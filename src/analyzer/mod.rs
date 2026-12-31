pub mod graph;
pub mod parser;
pub mod resolve;
pub mod scanner;

use anyhow::{Context, Result};
use rayon::prelude::*;
use std::path::Path;

use crate::db::Database;
use parser::{parse_file, ExtractedSymbol, ParseResult};

/// Projenin tam analizini çalıştırır.
pub fn analyze_project(db: &Database, root: &Path) -> Result<AnalysisResult> {
    let files = scanner::scan_project(root)?;

    let mut total_symbols = 0usize;
    let mut total_imports = 0usize;
    let mut analyzed_files = 0usize;
    let mut skipped_files = 0usize;
    let mut all_paths: Vec<String> = Vec::new();
    let mut pending: Vec<(usize, String, String)> = Vec::new();

    for (index, file) in files.iter().enumerate() {
        all_paths.push(file.relative_path.clone());

        // Hash değişmediyse yeniden ayrıştırma.
        let existing = db.get_file_by_path(&file.relative_path)?;
        let needs_reanalyze = existing.map(|f| f.hash != file.hash).unwrap_or(true);

        db.upsert_file(
            &file.relative_path,
            &file.language,
            file.size_bytes as i64,
            &file.hash,
            file.line_count as i64,
        )?;

        if !needs_reanalyze {
            skipped_files += 1;
            continue;
        }

        pending.push((index, file.content.clone(), file.language.clone()));
        analyzed_files += 1;
    }

    // Ayrıştırma CPU işidir; SQLite yazmaları ana iş parçacığında kalır.
    let parsed: Vec<(usize, Option<ParseResult>)> = pending
        .par_iter()
        .map(|(index, content, language)| {
            let file = &files[*index];
            if file.parse {
                (*index, parse_file(content, language).ok())
            } else {
                (*index, None)
            }
        })
        .collect();

    for (index, result) in parsed {
        let file = &files[index];
        let file_id = db
            .get_file_id(&file.relative_path)?
            .context("File should exist after upsert")?;

        db.clear_symbols(file_id)?;
        db.clear_dependencies(file_id)?;

        if let Some(result) = result {
            for sym in &result.symbols {
                store_symbol(db, file_id, sym, None)?;
                total_symbols += 1;
                total_symbols += sym.children.len();
            }

            for imp in &result.imports {
                db.insert_dependency(
                    file_id,
                    &imp.path,
                    &imp.kind,
                    &serde_json::to_string(&imp.names).unwrap_or_else(|_| "[]".to_string()),
                )?;
                total_imports += 1;
            }
        }
    }

    // Artık bulunmayan dosyaları sil.
    let removed = db.remove_files_not_in(&all_paths)?;

    // İçe aktarma bağlarını çöz.
    db.resolve_dependencies()?;

    // Arama indeksini yeniden kur.
    db.rebuild_search_index()?;

    Ok(AnalysisResult {
        total_files: files.len(),
        analyzed_files,
        skipped_files,
        removed_files: removed,
        total_symbols,
        total_imports,
    })
}

/// Sembolü ve çocuklarını özyinelemeli kaydeder.
fn store_symbol(
    db: &Database,
    file_id: i64,
    sym: &ExtractedSymbol,
    parent_id: Option<i64>,
) -> Result<()> {
    let sym_id = db.insert_symbol(
        file_id,
        &sym.name,
        &sym.kind,
        sym.start_line as i64,
        sym.end_line as i64,
        &sym.signature,
        parent_id,
    )?;

    for child in &sym.children {
        store_symbol(db, file_id, child, Some(sym_id))?;
    }

    Ok(())
}

/// Proje analizi sonucu
#[derive(Debug)]
pub struct AnalysisResult {
    pub total_files: usize,
    pub analyzed_files: usize,
    pub skipped_files: usize,
    pub removed_files: usize,
    pub total_symbols: usize,
    pub total_imports: usize,
}
