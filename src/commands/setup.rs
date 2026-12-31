use super::*;
use crate::cli::SetupTarget;

pub(super) fn cmd_setup(target: SetupTarget, json_mode: bool) -> Result<()> {
    let binary = std::env::current_exe()
        .ok()
        .and_then(|path| path.to_str().map(str::to_owned))
        .unwrap_or_else(|| "ctx".to_string());

    let snippet = match target {
        SetupTarget::Claude => format!(
            "{{\n  \"mcpServers\": {{\n    \"ctx\": {{\n      \"command\": \"{binary}\",\n      \"args\": [\"mcp\"]\n    }}\n  }}\n}}\n"
        ),
        SetupTarget::Cursor => format!(
            "{{\n  \"mcpServers\": {{\n    \"ctx\": {{\n      \"command\": \"{binary}\",\n      \"args\": [\"mcp\"]\n    }}\n  }}\n}}\n"
        ),
        SetupTarget::Codex => format!(
            "[mcp_servers.ctx]\ncommand = \"{binary}\"\nargs = [\"mcp\"]\n"
        ),
        SetupTarget::Gemini => format!(
            "{{\n  \"mcpServers\": {{\n    \"ctx\": {{\n      \"command\": \"{binary}\",\n      \"args\": [\"mcp\"]\n    }}\n  }}\n}}\n"
        ),
        SetupTarget::Vscode => format!(
            "{{\n  \"mcp\": {{\n    \"servers\": {{\n      \"ctx\": {{\n        \"command\": \"{binary}\",\n        \"args\": [\"mcp\"]\n      }}\n    }}\n  }}\n}}\n"
        ),
    };

    if json_mode {
        println!(
            "{}",
            json!({
                "command": "setup",
                "target": format!("{target:?}").to_ascii_lowercase(),
                "snippet": snippet,
            })
        );
    } else {
        print!("{snippet}");
    }
    Ok(())
}
