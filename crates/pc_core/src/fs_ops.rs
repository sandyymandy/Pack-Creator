//! Everything the workspace does to files. Every path comes in relative to the project and is checked to stay inside it, because the paths come from a web page.

use crate::error::{Error, Result};
use crate::layout::{locate, FileKind};
use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The largest text file the editor opens.
pub const MAX_EDIT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub name: String,
    /// Relative to the project, written with `/`.
    pub rel: String,
    pub is_dir: bool,
    pub kind: FileKind,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Content {
    Text { text: String },
    Binary { size: u64 },
    TooLarge { size: u64 },
}

/// The real path of `rel` inside `root`, or why it is refused. Nothing that leaves the project passes: no `..`, no absolute path, no drive.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf> {
    let path = Path::new(rel);

    /* Every part of the path must be a plain name: no "..", no ".", no empty part, no drive, no back slash. */
    let plain = rel.is_empty() || rel.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(':') && !part.contains('\\'));

    if !plain || path.is_absolute() || path.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(Error::Outside(rel.to_string()));
    }

    let joined = root.join(path);

    /* A link inside the project that leads out of it is outside too. */
    let anchor = if joined.exists() { joined.clone() } else { joined.parent().map(Path::to_path_buf).unwrap_or_else(|| root.to_path_buf()) };

    if let (Ok(real), Ok(base)) = (anchor.canonicalize(), root.canonicalize()) {
        if !real.starts_with(&base) {
            /* The one exception: the view of the mod (see `modview`) links its folders to the mod's own, and those are the project. */
            let inside_mod = crate::project::mod_source(root).and_then(|resources| resources.canonicalize().ok()).is_some_and(|resources| real.starts_with(resources));

            if !inside_mod {
                return Err(Error::Outside(rel.to_string()));
            }
        }
    }

    Ok(joined)
}

/// Why this is not a name for a file or a folder, or None when it is.
pub fn name_problem(name: &str) -> Option<String> {
    let trimmed = name.trim();

    if trimmed.is_empty() {
        return Some("The name cannot be empty.".into());
    }

    if trimmed != name || name.ends_with('.') {
        return Some("The name cannot start or end with a space, or end with a dot.".into());
    }

    if name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()) {
        return Some("The name cannot have any of < > : \" / \\ | ? *".into());
    }

    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();

    if ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "LPT1", "LPT2", "LPT3"].contains(&stem.as_str()) {
        return Some(format!("{stem} is a name Windows keeps for itself."));
    }

    if name.len() > 100 {
        return Some("The name is too long.".into());
    }

    None
}

/// The entries of a folder: folders first, then files, each in alphabetical order. Hidden files and the tool's folder are left out.
pub fn list_dir(root: &Path, rel: &str) -> Result<Vec<Entry>> {
    let dir = resolve(root, rel)?;
    let mut entries = Vec::new();

    for entry in fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();

        if name.starts_with('.') {
            continue;
        }

        /* What a link points to is what it is (the mod's folders are linked into its view). */
        let meta = fs::metadata(entry.path()).map_err(|e| Error::io(entry.path(), e))?;
        let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };

        entries.push(Entry { kind: if meta.is_dir() { FileKind::Other } else { locate(&child).kind }, name, rel: child, is_dir: meta.is_dir(), size: meta.len() });
    }

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(entries)
}

/// What a file holds, for the editor: its text if it is text, else just its size.
pub fn read(root: &Path, rel: &str) -> Result<Content> {
    let path = resolve(root, rel)?;
    let size = fs::metadata(&path).map_err(|e| Error::io(&path, e))?.len();

    if size > MAX_EDIT_BYTES {
        return Ok(Content::TooLarge { size });
    }

    let bytes = fs::read(&path).map_err(|e| Error::io(&path, e))?;

    Ok(match String::from_utf8(bytes) {
        Ok(text) => Content::Text { text: text.strip_prefix('\u{feff}').map(String::from).unwrap_or(text) },
        Err(_) => Content::Binary { size },
    })
}

/// The bytes of a file, up to `limit` (a picture to show).
pub fn read_bytes(root: &Path, rel: &str, limit: u64) -> Result<Vec<u8>> {
    let path = resolve(root, rel)?;
    let size = fs::metadata(&path).map_err(|e| Error::io(&path, e))?.len();

    if size > limit {
        return Err(Error::invalid(format!("The file is {} MiB, too large to show.", size / 1024 / 1024)));
    }

    fs::read(&path).map_err(|e| Error::io(&path, e))
}

