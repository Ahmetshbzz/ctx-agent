use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Stdio üzerinde MCP JSON-RPC döngüsü. Ajanlar tek binary ile bağlanır.
pub fn serve() -> Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut reader = stdin.lock();

    loop {
        let Some(message) = read_message(&mut reader)? else {
            break;
        };
        if let Some(response) = handle_message(&message)? {
            write_message(&mut stdout, &response)?;
        }
    }
    Ok(())
}

fn handle_message(message: &Value) -> Result<Option<Value>> {
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let id = message.get("id").cloned();

    // Bildirimlerin yanıtı yoktur.
    if id.is_none() {
        return Ok(None);
    }
    let id = id.unwrap_or(Value::Null);

    let result = match method {
        "initialize" => json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "ctx", "version": env!("CARGO_PKG_VERSION") }
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tool_definitions() }),
        "tools/call" => {
            let params = message.get("params").cloned().unwrap_or(json!({}));
            call_tool(&params)?
        }
        _ => {
            return Ok(Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") }
            })));
        }
    };

    Ok(Some(json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })))
}

fn tool_definitions() -> Vec<Value> {
    vec![
        tool(
            "ctx_init",
            "Index the project: files, symbols, imports, git decisions.",
            &["project_path"],
        ),
        tool(
            "ctx_status",
            "Compact project dashboard: files, symbols, languages, index generation.",
            &["project_path"],
        ),
        tool(
            "ctx_scan",
            "Incrementally re-index files whose content hash changed.",
            &["project_path"],
        ),
        tool_with_query(
            "ctx_query",
            "Search symbols. Exact names rank first. Returns file and line.",
        ),
        tool_with_path(
            "ctx_blast_radius",
            "Show files affected by changing a path. Use before editing.",
        ),
        tool(
            "ctx_map",
            "Directory map with file and symbol counts. Truncated for large repos.",
            &["project_path"],
        ),
        tool(
            "ctx_warnings",
            "Fragile, large, and potentially unused files.",
            &["project_path"],
        ),
        tool(
            "ctx_doctor",
            "Check install, index, git, and watch readiness.",
            &["project_path"],
        ),
        tool_with_pattern(
            "ctx_grep",
            "Raw text search when a symbol query is not enough.",
        ),
    ]
}

fn tool(name: &str, description: &str, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": {
                "project_path": { "type": "string", "description": "Absolute project root" }
            },
            "required": required
        }
    })
}

fn tool_with_query(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": {
                "project_path": { "type": "string" },
                "query": { "type": "string", "description": "Symbol name or prefix" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 50 },
                "offset": { "type": "integer", "minimum": 0 }
            },
            "required": ["project_path", "query"]
        }
    })
}

fn tool_with_path(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": {
                "project_path": { "type": "string" },
                "file_path": { "type": "string", "description": "Path relative to the project root" }
            },
            "required": ["project_path", "file_path"]
        }
    })
}

fn tool_with_pattern(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": {
                "project_path": { "type": "string" },
                "pattern": { "type": "string" },
                "max_results": { "type": "integer", "minimum": 1, "maximum": 200 }
            },
            "required": ["project_path", "pattern"]
        }
    })
}

fn call_tool(params: &Value) -> Result<Value> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let project = args
        .get("project_path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?);

    let output = match name {
        "ctx_init" => run_ctx(&project, &["--json", "init"])?,
        "ctx_status" => run_ctx(&project, &["--json", "status"])?,
        "ctx_scan" => run_ctx(&project, &["--json", "scan"])?,
        "ctx_map" => run_ctx(&project, &["--json", "map"])?,
        "ctx_warnings" => run_ctx(&project, &["--json", "warnings"])?,
        "ctx_doctor" => run_ctx(&project, &["--json", "doctor"])?,
        "ctx_query" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20);
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0);
            run_ctx(
                &project,
                &[
                    "--json",
                    "query",
                    query,
                    "--limit",
                    &limit.to_string(),
                    "--offset",
                    &offset.to_string(),
                ],
            )?
        }
        "ctx_blast_radius" => {
            let path = args.get("file_path").and_then(Value::as_str).unwrap_or("");
            run_ctx(&project, &["--json", "blast-radius", path])?
        }
        "ctx_grep" => {
            let pattern = args.get("pattern").and_then(Value::as_str).unwrap_or("");
            let max = args
                .get("max_results")
                .and_then(Value::as_u64)
                .unwrap_or(60);
            run_ctx(
                &project,
                &["--json", "grep", pattern, "--max-results", &max.to_string()],
            )?
        }
        other => format!("{{\"error\":\"unknown tool: {other}\"}}"),
    };

    Ok(json!({
        "content": [{ "type": "text", "text": output }],
        "isError": output.contains("\"error\"") || output.starts_with("Error:")
    }))
}

fn run_ctx(project: &Path, args: &[&str]) -> Result<String> {
    let exe = std::env::current_exe().context("Failed to resolve ctx binary")?;
    let output = Command::new(exe)
        .arg("-p")
        .arg(project)
        .args(args)
        .env("CTX_AGENT_NO_WATCH", "1")
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("Failed to run ctx")?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(format!(
            "{{\"error\":{}}}",
            serde_json::to_string(if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            })
            .unwrap_or_else(|_| "\"ctx command failed\"".to_string())
        ))
    }
}

fn read_message(reader: &mut impl BufRead) -> Result<Option<Value>> {
    let mut content_length = None;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some(value) = trimmed.strip_prefix("Content-Length:") {
            content_length = value.trim().parse::<usize>().ok();
        }
    }
    let Some(length) = content_length else {
        anyhow::bail!("MCP message missing Content-Length");
    };
    let mut buf = vec![0u8; length];
    reader.read_exact(&mut buf)?;
    Ok(Some(serde_json::from_slice(&buf)?))
}

fn write_message(stdout: &mut impl Write, message: &Value) -> Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(stdout, "Content-Length: {}\r\n\r\n", body.len())?;
    stdout.write_all(&body)?;
    stdout.flush()?;
    Ok(())
}
