//! Repairs: what the Fix buttons of the Problems panel do, one problem at a time or all of them. A check that knows the exact repair says so (a quick fix replaces a range of the file's
//! text; an action does something to a whole file, such as writing a skeleton id into a model). "Fix all" makes only the certain ones, the quick fixes marked `safe` and the actions;
//! a guess (the nearest of several words) is left for the person to pick.

use crate::diagnostics::Diagnostic;
use crate::reference::Reference;
use crate::{check, fs_ops, history, migrate, skeleton_ids, Error, Result};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

/// What a round of repairs did.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Applied {
    /// Pieces of text changed.
    pub text_fixes: usize,
    /// Files whose text changed, and files an action changed.
    pub files: usize,
    /// Actions made (a skeleton id written, an animation stamped again).
    pub actions: usize,
    /// What could not be repaired, with why.
    pub failed: Vec<String>,
}

/// The byte offset of a line and column as the checks report them (1 based, the column in UTF-16 units), None when the place is not in the text.
pub fn offset_of(text: &str, line: u32, column: u32) -> Option<usize> {
    let mut start = 0usize;

    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }

    let rest = &text[start..];
    let line_end = rest.find('\n').unwrap_or(rest.len());
    let mut units = 0u32;

    for (at, ch) in rest[..line_end].char_indices() {
        if units + 1 >= column {
            return Some(start + at);
        }

        units += ch.len_utf16() as u32;
    }

    (units + 1 >= column).then_some(start + line_end)
}

/// Replaces the ranges of `text` the problems point at with their repairs. A repair that overlaps one already taken is left for the next round.
fn replaced(text: &str, problems: &[&Diagnostic]) -> (String, usize) {
    let mut edits: Vec<(usize, usize, &str)> = problems
        .iter()
        .filter_map(|d| {
            let fix = d.fix.as_ref()?;
            let start = offset_of(text, d.line, d.column)?;
            let end = offset_of(text, d.end_line, d.end_column)?;

            (start <= end).then_some((start, end, fix.replacement.as_str()))
        })
        .collect();

    edits.sort_by_key(|e| (e.0, e.1));

    let mut taken: Vec<(usize, usize, &str)> = Vec::new();

    for edit in edits {
        if taken.last().map_or(true, |last| edit.0 >= last.1) && !taken.iter().any(|t| t.0 == edit.0 && t.1 == edit.1) {
            taken.push(edit);
        }
    }

    let mut out = text.to_string();

    for (start, end, replacement) in taken.iter().rev() {
        out.replace_range(*start..*end, replacement);
    }

    (out, taken.len())
}

/// Makes the quick fixes of `problems` (all of one file) in that file. With `only_safe`, only the certain ones. Returns how many were made.
pub fn apply_text_fixes(root: &Path, rel: &str, problems: &[Diagnostic], only_safe: bool) -> Result<usize> {
    let wanted: Vec<&Diagnostic> = problems.iter().filter(|d| d.file == rel && d.fix.as_ref().is_some_and(|f| f.safe || !only_safe)).collect();

    if wanted.is_empty() {
        return Ok(0);
    }

    let path = fs_ops::resolve(root, rel)?;
    let before = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    let (after, count) = replaced(&before, &wanted);

    if count == 0 || after == before {
        return Ok(0);
    }

    fs_ops::write_text(root, rel, &after)?;
    history::record_now(root, rel, Some(&before), &after);

    Ok(count)
}

/// The namespace and the scene a file of a scene's role folders belongs to (`data/<ns>/asset_sync/strut/animations/scenes/<scene>/<role>/...`).
fn scene_of_role_file(rel: &str) -> Option<(String, String)> {
    let rest = rel.strip_prefix("data/")?;
    let (namespace, rest) = rest.split_once('/')?;
    let rest = rest.strip_prefix(crate::layout::ASSET_SYNC)?.strip_prefix("/strut/animations/scenes/")?;
    let (scene, tail) = rest.split_once('/')?;

    tail.contains('/').then(|| (namespace.to_string(), scene.to_string()))
}

