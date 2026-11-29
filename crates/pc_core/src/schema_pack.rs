//! Schemas for the files that name things of the pack itself: a scene layout (skeleton ids, clip sets, clips), an armour wearer (bones), an armour set and a look. What can be
//! typed in them depends on the pack, so these are made from what is in it: the editor offers the real bone names, skeleton ids and clip names. Offering is all the schema does
//! (the editor does not validate with it); the checks say what is wrong.

use crate::layout::{locate, FileKind, ASSET_SYNC};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// What the pack has that a file may name.
#[derive(Debug, Default)]
pub struct Context {
    pub bones: Vec<String>,
    pub skeletons: Vec<String>,
    pub clips: Vec<String>,
    pub clip_sets: Vec<String>,
    pub wearers: Vec<String>,
    pub sets: Vec<String>,
    pub textures: Vec<String>,
}

fn sorted(set: BTreeSet<String>) -> Vec<String> {
    set.into_iter().collect()
}

/// Reads what the pack has that the file at `rel` may refer to.
pub fn context(root: &Path, rel: &str) -> Context {
    let files = crate::check::walk(root);
    let located = locate(rel);
    let id = located.id.clone().unwrap_or_default();
    let namespace = located.namespace.clone().unwrap_or_else(|| crate::layout::GAME_NAMESPACE.to_string());
    let mut context = Context::default();
    let mut bones = BTreeSet::new();
    let mut skeletons: BTreeSet<String> = BTreeSet::new();
    let mut clips = BTreeSet::new();
    let mut wearers = BTreeSet::new();
    let mut sets = BTreeSet::new();
    let mut textures = BTreeSet::new();

    skeletons.insert(crate::skeleton_ids::MALE_ID.to_string());

    for other in &files {
        let Some((_, rest)) = other.split_once(&format!("/{ASSET_SYNC}/")) else { continue };

        /* Her bones, from her models. */
        if matches!(located.kind, FileKind::ArmourWearer) && crate::paths::is_girl_model(rest.trim_start_matches("strut/")) && other.rsplit('/').next().map(|n| n.trim_end_matches(".strutmodel")) == Some(id.as_str()) {
            if let Some(model) = std::fs::read(root.join(other)).ok().and_then(|b| crate::strut_model::read(&b).ok()) {
                bones.extend(model.group_bones.iter().map(|b| b.name.clone()));
            }
        }

        /* Skeleton ids, from the models that carry one. */
        if other.ends_with(".strutmodel") && crate::paths::is_body_model(rest.trim_start_matches("strut/")) {
            if let Some(model) = std::fs::read(root.join(other)).ok().and_then(|b| crate::strut_model::read(&b).ok()) {
                skeletons.extend(model.skeleton_id);
            }
        }

        if let Some(name) = rest.strip_prefix("strut/armour/wearers/").and_then(|n| n.strip_suffix(".json")) {
            wearers.insert(format!("{namespace}:{name}"));
        }

        if let Some(name) = rest.strip_prefix("strut/armour/sets/").and_then(|n| n.strip_suffix(".json")) {
            sets.insert(format!("{namespace}:{name}"));
        }

        if let Some(name) = rest.strip_prefix("textures/") {
            if name.ends_with(".png") {
                textures.insert(format!("{namespace}:textures/{name}"));
            }
        }

        /* The clips a scene's role folders have. */
        if matches!(located.kind, FileKind::StrutScene) && other.ends_with(".strutanim") && rest.contains(&format!("strut/animations/scenes/{id}/")) {
            if let Some(found) = std::fs::read(root.join(other)).ok().and_then(|b| crate::strut_anim::read(&b).ok()) {
                clips.extend(found.into_iter().map(|c| c.name));
            }
        }
    }

    /* The game's own armour. */
    for game in ["girl", "kobold", "lucy", "mika", "momo"] {
        wearers.insert(format!("{}:{game}", crate::layout::GAME_NAMESPACE));
        sets.insert(format!("{}:{game}", crate::layout::GAME_NAMESPACE));
    }

    textures.insert(format!("{}:textures/armor/armor.png", crate::layout::GAME_NAMESPACE));

    context.bones = sorted(bones);
    context.skeletons = sorted(skeletons);
    context.clips = sorted(clips);
    context.clip_sets = vec![format!("scenes/{id}/host"), format!("scenes/{id}/male")];
    context.wearers = sorted(wearers);
    context.sets = sorted(sets);
    context.textures = sorted(textures);
    context
}