/// Writes a text file so that a crash in the middle leaves the old file, not half a new one: the text goes to a temporary file beside it, which then replaces it.
pub fn write_text(root: &Path, rel: &str, text: &str) -> Result<()> {
    let path = resolve(root, rel)?;
    let temp = path.with_extension(format!("{}.pctmp", path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()));

    fs::write(&temp, text).map_err(|e| Error::io(&temp, e))?;
    fs::rename(&temp, &path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        Error::io(&path, e)
    })
}

/// Writes a binary file the same careful way as `write_text`: a temporary file beside it, then a rename over it.
pub fn write_bytes(root: &Path, rel: &str, bytes: &[u8]) -> Result<()> {
    let path = resolve(root, rel)?;
    let temp = path.with_extension(format!("{}.pctmp", path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default()));

    fs::write(&temp, bytes).map_err(|e| Error::io(&temp, e))?;
    fs::rename(&temp, &path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        Error::io(&path, e)
    })
}

/// When a file last changed and how big it is, as one string that differs whenever the file does (nothing when it is not there). The page compares these to notice that a
/// file was changed by another program.
pub fn stamp(root: &Path, rel: &str) -> Option<String> {
    let path = resolve(root, rel).ok()?;
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();

    Some(format!("{modified}:{}", meta.len()))
}

/// Makes a new file with `text`. Refuses one that exists.
pub fn create_file(root: &Path, rel: &str, text: &str) -> Result<()> {
    let path = resolve(root, rel)?;

    check_new(&path, rel)?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }

    fs::write(&path, text).map_err(|e| Error::io(&path, e))
}

pub fn create_dir(root: &Path, rel: &str) -> Result<()> {
    let path = resolve(root, rel)?;

    check_new(&path, rel)?;
    fs::create_dir_all(&path).map_err(|e| Error::io(&path, e))
}

fn check_new(path: &Path, rel: &str) -> Result<()> {
    if let Some(problem) = path.file_name().and_then(|n| name_problem(&n.to_string_lossy())) {
        return Err(Error::invalid(problem));
    }

    if path.exists() {
        return Err(Error::invalid(format!("{rel} already exists.")));
    }

    Ok(())
}

pub fn rename(root: &Path, from: &str, to: &str) -> Result<()> {
    let source = resolve(root, from)?;
    let target = resolve(root, to)?;

    if crate::modview::is_link(&source) {
        return Err(Error::invalid(format!("{from} is a folder of the mod linked into this view, so it cannot be renamed or moved here: rename the folder in the mod itself.")));
    }

    check_new(&target, to)?;

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }

    fs::rename(&source, &target).map_err(|e| Error::io(&source, e))
}

/// What a merging move did.
#[derive(Debug, Default, Clone, serde::Serialize, PartialEq)]
pub struct Merged {
    pub moved: usize,
    pub replaced: usize,
    pub skipped: usize,
    /// The target already existed, so what was moved went inside it (and the move cannot be undone as a rename).
    pub merged: bool,
}

/// The files a move of `from` to `to` would overwrite: when `to` already exists and both are folders, every file of `from` that has a file of the same name at the same place in
/// `to` (a folder is merged, as Windows does); when both are files, `to` itself. Paths are relative to the pack, as they would be after the move. Empty when nothing is in the way.
pub fn move_conflicts(root: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let source = resolve(root, from)?;
    let target = resolve(root, to)?;
    let mut found = Vec::new();

    if !target.exists() {
        return Ok(found);
    }

    match (source.is_dir(), target.is_dir()) {
        (true, true) => collect_conflicts(&source, &target, to, &mut found)?,
        (false, false) => found.push(to.to_string()),
        (true, false) => return Err(Error::invalid(format!("{to} is a file, so the folder {from} cannot be put there."))),
        (false, true) => return Err(Error::invalid(format!("{to} is a folder, so the file {from} cannot be put there."))),
    }

    Ok(found)
}

fn collect_conflicts(source: &Path, target: &Path, prefix: &str, found: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(source).map_err(|e| Error::io(source, e))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let there = target.join(&name);
        let rel = format!("{prefix}/{name}");

        if !there.exists() {
            continue;
        }

        match (entry.path().is_dir(), there.is_dir()) {
            (true, true) => collect_conflicts(&entry.path(), &there, &rel, found)?,
            (false, false) => found.push(rel),
            _ => return Err(Error::invalid(format!("{rel} is a folder in one place and a file in the other, so they cannot be merged."))),
        }
    }

    Ok(())
}