fn layout_path(namespace: &str, scene: &str) -> String {
    format!("data/{namespace}/{}/strut/scenes/{scene}.strutscene", crate::layout::ASSET_SYNC)
}

/// One clip as the layout lists it: its length in ticks, its loop mode and, when the name says, its phase.
fn layout_clip(name: &str, seconds: f32, mode: u8) -> serde_json::Value {
    let mut entry = serde_json::Map::new();

    entry.insert("length".into(), serde_json::json!(((seconds as f64) * 20.0).round().max(1.0) as i64));
    entry.insert("loop".into(), serde_json::json!(match mode { 1 => "loop", 2 => "hold", _ => "once" }));

    if let Some((phase, _, _)) = crate::layers::clip_parts(name) {
        entry.insert("phase".into(), serde_json::json!(phase));
    }

    serde_json::Value::Object(entry)
}

type RoleClips = (Option<String>, Vec<(String, f32, u8)>);

/// The role folders of a scene: for each role, the skeleton id of its files (the first that names one) and its clips (name, seconds, loop mode) in the order the files give them.
fn role_folders(root: &Path, namespace: &str, scene: &str) -> std::collections::BTreeMap<String, RoleClips> {
    let prefix = format!("data/{namespace}/{}/strut/animations/scenes/{scene}/", crate::layout::ASSET_SYNC);
    let mut roles: std::collections::BTreeMap<String, RoleClips> = std::collections::BTreeMap::new();

    for rel in check::walk(root).iter().filter(|r| r.starts_with(&prefix) && r.ends_with(".strutanim")) {
        let tail = &rel[prefix.len()..];
        let Some(role) = tail.split('/').next().filter(|_| tail.matches('/').count() == 2) else { continue };
        let Ok(bytes) = std::fs::read(root.join(rel)) else { continue };
        let entry = roles.entry(role.to_string()).or_default();

        if entry.0.is_none() {
            entry.0 = crate::strut_anim::skeleton_id(&bytes).ok().flatten();
        }

        if let Ok(clips) = crate::strut_anim::read(&bytes) {
            for clip in clips {
                if !entry.1.iter().any(|c| c.0 == clip.name) {
                    entry.1.push((clip.name, clip.duration, clip.loop_mode));
                }
            }
        }
    }

    roles
}

/// Writes the layout of a scene from its role folders: each role with its clip set and the skeleton its files are made for, and the clips the roles play with their lengths.
fn make_layout(root: &Path, rel: &str) -> Result<String> {
    let (namespace, scene) = scene_of_role_file(rel).ok_or_else(|| Error::invalid(format!("{rel} is not a file of a scene's role folders.")))?;
    let target = layout_path(&namespace, &scene);

    if fs_ops::resolve(root, &target)?.exists() {
        return Err(Error::invalid(format!("{target} already exists.")));
    }

    let folders = role_folders(root, &namespace, &scene);
    let mut roles = serde_json::Map::new();
    let mut clips = serde_json::Map::new();

    for (role, (skeleton, role_clips)) in &folders {
        let mut entry = serde_json::Map::new();

        entry.insert("clipSet".into(), serde_json::json!(format!("scenes/{scene}/{role}")));

        if let Some(id) = skeleton {
            entry.insert("skeleton".into(), serde_json::json!(id));
        }

        if role != "host" {
            entry.insert("required".into(), serde_json::json!(false));
        }

        roles.insert(role.clone(), serde_json::Value::Object(entry));

        for (name, seconds, mode) in role_clips {
            clips.entry(name.clone()).or_insert_with(|| layout_clip(name, *seconds, *mode));
        }
    }

    if roles.is_empty() {
        return Err(Error::invalid("The scene's role folders have no animation files to make a layout from."));
    }

    let (role_count, clip_count) = (roles.len(), clips.len());
    let text = serde_json::to_string_pretty(&serde_json::json!({ "roles": roles, "clips": clips })).map_err(|e| Error::Other(e.to_string()))? + "\n";

    fs_ops::write_text(root, &target, &text)?;
    Ok(format!("Made {target} with {role_count} role{} and {clip_count} clip{}.", if role_count == 1 { "" } else { "s" }, if clip_count == 1 { "" } else { "s" }))
}