fn clip_schema() -> Value {
    json!({
        "type": "object",
        "description": "One clip of the scene: how long it is, whether it repeats, and what it does.",
        "properties": {
            "length": { "type": "integer", "minimum": 1, "description": "How long the clip is in ticks (20 to a second). It has to match the clip in the animation files." },
            "loop": { "enum": super::check::strutscene::LOOPS, "description": "once: plays through and stops. loop: repeats. hold: plays through and holds the last pose. any: the game chooses." },
            "phase": { "enum": super::check::strutscene::PHASES, "description": "What part of the scene the clip is. The game reads it from the end of the clip's name, so they should agree." },
            "variant": { "type": "integer", "minimum": 1, "description": "Which of several clips of the same phase this is (1 is the first)." },
            "side": { "enum": super::check::strutscene::SIDES, "description": "For a slow clip that has sides: L or R, and the swapped ones. Leave it out when the scene has no sides." }
        },
        "additionalProperties": false
    })
}

/// A scene layout: its roles and its clips.
pub fn strutscene(context: &Context) -> Value {
    let skeleton = json!({ "type": "string", "enum": context.skeletons, "description": "The rig that fills the role: a skeleton id such as pleasurehorizons:jenny." });
    let role = |name: &str, description: &str| {
        json!({
            "type": "object",
            "description": description,
            "properties": {
                "clipSet": { "type": "string", "enum": context.clip_sets.iter().filter(|c| c.ends_with(&format!("/{name}"))).collect::<Vec<_>>(), "description": "The folder of this role's animation files, under strut/animations/." },
                "skeleton": skeleton,
                "compatible": { "type": "array", "items": { "type": "string", "enum": context.skeletons }, "description": "Other skeletons that may fill the role too (their girls play this scene with the host's clips)." },
                "required": { "type": "boolean", "description": "Whether the scene cannot be played without someone in this role." }
            },
            "additionalProperties": false
        })
    };
    let mut clips = serde_json::Map::new();

    for name in &context.clips {
        clips.insert(name.clone(), clip_schema());
    }

    json!({
        "type": "object",
        "description": "A scene's layout: who fills which role, and what each clip of the scene is.",
        "properties": {
            "roles": {
                "type": "object",
                "description": "The roles of the scene.",
                "properties": {
                    "host": role("host", "The girl the scene is about."),
                    "male": role("male", "The male: the player, or the one who plays the part.")
                },
                "additionalProperties": role("host", "Another role of the scene.")
            },
            "clips": { "type": "object", "description": "Every clip of the scene, by name (animation.<scene>.<part>).", "properties": clips, "additionalProperties": clip_schema() }
        },
        "required": ["roles"],
        "additionalProperties": false
    })
}

/// An armour wearer: which bones each slot hides, and how much it damps.
pub fn wearer(context: &Context) -> Value {
    let slot = json!({
        "type": "object",
        "properties": {
            "covers": { "type": "array", "items": { "type": "string", "enum": context.bones }, "description": "Her bones that are not drawn while this armour is worn." },
            "damps": { "type": "object", "additionalProperties": { "type": "number", "minimum": 0, "maximum": 1 }, "description": "How much of a group of soft bones' movement is kept under this armour: 0 holds them still, 1 leaves them free." }
        }
    });

    json!({
        "type": "object",
        "description": "Which armour a character wears and what it hides.",
        "properties": {
            "extends": { "type": "string", "enum": context.wearers, "description": "Another wearer to start from; what this file lists replaces what that one has for the same slot." },
            "slots": { "type": "object", "properties": { "head": slot, "chest": slot, "legs": slot, "feet": slot }, "additionalProperties": false }
        },
        "additionalProperties": true
    })
}

/// An armour set: the texture the armour is painted on.
pub fn armour_set(context: &Context) -> Value {
    json!({
        "type": "object",
        "description": "The armour texture and where its pieces are on it.",
        "properties": {
            "extends": { "type": "string", "enum": context.sets, "description": "Another set to start from." },
            "texture": { "type": "string", "enum": context.textures, "description": "The texture the armour is painted on." },
            "texture_size": { "type": "array", "items": { "type": "integer" }, "minItems": 2, "maxItems": 2, "description": "The texture's width and height in pixels." },
            "column": { "type": "array", "items": { "type": "integer" }, "minItems": 2, "maxItems": 2, "description": "The width of one material's column of the texture, and where the first begins." }
        },
        "additionalProperties": true
    })
}

pub fn armour_look() -> Value {
    json!({
        "type": "object",
        "description": "Which materials look which way: the column of the armour texture a material uses.",
        "properties": {
            "match": { "type": "object", "description": "What the look is for.", "properties": { "materials": { "type": "array", "items": { "type": "string" }, "description": "Armour material ids, such as minecraft:diamond." } } },
            "column": { "type": "integer", "minimum": 0, "description": "Which column of the texture the material uses (0 is the first)." },
            "tint": { "type": "string", "description": "dye: the item's own dye colour tints it (leather)." },
            "undyed": { "type": "string", "description": "The colour of the armour when it has no dye, such as #A06540." }
        },
        "additionalProperties": true
    })
}
