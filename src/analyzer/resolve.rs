use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::paths::normalize_relative;

/// Dil bazlı içe aktarma çözümlemesi için dosya dizini.
pub struct ResolveIndex {
    pub by_path: HashMap<String, i64>,
    go_packages: HashMap<String, i64>,
    go_modules: Vec<GoModule>,
    python_modules: HashMap<String, i64>,
    js_packages: HashMap<String, String>,
    rust_crates: HashMap<String, String>,
}

#[derive(Debug, Clone)]
struct GoModule {
    import_path: String,
    relative_root: String,
}

impl ResolveIndex {
    pub fn build(
        project_root: &Path,
        files: &[(i64, String, String)],
        go_mod_paths: &[String],
    ) -> Self {
        let mut by_path = HashMap::new();
        let mut go_packages: HashMap<String, (i64, bool)> = HashMap::new();
        let mut python_modules = HashMap::new();

        for (id, path, language) in files {
            by_path.insert(path.clone(), *id);
            if language == "go" {
                let package = Path::new(path)
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .to_string_lossy()
                    .replace('\\', "/");
                let is_test = path.ends_with("_test.go");
                match go_packages.get(&package) {
                    Some((_, existing_is_test)) if !existing_is_test || is_test => {}
                    _ => {
                        go_packages.insert(package, (*id, is_test));
                    }
                }
            }
            if language == "python" {
                for key in python_module_keys(path) {
                    python_modules.entry(key).or_insert(*id);
                }
            }
        }

        Self {
            by_path,
            go_packages: go_packages
                .into_iter()
                .map(|(package, (id, _))| (package, id))
                .collect(),
            go_modules: discover_go_modules(project_root, go_mod_paths),
            python_modules,
            js_packages: discover_js_packages(project_root, files),
            rust_crates: discover_rust_crates(project_root, files),
        }
    }

    pub fn resolve(&self, from_path: &str, language: &str, raw_target: &str) -> Option<i64> {
        let target = raw_target.trim();
        if target.is_empty() {
            return None;
        }
        match language {
            "go" => resolve_go_import(target, &self.go_modules, &self.go_packages),
            "python" => self.resolve_python(from_path, target),
            "typescript" | "tsx" | "javascript" | "jsx" => self.resolve_js(from_path, target),
            "rust" => self.resolve_rust(from_path, target),
            "c" | "cpp" => self.resolve_c_include(from_path, target),
            _ => self.resolve_relative_only(from_path, target),
        }
    }

    fn lookup(&self, candidate: &str) -> Option<i64> {
        let normalized = normalize_relative(candidate);
        self.by_path.get(&normalized).copied()
    }

    fn lookup_with_exts(&self, base: &str, exts: &[&str]) -> Option<i64> {
        let normalized = normalize_relative(base);
        if let Some(id) = self.lookup(&normalized) {
            return Some(id);
        }
        for ext in exts {
            if let Some(id) = self.lookup(&format!("{normalized}{ext}")) {
                return Some(id);
            }
        }
        None
    }

    fn resolve_python(&self, from_path: &str, target: &str) -> Option<i64> {
        if target.starts_with('.') {
            return self.resolve_python_relative(from_path, target);
        }
        if let Some(id) = self.python_modules.get(target).copied() {
            return Some(id);
        }
        // `flask.app` gibi paket yolları
        let as_path = target.replace('.', "/");
        self.lookup_with_exts(&as_path, &[".py"])
            .or_else(|| self.lookup(&format!("{as_path}/__init__.py")))
            .or_else(|| self.lookup_with_exts(&format!("src/{as_path}"), &[".py"]))
            .or_else(|| self.lookup(&format!("src/{as_path}/__init__.py")))
    }