/// Moves `from` to `to`, merging when `to` is a folder that already exists: what is in `from` goes inside it, folder by folder, and a file that is already there is replaced
/// (`replace`) or left as it is and the one being moved stays where it was (not `replace`). The folders that are emptied are removed.
pub fn merge_move(root: &Path, from: &str, to: &str, replace: bool) -> Result<Merged> {
    let source = resolve(root, from)?;
    let target = resolve(root, to)?;
    let mut done = Merged::default();

    if !target.exists() {
        rename(root, from, to)?;
        done.moved = 1;
        return Ok(done);
    }

    if target.starts_with(&source) && target != source {
        return Err(Error::invalid(format!("{from} cannot be moved into itself.")));
    }

    done.merged = true;
    merge_into(&source, &target, replace, &mut done)?;
    Ok(done)
}

fn merge_into(source: &Path, target: &Path, replace: bool, done: &mut Merged) -> Result<()> {
    if source.is_file() {
        if target.exists() && !replace {
            done.skipped += 1;
            return Ok(());
        }

        if target.exists() {
            fs::remove_file(target).map_err(|e| Error::io(target, e))?;
            done.replaced += 1;
        } else {
            done.moved += 1;
        }

        return fs::rename(source, target).map_err(|e| Error::io(source, e));
    }

    fs::create_dir_all(target).map_err(|e| Error::io(target, e))?;

    for entry in fs::read_dir(source).map_err(|e| Error::io(source, e))?.flatten() {
        merge_into(&entry.path(), &target.join(entry.file_name()), replace, done)?;
    }

    /* Only an emptied folder goes: what was skipped stays where it was. */
    let _ = fs::remove_dir(source);
    Ok(())
}

/// What copying from another pack did.
#[derive(Debug, Default, Clone, serde::Serialize, PartialEq)]
pub struct Copied {
    pub copied: usize,
    pub replaced: usize,
    pub skipped: usize,
    /// The path in this pack of what was copied (the file, or the folder), for opening it.
    pub rel: String,
}

/// Where a file or folder of another pack lands in this one: the folder it is dropped on, with its own name.
fn landing(target_folder: &str, source_rel: &str) -> Result<String> {
    let name = source_rel.rsplit('/').next().filter(|n| !n.is_empty()).ok_or_else(|| Error::invalid("The pack's own folder cannot be copied as one entry."))?;

    Ok(if target_folder.is_empty() { name.to_string() } else { format!("{target_folder}/{name}") })
}

fn copy_conflicts_in(source: &Path, target: &Path, prefix: &str, found: &mut Vec<String>) -> Result<()> {
    if source.is_file() {
        if target.exists() {
            found.push(prefix.to_string());
        }

        return Ok(());
    }

    for entry in fs::read_dir(source).map_err(|e| Error::io(source, e))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();

        if name == crate::project::META_DIR {
            continue;
        }

        copy_conflicts_in(&entry.path(), &target.join(&name), &format!("{prefix}/{name}"), found)?;
    }

    Ok(())
}

/// The files that copying `source_rel` of the pack at `source_root` into `target_folder` of this pack would overwrite, as paths of this pack. The pack the entry comes from is not
/// changed: this is a copy.
pub fn copy_from_conflicts(source_root: &Path, source_rel: &str, root: &Path, target_folder: &str) -> Result<Vec<String>> {
    let source = resolve(source_root, source_rel)?;
    let to = landing(target_folder, source_rel)?;
    let target = resolve(root, &to)?;
    let mut found = Vec::new();

    if !source.exists() {
        return Err(Error::invalid(format!("{source_rel} is no longer in the other pack.")));
    }

    if source.is_dir() != target.is_dir() && target.exists() {
        return Err(Error::invalid(format!("{to} is a {} here, so the {} cannot be put there.", if target.is_dir() { "folder" } else { "file" }, if source.is_dir() { "folder" } else { "file" })));
    }

    copy_conflicts_in(&source, &target, &to, &mut found)?;
    Ok(found)
}

