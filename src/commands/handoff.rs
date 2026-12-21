use super::*;
use git2::{Repository, StatusOptions};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    task: String,
    next: String,
    tried: Vec<String>,
    saved_at: String,
    state: State,
}

#[derive(Serialize, Deserialize)]
struct State {
    head: Option<String>,
    branch: Option<String>,
    dirty: BTreeMap<String, String>,
}

fn snapshot(repo: &Repository) -> Result<State> {
    let root = repo.workdir().context("Expected a Git working tree")?;
    let head = match repo.head() {
        Ok(r) => Some(r.peel_to_commit()?.id().to_string()),
        Err(e) if e.code() == git2::ErrorCode::UnbornBranch => None,
        Err(e) => return Err(e.into()),
    };
    let branch = repo
        .find_reference("HEAD")?
        .symbolic_target()
        .map(String::from);
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let index = repo.index()?;
    let mut dirty = BTreeMap::new();
    for entry in repo.statuses(Some(&mut options))?.iter() {
        let path = entry.path().context("Non-UTF-8 Git path")?;
        let file = root.join(path);
        let mut hash = blake3::Hasher::new();
        hash.update(&entry.status().bits().to_le_bytes());
        if let Some(item) = index.get_path(Path::new(path), 0) {
            hash.update(item.id.as_bytes());
        }
        match file.symlink_metadata() {
            Ok(m) if m.is_file() => {
                hash.update_reader(std::fs::File::open(&file)?)?;
            }
            Ok(m) if m.is_symlink() => {
                hash.update(file.read_link()?.as_os_str().as_encoded_bytes());
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        dirty.insert(path.to_owned(), hash.finalize().to_string());
    }
    Ok(State {
        head,
        branch,
        dirty,
    })
}

pub(super) fn save(
    root: &Path,
    task: String,
    next: String,
    tried: Vec<String>,
    json_mode: bool,
) -> Result<()> {
    anyhow::ensure!(
        !task.trim().is_empty() && !next.trim().is_empty(),
        "Task and next step are required"
    );
    let db = ensure_initialized(root)?;
    let checkpoint = Checkpoint {
        task,
        next,
        tried,
        saved_at: chrono::Utc::now().to_rfc3339(),
        state: snapshot(&Repository::open(root)?)?,
    };
    let id = db.save_handoff(&serde_json::to_string(&checkpoint)?)?;
    let count = checkpoint.state.dirty.len();
    if json_mode {
        println!(
            "{}",
            json!({"command":"handoff","id":id,"saved_at":checkpoint.saved_at,"dirty_count":count})
        );
    } else {
        println!(
            "Saved local checkpoint #{id} ({count} pending paths). Run ctx resume to continue."
        );
    }
    Ok(())
}

pub(super) fn resume(
    root: &Path,
    requested: Option<i64>,
    list: bool,
    json_mode: bool,
) -> Result<()> {
    let rows = ensure_initialized(root)?.handoffs()?;
    if list {
        let mut history = Vec::new();
        for (id, raw) in rows {
            let item: Checkpoint = serde_json::from_str(&raw)?;
            if json_mode {
                history.push(json!({"id":id,"task":item.task,"saved_at":item.saved_at,"branch":item.state.branch}));
            } else {
                println!("#{id}  {}  {}", item.saved_at, item.task);
            }
        }
        if json_mode {
            println!("{}", json!({"command":"resume","history":history}));
        }
        return Ok(());
    }
    let (id, raw) = rows
        .into_iter()
        .find(|(id, _)| requested.is_none() || requested == Some(*id))
        .context("Checkpoint unavailable. Try ctx resume --list or ctx handoff.")?;
    let saved: Checkpoint = serde_json::from_str(&raw)?;
    let repo = Repository::open(root)?;
    let now = snapshot(&repo)?;
    let old = &saved.state;
    let changed: BTreeSet<_> = old
        .dirty
        .keys()
        .chain(now.dirty.keys())
        .filter(|p| old.dirty.get(*p) != now.dirty.get(*p))
        .collect();
    let moved = old.head != now.head || old.branch != now.branch;
    if json_mode {
        println!(
            "{}",
            json!({"command":"resume","id":id,"task":saved.task,"next":saved.next,
        "tried":saved.tried,"saved_at":saved.saved_at,"saved_head":old.head,"head":now.head,
        "saved_branch":old.branch,"branch":now.branch,"head_changed":moved,
        "pending_at_save":old.dirty.keys().collect::<Vec<_>>(),
        "pending_now":now.dirty.keys().collect::<Vec<_>>(),"pending_changes":changed})
        );
    } else {
        println!(
            "#{id}  {} · {}\nNext: {}",
            saved.saved_at, saved.task, saved.next
        );
        for note in saved.tried {
            println!("Already tried: {note}");
        }
        if moved {
            println!("HEAD or branch changed. Recheck committed changes before continuing.");
        }
        for path in now.dirty.keys() {
            println!("Pending: {path}");
        }
        for path in changed {
            println!("Pending state changed: {path}");
        }
    }
    Ok(())
}
