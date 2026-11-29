//! Skeleton ids: the one string on a model (and on every animation file made for it) that says which rig it is, `pleasurehorizons:jenny`. The game and Strut compare these ids and
//! nothing else to decide who may play a clip or fill a scene role. This finds the id each model and animation file of a pack should have, shows the grouping so a person can
//! merge girls who share a rig or split one who does not, and writes the ids in. Writing an id changes no behaviour by itself.

use crate::{fs_ops, layout::ASSET_SYNC, strut_anim, strut_model, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What a model or an animation file is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Model,
    Animation,
}

/// One file and the id it should have.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Assignment {
    pub rel: String,
    pub kind: Kind,
    /// Who the file belongs to: the girl (`amber`) or the skeleton (`jenny`) its name gives.
    pub character: String,
    /// The id it should have.
    pub id: String,
    /// The id it has now.
    pub current: Option<String>,
}

/// Every id and the files that take it, for showing the grouping once.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub id: String,
    pub models: Vec<String>,
    pub animations: usize,
    /// True for one of the game's own skeletons (`pleasurehorizons:jenny`), false for a skeleton of the pack's own.
    pub preset: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Plan {
    pub assignments: Vec<Assignment>,
    pub groups: Vec<Group>,
    /// Files that could not be read, with why (they are left out).
    pub unreadable: Vec<String>,
    /// Ids a person typed that are not skeleton ids (the girl keeps the one she would have had), with why.
    #[serde(default)]
    pub rejected: Vec<String>,
}

/// The game's own skeletons: its body types, and the male. Anything else is a skeleton a pack brings.
const PRESETS: [&str; 8] = ["jenny", "bia", "ellie", "luna", "goblin", "galath", "kobold", "male"];

/// Whether this is one of the game's own skeleton ids.
pub fn is_preset(id: &str) -> bool {
    id.split_once(':').is_some_and(|(namespace, path)| namespace == crate::layout::GAME_NAMESPACE && PRESETS.contains(&path))
}

/// Whether a text is a skeleton id: a namespace, a colon and a path, in the characters ids may have.
pub fn is_valid_id(id: &str) -> bool {
    id.split_once(':').is_some_and(|(namespace, path)| !namespace.is_empty() && !path.is_empty()) && crate::check::values::is_identifier(id)
}

/// A skeleton of the pack's own: a valid id that is not one of the game's.
pub fn is_custom(id: &str) -> bool {
    is_valid_id(id) && !is_preset(id)
}

/// The skeleton id a girl's model of this pack carries (her nude model's, else her dressed one's), None when she has no model or it names none.
pub fn girl_skeleton(root: &Path, girl: &str) -> Option<String> {
    girl_skeleton_in(root, &crate::check::walk(root), girl)
}

/// The same, from the files of the pack already listed (so a list of girls walks the pack once).
pub fn girl_skeleton_in(root: &Path, files: &[String], girl: &str) -> Option<String> {
    let mut found: Vec<&String> = files.iter().filter(|rel| rel.contains("/strut/models/") && rel.ends_with(&format!("/{girl}.strutmodel")) && !rel.contains("/armour/")).collect();

    /* The nude model first: it is the one the animations were made against. */
    found.sort_by_key(|rel| !rel.contains("/nude/"));

    found.into_iter().find_map(|rel| std::fs::read(root.join(rel)).ok().and_then(|bytes| strut_model::read(&bytes).ok()).and_then(|model| model.skeleton_id))
}

/// The body type a girl's file names (`pleasurehorizons:body` / `body_type`), by her id, from the girl files of the pack.
fn body_types(root: &Path, files: &[String]) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();

    for rel in files {
        let parts: Vec<&str> = rel.split('/').collect();

        if parts.len() == 4 && parts[0] == "data" && parts[2] == "girls" && parts[3].ends_with(".json") {
            let Ok(text) = std::fs::read_to_string(root.join(rel)) else { continue };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
            let body = json.get("components").and_then(|c| c.as_object()).and_then(|c| c.iter().find(|(k, _)| k.ends_with(":body")).map(|(_, v)| v)).and_then(|b| b.get("body_type")).and_then(|b| b.as_str());
            let id = json.get("id").and_then(|i| i.as_str()).map(str::to_string).unwrap_or_else(|| parts[3].trim_end_matches(".json").to_string());

            if let Some(body) = body {
                found.insert(id, body.to_string());
            }
        }
    }

    found
}