fn copy_into(source: &Path, target: &Path, replace: bool, done: &mut Copied) -> Result<()> {
    if source.is_file() {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }

        if target.exists() {
            if !replace {
                done.skipped += 1;
                return Ok(());
            }

            done.replaced += 1;
        } else {
            done.copied += 1;
        }

        fs::copy(source, target).map_err(|e| Error::io(source, e))?;
        return Ok(());
    }

    fs::create_dir_all(target).map_err(|e| Error::io(target, e))?;

    for entry in fs::read_dir(source).map_err(|e| Error::io(source, e))?.flatten() {
        if entry.file_name().to_string_lossy() == crate::project::META_DIR {
            continue;
        }

        copy_into(&entry.path(), &target.join(entry.file_name()), replace, done)?;
    }

    Ok(())
}

/// Copies a file or folder of another pack into `target_folder` of this one ('' is the top of the pack), merging with a folder of the same name as Windows does: a file that is
/// already there is replaced (`replace`) or left as it is.
pub fn copy_from_pack(source_root: &Path, source_rel: &str, root: &Path, target_folder: &str, replace: bool) -> Result<Copied> {
    let source = resolve(source_root, source_rel)?;
    let to = landing(target_folder, source_rel)?;
    let target = resolve(root, &to)?;

    if !source.exists() {
        return Err(Error::invalid(format!("{source_rel} is no longer in the other pack.")));
    }

    if let (Ok(a), Ok(b)) = (fs::canonicalize(&source), fs::canonicalize(root)) {
        if a.starts_with(&b) {
            return Err(Error::invalid("That is a file of this pack: move it in the tree instead."));
        }
    }

    let mut done = Copied { rel: to, ..Default::default() };

    copy_into(&source, &target, replace, &mut done)?;
    Ok(done)
}

