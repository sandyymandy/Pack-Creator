//! A scene is one file: its layout (`strut/scenes/<scene>.strutscene`), which holds the scene's settings (what used to be `data/<namespace>/scenes/<scene>.json`: type, affection,
//! stage, cum threshold, tags, who it is for) in a `"settings"` object beside its roles and clips. The game reads the settings from there (Strut returns the object as written, and
//! the mod decodes it with the keys the data file had), so the tool no longer makes the second file, and moves the settings of a pack that still has one into the layout.
//! Keys the tool does not know are kept as they are: the settings are the mod's data.

use crate::layout::{locate, FileKind, ASSET_SYNC};
use crate::{check, fs_ops, history, Error, Result};
use serde_json::{json, Map, Value};
use std::path::Path;

/// Where a scene's layout is, in a namespace of the pack.
pub fn layout_rel(namespace: &str, scene: &str) -> String {
    format!("data/{namespace}/{ASSET_SYNC}/strut/scenes/{scene}.strutscene")
}

/// The scene files of the older kind that are left: `(namespace, scene, path)`.
pub fn legacy_files(root: &Path) -> Vec<(String, String, String)> {
    check::walk(root)
        .into_iter()
        .filter_map(|rel| {
            let located = locate(&rel);

            (located.kind == FileKind::Scene).then(|| Some((located.namespace?, located.id?, rel.clone()))).flatten()
        })
        .collect()
}

/// The layout of a scene wherever it is (in the namespace of the old file first), None when the pack has none.
pub fn find_layout(files: &[String], namespace: &str, scene: &str) -> Option<String> {
    let suffix = format!("/strut/scenes/{scene}.strutscene");
    let own = layout_rel(namespace, scene);

    if files.contains(&own) {
        return Some(own);
    }

    files.iter().find(|f| f.starts_with("data/") && f.ends_with(&suffix)).cloned()
}

/// A layout for a scene that has only settings so far: the settings, and the two roles every scene has, to be filled with the animations made in Blockbench's Strut Scenes.
pub fn starter(scene: &str, settings: Value) -> Value {
    json!({
        "settings": settings,
        "roles": {
            "host": { "clipSet": format!("scenes/{scene}/host"), "skeleton": "pleasurehorizons:jenny", "required": true },
            "male": { "clipSet": format!("scenes/{scene}/male"), "skeleton": "pleasurehorizons:male", "required": true }
        },
        "clips": {}
    })
}

/// A new scene: where its layout goes and what it holds. The settings start as a plain scene of the chosen type, and the layout has no clips until they are made.
pub fn new_scene(namespace: &str, scene: &str, scene_type: &str) -> (String, String) {
    let settings = json!({ "type": scene_type, "requires_affection": 0, "tags": [] });
    let body = serde_json::to_string_pretty(&starter(scene, settings)).unwrap_or_default() + "\n";

    (layout_rel(namespace, scene), body)
}

/// The settings a layout carries (an object), None when it has none or they are empty.
pub fn settings_of(layout_text: &str) -> Option<Map<String, Value>> {
    serde_json::from_str::<Value>(layout_text).ok()?.get("settings")?.as_object().filter(|o| !o.is_empty()).cloned()
}