/// The male's rig is named for what it is, whatever girl's file it came out of.
pub const MALE_ID: &str = "pleasurehorizons:male";

/// Proposes an id for every model and animation file of the pack: a girl's model takes her body type (`jenny` is `pleasurehorizons:jenny`) when her girl file names one, and
/// her own id otherwise; an animation file takes the id of the girl or the skeleton in its name. `overrides` maps a girl or skeleton (the character) to an id a person chose.
pub fn plan(root: &Path, overrides: &BTreeMap<String, String>) -> Plan {
    let files = crate::check::walk(root);
    let bodies = body_types(root, &files);
    let mut result = Plan::default();
    let mut models: BTreeMap<String, String> = BTreeMap::new();

    /* A typed id has to be one; a wrong one is set aside and her own is kept. */
    let mut chosen: BTreeMap<String, String> = BTreeMap::new();

    for (character, id) in overrides {
        if is_valid_id(id) {
            chosen.insert(character.clone(), id.clone());
        } else {
            result.rejected.push(format!("\"{id}\" for {character} is not a skeleton id. Write it as namespace:name, such as mypack:dragon."));
        }
    }

    let overrides = &chosen;

    /* Models: data/<ns>/asset_sync/strut/models/<folder>/<girl>.strutmodel */
    for rel in &files {
        let parts: Vec<&str> = rel.split('/').collect();

        if parts.len() < 7 || parts[0] != "data" || parts[2] != ASSET_SYNC || parts[3] != "strut" || parts[4] != "models" || !rel.ends_with(".strutmodel") {
            continue;
        }

        /* Only the models that are a body get an id: not armour, blocks or items, which are fitted to a body or are not one. */
        if !crate::paths::is_body_model(&parts[3..].join("/").trim_start_matches("strut/").to_string()) {
            continue;
        }

        let namespace = parts[1];
        let stem = parts[parts.len() - 1].trim_end_matches(".strutmodel");
        let current = match std::fs::read(root.join(rel)).map_err(|e| e.to_string()).and_then(|b| strut_model::read(&b)) {
            Ok(model) => model.skeleton_id,
            Err(e) => {
                result.unreadable.push(format!("{rel}: {e}"));
                continue;
            }
        };
        /* A model that already carries a skeleton of the pack's own keeps it: the body type is only a fallback for a rig the game has, and must not turn her own rig into one of those. */
        let default = match (&current, bodies.get(stem)) {
            (Some(id), _) if is_custom(id) => id.clone(),
            (_, Some(body)) => format!("{}:{}", crate::layout::GAME_NAMESPACE, body),
            _ if stem == "male" || stem == "player" || rel.contains("/models/male/") || rel.contains("/models/entities/male/") => MALE_ID.to_string(),
            _ => format!("{namespace}:{stem}"),
        };
        let id = overrides.get(stem).cloned().unwrap_or(default);

        models.entry(stem.to_string()).or_insert_with(|| id.clone());
        result.assignments.push(Assignment { rel: rel.clone(), kind: Kind::Model, character: stem.to_string(), id, current });
    }

    /* Animation files: base.<girl>, <scene>-<girl> and <scene>.<skeleton>. What matches nothing is left alone (it is for everyone). */
    let skeleton_of = |character: &str| -> Option<String> {
        if let Some(id) = overrides.get(character) {
            return Some(id.clone());
        }

        if let Some(id) = models.get(character) {
            return Some(id.clone());
        }

        /* A skeleton named by its path, `<scene>.jenny` or `<scene>.dragon`: the id of a model of the pack whose path it is, else the game's own. */
        let path_of = |id: &String| id.split_once(':').map_or(id.as_str(), |(_, p)| p) == character;

        models.values().find(|id| path_of(id)).cloned().or_else(|| {
            let bare = format!("{}:{}", crate::layout::GAME_NAMESPACE, character);

            models.values().any(|id| *id == bare).then_some(bare)
        })
    };

    for rel in &files {
        let parts: Vec<&str> = rel.split('/').collect();

        if parts.len() < 6 || parts[0] != "data" || parts[2] != ASSET_SYNC || parts[3] != "strut" || parts[4] != "animations" || !rel.ends_with(".strutanim") {
            continue;
        }

        let name = parts[parts.len() - 1].trim_end_matches(".strutanim");
        let character = if let Some(girl) = name.strip_prefix("base.") {
            Some(girl.to_string())
        } else if parts.len() > 6 && parts[5] == "scenes" {
            /* `<scene>-<girl>` first, then `<scene>.<skeleton>`: the last separator splits them. */
            name.rsplit_once('-').map(|(_, girl)| girl.to_string()).filter(|girl| skeleton_of(girl).is_some()).or_else(|| name.rsplit_once('.').map(|(_, s)| s.to_string()))
        } else {
            None
        };
        let Some(character) = character else { continue };
        let Some(id) = skeleton_of(&character) else { continue };

        let current = match std::fs::read(root.join(rel)).map_err(|e| e.to_string()).and_then(|b| strut_anim::skeleton_id(&b)) {
            Ok(id) => id,
            Err(e) => {
                result.unreadable.push(format!("{rel}: {e}"));
                continue;
            }
        };

        result.assignments.push(Assignment { rel: rel.clone(), kind: Kind::Animation, character, id, current });
    }

    let mut groups: BTreeMap<String, Group> = BTreeMap::new();

    for a in &result.assignments {
        let group = groups.entry(a.id.clone()).or_insert_with(|| Group { id: a.id.clone(), models: Vec::new(), animations: 0, preset: is_preset(&a.id) });

        match a.kind {
            Kind::Model => group.models.push(a.character.clone()),
            Kind::Animation => group.animations += 1,
        }
    }

    result.groups = groups.into_values().collect();
    result
}