    fn resolve_python_relative(&self, from_path: &str, target: &str) -> Option<i64> {
        let dots = target.chars().take_while(|ch| *ch == '.').count();
        let rest = target[dots..].trim_start_matches('.');
        let mut dir = Path::new(from_path)
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .to_path_buf();
        // İlk nokta mevcut paket; sonrakiler bir üst dizine çıkar.
        for _ in 1..dots {
            dir = dir.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
        }
        let joined = if rest.is_empty() {
            dir.join("__init__.py")
        } else {
            dir.join(rest.replace('.', "/"))
        };
        let base = normalize_relative(&joined.to_string_lossy());
        if rest.is_empty() {
            return self.lookup(&base);
        }
        self.lookup_with_exts(&base, &[".py"])
            .or_else(|| self.lookup(&format!("{base}/__init__.py")))
    }

    fn resolve_js(&self, from_path: &str, target: &str) -> Option<i64> {
        let cleaned = target.split('?').next().unwrap_or(target);
        if cleaned.starts_with('.') || cleaned.starts_with('/') {
            return self.resolve_js_relative(from_path, cleaned);
        }
        if let Some(root) = self.js_packages.get(cleaned) {
            return self.resolve_js_relative(&format!("{root}/index.ts"), "./");
        }
        // `@scope/pkg/subpath`
        if let Some((pkg, sub)) = split_package_subpath(cleaned) {
            if let Some(root) = self.js_packages.get(pkg) {
                return self.resolve_js_relative(&format!("{root}/index.ts"), &format!("./{sub}"));
            }
        }
        None
    }

