//! The project's undo history: one list of everything that was done to the pack's files, in the order it was done, that can be walked back and forward (Ctrl+Z, Ctrl+Y) and
//! jumped about in, as Blender's does.
//!
//! Nothing here knows what an operation is. Each one (a save, a rename, a delete, a repair, an import) says which paths it is about; the journal looks at them before and after, and
//! keeps what each path was and what it became (a file's bytes, a folder, or nothing). Undoing puts every path back as it was, redoing as it became, whatever the operation
//! was, so a new kind of operation is covered by naming its paths. Nothing is ever destroyed by an undo: the bytes of both states are kept (in `.packcreator/journal`, which is not
//! exported and not shown), and what an undo overwrites that the journal had not seen (a change made by another program) is kept in the file's history first.

use crate::error::{Error, Result};
use crate::project::META_DIR;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many steps are kept.
pub const KEEP_ENTRIES: usize = 400;
/// The most that is looked at for one step: an operation on more than this is done but cannot be undone, and says so.
pub const MAX_SNAPSHOT_BYTES: u64 = 512 * 1024 * 1024;
/// Typing in one file within this long of the last step is the same step.
pub const TYPING_MS: u64 = 2000;

static LOCK: Mutex<()> = Mutex::new(());

/// What one path was, or became.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Item {
    Absent,
    Dir,
    File { hash: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub rel: String,
    pub before: Item,
    pub after: Item,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub label: String,
    pub at: u64,
    pub changes: Vec<Change>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    entries: Vec<Entry>,
    /// How many of the entries are done: the ones after it were undone and can be redone.
    cursor: usize,
}

/// What the page shows of a step.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub id: u64,
    pub label: String,
    pub at: u64,
    pub files: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub steps: Vec<Step>,
    pub cursor: usize,
}

/// What an undo, a redo or a jump did: the paths whose state changed, so the page can read them again.
#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub label: String,
    pub rels: Vec<String>,
    pub cursor: usize,
    pub total: usize,
}

fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn dir(root: &Path) -> PathBuf {
    root.join(META_DIR).join("journal")
}

fn state_file(root: &Path) -> PathBuf {
    dir(root).join("state.json")
}

fn blob_path(root: &Path, hash: &str) -> PathBuf {
    dir(root).join("blobs").join(hash)
}

fn load(root: &Path) -> State {
    fs::read(state_file(root)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn save(root: &Path, state: &State) -> Result<()> {
    let file = state_file(root);

    fs::create_dir_all(dir(root)).map_err(|e| Error::io(&dir(root), e))?;

    let temp = file.with_extension("tmp");

    fs::write(&temp, serde_json::to_vec(state).map_err(|e| Error::invalid(e.to_string()))?).map_err(|e| Error::io(&temp, e))?;
    fs::rename(&temp, &file).map_err(|e| Error::io(&file, e))
}

/// A fingerprint of some bytes: the same bytes always give the same one (the file's length is part of it).
pub fn hash_of(bytes: &[u8]) -> String {
    let mut a: u64 = 0xcbf29ce484222325;
    let mut b: u64 = 0x9e3779b97f4a7c15;

    for chunk in bytes.chunks(8) {
        let mut word = [0u8; 8];

        word[..chunk.len()].copy_from_slice(chunk);

        let value = u64::from_le_bytes(word);

        a = (a ^ value).wrapping_mul(0x100000001b3).rotate_left(5);
        b = (b.rotate_left(27) ^ value).wrapping_mul(0x9e3779b97f4a7c15);
    }

    format!("{a:016x}{b:016x}-{}", bytes.len())
}

fn keep_blob(root: &Path, bytes: &[u8]) -> Result<String> {
    let hash = hash_of(bytes);
    let path = blob_path(root, &hash);

    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }

        fs::write(&path, bytes).map_err(|e| Error::io(&path, e))?;
    }

    Ok(hash)
}

fn read_blob(root: &Path, hash: &str) -> Result<Vec<u8>> {
    let path = blob_path(root, hash);

    fs::read(&path).map_err(|e| Error::io(&path, e))
}

fn real(root: &Path, rel: &str) -> Result<PathBuf> {
    crate::fs_ops::resolve(root, rel)
}