/// What writing the ids did.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Written {
    pub written: usize,
    pub already: usize,
    pub failed: Vec<String>,
}

/// Writes the ids of a plan into the files. A file that already has its id is left as it is. Every new file must read back with its id before it replaces the old one, and a
/// copy of the original is kept in the project's `.packcreator/backups` folder.
pub fn apply(root: &Path, assignments: &[Assignment]) -> Result<Written> {
    let mut done = Written::default();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);

    for a in assignments {
        let bytes = match fs_ops::read_bytes(root, &a.rel, 64 * 1024 * 1024) {
            Ok(b) => b,
            Err(e) => {
                done.failed.push(format!("{}: {e}", a.rel));
                continue;
            }
        };
        let edited = match a.kind {
            Kind::Model => strut_model::set_skeleton_id(&bytes, Some(&a.id)).and_then(|new| match strut_model::read(&new)?.skeleton_id.as_deref() {
                Some(id) if id == a.id => Ok(new),
                _ => Err("the new file did not read back with its id".to_string()),
            }),
            Kind::Animation => strut_anim::set_skeleton_id(&bytes, Some(&a.id)).and_then(|new| match strut_anim::skeleton_id(&new)?.as_deref() {
                Some(id) if id == a.id => Ok(new),
                _ => Err("the new file did not read back with its id".to_string()),
            }),
        };

        match edited {
            Ok(new) if new == bytes => done.already += 1,
            Ok(new) => {
                let ext = if a.kind == Kind::Model { "strutmodel" } else { "strutanim" };
                let folder = root.join(crate::project::META_DIR).join("backups").join(a.rel.replace(['/', '\\', ':'], "~"));

                if std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(folder.join(format!("{stamp}.{ext}")), &bytes)).is_err() {
                    done.failed.push(format!("{}: a copy of the original could not be kept, so it was not changed", a.rel));
                    continue;
                }

                match fs_ops::write_bytes(root, &a.rel, &new) {
                    Ok(()) => done.written += 1,
                    Err(e) => done.failed.push(format!("{}: {e}", a.rel)),
                }
            }
            Err(e) => done.failed.push(format!("{}: {e}", a.rel)),
        }
    }

    Ok(done)
}

/// What the skeleton dialog of one model or animation file shows: the id it has, whose file it is, how many other files of hers carry (or should carry) her id, and the ids to choose from.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FileSkeleton {
    pub kind: Kind,
    pub current: Option<String>,
    /// The girl (or skeleton) whose file it is, when the pack's naming says so.
    pub character: Option<String>,
    /// The other models and animation files of hers.
    pub others: usize,
    /// Every id in use in the pack, then the game's own.
    pub known: Vec<String>,
}

fn kind_of(rel: &str) -> Result<Kind> {
    if rel.ends_with(".strutmodel") {
        Ok(Kind::Model)
    } else if rel.ends_with(".strutanim") {
        Ok(Kind::Animation)
    } else {
        Err(crate::Error::invalid(format!("{rel} is not a model or an animation file, so it has no skeleton id.")))
    }
}