/// Adds the clips the host plays that the scene's layout does not list, with their lengths and loop modes.
fn add_clips_to_layout(root: &Path, rel: &str) -> Result<String> {
    let (namespace, scene) = scene_of_role_file(rel).ok_or_else(|| Error::invalid(format!("{rel} is not a file of a scene's role folders.")))?;
    let target = layout_path(&namespace, &scene);
    let path = fs_ops::resolve(root, &target)?;
    let before = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    let mut layout: serde_json::Value = serde_json::from_str(&before).map_err(|e| Error::invalid(format!("{target} is not valid JSON ({e}): fix that first.")))?;
    let host = role_folders(root, &namespace, &scene).remove("host").map(|(_, clips)| clips).unwrap_or_default();
    let clips = layout.as_object_mut().ok_or_else(|| Error::invalid(format!("{target} is not a scene layout.")))?.entry("clips").or_insert_with(|| serde_json::json!({}));
    let list = clips.as_object_mut().ok_or_else(|| Error::invalid(format!("\"clips\" in {target} is not an object.")))?;
    let mut added = 0;

    for (name, seconds, mode) in host {
        if !list.contains_key(&name) {
            list.insert(name.clone(), layout_clip(&name, seconds, mode));
            added += 1;
        }
    }

    if added == 0 {
        return Ok("The layout already lists every clip.".into());
    }

    let after = serde_json::to_string_pretty(&layout).map_err(|e| Error::Other(e.to_string()))? + "\n";

    fs_ops::write_text(root, &target, &after)?;
    history::record_now(root, &target, Some(&before), &after);
    Ok(format!("Added {added} clip{} to {target}.", if added == 1 { "" } else { "s" }))
}

/// Does what a problem's action says to the file it is in. Returns a line saying what was done.
pub fn apply_action(root: &Path, rel: &str, action: &str) -> Result<String> {
    match action {
        "move-scene-settings" => {
            /* The problem is on the scene's data file, or on its layout (which has no settings while the data file still has them). */
            let legacy = if rel.ends_with(".strutscene") {
                let scene = rel.rsplit('/').next().unwrap_or("").trim_end_matches(".strutscene");

                crate::scene_settings::legacy_files(root).into_iter().find(|(_, id, _)| id == scene).map(|(_, _, path)| path)
            } else {
                Some(rel.to_string())
            };

            match legacy {
                Some(json) => crate::scene_settings::move_into_layout(root, &json),
                None => Ok("The scene has no data file left: its settings are in the layout.".to_string()),
            }
        }
        "make-layout" => make_layout(root, rel),
        "add-clips-to-layout" => add_clips_to_layout(root, rel),
        "trash-file" => {
            fs_ops::delete(root, rel)?;
            Ok(format!("{rel} was moved to the Recycle Bin."))
        }
        "stamp-skeleton-id" => {
            let plan = skeleton_ids::plan(root, &Default::default());
            let mine: Vec<_> = plan.assignments.into_iter().filter(|a| a.rel == rel).collect();

            if mine.is_empty() {
                return Err(Error::invalid(format!("{rel} is not a model or an animation file the skeleton ids know.")));
            }

            let done = skeleton_ids::apply(root, &mine)?;

            match done.failed.first() {
                Some(why) => Err(Error::invalid(why.clone())),
                None => Ok(format!("Wrote the skeleton id {} into {rel}.", mine[0].id)),
            }
        }
        "restamp-fingerprint" => {
            let count = migrate::restamp(root)?;

            Ok(format!("Stamped {count} animation file{} with the bones of the models.", if count == 1 { "" } else { "s" }))
        }
        other => Err(Error::invalid(format!("There is no repair called \"{other}\"."))),
    }
}