/// What every path in `scope` is now (a folder counts as itself and everything in it), keeping the bytes of what it finds. None when it is more than a step may hold.
fn snapshot(root: &Path, scope: &[String]) -> Option<BTreeMap<String, Item>> {
    let mut found = BTreeMap::new();
    let mut budget = MAX_SNAPSHOT_BYTES;

    fn visit(root: &Path, rel: &str, path: &Path, found: &mut BTreeMap<String, Item>, budget: &mut u64, depth: usize) -> bool {
        if depth > 32 {
            return true;
        }

        if path.is_dir() {
            found.insert(rel.to_string(), Item::Dir);

            let Ok(entries) = fs::read_dir(path) else { return true };

            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();

                if name.starts_with('.') || name.ends_with(".pctmp") {
                    continue;
                }

                let child = if rel.is_empty() { name } else { format!("{rel}/{name}") };

                if !visit(root, &child, &entry.path(), found, budget, depth + 1) {
                    return false;
                }
            }

            true
        } else if path.is_file() {
            let Ok(bytes) = fs::read(path) else { return true };

            if (bytes.len() as u64) > *budget {
                return false;
            }

            *budget -= bytes.len() as u64;

            match keep_blob(root, &bytes) {
                Ok(hash) => {
                    found.insert(rel.to_string(), Item::File { hash });
                    true
                }
                Err(_) => false,
            }
        } else {
            found.insert(rel.to_string(), Item::Absent);
            true
        }
    }

    for rel in scope {
        let path = real(root, rel).ok()?;

        if !visit(root, rel, &path, &mut found, &mut budget, 0) {
            return None;
        }
    }

    Some(found)
}

fn is_text(rel: &str) -> bool {
    matches!(rel.rsplit('.').next().map(str::to_ascii_lowercase).as_deref(), Some("json" | "strutscene" | "lang" | "mcmeta" | "txt" | "md" | "properties" | "toml" | "cfg"))
}

/// The look at what an operation is about, taken before it is done. `finish` takes the second look and keeps what differs.
pub struct Pending {
    root: PathBuf,
    label: String,
    scope: Vec<String>,
    before: BTreeMap<String, Item>,
    /// Every file a repair can change is looked at again afterwards, and every file of any kind that was not there before (for operations that may touch any of them).
    whole_text: bool,
    /// The files of the pack before the operation (only for those).
    known: BTreeSet<String>,
}

/// Looks at `scope` (files and folders, relative to the pack) before an operation. None when the operation cannot be kept (too big), which is not a reason not to do it.
pub fn begin(root: &Path, label: &str, scope: &[String]) -> Option<Pending> {
    let _guard = LOCK.lock().ok()?;
    let mut paths: Vec<String> = scope.iter().filter(|p| !p.is_empty()).cloned().collect();

    paths.sort();
    paths.dedup();

    Some(Pending { root: root.to_path_buf(), label: label.to_string(), before: snapshot(root, &paths)?, scope: paths, whole_text: false, known: BTreeSet::new() })
}

/// What a repair or a conversion can change: the text files, the models and the animations.
fn is_tracked(rel: &str) -> bool {
    is_text(rel) || rel.ends_with(".strutmodel") || rel.ends_with(".strutanim")
}

/// The same for an operation that may change any of those files of the pack.
pub fn begin_tracked(root: &Path, label: &str) -> Option<Pending> {
    let all = crate::check::walk(root);
    let scope: Vec<String> = all.iter().filter(|rel| is_tracked(rel)).cloned().collect();
    let mut pending = begin(root, label, &scope)?;

    pending.whole_text = true;
    pending.known = all.into_iter().collect();
    Some(pending)
}

