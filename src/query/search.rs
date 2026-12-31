use crate::db::{Database, SearchHit};
use anyhow::Result;
use colored::*;

/// Arama sorgusunu çalıştırır ve sonuçları yazdırır.
pub fn execute_search(db: &Database, query: &str) -> Result<()> {
    let results = db.search(query)?;
    execute_search_hits(&results, query)
}

/// Hazır sonuç listesini yazdırır.
pub fn execute_search_hits(results: &[SearchHit], query: &str) -> Result<()> {
    if results.is_empty() {
        println!("{}", "  No results found.".dimmed());
        return Ok(());
    }

    println!(
        "  {} results for \"{}\":\n",
        results.len().to_string().cyan(),
        query.yellow()
    );

    for hit in results {
        let icon = match hit.kind.as_str() {
            "function" => "ƒ".cyan(),
            "method" => "ƒ".blue(),
            "class" => "C".magenta(),
            "struct" => "S".green(),
            "interface" => "I".yellow(),
            "enum" => "E".red(),
            "constant" => "K".white(),
            "type_alias" => "T".cyan(),
            "module" => "M".blue(),
            _ => "?".dimmed(),
        };
        println!(
            "  {} {} {}:{}",
            icon,
            hit.signature.white().bold(),
            hit.path.dimmed(),
            hit.start_line
        );
    }

    Ok(())
}