/// Moves a file or folder to the Recycle Bin, so a mistake can be undone from Windows.
pub fn delete(root: &Path, rel: &str) -> Result<()> {
    if rel.is_empty() {
        return Err(Error::invalid("The pack's own folder cannot be deleted from inside it."));
    }

    let path = resolve(root, rel)?;

    if crate::modview::is_link(&path) {
        return Err(Error::invalid(format!("{rel} is a folder of the mod linked into this view, so it cannot be deleted here: delete the files inside it, or the folder in the mod itself.")));
    }

    trash::delete(&path).map_err(|e| Error::Other(format!("{rel} could not be moved to the Recycle Bin: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_of_another_pack_is_copied_in_and_merged() {
        let one = tempfile::tempdir().unwrap();
        let two = tempfile::tempdir().unwrap();
        let put = |root: &Path, rel: &str, text: &str| {
            let path = root.join(rel);

            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };

        put(one.path(), "data/x/models/a.txt", "from one a");
        put(one.path(), "data/x/models/b.txt", "from one b");
        put(one.path(), ".packcreator/history/h.txt", "never copied");
        put(two.path(), "stuff/models/a.txt", "two a");

        /* A folder dropped on a folder: it lands inside, under its own name. */
        assert_eq!(copy_from_conflicts(one.path(), "data/x/models", two.path(), "stuff").unwrap(), vec!["stuff/models/a.txt"]);

        let skipped = copy_from_pack(one.path(), "data/x/models", two.path(), "stuff", false).unwrap();

        assert_eq!((skipped.copied, skipped.replaced, skipped.skipped, skipped.rel.as_str()), (1, 0, 1, "stuff/models"));
        assert_eq!(fs::read_to_string(two.path().join("stuff/models/a.txt")).unwrap(), "two a");
        assert_eq!(fs::read_to_string(two.path().join("stuff/models/b.txt")).unwrap(), "from one b");
        /* A copy: the other pack keeps everything. */
        assert!(one.path().join("data/x/models/a.txt").is_file());

        let replaced = copy_from_pack(one.path(), "data/x/models", two.path(), "stuff", true).unwrap();

        assert_eq!((replaced.copied, replaced.replaced), (0, 2));
        assert_eq!(fs::read_to_string(two.path().join("stuff/models/a.txt")).unwrap(), "from one a");

        /* A single file, at the top of the pack, and the pack's own folder is not an entry. */
        assert_eq!(copy_from_pack(one.path(), "data/x/models/b.txt", two.path(), "", false).unwrap().rel, "b.txt");
        assert!(copy_from_pack(one.path(), "", two.path(), "", false).is_err());
        assert!(copy_from_pack(one.path(), "../x", two.path(), "", false).is_err());
    }

    #[test]
    fn a_folder_moved_onto_one_of_the_same_name_is_merged() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let put = |rel: &str, text: &str| {
            let path = root.join(rel);

            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };

        put("a/strut/models/x.txt", "new x");
        put("a/strut/models/y.txt", "new y");
        put("a/strut/sub/z.txt", "z");
        put("b/strut/models/x.txt", "old x");
        put("b/strut/keep.txt", "keep");

        assert_eq!(move_conflicts(root, "a/strut", "b/strut").unwrap(), vec!["b/strut/models/x.txt"]);

        let skipped = merge_move(root, "a/strut", "b/strut", false).unwrap();

        assert_eq!((skipped.moved, skipped.replaced, skipped.skipped), (2, 0, 1));
        assert_eq!(fs::read_to_string(root.join("b/strut/models/x.txt")).unwrap(), "old x");
        assert_eq!(fs::read_to_string(root.join("a/strut/models/x.txt")).unwrap(), "new x");
        assert_eq!(fs::read_to_string(root.join("b/strut/models/y.txt")).unwrap(), "new y");
        assert_eq!(fs::read_to_string(root.join("b/strut/sub/z.txt")).unwrap(), "z");
        assert_eq!(fs::read_to_string(root.join("b/strut/keep.txt")).unwrap(), "keep");

        let replaced = merge_move(root, "a/strut", "b/strut", true).unwrap();

        assert_eq!((replaced.moved, replaced.replaced), (0, 1));
        assert_eq!(fs::read_to_string(root.join("b/strut/models/x.txt")).unwrap(), "new x");
        assert!(!root.join("a/strut").exists());
        assert!(merge_move(root, "b", "b/strut", true).is_err());
    }

    #[test]
    fn refuses_paths_that_leave_the_project() {
        let dir = tempfile::tempdir().unwrap();

        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/x", "a\\b", "a/./b"] {
            assert!(resolve(dir.path(), bad).is_err(), "{bad}");
        }

        assert!(resolve(dir.path(), "data/x/girls/a.json").is_ok());
        assert!(resolve(dir.path(), "").is_ok());
    }

    #[test]
    fn writes_without_leaving_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();

        create_file(dir.path(), "data/x/a.json", "{}").unwrap();
        write_text(dir.path(), "data/x/a.json", "{\"a\":1}").unwrap();

        assert!(matches!(read(dir.path(), "data/x/a.json").unwrap(), Content::Text { text } if text == "{\"a\":1}"));
        assert_eq!(fs::read_dir(dir.path().join("data/x")).unwrap().count(), 1);
        assert!(create_file(dir.path(), "data/x/a.json", "").is_err());
    }

    #[test]
    fn lists_folders_first_and_hides_the_tools_own() {
        let dir = tempfile::tempdir().unwrap();

        create_file(dir.path(), "b.txt", "").unwrap();
        create_file(dir.path(), "a/x.json", "").unwrap();
        create_file(dir.path(), ".packcreator/project.json", "").unwrap();

        let names: Vec<_> = list_dir(dir.path(), "").unwrap().into_iter().map(|e| e.name).collect();

        assert_eq!(names, vec!["a", "b.txt"]);
    }

    #[test]
    fn renames_and_checks_names() {
        let dir = tempfile::tempdir().unwrap();

        create_file(dir.path(), "a.json", "x").unwrap();
        rename(dir.path(), "a.json", "sub/b.json").unwrap();

        assert!(dir.path().join("sub/b.json").is_file());
        assert!(name_problem("a:b").is_some());
        assert!(name_problem("con.json").is_some());
        assert!(name_problem("fine_name.json").is_none());
        assert!(create_file(dir.path(), "bad?.json", "").is_err());
    }

    #[test]
    fn a_stamp_changes_when_the_file_does() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(stamp(dir.path(), "a.txt"), None);
        create_file(dir.path(), "a.txt", "one").unwrap();

        let first = stamp(dir.path(), "a.txt").unwrap();

        write_text(dir.path(), "a.txt", "three").unwrap();
        assert_ne!(stamp(dir.path(), "a.txt").unwrap(), first);
    }

    #[test]
    fn tells_text_from_binary() {
        let dir = tempfile::tempdir().unwrap();

        fs::write(dir.path().join("a.bin"), [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(read(dir.path(), "a.bin").unwrap(), Content::Binary { size: 3 }));
    }
}