/// Reads the skeleton id of a model or animation file and what else would change with it.
pub fn of_file(root: &Path, rel: &str) -> Result<FileSkeleton> {
    let kind = kind_of(rel)?;
    let bytes = fs_ops::read_bytes(root, rel, 64 * 1024 * 1024)?;
    let current = match kind {
        Kind::Model => strut_model::read(&bytes).map_err(crate::Error::invalid)?.skeleton_id,
        Kind::Animation => strut_anim::skeleton_id(&bytes).map_err(crate::Error::invalid)?,
    };
    let plan = plan(root, &BTreeMap::new());
    let character = plan.assignments.iter().find(|a| a.rel == rel).map(|a| a.character.clone());
    let others = character.as_ref().map_or(0, |c| plan.assignments.iter().filter(|a| &a.character == c && a.rel != rel).count());
    let mut known: Vec<String> = plan.groups.iter().map(|g| g.id.clone()).collect();

    for preset in PRESETS {
        let id = format!("{}:{preset}", crate::layout::GAME_NAMESPACE);

        if !known.contains(&id) {
            known.push(id);
        }
    }

    Ok(FileSkeleton { kind, current, character, others, known })
}

/// Gives a model or an animation file a skeleton id, and with `with_others` every other model and animation file of the same girl too (so she stays one rig). A copy of each
/// file as it was is kept, as when writing the ids of the whole pack.
pub fn set_file(root: &Path, rel: &str, id: &str, with_others: bool) -> Result<Written> {
    let id = id.trim();

    if !is_valid_id(id) {
        return Err(crate::Error::invalid(format!("\"{id}\" is not a skeleton id. Write it as namespace:name in lower case, such as mypack:dragon.")));
    }

    let kind = kind_of(rel)?;
    let current = of_file(root, rel)?;
    let chosen = BTreeMap::new();
    let planned = plan(root, &chosen);
    let mut assignments: Vec<Assignment> = Vec::new();

    match (with_others, &current.character) {
        (true, Some(character)) => {
            let overrides = BTreeMap::from([(character.clone(), id.to_string())]);

            assignments.extend(plan(root, &overrides).assignments.into_iter().filter(|a| &a.character == character));
        }
        _ => assignments.push(Assignment { rel: rel.to_string(), kind, character: planned.assignments.iter().find(|a| a.rel == rel).map_or_else(String::new, |a| a.character.clone()), id: id.to_string(), current: current.current }),
    }

    apply(root, &assignments)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn telling_the_games_skeletons_from_a_packs_own() {
        assert!(is_preset("pleasurehorizons:jenny") && is_preset("pleasurehorizons:male"));
        assert!(!is_preset("mypack:jenny") && !is_preset("pleasurehorizons:dragon"));
        assert!(is_custom("mypack:dragon") && is_custom("pleasurehorizons:dragon"));
        assert!(!is_custom("pleasurehorizons:bia") && !is_custom("dragon") && !is_custom("mypack:") && !is_custom("My Pack:Dragon"));

        /* The list of the game's skeletons is the reference's body types (and the male). */
        let reference = crate::reference::Reference::builtin();

        for body in reference.body_types() {
            assert!(is_preset(&format!("pleasurehorizons:{body}")), "{body} is a body type but not in PRESETS");
        }
    }

    #[test]
    fn one_file_or_all_of_hers_get_the_id() {
        let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_pack");

        if !source.join("data").is_dir() {
            return;
        }

        let copy = std::env::temp_dir().join(format!("pc-skeleton-set-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&copy);
        copy_dir(&source, &copy);

        let plan = plan(&copy, &BTreeMap::new());
        let model = plan.assignments.iter().find(|a| a.kind == Kind::Model && a.character == "amber").unwrap().rel.clone();
        let shown = of_file(&copy, &model).unwrap();

        assert_eq!(shown.character.as_deref(), Some("amber"));
        assert!(shown.others > 0 && shown.known.contains(&"pleasurehorizons:jenny".to_string()));
        assert!(set_file(&copy, &model, "Not An Id", false).is_err());

        /* One file. */
        assert!(set_file(&copy, &model, "mypack:rig", false).unwrap().failed.is_empty());
        assert_eq!(of_file(&copy, &model).unwrap().current.as_deref(), Some("mypack:rig"));
        assert_ne!(of_file(&copy, &plan.assignments.iter().find(|a| a.kind == Kind::Animation && a.character == "amber").unwrap().rel).unwrap().current.as_deref(), Some("mypack:rig"));

        /* All of hers. */
        assert!(set_file(&copy, &model, "mypack:rig", true).unwrap().failed.is_empty());

        for a in plan.assignments.iter().filter(|a| a.character == "amber") {
            assert_eq!(of_file(&copy, &a.rel).unwrap().current.as_deref(), Some("mypack:rig"), "{}", a.rel);
        }

        let _ = std::fs::remove_dir_all(&copy);
    }

    #[test]
    fn a_skeleton_of_the_packs_own_is_kept() {
        let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_pack");

        if !source.join("data").is_dir() {
            return;
        }

        let copy = std::env::temp_dir().join(format!("pc-skeleton-custom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&copy);
        copy_dir(&source, &copy);

        /* Amber gets a rig of her own, written into her model. */
        let first = plan(&copy, &BTreeMap::new());
        let amber: Vec<Assignment> = first.assignments.iter().filter(|a| a.character == "amber" && a.kind == Kind::Model).cloned().collect();

        assert!(!amber.is_empty());

        let own = BTreeMap::from([("amber".to_string(), "mypack:amber_rig".to_string())]);
        let chosen = plan(&copy, &own);

        assert!(chosen.rejected.is_empty());

        let mine: Vec<Assignment> = chosen.assignments.iter().filter(|a| a.character == "amber").cloned().collect();

        assert!(apply(&copy, &mine).unwrap().failed.is_empty());

        /* Planning again with no choice keeps it: her body type does not turn it back into a game skeleton. */
        let again = plan(&copy, &BTreeMap::new());

        assert!(again.assignments.iter().filter(|a| a.character == "amber" && a.kind == Kind::Model).all(|a| a.id == "mypack:amber_rig" && a.current.as_deref() == Some("mypack:amber_rig")));

        let group = again.groups.iter().find(|g| g.id == "mypack:amber_rig").unwrap();

        assert!(!group.preset && group.models.contains(&"amber".to_string()));
        assert_eq!(girl_skeleton(&copy, "amber").as_deref(), Some("mypack:amber_rig"));

        /* A typed id that is not one is set aside. */
        let wrong = plan(&copy, &BTreeMap::from([("amber".to_string(), "Not An Id".to_string())]));

        assert_eq!(wrong.rejected.len(), 1);
        let _ = std::fs::remove_dir_all(&copy);
    }

    #[test]
    fn plans_and_writes_the_ids_of_the_test_pack() {
        let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test_pack");

        if !source.join("data").is_dir() {
            return;
        }

        let copy = std::env::temp_dir().join(format!("pc-skeleton-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&copy);

        copy_dir(&source, &copy);

        let first = plan(&copy, &BTreeMap::new());

        assert!(first.assignments.iter().filter(|a| a.kind == Kind::Model).all(|a| a.rel.contains("/nude/") || a.rel.contains("/dressed/") || a.rel.contains("/male/")));

        assert!(first.unreadable.is_empty(), "{:?}", first.unreadable);
        assert!(first.assignments.iter().any(|a| a.kind == Kind::Model && a.character == "jenny" && a.id == "pleasurehorizons:jenny"));
        assert!(first.assignments.iter().any(|a| a.kind == Kind::Animation && a.rel.ends_with("base.amber.strutanim") && a.id == "pleasurehorizons:jenny"));
        assert!(first.assignments.iter().any(|a| a.kind == Kind::Animation && a.rel.contains("scenes/") && a.rel.ends_with("-2b.strutanim") && a.id == "pleasurehorizons:jenny"));
        assert!(first.assignments.iter().all(|a| a.current.is_none()));

        let written = apply(&copy, &first.assignments).unwrap();

        assert!(written.failed.is_empty(), "{:?}", written.failed);
        assert_eq!(written.written, first.assignments.len());

        /* Planning again finds every id in place, and writing again changes nothing. */
        let second = plan(&copy, &BTreeMap::new());

        assert!(second.assignments.iter().all(|a| a.current.as_deref() == Some(a.id.as_str())));
        assert_eq!(apply(&copy, &second.assignments).unwrap().written, 0);

        /* A choice made in the app wins: amber gets a rig of her own. */
        let split = plan(&copy, &BTreeMap::from([("amber".to_string(), "pleasurehorizons:amber".to_string())]));

        assert!(split.groups.iter().find(|g| g.id == "pleasurehorizons:amber").unwrap().models.contains(&"amber".to_string()));
        assert!(!split.groups.iter().find(|g| g.id == "pleasurehorizons:jenny").unwrap().models.contains(&"amber".to_string()));
        let _ = std::fs::remove_dir_all(&copy);
    }
}