/// The problems of the pack (or of one file or folder) with a certain repair, and all of them repaired: the quick fixes marked safe, then the actions. The pack should be checked again after.
pub fn fix_all(root: &Path, reference: &Reference, only: Option<&str>) -> Applied {
    let problems: Vec<Diagnostic> = crate::ignore::filter(root, check::check_project(root, reference)).into_iter().filter(|d| only.map_or(true, |f| f.is_empty() || d.file == f || d.file.starts_with(&format!("{f}/")))).collect();
    let mut done = Applied::default();
    let mut changed: BTreeSet<String> = BTreeSet::new();
    let files: BTreeSet<String> = problems.iter().filter(|d| d.fix.as_ref().is_some_and(|f| f.safe)).map(|d| d.file.clone()).collect();

    for rel in &files {
        match apply_text_fixes(root, rel, &problems, true) {
            Ok(0) => {}
            Ok(count) => {
                done.text_fixes += count;
                changed.insert(rel.clone());
            }
            Err(e) => done.failed.push(format!("{rel}: {e}")),
        }
    }

    let mut once: BTreeSet<(String, String)> = BTreeSet::new();

    for d in &problems {
        let Some(action) = d.action.as_ref().filter(|a| a.bulk) else { continue };

        /* An action on the whole pack is made once, whichever file reported it; one on a scene once for the scene. */
        let key = match (action.id.as_str(), scene_of_role_file(&d.file)) {
            ("restamp-fingerprint", _) => (action.id.clone(), String::new()),
            /* The data file and the layout both report it: one move for the scene. */
            ("move-scene-settings", _) => (action.id.clone(), d.file.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").to_string()),
            ("make-layout" | "add-clips-to-layout", Some((namespace, scene))) => (action.id.clone(), format!("{namespace}/{scene}")),
            _ => (action.id.clone(), d.file.clone()),
        };

        if !once.insert(key) {
            continue;
        }

        match apply_action(root, &d.file, &action.id) {
            Ok(_) => {
                done.actions += 1;
                changed.insert(d.file.clone());
            }
            Err(e) => done.failed.push(format!("{}: {e}", d.file)),
        }
    }

    done.files = changed.len();
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::QuickFix;

    fn problem(line: u32, column: u32, end_column: u32, replacement: &str, safe: bool) -> Diagnostic {
        let mut d = crate::diagnostics::file_level(crate::diagnostics::Severity::Warning, "x", "m", "f.json");

        d.line = line;
        d.column = column;
        d.end_line = line;
        d.end_column = end_column;
        d.fix = Some(if safe { QuickFix::safe("t", replacement.into()) } else { QuickFix::new("t", replacement.into()) });
        d
    }

    #[test]
    fn a_line_and_column_are_found_in_the_text() {
        let text = "{\n  \"a\": 40,\n  \"é\": 1\n}";

        assert_eq!(offset_of(text, 1, 1), Some(0));
        assert_eq!(&text[offset_of(text, 2, 8).unwrap()..][..2], "40");
        /* The column counts UTF-16 units, an é is one. */
        assert_eq!(&text[offset_of(text, 3, 8).unwrap()..][..1], "1");
        assert_eq!(offset_of(text, 9, 1), None);
    }

    #[test]
    fn repairs_are_made_from_the_end_and_overlaps_wait() {
        let text = "{ \"a\": 1.5, \"b\": 2 }";
        let a = problem(1, 8, 11, "2", true);
        let b = problem(1, 18, 19, "3", true);
        let overlapping = problem(1, 9, 12, "9", true);
        let (out, count) = replaced(text, &[&a, &b, &overlapping]);

        assert_eq!(out, "{ \"a\": 2, \"b\": 3 }");
        assert_eq!(count, 2);
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();

        for e in std::fs::read_dir(from).unwrap().flatten() {
            let p = e.path();

            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }

            if p.is_dir() {
                copy_dir(&p, &to.join(e.file_name()));
            } else {
                std::fs::copy(&p, to.join(e.file_name())).unwrap();
            }
        }
    }

    #[test]
    fn a_missing_layout_is_made_and_missing_clips_are_added() {
        let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_pack");

        if !source.join("data").is_dir() {
            return;
        }

        let copy = std::env::temp_dir().join(format!("pc-fixes-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&copy);
        copy_dir(&source, &copy);
        crate::migrate::update(&copy, true).unwrap();

        let reference = Reference::builtin();
        let layouts: Vec<String> = check::walk(&copy).into_iter().filter(|r| r.ends_with(".strutscene")).collect();

        assert!(!layouts.is_empty());

        let layout = layouts[0].clone();
        let scene = layout.rsplit('/').next().unwrap().trim_end_matches(".strutscene").to_string();
        let original: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(copy.join(&layout)).unwrap()).unwrap();

        /* The layout is gone: it is made again from the role folders, with the same clips. */
        std::fs::remove_file(copy.join(&layout)).unwrap();

        let missing = check::check_project(&copy, &reference).into_iter().find(|d| d.code == "scene-without-layout" && d.file.contains(&format!("/scenes/{scene}/"))).expect("the missing layout is reported");

        assert_eq!(missing.action.as_ref().map(|a| a.id.as_str()), Some("make-layout"));
        assert!(apply_action(&copy, &missing.file, "make-layout").is_ok());

        let made: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(copy.join(&layout)).unwrap()).unwrap();

        assert_eq!(made["clips"].as_object().unwrap().keys().collect::<Vec<_>>(), original["clips"].as_object().unwrap().keys().collect::<Vec<_>>());
        assert!(made["roles"]["host"]["skeleton"].is_string());
        assert!(apply_action(&copy, &missing.file, "make-layout").is_err(), "an existing layout is not overwritten");

        /* A clip the layout does not list is added by the repair, with its length. */
        let mut cut = made.clone();
        let removed = cut["clips"].as_object_mut().unwrap().keys().next().unwrap().clone();

        cut["clips"].as_object_mut().unwrap().remove(&removed);
        std::fs::write(copy.join(&layout), serde_json::to_string_pretty(&cut).unwrap()).unwrap();

        let unlisted = check::check_project(&copy, &reference).into_iter().find(|d| d.code == "clip-not-in-layout").expect("the unlisted clip is reported");

        assert_eq!(unlisted.action.as_ref().map(|a| a.id.as_str()), Some("add-clips-to-layout"));

        let done = fix_all(&copy, &reference, None);

        assert!(done.failed.is_empty(), "{done:?}");

        let again: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(copy.join(&layout)).unwrap()).unwrap();

        assert_eq!(again["clips"][&removed], made["clips"][&removed]);
        assert!(!check::check_project(&copy, &reference).iter().any(|d| d.code == "clip-not-in-layout"));
        let _ = std::fs::remove_dir_all(&copy);
    }

    #[test]
    fn a_scene_data_file_is_moved_into_its_layout_by_fix_all() {
        let root = std::env::temp_dir().join(format!("pc-fixes-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data/x/scenes")).unwrap();
        std::fs::create_dir_all(root.join("data/x/asset_sync/strut/scenes")).unwrap();
        std::fs::write(root.join("pack.mcmeta"), format!("{{\"pack\":{{\"pack_format\":{},\"description\":\"d\"}}}}", crate::check::PACK_FORMAT)).unwrap();
        std::fs::write(root.join("data/x/scenes/hug.json"), "{ \"type\": \"on_bed\", \"min_stage\": \"close\", \"requires_affection\": 4 }").unwrap();
        std::fs::write(root.join("data/x/asset_sync/strut/scenes/hug.strutscene"), "{ \"roles\": { \"host\": { \"clipSet\": \"scenes/hug/host\", \"skeleton\": \"pleasurehorizons:jenny\" } }, \"clips\": {} }").unwrap();

        let reference = Reference::builtin();
        let before = check::check_project(&root, &reference);

        assert!(before.iter().any(|d| d.code == "scene-json-legacy" && d.action.as_ref().is_some_and(|a| a.id == "move-scene-settings" && a.bulk)), "{before:?}");
        assert!(before.iter().any(|d| d.code == "layout-without-settings" && d.action.is_some()));

        let done = fix_all(&root, &reference, None);

        assert!(done.failed.is_empty(), "{done:?}");
        assert!(!root.join("data/x/scenes/hug.json").exists());

        let layout: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("data/x/asset_sync/strut/scenes/hug.strutscene")).unwrap()).unwrap();

        assert_eq!(layout["settings"]["min_stage"], "close");

        /* The settings are checked as a scene's were: a value the game does not have is an error in the layout. */
        let mut bad = layout.clone();

        bad["settings"]["min_stage"] = serde_json::json!("royal");
        std::fs::write(root.join("data/x/asset_sync/strut/scenes/hug.strutscene"), serde_json::to_string_pretty(&bad).unwrap()).unwrap();

        let after = check::check_project(&root, &reference);

        assert!(!after.iter().any(|d| d.code == "scene-json-legacy" || d.code == "layout-without-settings"));
        assert!(after.iter().any(|d| d.code == "bad-choice" && d.file.ends_with("hug.strutscene")), "{after:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_trailing_comma_is_removed() {
        let root = std::env::temp_dir().join(format!("pc-fixes-comma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data/x")).unwrap();
        std::fs::write(root.join("pack.mcmeta"), "{\n  \"pack\": { \"pack_format\": 15, \"description\": \"d\", },\n}\n").unwrap();

        let reference = Reference::builtin();
        let done = fix_all(&root, &reference, None);

        assert_eq!(done.text_fixes, 1, "{done:?}");

        /* The file had two commas; a second round takes the next one and it ends up valid. */
        let _ = fix_all(&root, &reference, None);

        assert!(crate::json_ast::parse(&std::fs::read_to_string(root.join("pack.mcmeta")).unwrap()).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn fix_all_makes_only_the_certain_ones() {
        let root = std::env::temp_dir().join(format!("pc-fixes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data/x/asset_sync/strut/scenes")).unwrap();
        std::fs::write(root.join("pack.mcmeta"), "{\"pack\":{\"pack_format\":15,\"description\":\"d\"}}").unwrap();

        let rel = "data/x/asset_sync/strut/scenes/hug.strutscene";
        std::fs::write(root.join(rel), "{\n  \"roles\": { \"host\": { \"clipSet\": \"scenes/hug/host\", \"skeleton\": \"Mypack:Dragon\" } },\n  \"clips\": { \"animation.hug.intro\": { \"length\": 40.5, \"loop\": \"hol\" } }\n}\n").unwrap();

        let reference = Reference::builtin();
        let before = check::check_project(&root, &reference);

        assert!(before.iter().any(|d| d.code == "bad-skeleton-id" && d.fix.as_ref().is_some_and(|f| f.safe)), "{before:?}");
        assert!(before.iter().any(|d| d.code == "bad-length" && d.fix.as_ref().is_some_and(|f| f.safe)));
        /* The nearest of several words is a guess. */
        assert!(before.iter().any(|d| d.code == "bad-choice" && d.fix.as_ref().is_some_and(|f| !f.safe)));

        let done = fix_all(&root, &reference, None);

        /* The layout's two certain repairs, and the pack format of the mcmeta (15 is not the game's). */
        assert_eq!(done.text_fixes, 3, "{done:?}");
        assert!(!std::fs::read_to_string(root.join("pack.mcmeta")).unwrap().contains("15"));

        let text = std::fs::read_to_string(root.join(rel)).unwrap();

        assert!(text.contains("\"mypack:dragon\"") && text.contains("\"length\": 41") && text.contains("\"hol\""), "{text}");

        let _ = std::fs::remove_dir_all(&root);
    }
}
