use anyhow::Result;
use ctx::analyzer::parser::parse_file;
use ctx::{analyzer::analyze_project, Database};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct TempProject {
    base: PathBuf,
    root: PathBuf,
    store: PathBuf,
}

impl TempProject {
    fn new() -> Result<Self> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let base = std::env::temp_dir().join(format!("ctx-reg-{}-{nonce}", std::process::id()));
        let root = base.join("project");
        let store = base.join("store");
        fs::create_dir_all(&root)?;
        Ok(Self { base, root, store })
    }

    fn write(&self, relative_path: &str, content: &str) -> Result<()> {
        let path = self.root.join(relative_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
        Ok(())
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn python_relative_import_keeps_module_path() {
    let result = parse_file("from .app import Flask\n", "python").unwrap();
    assert_eq!(result.imports.len(), 1);
    assert_eq!(result.imports[0].path, ".app");
    assert!(result.imports[0].names.contains(&"Flask".to_string()));
}

#[test]
fn tsx_function_with_jsx_is_extracted() {
    let source = "export function Hello() { return <span>hi</span>; }\n";
    let result = parse_file(source, "tsx").unwrap();
    assert!(result.symbols.iter().any(|symbol| symbol.name == "Hello"));
}

#[test]
fn resolves_python_relative_imports_and_ranks_exact_symbols() -> Result<()> {
    let project = TempProject::new()?;
    project.write("src/flask/__init__.py", "from .app import Flask\n")?;
    project.write("src/flask/app.py", "class Flask:\n    pass\n")?;
    project.write(
        "src/flask/views.py",
        "class View:\n    def dispatch_request(self):\n        return None\n",
    )?;
    project.write(
        "tests/test_app.py",
        "def test_flask_app():\n    assert True\n",
    )?;

    let db = Database::open_in(&project.root, project.store.clone())?;
    analyze_project(&db, &project.root)?;

    let init_id = db.get_file_id("src/flask/__init__.py")?.expect("init");
    let app_id = db.get_file_id("src/flask/app.py")?.expect("app");
    assert!(db
        .get_dependencies_of(init_id)?
        .iter()
        .any(|(target, path)| *target == Some(app_id) && path == ".app"));

    let hits = db.search("Flask")?;
    assert_eq!(hits.first().map(|hit| hit.name.as_str()), Some("Flask"));
    assert_eq!(
        hits.first().map(|hit| hit.path.as_str()),
        Some("src/flask/app.py")
    );
    Ok(())
}

#[test]
fn ignores_go_stdlib_when_local_file_shares_the_name() -> Result<()> {
    let project = TempProject::new()?;
    project.write("go.mod", "module example.test/app\n\ngo 1.22\n")?;
    project.write("errors.go", "package app\n\ntype E struct{}\n")?;
    project.write(
        "auth.go",
        "package app\n\nimport \"errors\"\n\nfunc F() { _ = errors.New(\"x\") }\n",
    )?;

    let db = Database::open_in(&project.root, project.store.clone())?;
    analyze_project(&db, &project.root)?;
    let auth_id = db.get_file_id("auth.go")?.expect("auth");
    assert!(db
        .get_dependencies_of(auth_id)?
        .iter()
        .any(|(target, path)| target.is_none() && path == "errors"));
    Ok(())
}

#[test]
fn empty_git_repo_can_initialize() -> Result<()> {
    let project = TempProject::new()?;
    project.write("main.rs", "fn main() {}\n")?;
    let status = Command::new("git")
        .args(["init"])
        .current_dir(&project.root)
        .status()?;
    assert!(status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["--project", path_text(&project.root), "--json", "init"])
        .env("CTX_AGENT_DATA_DIR", &project.store)
        .env("CTX_AGENT_NO_WATCH", "1")
        .output()?;
    assert!(
        output.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn blast_radius_missing_file_exits_nonzero() -> Result<()> {
    let project = TempProject::new()?;
    project.write("main.rs", "fn main() {}\n")?;
    let init = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["--project", path_text(&project.root), "--json", "init"])
        .env("CTX_AGENT_DATA_DIR", &project.store)
        .env("CTX_AGENT_NO_WATCH", "1")
        .output()?;
    assert!(init.status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args([
            "--project",
            path_text(&project.root),
            "--json",
            "blast-radius",
            "missing.rs",
        ])
        .env("CTX_AGENT_DATA_DIR", &project.store)
        .env("CTX_AGENT_NO_WATCH", "1")
        .output()?;
    assert!(!output.status.success());
    Ok(())
}

#[test]
fn doctor_setup_and_query_limit_work() -> Result<()> {
    let project = TempProject::new()?;
    project.write("main.rs", "fn main() {}\nfn helper() {}\n")?;
    let init = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["--project", path_text(&project.root), "--json", "init"])
        .env("CTX_AGENT_DATA_DIR", &project.store)
        .env("CTX_AGENT_NO_WATCH", "1")
        .output()?;
    assert!(init.status.success());

    let doctor = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["--project", path_text(&project.root), "--json", "doctor"])
        .env("CTX_AGENT_DATA_DIR", &project.store)
        .env("CTX_AGENT_NO_WATCH", "1")
        .output()?;
    assert!(
        doctor.status.success(),
        "doctor failed: {}",
        String::from_utf8_lossy(&doctor.stderr)
    );

    let query = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args([
            "--project",
            path_text(&project.root),
            "--json",
            "query",
            "main",
            "--limit",
            "1",
        ])
        .env("CTX_AGENT_DATA_DIR", &project.store)
        .env("CTX_AGENT_NO_WATCH", "1")
        .output()?;
    let payload: serde_json::Value = serde_json::from_slice(&query.stdout)?;
    assert_eq!(payload["count"], 1);

    let setup = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["setup", "cursor"])
        .output()?;
    let stdout = String::from_utf8_lossy(&setup.stdout);
    assert!(stdout.contains("\"mcp\""));
    Ok(())
}

fn path_text(path: &Path) -> &str {
    path.to_str().expect("fixture path must be UTF-8")
}
