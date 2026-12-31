use super::*;

pub(super) fn cmd_query(
    root: &Path,
    term: &str,
    limit: usize,
    offset: usize,
    json_mode: bool,
) -> Result<()> {
    let db = ensure_initialized(root)?;
    let results = db.search_page(term, limit, offset)?;

    if json_mode {
        let entries: Vec<_> = results
            .iter()
            .map(|hit| {
                json!({
                    "name": hit.name,
                    "kind": hit.kind,
                    "signature": hit.signature,
                    "file": hit.path,
                    "line": hit.start_line,
                })
            })
            .collect();
        println!(
            "{}",
            json!({
                "command": "query",
                "term": term,
                "count": entries.len(),
                "limit": limit,
                "offset": offset,
                "results": entries,
            })
        );
    } else {
        println!();
        ctx::query::execute_search_hits(&results, term)?;
        println!();
    }

    Ok(())
}
