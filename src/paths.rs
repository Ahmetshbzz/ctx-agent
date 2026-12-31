use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Kullanıcıya ait ctx veri kökünü döndürür.
/// CTX_AGENT_HOME, HOME ve Windows USERPROFILE sırasıyla denenir.
pub fn ctx_home() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("CTX_AGENT_HOME") {
        return Ok(PathBuf::from(path));
    }
    if let Some(path) = std::env::var_os("CTX_AGENT_DATA_DIR") {
        // Veri dizini verilmişse üst dizini ev kabul et; watch durumu da burada dursun.
        let data = PathBuf::from(path);
        if let Some(parent) = data.parent() {
            return Ok(parent.to_path_buf());
        }
        return Ok(data);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".ctx-agent"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        return Ok(PathBuf::from(home).join(".ctx-agent"));
    }
    anyhow::bail!("Could not determine a home directory. Set HOME, USERPROFILE, or CTX_AGENT_HOME.")
}

/// Proje veritabanlarının tutulduğu kök.
pub fn projects_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("CTX_AGENT_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    Ok(ctx_home()?.join("projects"))
}

/// Watch durum dosyalarının dizini.
pub fn watch_state_dir() -> Result<PathBuf> {
    Ok(ctx_home()?.join("watch-state"))
}

/// Watch günlüklerinin dizini.
pub fn watch_log_dir() -> Result<PathBuf> {
    Ok(ctx_home()?.join("watch-logs"))
}

/// Göreli yolu her platformda `/` ayırıcılı hale getirir ve `.` / `..` parçalarını sadeleştirir.
pub fn normalize_relative(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    let mut parts = Vec::new();
    for part in replaced.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Mutlak veya göreli girdiyi proje içi göreli yola çevirir.
pub fn relativize_input(project_root: &Path, input: &str) -> String {
    let raw = PathBuf::from(input);
    let candidate = if raw.is_absolute() {
        raw
    } else {
        project_root.join(&raw)
    };
    let canonical_root =
        std::fs::canonicalize(project_root).unwrap_or_else(|_| project_root.to_path_buf());
    let canonical_input = std::fs::canonicalize(&candidate).unwrap_or(candidate);
    if let Ok(relative) = canonical_input.strip_prefix(&canonical_root) {
        return normalize_relative(&relative.to_string_lossy());
    }
    normalize_relative(input)
}

/// Ev dizinini oluşturur.
pub fn ensure_dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).with_context(|| format!("Failed to create {}", path.display()))
}