impl Pending {
    /// Takes the second look, with the paths the operation made that were not known before it (`created`), and keeps the step if anything differs. Returns its id.
    pub fn finish(self, created: &[String]) -> Option<u64> {
        let _guard = LOCK.lock().ok()?;
        let mut scope: BTreeSet<String> = self.scope.iter().cloned().collect();

        scope.extend(created.iter().filter(|p| !p.is_empty()).cloned());

        if self.whole_text {
            scope.extend(crate::check::walk(&self.root).into_iter().filter(|rel| is_tracked(rel) || !self.known.contains(rel)));
        }

        let scope: Vec<String> = scope.into_iter().collect();
        let after = snapshot(&self.root, &scope)?;
        let mut changes = Vec::new();
        let mut rels: BTreeSet<&String> = after.keys().collect();

        rels.extend(self.before.keys());

        for rel in rels {
            let before = self.before.get(rel).cloned().unwrap_or(Item::Absent);
            let now = after.get(rel).cloned().unwrap_or(Item::Absent);

            if before != now {
                changes.push(Change { rel: rel.clone(), before, after: now });
            }
        }

        if changes.is_empty() {
            return None;
        }

        push(&self.root, self.label, changes)
    }
}

fn push(root: &Path, label: String, changes: Vec<Change>) -> Option<u64> {
    let mut state = load(root);
    let id = now_millis();

    state.entries.truncate(state.cursor);
    state.entries.push(Entry { id, label, at: id, changes });

    let excess = state.entries.len().saturating_sub(KEEP_ENTRIES);

    state.entries.drain(..excess);
    state.cursor = state.entries.len();

    save(root, &state).ok()?;
    collect_blobs(root, &state);
    Some(id)
}

/// Removes the kept bytes that no step refers to any more (steps that were thrown away, or fell off the end of the list).
fn collect_blobs(root: &Path, state: &State) {
    let used: BTreeSet<&String> = state.entries.iter().flat_map(|e| e.changes.iter()).flat_map(|c| [&c.before, &c.after]).filter_map(|item| match item { Item::File { hash } => Some(hash), _ => None }).collect();
    let Ok(entries) = fs::read_dir(dir(root).join("blobs")) else { return };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();

        if !used.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// A file was saved with `new_text` where it held `previous`. The same file saved again soon after (typing) is the same step.
pub fn record_text(root: &Path, rel: &str, previous: Option<&str>, new_text: &str) {
    record_text_at(root, rel, previous, new_text, now_millis());
}

pub fn record_text_at(root: &Path, rel: &str, previous: Option<&str>, new_text: &str, now: u64) {
    let Ok(_guard) = LOCK.lock() else { return };

    if previous == Some(new_text) {
        return;
    }

    let Ok(after) = keep_blob(root, new_text.as_bytes()) else { return };
    let before = match previous {
        Some(text) => match keep_blob(root, text.as_bytes()) {
            Ok(hash) => Item::File { hash },
            Err(_) => return,
        },
        None => Item::Absent,
    };

    let mut state = load(root);
    let name = rel.rsplit('/').next().unwrap_or(rel);

    /* Still the step of the last save: the same file, nothing done in between, and not long since. */
    if state.cursor == state.entries.len() {
        if let Some(last) = state.entries.last_mut() {
            let same = last.changes.len() == 1 && last.changes[0].rel == rel && last.changes[0].after == before && last.label.starts_with("Edit ") && now.saturating_sub(last.at) < TYPING_MS;

            if same {
                last.at = now;

                if last.changes[0].before == (Item::File { hash: after.clone() }) {
                    /* Typed back to what it was: there is nothing to undo any more. */
                    state.entries.pop();
                    state.cursor = state.entries.len();
                } else {
                    last.changes[0].after = Item::File { hash: after };
                }

                let _ = save(root, &state);
                collect_blobs(root, &state);
                return;
            }
        }
    }

    state.entries.truncate(state.cursor);
    state.entries.push(Entry { id: now, label: format!("Edit {name}"), at: now, changes: vec![Change { rel: rel.to_string(), before, after: Item::File { hash: after } }] });

    let excess = state.entries.len().saturating_sub(KEEP_ENTRIES);

    state.entries.drain(..excess);
    state.cursor = state.entries.len();

    let _ = save(root, &state);
    collect_blobs(root, &state);
}

/// What is in the history, oldest first, and how many are done.
pub fn view(root: &Path) -> View {
    let state = load(root);

    View { steps: state.entries.iter().map(|e| Step { id: e.id, label: e.label.clone(), at: e.at, files: e.changes.iter().filter(|c| c.before != Item::Dir && c.after != Item::Dir).count() }).collect(), cursor: state.cursor }
}

fn current(path: &Path) -> Item {
    if path.is_dir() {
        Item::Dir
    } else if let Ok(bytes) = fs::read(path) {
        Item::File { hash: hash_of(&bytes) }
    } else {
        Item::Absent
    }
}

/// Puts every path of a step in the state it had before (`undo`) or after it.
fn apply(root: &Path, entry: &Entry, undo: bool) -> Result<Vec<String>> {
    let wanted = |c: &Change| if undo { c.before.clone() } else { c.after.clone() };
    let expected = |c: &Change| if undo { c.after.clone() } else { c.before.clone() };
    let mut touched = Vec::new();

    /* What is about to be written over and is not what the step left there was changed by something else: its text is kept in the file's history, so nothing is lost. */
    for change in &entry.changes {
        let path = real(root, &change.rel)?;
        let now = current(&path);

        if now != expected(change) && now != wanted(change) {
            if let (Item::File { .. }, Ok(text)) = (&now, fs::read_to_string(&path)) {
                crate::history::record(root, &change.rel, None, &text, now_millis() + crate::history::GAP_SECONDS * 1000 + 1);
            }
        }
    }

    /* Files that should not be there go first, then the folders and files that should. */
    for change in &entry.changes {
        if wanted(change) == Item::Absent {
            let path = real(root, &change.rel)?;

            if path.is_file() {
                fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
                touched.push(change.rel.clone());
            }
        }
    }

    for change in &entry.changes {
        let path = real(root, &change.rel)?;

        match wanted(change) {
            Item::Dir => {
                if !path.is_dir() {
                    fs::create_dir_all(&path).map_err(|e| Error::io(&path, e))?;
                    touched.push(change.rel.clone());
                }
            }
            Item::File { hash } => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
                }

                let bytes = read_blob(root, &hash)?;

                if fs::read(&path).map(|now| now != bytes).unwrap_or(true) {
                    fs::write(&path, bytes).map_err(|e| Error::io(&path, e))?;
                    touched.push(change.rel.clone());
                }
            }
            Item::Absent => {}
        }
    }

    /* Folders that should not be there, the deepest first, once they are empty. */
    let mut gone: Vec<&Change> = entry.changes.iter().filter(|c| wanted(c) == Item::Absent && c.before != c.after).collect();

    gone.sort_by_key(|c| std::cmp::Reverse(c.rel.len()));

    for change in gone {
        let path = real(root, &change.rel)?;

        if path.is_dir() && fs::remove_dir(&path).is_ok() {
            touched.push(change.rel.clone());
        }
    }

    Ok(touched)
}

