use anyhow::Result;

use super::core::Database;

/// Tek bir sembol arama sonucu.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub signature: String,
    pub start_line: i64,
}

impl Database {
    pub fn rebuild_search_index(&self) -> Result<()> {
        self.conn.execute("DELETE FROM search_index", [])?;
        self.conn.execute(
            "INSERT INTO search_index(name, path, kind, signature)
             SELECT s.name, f.path, s.kind, s.signature
             FROM symbols s JOIN files f ON f.id = s.file_id",
            [],
        )?;
        Ok(())
    }

    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
        self.search_page(query, 50, 0)
    }

    pub fn search_page(&self, query: &str, limit: usize, offset: usize) -> Result<Vec<SearchHit>> {
        let Some(fts_query) = fts_prefix_query(query) else {
            return Ok(Vec::new());
        };

        let mut stmt = self.conn.prepare(
            "SELECT name, path, kind, signature, bm25(search_index) AS rank
             FROM search_index
             WHERE search_index MATCH ?1
             LIMIT 400",
        )?;
        let rows = stmt.query_map([&fts_query], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, f64>(4)?,
            ))
        })?;

        let exact = query.trim();
        let mut hits = Vec::new();
        for row in rows {
            let (name, path, kind, signature, rank) = row?;
            let start_line = self.symbol_start_line(&path, &name, &signature)?;
            hits.push((
                rank_key(exact, &name, &path, &kind, rank),
                SearchHit {
                    name,
                    path,
                    kind,
                    signature,
                    start_line,
                },
            ));
        }

        hits.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.path.cmp(&right.1.path))
                .then_with(|| left.1.start_line.cmp(&right.1.start_line))
                .then_with(|| left.1.name.cmp(&right.1.name))
        });

        Ok(hits
            .into_iter()
            .skip(offset)
            .take(limit.clamp(1, 200))
            .map(|(_, hit)| hit)
            .collect())
    }

    fn symbol_start_line(&self, path: &str, name: &str, signature: &str) -> Result<i64> {
        let mut stmt = self.conn.prepare(
            "SELECT s.start_line FROM symbols s
             JOIN files f ON f.id = s.file_id
             WHERE f.path = ?1 AND s.name = ?2 AND s.signature = ?3
             LIMIT 1",
        )?;
        let line = stmt
            .query_row(rusqlite::params![path, name, signature], |row| row.get(0))
            .unwrap_or(0);
        Ok(line)
    }
}

fn rank_key(query: &str, name: &str, path: &str, kind: &str, bm25: f64) -> (i32, i32, i32, i64) {
    let query_lower = query.to_ascii_lowercase();
    let name_lower = name.to_ascii_lowercase();
    let exact = i32::from(name_lower != query_lower);
    let prefix = i32::from(!name_lower.starts_with(&query_lower));
    let test_penalty = i32::from(is_test_path(path));
    let kind_penalty = match kind {
        "struct" | "class" | "interface" | "enum" | "trait" | "type_alias" => 0,
        "function" | "method" => 1,
        _ => 2,
    };
    // bm25 daha küçük (daha negatif) daha iyidir; sıralama için ölçekle.
    let rank = (bm25 * 1000.0) as i64;
    (exact, prefix, test_penalty + kind_penalty, rank)
}

fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("/tests/")
        || lower.contains("/test/")
        || lower.ends_with("_test.go")
        || lower.ends_with("_test.rs")
        || lower.contains(".test.")
        || lower.contains(".spec.")
        || lower
            .rsplit('/')
            .next()
            .is_some_and(|name| name.starts_with("test_"))
}

fn fts_prefix_query(query: &str) -> Option<String> {
    let terms = query
        .split(|character: char| !(character.is_alphanumeric() || character == '_'))
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{term}\"*"))
        .collect::<Vec<_>>();
    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    use super::fts_prefix_query;

    #[test]
    fn builds_literal_prefix_terms() {
        assert_eq!(
            fts_prefix_query("ProductFamilyService::Create"),
            Some("\"ProductFamilyService\"* \"Create\"*".to_string())
        );
        assert_eq!(
            fts_prefix_query("OR NEAR foo-bar"),
            Some("\"OR\"* \"NEAR\"* \"foo\"* \"bar\"*".to_string())
        );
        assert_eq!(
            fts_prefix_query("müşteri_ödemesi"),
            Some("\"müşteri_ödemesi\"*".to_string())
        );
    }

    #[test]
    fn ignores_punctuation_only_queries() {
        assert_eq!(fts_prefix_query("\"*():-"), None);
    }
}
