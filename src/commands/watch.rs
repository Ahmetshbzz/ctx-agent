use super::*;

pub(super) fn cmd_watch(root: &Path) -> Result<()> {
    let db = ensure_initialized(root)?;
    drop(db); // İzleyici kendi bağlantısını açmadan önce kapat

    println!("\n  {} — Watch Mode\n", "ctx-agent".cyan().bold());
    watcher::watch_project(root)?;
    Ok(())
}
