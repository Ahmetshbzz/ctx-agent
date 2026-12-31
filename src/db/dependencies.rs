use anyhow::Result;

use super::core::Database;
use crate::analyzer::resolve::ResolveIndex;

impl Database {
    pub fn clear_dependencies(&self, file_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM dependencies WHERE from_file_id = ?1",
            [file_id],
        )?;
        Ok(())
    }

    pub fn insert_dependency(
        &self,
        from_file_id: i64,
        to_path: &str,
        kind: &str,
        imported_names: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO dependencies (from_file_id, to_path, kind, imported_names)
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![from_file_id, to_path, kind, imported_names],
        )?;
        Ok(())
    }

    /// Tüm içe aktarmaları dil kurallarına göre yeniden bağlar.
    pub fn resolve_dependencies(&self) -> Result<()> {
        // Yanlış eski bağlar kalmasın diye her taramada sıfırdan çöz.
        self.conn
            .execute("UPDATE dependencies SET to_file_id = NULL", [])?;

        let files = self.indexed_files()?;
        let go_mod_paths: Vec<String> = files
            .iter()
            .filter(|(_, _, language)| language == "gomod")
            .map(|(_, path, _)| path.clone())
            .collect();
        let index = ResolveIndex::build(&self.project_root, &files, &go_mod_paths);

        let unresolved = self.unresolved_dependencies()?;
        for (dep_id, to_path, from_path, language) in unresolved {
            if let Some(target_id) = index.resolve(&from_path, &language, &to_path) {
                self.conn.execute(
                    "UPDATE dependencies SET to_file_id = ?1 WHERE id = ?2",
                    rusqlite::params![target_id, dep_id],
                )?;
            }
        }
        Ok(())
    }

    pub fn get_dependents(&self, file_id: i64) -> Result<Vec<(i64, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT f.id, f.path FROM dependencies d
             JOIN files f ON f.id = d.from_file_id
             WHERE d.to_file_id = ?1 AND f.id != ?1",
        )?;
        let rows = stmt.query_map([file_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_dependencies_of(&self, file_id: i64) -> Result<Vec<(Option<i64>, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT d.to_file_id, d.to_path FROM dependencies d WHERE d.from_file_id = ?1",
        )?;
        let rows = stmt.query_map([file_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn count_dependencies(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM dependencies", [], |row| row.get(0))?)
    }

    fn unresolved_dependencies(&self) -> Result<Vec<(i64, String, String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT d.id, d.to_path, f.path, f.language
             FROM dependencies d
             JOIN files f ON f.id = d.from_file_id
             WHERE d.to_file_id IS NULL",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn indexed_files(&self) -> Result<Vec<(i64, String, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, language FROM files ORDER BY path")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}