    fn resolve_js_relative(&self, from_path: &str, target: &str) -> Option<i64> {
        let from_dir = Path::new(from_path)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let joined = if target.starts_with('/') {
            PathBuf::from(target.trim_start_matches('/'))
        } else {
            from_dir.join(target)
        };
        let base = normalize_relative(&joined.to_string_lossy());
        const EXTS: &[&str] = &[".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".json"];
        if let Some(id) = self.lookup(&base) {
            return Some(id);
        }
        if Path::new(&base).extension().is_some() {
            // `.js` uzantısı TypeScript kaynağına işaret edebilir.
            if let Some(stripped) = base.strip_suffix(".js") {
                if let Some(id) = self.lookup_with_exts(stripped, &[".ts", ".tsx"]) {
                    return Some(id);
                }
            }
            return self.lookup(&base);
        }
        self.lookup_with_exts(&base, EXTS).or_else(|| {
            for ext in EXTS {
                if let Some(id) = self.lookup(&format!("{base}/index{ext}")) {
                    return Some(id);
                }
            }
            None
        })
    }

    fn resolve_rust(&self, from_path: &str, raw_target: &str) -> Option<i64> {
        let target = normalize_rust_use(raw_target)?;
        if target == "std"
            || target.starts_with("std::")
            || target == "alloc"
            || target.starts_with("alloc::")
        {
            return None;
        }

        if let Some(rest) = target.strip_prefix("crate::") {
            return self.resolve_rust_mod_path("src", rest);
        }
        if target == "crate" {
            return self
                .lookup("src/lib.rs")
                .or_else(|| self.lookup("src/main.rs"));
        }
        if let Some(rest) = target.strip_prefix("self::") {
            let dir = rust_module_dir(from_path);
            return self.resolve_rust_mod_path(&dir, rest);
        }
        if target.starts_with("super::") {
            return self.resolve_rust_super(from_path, &target);
        }
        if !target.contains("::") {
            // `mod foo;` aynı dizindeki dosyayı gösterir.
            let dir = Path::new(from_path)
                .parent()
                .unwrap_or_else(|| Path::new(""));
            let base = normalize_relative(&dir.join(&target).to_string_lossy());
            if let Some(id) = self
                .lookup(&format!("{base}.rs"))
                .or_else(|| self.lookup(&format!("{base}/mod.rs")))
            {
                return Some(id);
            }
        }

        let crate_name = target
            .split("::")
            .next()
            .unwrap_or(&target)
            .replace('-', "_");
        if crate_name == "core" {
            // `core` hem standart kütüphane hem yerel modül olabilir; önce yerel dosyayı dene.
            if let Some(id) = self
                .lookup("src/core.rs")
                .or_else(|| self.lookup("src/core/mod.rs"))
                .or_else(|| {
                    let dir = Path::new(from_path)
                        .parent()
                        .unwrap_or_else(|| Path::new(""));
                    let base = normalize_relative(&dir.join("core").to_string_lossy());
                    self.lookup(&format!("{base}.rs"))
                        .or_else(|| self.lookup(&format!("{base}/mod.rs")))
                })
            {
                return Some(id);
            }
            return None;
        }
        if let Some(crate_root) = self.rust_crates.get(&crate_name) {
            let rest = target.split_once("::").map(|(_, rest)| rest).unwrap_or("");
            if rest.is_empty() {
                return self
                    .lookup(&format!("{crate_root}/src/lib.rs"))
                    .or_else(|| self.lookup(&format!("{crate_root}/src/main.rs")))
                    .or_else(|| {
                        if crate_root.is_empty() {
                            self.lookup("src/lib.rs")
                        } else {
                            None
                        }
                    });
            }
            let src_root = if crate_root.is_empty() {
                "src".to_string()
            } else {
                format!("{crate_root}/src")
            };
            return self.resolve_rust_mod_path(&src_root, rest);
        }
        None
    }

    fn resolve_rust_super(&self, from_path: &str, target: &str) -> Option<i64> {
        let mut rest = target;
        let mut dir = rust_super_dir(from_path);
        // İlk `super` mevcut modülün ebeveynidir; sonrakiler bir üst dizine çıkar.
        rest = rest.strip_prefix("super::").unwrap_or("");
        while let Some(next) = rest.strip_prefix("super::") {
            dir = parent_dir(&dir);
            rest = next;
        }
        if rest == "super" {
            dir = parent_dir(&dir);
            rest = "";
        }
        if rest.is_empty() {
            return self
                .lookup(&format!("{dir}/mod.rs"))
                .or_else(|| self.lookup(&format!("{dir}.rs")))
                .or_else(|| self.lookup("src/lib.rs"));
        }
        self.resolve_rust_mod_path(&dir, rest)
    }

    fn resolve_rust_mod_path(&self, root: &str, rest: &str) -> Option<i64> {
        let rel = rest.replace("::", "/");
        let base = if root.is_empty() {
            rel.clone()
        } else if rel.is_empty() {
            root.to_string()
        } else {
            format!("{root}/{rel}")
        };
        // `crate::db::Database` için son parça sembol olabilir.
        if let Some(id) = self
            .lookup(&format!("{base}.rs"))
            .or_else(|| self.lookup(&format!("{base}/mod.rs")))
        {
            return Some(id);
        }
        if let Some((parent, _)) = base.rsplit_once('/') {
            return self
                .lookup(&format!("{parent}.rs"))
                .or_else(|| self.lookup(&format!("{parent}/mod.rs")));
        }
        self.lookup(&format!("{root}.rs"))
            .or_else(|| self.lookup(&format!("{root}/mod.rs")))
            .or_else(|| self.lookup("src/lib.rs"))
    }

    fn resolve_c_include(&self, from_path: &str, target: &str) -> Option<i64> {
        let cleaned = target.trim_matches(|ch| ch == '"' || ch == '<' || ch == '>');
        if target.contains('<') {
            return None;
        }
        self.resolve_relative_only(from_path, cleaned)
            .or_else(|| self.lookup(cleaned))
    }

    fn resolve_relative_only(&self, from_path: &str, target: &str) -> Option<i64> {
        if !(target.starts_with('.') || target.contains('/')) {
            return None;
        }
        let from_dir = Path::new(from_path)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let joined = from_dir.join(target);
        self.lookup(&normalize_relative(&joined.to_string_lossy()))
    }
}

fn rust_module_dir(from_path: &str) -> String {
    let path = Path::new(from_path);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem == "mod" || stem == "lib" || stem == "main" {
        path.parent()
            .unwrap_or_else(|| Path::new(""))
            .to_string_lossy()
            .replace('\\', "/")
    } else {
        path.with_extension("").to_string_lossy().replace('\\', "/")
    }
}

/// `super` için başlangıç dizini: alt modül dosyasında dosyanın bulunduğu klasör.
fn rust_super_dir(from_path: &str) -> String {
    let path = Path::new(from_path);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem == "mod" || stem == "lib" || stem == "main" {
        path.parent()
            .and_then(Path::parent)
            .unwrap_or_else(|| Path::new(""))
            .to_string_lossy()
            .replace('\\', "/")
    } else {
        path.parent()
            .unwrap_or_else(|| Path::new(""))
            .to_string_lossy()
            .replace('\\', "/")
    }
}

fn parent_dir(dir: &str) -> String {
    Path::new(dir)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_string_lossy()
        .replace('\\', "/")
}

fn normalize_rust_use(raw: &str) -> Option<String> {
    let mut target = raw.trim().trim_end_matches(';').trim();
    if let Some(stripped) = target.strip_prefix("pub ") {
        target = stripped.trim();
    }
    if let Some(stripped) = target.strip_prefix("use ") {
        target = stripped.trim();
    }
    if let Some((left, _)) = target.split_once(" as ") {
        target = left.trim();
    }
    if let Some((left, _)) = target.split_once('{') {
        target = left.trim().trim_end_matches("::").trim();
    }
    if target.is_empty() {
        None
    } else {
        Some(target.replace(['\n', ' '], ""))
    }
}

fn python_module_keys(path: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let without_ext = path.strip_suffix(".py").unwrap_or(path);
    let dotted = without_ext.replace('/', ".");
    keys.push(dotted.clone());
    if let Some(stripped) = dotted.strip_suffix(".__init__") {
        keys.push(stripped.to_string());
    }
    if let Some(stripped) = dotted.strip_prefix("src.") {
        keys.push(stripped.to_string());
        if let Some(init) = stripped.strip_suffix(".__init__") {
            keys.push(init.to_string());
        }
    }
    keys
}

fn split_package_subpath(target: &str) -> Option<(&str, &str)> {
    if let Some(rest) = target.strip_prefix('@') {
        let mut parts = rest.splitn(3, '/');
        let scope = parts.next()?;
        let name = parts.next()?;
        let sub = parts.next()?;
        let pkg_len = 1 + scope.len() + 1 + name.len();
        return Some((&target[..pkg_len], sub));
    }
    target.split_once('/')
}

fn discover_go_modules(project_root: &Path, go_mod_paths: &[String]) -> Vec<GoModule> {
    let mut modules = Vec::new();
    for relative_path in go_mod_paths {
        let path = project_root.join(relative_path);
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some(import_path) = parse_go_module_path(&content) else {
            continue;
        };
        let relative_root = Path::new(relative_path)
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .to_string_lossy()
            .replace('\\', "/");
        modules.push(GoModule {
            import_path,
            relative_root,
        });
    }
    modules.sort_by_key(|module| std::cmp::Reverse(module.import_path.len()));
    modules
}

pub fn parse_go_module_path(content: &str) -> Option<String> {
    content.lines().find_map(|line| {
        let line = line.split("//").next()?.trim();
        let mut parts = line.split_whitespace();
        (parts.next()? == "module")
            .then(|| parts.next().map(str::to_owned))
            .flatten()
    })
}

fn resolve_go_import(
    raw_target: &str,
    modules: &[GoModule],
    packages: &HashMap<String, i64>,
) -> Option<i64> {
    let target = raw_target.trim().trim_matches('"');
    // Nokta içermeyen yollar standart kütüphanedir; yerel `errors.go` ile eşleme.
    if !target.contains('.') && !target.contains('/') {
        let module = modules.iter().find(|module| target == module.import_path)?;
        let package = module.relative_root.clone();
        return packages.get(&package).copied();
    }
    let module = modules.iter().find(|module| {
        target == module.import_path
            || target
                .strip_prefix(&module.import_path)
                .is_some_and(|rest| rest.starts_with('/'))
    })?;
    let suffix = target
        .strip_prefix(&module.import_path)?
        .trim_start_matches('/');
    let package = match (module.relative_root.is_empty(), suffix.is_empty()) {
        (true, _) => suffix.to_string(),
        (_, true) => module.relative_root.clone(),
        _ => format!("{}/{}", module.relative_root, suffix),
    };
    packages.get(&package).copied()
}

fn discover_js_packages(
    project_root: &Path,
    files: &[(i64, String, String)],
) -> HashMap<String, String> {
    let mut packages = HashMap::new();
    for (_, path, language) in files {
        if language != "json" || !path.ends_with("package.json") {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(project_root.join(path)) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) else {
            continue;
        };
        let Some(name) = value.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let root = Path::new(path)
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .to_string_lossy()
            .replace('\\', "/");
        packages.insert(name.to_string(), root);
    }
    packages
}

fn discover_rust_crates(
    project_root: &Path,
    files: &[(i64, String, String)],
) -> HashMap<String, String> {
    let mut crates = HashMap::new();
    let mut seen = HashSet::new();
    for (_, path, language) in files {
        if language != "toml" || !path.ends_with("Cargo.toml") {
            continue;
        }
        if !seen.insert(path.clone()) {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(project_root.join(path)) else {
            continue;
        };
        if let Some(name) = parse_cargo_package_name(&content) {
            let root = Path::new(path)
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .to_string_lossy()
                .replace('\\', "/");
            crates.insert(name.replace('-', "_"), root);
        }
    }
    crates
}

fn parse_cargo_package_name(content: &str) -> Option<String> {
    let mut in_package = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = trimmed.strip_prefix("name") {
                let rest = rest.trim().trim_start_matches('=').trim();
                return Some(rest.trim_matches('"').trim_matches('\'').to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(files: &[(&str, &str)]) -> ResolveIndex {
        let owned: Vec<(i64, String, String)> = files
            .iter()
            .enumerate()
            .map(|(i, (path, lang))| (i as i64 + 1, path.to_string(), lang.to_string()))
            .collect();
        ResolveIndex::build(Path::new("/tmp"), &owned, &[])
    }

    #[test]
    fn python_relative_and_package_imports() {
        let idx = index(&[
            ("src/flask/__init__.py", "python"),
            ("src/flask/app.py", "python"),
            ("src/flask/typing.py", "python"),
        ]);
        assert_eq!(
            idx.resolve("src/flask/__init__.py", "python", ".app"),
            Some(2)
        );
        assert_eq!(idx.resolve("src/flask/app.py", "python", "typing"), None);
        assert_eq!(
            idx.resolve("src/flask/app.py", "python", "flask.app"),
            Some(2)
        );
    }

    #[test]
    fn js_relative_imports_resolve() {
        let idx = index(&[
            ("src/index.ts", "typescript"),
            ("src/router.ts", "typescript"),
            ("src/ui/index.tsx", "tsx"),
        ]);
        assert_eq!(
            idx.resolve("src/index.ts", "typescript", "./router"),
            Some(2)
        );
        assert_eq!(idx.resolve("src/index.ts", "typescript", "./ui"), Some(3));
        assert_eq!(idx.resolve("src/index.ts", "typescript", "react"), None);
    }

    #[test]
    fn rust_super_and_crate_imports() {
        let idx = index(&[
            ("src/lib.rs", "rust"),
            ("src/db/mod.rs", "rust"),
            ("src/db/core.rs", "rust"),
            ("src/db/files.rs", "rust"),
        ]);
        assert_eq!(
            idx.resolve("src/db/files.rs", "rust", "super::core::Database"),
            Some(3)
        );
        assert_eq!(
            idx.resolve("src/analyzer/mod.rs", "rust", "crate::db::Database"),
            Some(2)
        );
        assert_eq!(
            idx.resolve("src/db/files.rs", "rust", "anyhow::Result"),
            None
        );
        assert_eq!(idx.resolve("src/db/mod.rs", "rust", "core"), Some(3));
    }

    #[test]
    fn go_stdlib_does_not_match_local_file() {
        let idx = index(&[("errors.go", "go"), ("auth.go", "go")]);
        assert_eq!(idx.resolve("auth.go", "go", "errors"), None);
    }

    #[test]
    fn parses_go_module_directive() {
        assert_eq!(
            parse_go_module_path("// comment\nmodule example.test/app // main\n\ngo 1.26\n"),
            Some("example.test/app".to_string())
        );
    }
}
