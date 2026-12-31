use anyhow::Result;
use ignore::WalkBuilder;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::paths::normalize_relative;

/// Ayrıştırılacak en büyük dosya. Daha büyükleri izlenir ama parse edilmez.
pub const MAX_PARSE_BYTES: u64 = 1_500_000;
/// Hiç okunmayacak üst sınır; bellek taşmasını önler.
pub const MAX_READ_BYTES: u64 = 8_000_000;
const BINARY_SNIFF_BYTES: usize = 8_192;

/// Represents a discovered source file
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub relative_path: String,
    pub absolute_path: PathBuf,
    pub language: String,
    pub size_bytes: u64,
    pub content: String,
    pub line_count: usize,
    pub hash: String,
    pub parse: bool,
}

/// Map file extension to language name
fn detect_language(ext: &str) -> Option<&'static str> {
    match ext {
        "ts" => Some("typescript"),
        "tsx" => Some("tsx"),
        "js" | "mjs" | "cjs" => Some("javascript"),
        "jsx" => Some("jsx"),
        "py" | "pyw" => Some("python"),
        "rs" => Some("rust"),
        "go" => Some("go"),
        "java" => Some("java"),
        "c" | "h" => Some("c"),
        "cpp" | "cc" | "cxx" | "hpp" | "hxx" => Some("cpp"),
        "rb" => Some("ruby"),
        "php" => Some("php"),
        "swift" => Some("swift"),
        "kt" | "kts" => Some("kotlin"),
        "cs" => Some("csharp"),
        "json" => Some("json"),
        "yaml" | "yml" => Some("yaml"),
        "toml" => Some("toml"),
        "md" => Some("markdown"),
        "html" | "htm" => Some("html"),
        "css" | "scss" | "sass" | "less" => Some("css"),
        "sql" => Some("sql"),
        "sh" | "bash" | "zsh" => Some("shell"),
        "dockerfile" => Some("dockerfile"),
        _ => None,
    }
}

/// Languages we can parse with tree-sitter
pub fn is_parseable(language: &str) -> bool {
    matches!(
        language,
        "typescript"
            | "tsx"
            | "javascript"
            | "jsx"
            | "python"
            | "rust"
            | "go"
            | "c"
            | "cpp"
            | "csharp"
            | "java"
            | "php"
            | "ruby"
            | "shell"
            | "bash"
    )
}

fn hash_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0)
}

fn skip_dir_name(name: &str) -> bool {
    matches!(
        name,
        "node_modules"
            | ".git"
            | ".ctx"
            | "target"
            | "__pycache__"
            | ".next"
            | ".venv"
            | "venv"
            | ".tox"
            | "vendor"
            | "coverage"
            | ".cache"
            | ".turbo"
            | ".parcel-cache"
    )
}

/// Scan a project directory and return all source files
pub fn scan_project(root: &Path) -> Result<Vec<ScannedFile>> {
    let mut files = Vec::new();

    let walker = WalkBuilder::new(root)
        .hidden(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .follow_links(false)
        .add_custom_ignore_filename(".ctxignore")
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            !skip_dir_name(name.as_ref())
        })
        .build();

    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        let path = entry.path();
        let file_type = entry.file_type();
        let is_symlink = file_type.is_some_and(|ft| ft.is_symlink());
        let is_file = file_type.is_some_and(|ft| ft.is_file());
        // Dizin döngüsüne girmemek için yalnızca dosyaya giden sembolik bağları izle.
        if !(is_file || (is_symlink && path.is_file())) {
            continue;
        }

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

        let language = if file_name == "go.mod" {
            "gomod"
        } else if file_name.eq_ignore_ascii_case("dockerfile") {
            "dockerfile"
        } else {
            match detect_language(ext) {
                Some(lang) => lang,
                None => continue,
            }
        };

        let metadata = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if metadata.len() > MAX_READ_BYTES {
            continue;
        }

        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(_) => continue,
        };
        if looks_binary(&bytes) {
            continue;
        }

        let hash = hash_bytes(&bytes);
        let line_count = bytes.iter().filter(|byte| **byte == b'\n').count()
            + usize::from(!bytes.is_empty() && !bytes.ends_with(b"\n"));
        let parse = is_parseable(language) && metadata.len() <= MAX_PARSE_BYTES;
        let content = if parse {
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::new()
        };

        let relative_path = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();

        files.push(ScannedFile {
            relative_path: normalize_relative(&relative_path),
            absolute_path: path.to_path_buf(),
            language: language.to_string(),
            size_bytes: metadata.len(),
            content,
            line_count,
            hash,
            parse,
        });
    }

    files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(files)
}

/// Get project stats summary
pub fn project_stats(files: &[ScannedFile]) -> HashMap<String, (usize, usize)> {
    let mut stats: HashMap<String, (usize, usize)> = HashMap::new();
    for f in files {
        let entry = stats.entry(f.language.clone()).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += f.line_count;
    }
    stats
}
