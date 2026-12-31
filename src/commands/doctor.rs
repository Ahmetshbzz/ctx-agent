use super::*;
use serde_json::json;

pub(super) fn cmd_doctor(root: &Path, json_mode: bool) -> Result<()> {
    let mut checks = Vec::new();

    let data_dir = ctx::paths::projects_dir();
    checks.push(check(
        "data_dir",
        data_dir.is_ok(),
        data_dir
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|error| error.to_string()),
    ));

    let initialized = Database::exists(root);
    checks.push(check(
        "initialized",
        initialized,
        if initialized {
            "project index exists".to_string()
        } else {
            "run `ctx init` in the project root".to_string()
        },
    ));

    if initialized {
        match Database::open(root) {
            Ok(db) => {
                let files = db.count_files().unwrap_or(0);
                let generation = db
                    .get_meta("index_generation")
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "0".to_string());
                checks.push(check(
                    "index",
                    files > 0 && generation != "0",
                    format!("{files} files, generation {generation}"),
                ));
            }
            Err(error) => checks.push(check("index", false, error.to_string())),
        }
    }

    let git_ok = root.join(".git").exists();
    checks.push(check(
        "git",
        true,
        if git_ok {
            "git repository detected".to_string()
        } else {
            "not a git repository; history and decisions stay empty".to_string()
        },
    ));

    let watch = watcher::watch_status(root);
    checks.push(check(
        "watch",
        true,
        if watch.running {
            format!("running pid {}", watch.pid.unwrap_or(0))
        } else {
            "not running; `ctx watch` or agent auto-watch can start it".to_string()
        },
    ));

    let binary = std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "ctx".to_string());
    checks.push(check("binary", true, binary));

    let failed = checks.iter().filter(|item| item["ok"] == false).count();

    if json_mode {
        println!(
            "{}",
            json!({
                "command": "doctor",
                "ok": failed == 0,
                "failed": failed,
                "checks": checks,
            })
        );
    } else {
        println!("\n  ctx doctor\n");
        for item in &checks {
            let mark = if item["ok"] == true { "OK" } else { "!!" };
            println!(
                "  {mark}  {:<12} {}",
                item["name"].as_str().unwrap_or(""),
                item["detail"].as_str().unwrap_or("")
            );
        }
        println!();
    }

    if failed > 0 {
        anyhow::bail!("{failed} doctor check(s) failed");
    }
    Ok(())
}

fn check(name: &str, ok: bool, detail: String) -> serde_json::Value {
    json!({
        "name": name,
        "ok": ok,
        "detail": detail,
    })
}