fn label_of(state: &State, index: usize) -> String {
    state.entries.get(index).map(|e| e.label.clone()).unwrap_or_default()
}

/// Takes back the last step. None when there is nothing to take back.
pub fn undo(root: &Path) -> Result<Option<Applied>> {
    let _guard = LOCK.lock().map_err(|_| Error::invalid("the history is busy"))?;
    let mut state = load(root);

    if state.cursor == 0 {
        return Ok(None);
    }

    let entry = state.entries[state.cursor - 1].clone();
    let rels = apply(root, &entry, true)?;

    state.cursor -= 1;
    save(root, &state)?;

    Ok(Some(Applied { label: entry.label, rels, cursor: state.cursor, total: state.entries.len() }))
}

/// Does again the step that was taken back last. None when there is nothing to do again.
pub fn redo(root: &Path) -> Result<Option<Applied>> {
    let _guard = LOCK.lock().map_err(|_| Error::invalid("the history is busy"))?;
    let mut state = load(root);

    if state.cursor >= state.entries.len() {
        return Ok(None);
    }

    let entry = state.entries[state.cursor].clone();
    let rels = apply(root, &entry, false)?;

    state.cursor += 1;
    save(root, &state)?;

    Ok(Some(Applied { label: entry.label, rels, cursor: state.cursor, total: state.entries.len() }))
}