/// Moves the settings of a scene's data file into its layout and removes the data file (to the Recycle Bin). A layout that already has settings keeps its own values, and takes only
/// the keys it lacks from the file. A scene with no layout gets one (`starter`). Returns a line saying what was done.
pub fn move_into_layout(root: &Path, json_rel: &str) -> Result<String> {
    let located = locate(json_rel);

    let (Some(namespace), Some(scene)) = (located.namespace, located.id) else { return Err(Error::invalid(format!("{json_rel} is not a scene file."))) };

    if located.kind != FileKind::Scene {
        return Err(Error::invalid(format!("{json_rel} is not a scene file.")));
    }

    let text = std::fs::read_to_string(fs_ops::resolve(root, json_rel)?).map_err(|e| Error::invalid(format!("{json_rel} could not be read: {e}")))?;
    let old: Value = serde_json::from_str(&text).map_err(|e| Error::invalid(format!("{json_rel} is not valid JSON ({e}): fix that first.")))?;
    let old = old.as_object().cloned().ok_or_else(|| Error::invalid(format!("{json_rel} is not an object of settings.")))?;
    let files = check::walk(root);

    let (rel, mut layout, before) = match find_layout(&files, &namespace, &scene) {
        Some(rel) => {
            let before = std::fs::read_to_string(fs_ops::resolve(root, &rel)?).map_err(|e| Error::invalid(format!("{rel} could not be read: {e}")))?;
            let layout: Value = serde_json::from_str(&before).map_err(|e| Error::invalid(format!("{rel} is not valid JSON ({e}): fix that first.")))?;

            (rel, layout, Some(before))
        }
        None => (layout_rel(&namespace, &scene), starter(&scene, Value::Object(Map::new())), None),
    };

    let object = layout.as_object_mut().ok_or_else(|| Error::invalid(format!("{rel} is not a scene layout.")))?;
    let mut settings = object.get("settings").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut added = 0;

    for (key, value) in old {
        if !settings.contains_key(&key) {
            settings.insert(key, value);
            added += 1;
        }
    }

    /* The settings come first in the file, as the mod writes them. */
    let mut ordered = Map::new();

    ordered.insert("settings".into(), Value::Object(settings));

    for (key, value) in std::mem::take(object) {
        if key != "settings" {
            ordered.insert(key, value);
        }
    }

    let after = serde_json::to_string_pretty(&Value::Object(ordered)).map_err(|e| Error::Other(e.to_string()))? + "\n";

    fs_ops::write_text(root, &rel, &after)?;
    history::record_now(root, &rel, before.as_deref(), &after);
    fs_ops::delete(root, json_rel)?;

    Ok(format!("The settings of the scene {scene} ({added} setting{}) are now in {rel}, and {json_rel} was moved to the Recycle Bin.", if added == 1 { "" } else { "s" }))
}

/// Does that for every scene file the pack still has. Returns how many were moved and what could not be.
pub fn move_all(root: &Path) -> (usize, Vec<String>) {
    let mut moved = 0;
    let mut failed = Vec::new();

    for (_, _, rel) in legacy_files(root) {
        match move_into_layout(root, &rel) {
            Ok(_) => moved += 1,
            Err(e) => failed.push(format!("{rel}: {e}")),
        }
    }

    (moved, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn a_scene_file_moves_into_its_layout_and_keeps_what_it_has() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        put(root, "pack.mcmeta", "{}");
        put(root, "data/x/scenes/hug.json", r#"{ "type": "on_bed", "requires_affection": 3, "weird_new_key": [1, 2], "tags": ["kind"] }"#);
        put(root, "data/x/scenes/kiss.json", r#"{ "type": "on_player" }"#);
        put(root, "data/x/asset_sync/strut/scenes/hug.strutscene", r#"{ "roles": { "host": {} }, "clips": {}, "settings": { "requires_affection": 5 } }"#);

        assert_eq!(legacy_files(root).len(), 2);

        let (moved, failed) = move_all(root);

        assert_eq!((moved, failed.len()), (2, 0), "{failed:?}");
        assert!(legacy_files(root).is_empty());

        /* The layout's own value wins, the file's others come in, and a key nobody knows is kept. */
        let hug: Value = serde_json::from_str(&std::fs::read_to_string(root.join("data/x/asset_sync/strut/scenes/hug.strutscene")).unwrap()).unwrap();

        assert_eq!(hug["settings"]["requires_affection"], 5);
        assert_eq!(hug["settings"]["type"], "on_bed");
        assert_eq!(hug["settings"]["weird_new_key"], json!([1, 2]));
        assert_eq!(hug["roles"], json!({ "host": {} }));
        assert_eq!(hug.as_object().unwrap().keys().next().map(String::as_str), Some("settings"));

        /* A scene with no layout gets one, with its two roles. */
        let kiss: Value = serde_json::from_str(&std::fs::read_to_string(root.join("data/x/asset_sync/strut/scenes/kiss.strutscene")).unwrap()).unwrap();

        assert_eq!(kiss["settings"]["type"], "on_player");
        assert_eq!(kiss["roles"]["host"]["clipSet"], "scenes/kiss/host");

        assert_eq!(settings_of(&std::fs::read_to_string(root.join("data/x/asset_sync/strut/scenes/kiss.strutscene")).unwrap()).unwrap().len(), 1);
        assert!(settings_of("{ \"settings\": {} }").is_none());
    }
}
