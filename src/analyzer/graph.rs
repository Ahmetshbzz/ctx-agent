use std::collections::{HashSet, VecDeque};

use crate::db::Database;
use anyhow::Result;

/// Bir dosya değişince etkilenecek geçişli bağımlıları hesaplar.
pub fn blast_radius(db: &Database, file_id: i64) -> Result<Vec<(i64, String, usize)>> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    let mut result = Vec::new();

    visited.insert(file_id);
    queue.push_back((file_id, 0usize)); // (file_id, depth)

    while let Some((current_id, depth)) = queue.pop_front() {
        let dependents = db.get_dependents(current_id)?;
        for (dep_id, dep_path) in dependents {
            if visited.insert(dep_id) {
                result.push((dep_id, dep_path, depth + 1));
                queue.push_back((dep_id, depth + 1));
            }
        }

        // Go paketinde dosyalar birbirini import etmez; aynı dizin etki alanıdır.
        if let Some(path) = db.get_file_path(current_id)? {
            if path.ends_with(".go") {
                for (sib_id, sib_path) in db.same_dir_go_files(&path)? {
                    if visited.insert(sib_id) {
                        result.push((sib_id, sib_path, depth + 1));
                        queue.push_back((sib_id, depth + 1));
                    }
                }
            }
        }
    }

    // Yakın bağımlılar önce gelsin.
    result.sort_by_key(|r| r.2);
    Ok(result)
}