/// Goes to the state after `cursor` steps, undoing or redoing what lies between.
pub fn goto(root: &Path, cursor: usize) -> Result<Option<Applied>> {
    let _guard = LOCK.lock().map_err(|_| Error::invalid("the history is busy"))?;
    let mut state = load(root);
    let target = cursor.min(state.entries.len());

    if target == state.cursor {
        return Ok(None);
    }

    let mut rels = BTreeSet::new();
    let label = label_of(&state, if target < state.cursor { state.cursor - 1 } else { target - 1 });

    while state.cursor > target {
        let entry = state.entries[state.cursor - 1].clone();

        rels.extend(apply(root, &entry, true)?);
        state.cursor -= 1;
        save(root, &state)?;
    }

    while state.cursor < target {
        let entry = state.entries[state.cursor].clone();

        rels.extend(apply(root, &entry, false)?);
        state.cursor += 1;
        save(root, &state)?;
    }

    Ok(Some(Applied { label, rels: rels.into_iter().collect(), cursor: state.cursor, total: state.entries.len() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn text(root: &Path, rel: &str) -> Option<String> {
        fs::read_to_string(root.join(rel)).ok()
    }

    #[test]
    fn a_move_a_delete_and_an_edit_are_taken_back_in_order_and_done_again() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        put(root, "a/one.json", "one");
        put(root, "a/two.json", "two");

        /* An edit. */
        record_text_at(root, "a/one.json", Some("one"), "one!", 10_000);
        put(root, "a/one.json", "one!");

        /* A move of the folder. */
        let pending = begin(root, "Move a", &["a".to_string(), "b".to_string()]).unwrap();

        fs::rename(root.join("a"), root.join("b")).unwrap();
        assert!(pending.finish(&[]).is_some());

        /* A delete. */
        let pending = begin(root, "Delete two", &["b/two.json".to_string()]).unwrap();

        fs::remove_file(root.join("b/two.json")).unwrap();
        assert!(pending.finish(&[]).is_some());

        assert_eq!(view(root).steps.len(), 3);

        assert_eq!(undo(root).unwrap().unwrap().label, "Delete two");
        assert_eq!(text(root, "b/two.json").as_deref(), Some("two"));

        assert_eq!(undo(root).unwrap().unwrap().label, "Move a");
        assert_eq!(text(root, "a/one.json").as_deref(), Some("one!"));
        assert!(!root.join("b").exists(), "the folder it moved to is gone");

        assert_eq!(undo(root).unwrap().unwrap().label, "Edit one.json");
        assert_eq!(text(root, "a/one.json").as_deref(), Some("one"));
        assert!(undo(root).unwrap().is_none());

        redo(root).unwrap();
        redo(root).unwrap();
        assert_eq!(text(root, "b/one.json").as_deref(), Some("one!"));
        assert!(text(root, "a/one.json").is_none());

        redo(root).unwrap();
        assert!(text(root, "b/two.json").is_none());
        assert!(redo(root).unwrap().is_none());
    }

    #[test]
    fn typing_in_one_file_is_one_step_and_a_new_step_throws_away_what_was_undone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        put(root, "x.json", "a");
        record_text_at(root, "x.json", Some("a"), "ab", 1_000);
        record_text_at(root, "x.json", Some("ab"), "abc", 1_500);
        assert_eq!(view(root).steps.len(), 1, "typed one after the other");

        record_text_at(root, "x.json", Some("abc"), "abcd", 9_000);
        assert_eq!(view(root).steps.len(), 2, "after a pause");

        put(root, "x.json", "abcd");
        undo(root).unwrap();
        assert_eq!(text(root, "x.json").as_deref(), Some("abc"));

        record_text_at(root, "x.json", Some("abc"), "abX", 20_000);
        assert_eq!(view(root).steps.len(), 2, "the undone step is gone, the new one is in its place");
        assert_eq!(view(root).cursor, 2);
    }

    #[test]
    fn a_change_made_by_another_program_is_kept_before_an_undo_writes_over_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        put(root, "x.json", "a");
        record_text_at(root, "x.json", Some("a"), "b", 1_000);
        put(root, "x.json", "b but then changed elsewhere");

        undo(root).unwrap();
        assert_eq!(text(root, "x.json").as_deref(), Some("a"));
        assert!(crate::history::list(root, "x.json").iter().any(|v| crate::history::read(root, "x.json", v.id).unwrap() == "b but then changed elsewhere"));
    }
}
