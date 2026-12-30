//! Skeletons and their parts: `data/<ns>/skeletons/<id>.json`, a rig that generated girls are made on, and `data/<ns>/skeleton_parts/<skeleton>/<slot>/<part>.json`, one hair
//! style, pair of eyes or piece of clothing made for it. These are the game's own checks, so a pack that passes them here loads in the game.

use super::values::{is_identifier, unknown_key};
use super::PackFacts;
use crate::diagnostics::Sink;
use crate::json_ast::{Node, Value};
use crate::layout::{ASSET_SYNC, GAME_NAMESPACE};
use crate::reference::{Reference, SkeletonRef};
use std::collections::BTreeSet;

/// The slots that hold clothing unless the skeleton says otherwise (`"clothing": false`).
pub const CLOTHING_NAMES: [&str; 7] = ["underwear", "bottom", "top", "shoes", "headwear", "facewear", "accessory"];

const SKELETON_KEYS: [&str; 10] = ["model", "base_layers", "base_variants", "base_colours", "sex", "hitbox_height", "body", "body_bones", "slots", "colours"];
const SLOT_KEYS: [&str; 5] = ["id", "empty_chance", "default", "clothing", "tab"];
const COLOUR_KEYS: [&str; 5] = ["id", "main", "highlight", "accent", "weight"];
const PART_KEYS: [&str; 12] = ["model", "layers", "variants", "abilities", "tags", "weight", "fits", "needs", "conflicts", "fitted", "occupies", "hides"];
const FITTED_KEYS: [&str; 3] = ["when", "model", "layers"];
const HIDES_KEYS: [&str; 2] = ["slots", "bones"];
const ABILITY_KEYS: [&str; 5] = ["colours", "follows_expressions", "generated", "customisable", "kept_on"];
const LAYER_KEYS: [&str; 4] = ["main", "highlight", "accent", "detail"];
const VARIANT_KEYS: [&str; 3] = ["id", "weight", "layers"];

/// The body numbers that already size her (her whole body, her chest), so bones listed for them are sized twice.
const SIZED_ALREADY: [&str; 2] = ["height", "breasts"];

// =================================================================
// What a skeleton has
// =================================================================

/// What a part file is checked against, read from a skeleton file of the pack. A file that is not an object gives an empty skeleton.
pub fn facts_of(root: &Node) -> SkeletonRef {
    let mut skeleton = SkeletonRef::default();

    for slot in root.get("slots").and_then(|m| m.value.as_array()).unwrap_or(&[]) {
        let Some(id) = slot.get("id").and_then(|m| m.value.as_str()) else { continue };
        let clothing = match slot.get("clothing").map(|m| &m.value.value) {
            Some(Value::Bool(clothing)) => *clothing,
            _ => CLOTHING_NAMES.contains(&id),
        };

        skeleton.slots.push(id.to_string());

        if clothing {
            skeleton.clothing.insert(id.to_string());
        }
    }

    skeleton.colours = keys(root.get("colours").map(|m| &m.value));
    skeleton.body = keys(root.get("body").map(|m| &m.value));
    skeleton.model = root.get("model").and_then(|m| m.value.as_str()).is_some();
    skeleton
}

fn keys(node: Option<&Node>) -> Vec<String> {
    node.and_then(Node::as_object).unwrap_or(&[]).iter().map(|m| m.key.clone()).collect()
}

/// The skeleton a part folder names: one of the file's own namespace if there is one, else the game's, as the game finds it. Returns its full id too.
pub fn skeleton_of<'a>(namespace: &str, name: &str, reference: &'a Reference, facts: &'a PackFacts) -> Option<(String, &'a SkeletonRef)> {
    [format!("{namespace}:{name}"), format!("{GAME_NAMESPACE}:{name}")].into_iter().find_map(|id| {
        let found = facts.skeletons.get(&id).or_else(|| reference.skeletons.get(&id))?;

        Some((id, found))
    })
}

// =================================================================
// A skeleton file
// =================================================================

pub fn check_skeleton(sink: &mut Sink, root: &Node, facts: &PackFacts) {
    let Some(members) = root.as_object() else {
        sink.error("wrong-type", format!("A skeleton file must be an object ({{ ... }}), not {}.", root.describe()), root.start, root.end);
        return;
    };

    let mut tinted = false;

    for member in members {
        let node = &member.value;

        match member.key.as_str() {
            "model" => asset(sink, node, "model", "strutmodel", facts),
            "base_layers" => tinted |= layers(sink, node, "base_layers", facts),
            "base_variants" => tinted |= variants(sink, node, "base_variants", facts),
            "base_colours" | "sex" => {
                if node.as_str().is_none() {
                    sink.error("wrong-type", format!("\"{}\" must be text.", member.key), node.start, node.end);
                } else if member.key == "sex" && !matches!(node.as_str(), Some("female" | "male")) {
                    sink.error("unknown-id", "\"sex\" is \"female\" or \"male\".", node.start, node.end);
                }
            }
            "hitbox_height" => number(sink, node, "hitbox_height", 0.3, 5.0),
            "body" => {
                for (name, range_node) in object_members(sink, node, "body", "a range for each body number, such as { \"height\": [0.95, 1.05] }") {
                    range(sink, range_node, &format!("body.{name}"));
                }
            }
            "body_bones" => body_bones(sink, root, node),
            "slots" => slots(sink, node),
            "colours" => colours(sink, node),
            _ => unknown_key(sink, member, SKELETON_KEYS, "a skeleton"),
        }
    }

    let has = |key: &str| root.get(key);

    if let (Some(_), Some(variants)) = (has("base_layers"), has("base_variants")) {
        sink.error("layers-and-variants", "Give the base either base_layers or base_variants, not both.", variants.key_start, variants.key_end);
    }

    let groups = keys(has("colours").map(|m| &m.value));

    match has("base_colours") {
        Some(member) => {
            if let Some(group) = member.value.as_str() {
                if !groups.iter().any(|g| g == group) {
                    sink.error("unknown-colour-group", format!("The base takes the colour group \"{group}\", which is not in colours. The groups are: {}.", list(&groups)), member.value.start, member.value.end);
                }
            }
        }
        None if tinted => {
            let at = has("base_layers").or_else(|| has("base_variants")).map(|m| (m.key_start, m.key_end)).unwrap_or((root.start, root.start));

            sink.error("no-colour-group", "The base has tinted layers (main, highlight or accent), so name the colour group they take, for example \"base_colours\": \"skin\".", at.0, at.1);
        }
        None => {}
    }

    if has("model").is_none() {
        if let Some(textures) = has("base_layers").or_else(|| has("base_variants")) {
            sink.warn("textures-without-model", "The base has textures but no model, so they are never drawn.", textures.key_start, textures.key_end);
        }
    }
}

fn body_bones(sink: &mut Sink, root: &Node, node: &Node) {
    let numbers = keys(root.get("body").map(|m| &m.value));

    for (name, bones) in object_members(sink, node, "body_bones", "a list of bones for each body number, such as { \"butt\": [\"booty\"] }") {
        let member = node.as_object().and_then(|m| m.iter().find(|m| m.key == name));
        let (start, end) = member.map(|m| (m.key_start, m.key_end)).unwrap_or((bones.start, bones.end));

        if !numbers.iter().any(|n| n == name) {
            sink.warn("unknown-body-number", format!("\"{name}\" is not a body number, so its bones are never sized. The numbers are: {}.", list(&numbers)), start, end);
        }

        if SIZED_ALREADY.contains(&name) {
            sink.warn("sized-twice", format!("\"{name}\" sizes her already (height her whole body, breasts her chest), so these bones are sized twice."), start, end);
        }

        strings(sink, bones, &format!("body_bones.{name}"));

        for bone in bones.as_array().unwrap_or(&[]) {
            if bone.as_str().is_some_and(|b| b.trim().is_empty()) {
                sink.error("empty-name", "A bone name must not be empty.", bone.start, bone.end);
            }
        }
    }
}

fn slots(sink: &mut Sink, node: &Node) {
    let Some(items) = node.as_array() else {
        sink.error("wrong-type", "\"slots\" must be a list of slots, such as [{ \"id\": \"hair\" }].", node.start, node.end);
        return;
    };

    let mut seen = BTreeSet::new();

    for slot in items {
        let Some(members) = slot.as_object() else {
            sink.error("wrong-type", format!("A slot must be an object such as {{ \"id\": \"hair\" }}, not {}.", slot.describe()), slot.start, slot.end);
            continue;
        };

        match slot.get("id") {
            None => sink.error("missing-field", "A slot needs an \"id\": its name, which is also the folder its parts go in.", slot.start, slot.start + 1),
            Some(id) => match id.value.as_str() {
                Some(name) if !is_name(name) => sink.error("bad-name", format!("\"{name}\" is not a slot name: use lower case letters, digits and _."), id.value.start, id.value.end),
                Some(name) if !seen.insert(name.to_string()) => sink.error("duplicate-id", format!("The slot \"{name}\" is listed twice."), id.value.start, id.value.end),
                Some(_) => {}
                None => sink.error("wrong-type", "A slot's \"id\" must be text.", id.value.start, id.value.end),
            },
        }

        for member in members {
            match member.key.as_str() {
                "id" => {}
                "empty_chance" => number(sink, &member.value, "empty_chance", 0.0, 1.0),
                "default" => id(sink, &member.value, "default"),
                "clothing" => boolean(sink, &member.value, "clothing"),
                "tab" => match member.value.as_str() {
                    Some(tab) if is_name(tab) => {}
                    Some(tab) => sink.error("bad-name", format!("\"{tab}\" is not a tab name: use lower case letters, digits and _."), member.value.start, member.value.end),
                    None => sink.error("wrong-type", "\"tab\" must be text: slots with the same tab share it on the customise screen.", member.value.start, member.value.end),
                },
                _ => unknown_key(sink, member, SLOT_KEYS, "a slot"),
            }
        }
    }
}

fn colours(sink: &mut Sink, node: &Node) {
    for (group, sets) in object_members(sink, node, "colours", "a list of colour sets for each group, such as { \"hair\": [{ \"id\": \"black\", \"main\": \"#1E1A1F\" }] }") {
        let Some(items) = sets.as_array() else {
            sink.error("wrong-type", format!("The colour group \"{group}\" must be a list of colour sets."), sets.start, sets.end);
            continue;
        };

        if items.is_empty() {
            sink.error("empty-group", format!("The colour group \"{group}\" has no sets."), sets.start, sets.end);
        }

        let mut seen = BTreeSet::new();

        for set in items {
            let Some(members) = set.as_object() else {
                sink.error("wrong-type", format!("A colour set must be an object such as {{ \"id\": \"black\", \"main\": \"#1E1A1F\" }}, not {}.", set.describe()), set.start, set.end);
                continue;
            };

            for required in ["id", "main"] {
                if set.get(required).is_none() {
                    sink.error("missing-field", format!("A colour set needs \"{required}\"."), set.start, set.start + 1);
                }
            }

            for member in members {
                match member.key.as_str() {
                    "id" => match member.value.as_str() {
                        Some(id) if !seen.insert(id.to_string()) => sink.error("duplicate-id", format!("The id \"{id}\" is used twice in \"{group}\"."), member.value.start, member.value.end),
                        Some(_) => {}
                        None => sink.error("wrong-type", "A colour set's \"id\" must be text.", member.value.start, member.value.end),
                    },
                    "main" | "highlight" | "accent" => colour(sink, &member.value),
                    "weight" => weight(sink, &member.value),
                    _ => unknown_key(sink, member, COLOUR_KEYS, "a colour set"),
                }
            }
        }
    }
}

// =================================================================
// A part file
// =================================================================

pub fn check_part(sink: &mut Sink, root: &Node, rel: &str, reference: &Reference, facts: &PackFacts) {
    let Some(members) = root.as_object() else {
        sink.error("wrong-type", format!("A part file must be an object ({{ ... }}), not {}.", root.describe()), root.start, root.end);
        return;
    };

    /* data/<ns>/skeleton_parts/<skeleton>/<slot>/<part>.json */
    let path: Vec<&str> = rel.split('/').collect();
    let skeleton = if path.len() == 6 {
        let found = skeleton_of(path[1], path[3], reference, facts);

        if found.is_none() {
            sink.error("unknown-skeleton", format!("There is no skeleton \"{}\" in {} or {GAME_NAMESPACE}, so the game skips this part. Add data/{}/skeletons/{}.json, or move the part to a skeleton's folder.", path[3], path[1], path[1], path[3]), root.start, root.start + 1);
        }

        found
    } else {
        sink.error("part-folder", "A part file goes in skeleton_parts/<skeleton>/<slot>/<part>.json, so the game skips this one.", root.start, root.start + 1);
        None
    };

    let slot = path.get(4).copied().unwrap_or_default();

    if let Some((id, found)) = &skeleton {
        if !found.slots.iter().any(|s| s == slot) {
            sink.error("unknown-slot", format!("The skeleton {id} has no slot \"{slot}\". Its slots are: {}.", list(&found.slots)), root.start, root.start + 1);
        }
    }

    let mut tinted = false;

    for member in members {
        let node = &member.value;

        match member.key.as_str() {
            "model" => asset(sink, node, "model", "strutmodel", facts),
            "layers" => tinted |= layers(sink, node, "layers", facts),
            "variants" => tinted |= variants(sink, node, "variants", facts),
            "abilities" => abilities(sink, node),
            "tags" => strings(sink, node, "tags"),
            "needs" | "conflicts" => rules(sink, node, &member.key, slot, skeleton.as_ref().map(|(id, found)| (id.as_str(), *found))),
            "fitted" => tinted |= fitted(sink, node, slot, skeleton.as_ref().map(|(id, found)| (id.as_str(), *found)), facts),
            "occupies" => slot_list(sink, node, "occupies", slot, skeleton.as_ref().map(|(id, found)| (id.as_str(), *found))),
            "hides" => hides(sink, node, slot, skeleton.as_ref().map(|(id, found)| (id.as_str(), *found))),
            "weight" => weight(sink, node),
            "fits" => {
                for (name, range_node) in object_members(sink, node, "fits", "a range for each body number it is made for, such as { \"breasts\": [1.0, 1.3] }") {
                    range(sink, range_node, &format!("fits.{name}"));

                    if let Some((id, found)) = &skeleton {
                        if !found.body.iter().any(|n| n == name) {
                            sink.warn("unknown-body-number", format!("The skeleton {id} rolls no body number \"{name}\", so every girl counts as 1 for it."), range_node.start, range_node.end);
                        }
                    }
                }
            }
            _ => unknown_key(sink, member, PART_KEYS, "a part"),
        }
    }

    if root.get("model").is_none() && root.get("fitted").is_none() {
        sink.error("missing-field", "A part needs a \"model\": the .strutmodel made on the skeleton that holds only this part (or \"fitted\" models for the parts it is drawn over).", root.start, root.start + 1);
    }

    match (root.get("layers"), root.get("variants")) {
        (Some(_), Some(variants)) => sink.error("layers-and-variants", "Give a part either layers or variants, not both.", variants.key_start, variants.key_end),
        (None, None) => sink.error("no-textures", "Give the part its textures, in \"layers\" or \"variants\".", root.start, root.start + 1),
        _ => {}
    }

    let abilities = root.get("abilities").map(|m| &m.value);
    let ability = |key: &str| abilities.and_then(|a| a.get(key));
    let flag = |key: &str, default: bool| match ability(key).map(|m| &m.value.value) {
        Some(Value::Bool(value)) => *value,
        _ => default,
    };

    match ability("colours") {
        Some(member) => {
            if let (Some(group), Some((id, found))) = (member.value.as_str(), &skeleton) {
                if !found.colours.iter().any(|g| g == group) {
                    sink.error("unknown-colour-group", format!("The skeleton {id} has no colour group \"{group}\". Its groups are: {}.", list(&found.colours)), member.value.start, member.value.end);
                }
            }
        }
        None if tinted => {
            let at = root.get("layers").or_else(|| root.get("variants")).map(|m| (m.key_start, m.key_end)).unwrap_or((root.start, root.start));

            sink.error("no-colour-group", "The part has tinted layers (main, highlight or accent), so name the colour group they take, for example \"abilities\": { \"colours\": \"hair\" }.", at.0, at.1);
        }
        None => {}
    }

    if !flag("generated", true) && !flag("customisable", true) {
        let at = abilities.map(|a| (a.start, a.end)).unwrap_or((root.start, root.start));

        sink.warn("never-given", "The part can neither be rolled nor picked on the customise screen, so no girl will ever have it.", at.0, at.1);
    }

    if let (Some(member), Some((_, found))) = (ability("kept_on"), &skeleton) {
        if flag("kept_on", false) && found.slots.iter().any(|s| s == slot) && !found.clothing.contains(slot) {
            sink.warn("kept-on-not-clothing", format!("\"{slot}\" is not a clothing slot, so nothing in it comes off when she is stripped and \"kept_on\" does nothing."), member.key_start, member.key_end);
        }
    }
}

/// A list of rules: a tag (`long`), a slot and a tag (`breasts:shape_3`) or a slot and anything (`headwear:*`).
fn rules(sink: &mut Sink, node: &Node, what: &str, own_slot: &str, skeleton: Option<(&str, &SkeletonRef)>) {
    let Some(items) = node.as_array() else {
        sink.error("wrong-type", format!("\"{what}\" must be a list of rules, such as [\"long\", \"breasts:shape_3\", \"headwear:*\"]."), node.start, node.end);
        return;
    };

    for item in items {
        let Some(text) = item.as_str() else {
            sink.error("wrong-type", "A rule is text: a tag (long), a slot and a tag (breasts:shape_3) or a slot and * (headwear:*).", item.start, item.end);
            continue;
        };

        let (slot, tag) = match text.split_once(':') {
            Some((slot, tag)) => (Some(slot), tag),
            None => (None, text),
        };

        if tag.is_empty() || (tag != "*" && tag.contains(':')) || slot.is_some_and(|s| !is_name(s)) {
            sink.error("bad-rule", format!("\"{text}\" is not a rule. Write a tag (long), a slot and a tag (breasts:shape_3) or a slot and * (headwear:*)."), item.start, item.end);
            continue;
        }

        if slot.is_none() && tag == "*" {
            sink.error("bad-rule", "\"*\" alone means any part at all. Name the slot: headwear:*.", item.start, item.end);
            continue;
        }

        if let (Some(slot), Some((id, found))) = (slot, skeleton) {
            if !found.slots.iter().any(|s| s == slot) {
                sink.warn("unknown-slot", format!("\"{text}\" names the slot \"{slot}\", which {id} does not have, so it never matches."), item.start, item.end);
            } else if slot == own_slot {
                sink.warn("own-slot", format!("\"{text}\" looks in the part's own slot, where the part itself is the only one."), item.start, item.end);
            }
        }
    }
}

/// Models made to fit over her other parts: `[{ "when": ["breasts:shape_3"], "model": "..." }]`. Returns whether any has tinted layers of its own.
fn fitted(sink: &mut Sink, node: &Node, own_slot: &str, skeleton: Option<(&str, &SkeletonRef)>, facts: &PackFacts) -> bool {
    let Some(items) = node.as_array() else {
        sink.error("wrong-type", "\"fitted\" must be a list, such as [{ \"when\": [\"breasts:shape_3\"], \"model\": \"...\" }].", node.start, node.end);
        return false;
    };

    let mut tinted = false;

    for item in items {
        let Some(members) = item.as_object() else {
            sink.error("wrong-type", format!("A fitted model must be an object with \"when\" and \"model\", not {}.", item.describe()), item.start, item.end);
            continue;
        };

        for required in ["when", "model"] {
            if item.get(required).is_none() {
                sink.error("missing-field", format!("A fitted model needs \"{required}\"."), item.start, item.start + 1);
            }
        }

        for member in members {
            match member.key.as_str() {
                "when" => {
                    if member.value.as_array().is_some_and(<[Node]>::is_empty) {
                        sink.error("no-rules", "A fitted model needs at least one rule, or it is the part's own model.", member.value.start, member.value.end);
                    }

                    rules(sink, &member.value, "when", own_slot, skeleton);
                }
                "model" => asset(sink, &member.value, "model", "strutmodel", facts),
                "layers" => tinted |= layers(sink, &member.value, "layers", facts),
                _ => unknown_key(sink, member, FITTED_KEYS, "a fitted model"),
            }
        }
    }

    tinted
}

/// A list of the skeleton's slots other than the part's own.
fn slot_list(sink: &mut Sink, node: &Node, what: &str, own_slot: &str, skeleton: Option<(&str, &SkeletonRef)>) {
    strings(sink, node, what);

    for item in node.as_array().unwrap_or(&[]) {
        let Some(slot) = item.as_str() else { continue };

        if slot == own_slot {
            match what {
                "occupies" => sink.warn("own-slot", format!("A part always fills its own slot; \"{slot}\" need not be listed."), item.start, item.end),
                _ => sink.error("own-slot", "A part cannot hide its own slot.", item.start, item.end),
            }
        } else if let Some((id, found)) = skeleton {
            if !found.slots.iter().any(|s| s == slot) {
                sink.error("unknown-slot", format!("The skeleton {id} has no slot \"{slot}\". Its slots are: {}.", list(&found.slots)), item.start, item.end);
            }
        }
    }
}

/// What a part hides while it is on: `{ "slots": ["hair"], "bones": ["nippleL"] }`.
fn hides(sink: &mut Sink, node: &Node, own_slot: &str, skeleton: Option<(&str, &SkeletonRef)>) {
    let Some(members) = node.as_object() else {
        sink.error("wrong-type", "\"hides\" must be an object, such as { \"slots\": [\"hair\"], \"bones\": [\"nippleL\"] }.", node.start, node.end);
        return;
    };

    for member in members {
        match member.key.as_str() {
            "slots" => slot_list(sink, &member.value, "hides", own_slot, skeleton),
            "bones" => {
                strings(sink, &member.value, "bones");

                for bone in member.value.as_array().unwrap_or(&[]) {
                    if bone.as_str().is_some_and(|b| b.trim().is_empty()) {
                        sink.error("empty-name", "A bone name must not be empty.", bone.start, bone.end);
                    }
                }
            }
            _ => unknown_key(sink, member, HIDES_KEYS, "what a part hides"),
        }
    }
}

fn abilities(sink: &mut Sink, node: &Node) {
    let Some(members) = node.as_object() else {
        sink.error("wrong-type", "\"abilities\" must be an object, such as { \"colours\": \"hair\" }.", node.start, node.end);
        return;
    };

    for member in members {
        match member.key.as_str() {
            "colours" => {
                if member.value.as_str().is_none() {
                    sink.error("wrong-type", "\"colours\" must be the name of one of the skeleton's colour groups, such as \"hair\".", member.value.start, member.value.end);
                }
            }
            "follows_expressions" | "generated" | "customisable" | "kept_on" => boolean(sink, &member.value, &member.key),
            _ => unknown_key(sink, member, ABILITY_KEYS, "a part's abilities"),
        }
    }
}

// =================================================================
// Pieces both share
// =================================================================

/// A set of layers. Returns whether any is tinted (and so needs a colour group).
fn layers(sink: &mut Sink, node: &Node, what: &str, facts: &PackFacts) -> bool {
    let Some(members) = node.as_object() else {
        sink.error("wrong-type", format!("\"{what}\" must be an object of textures, such as {{ \"main\": \"mypack:textures/hair/long_main.png\" }}."), node.start, node.end);
        return false;
    };

    if members.is_empty() {
        sink.error("no-textures", "Give at least one layer: main, highlight, accent or detail.", node.start, node.end);
    }

    let mut tinted = false;

    for member in members {
        if LAYER_KEYS.contains(&member.key.as_str()) {
            asset(sink, &member.value, &member.key, "png", facts);
            tinted |= member.key != "detail";
        } else {
            unknown_key(sink, member, LAYER_KEYS, "a set of layers");
        }
    }

    tinted
}

/// A list of named texture sets. Returns whether any of them is tinted.
fn variants(sink: &mut Sink, node: &Node, what: &str, facts: &PackFacts) -> bool {
    let Some(items) = node.as_array() else {
        sink.error("wrong-type", format!("\"{what}\" must be a list, such as [{{ \"id\": \"round\", \"layers\": {{ \"detail\": \"...\" }} }}]."), node.start, node.end);
        return false;
    };

    let mut seen = BTreeSet::new();
    let mut tinted = false;

    for variant in items {
        let Some(members) = variant.as_object() else {
            sink.error("wrong-type", format!("A variant must be an object with an id and layers, not {}.", variant.describe()), variant.start, variant.end);
            continue;
        };

        for required in ["id", "layers"] {
            if variant.get(required).is_none() {
                sink.error("missing-field", format!("A variant needs \"{required}\"."), variant.start, variant.start + 1);
            }
        }

        for member in members {
            match member.key.as_str() {
                "id" => match member.value.as_str() {
                    Some(id) if !seen.insert(id.to_string()) => sink.error("duplicate-id", format!("The variant \"{id}\" is listed twice."), member.value.start, member.value.end),
                    Some(_) => {}
                    None => sink.error("wrong-type", "A variant's \"id\" must be text.", member.value.start, member.value.end),
                },
                "weight" => weight(sink, &member.value),
                "layers" => tinted |= layers(sink, &member.value, "layers", facts),
                _ => unknown_key(sink, member, VARIANT_KEYS, "a variant"),
            }
        }
    }

    tinted
}

/// An asset id (`mypack:textures/hair/long.png`). One in the pack's own namespace that the pack does not have is a warning: the game may have it, or another pack.
fn asset(sink: &mut Sink, node: &Node, what: &str, ending: &str, facts: &PackFacts) {
    let Some(text) = node.as_str() else {
        sink.error("wrong-type", format!("\"{what}\" must be an id such as \"mypack:{}\".", if ending == "png" { "textures/hair/long.png" } else { "strut/models/hair/long.strutmodel" }), node.start, node.end);
        return;
    };

    if !is_identifier(text) {
        sink.error("bad-id", format!("\"{text}\" is not an id: use lower case letters, digits, _, -, . and /, with the namespace before a colon."), node.start, node.end);
        return;
    }

    let (namespace, path) = text.split_once(':').unwrap_or(("minecraft", text));

    if !path.ends_with(&format!(".{ending}")) {
        sink.warn("wrong-ending", format!("\"{text}\" should be a .{ending} file, with the ending written out."), node.start, node.end);
        return;
    }

    if namespace != GAME_NAMESPACE && !facts.mod_mode && !facts.files.contains(&format!("data/{namespace}/{ASSET_SYNC}/{path}")) {
        sink.warn("missing-asset", format!("The pack has no file data/{namespace}/{ASSET_SYNC}/{path}. That is fine if another pack has it."), node.start, node.end);
    }
}

fn id(sink: &mut Sink, node: &Node, what: &str) {
    match node.as_str() {
        Some(text) if is_identifier(text) => {}
        Some(text) => sink.error("bad-id", format!("\"{text}\" is not an id."), node.start, node.end),
        None => sink.error("wrong-type", format!("\"{what}\" must be an id, such as \"mypack:long_straight\"."), node.start, node.end),
    }
}

fn range(sink: &mut Sink, node: &Node, what: &str) {
    let numbers: Option<Vec<f64>> = node.as_array().map(|items| items.iter().filter_map(Node::as_f64).collect());

    match numbers.as_deref() {
        Some([min, max]) if node.as_array().map(<[Node]>::len) == Some(2) => {
            if min > max {
                sink.error_with_fix("range-order", format!("The first number of a range is its smallest: write [{max}, {min}]."), node.start, node.end, "Swap them", format!("[{max}, {min}]"));
            } else if *min < 0.1 || *max > 5.0 {
                sink.error("out-of-range", format!("\"{what}\" must stay between 0.1 and 5."), node.start, node.end);
            }
        }
        _ => sink.error("wrong-type", format!("\"{what}\" is a range: two numbers, [min, max], for example [0.9, 1.1]."), node.start, node.end),
    }
}

fn number(sink: &mut Sink, node: &Node, what: &str, min: f64, max: f64) {
    match node.as_f64() {
        Some(value) if !(min..=max).contains(&value) => sink.error("out-of-range", format!("\"{what}\" must be from {min} to {max}."), node.start, node.end),
        Some(_) => {}
        None => sink.error("wrong-type", format!("\"{what}\" must be a number from {min} to {max}."), node.start, node.end),
    }
}

fn weight(sink: &mut Sink, node: &Node) {
    match node.value {
        Value::Number { value, integer: true } if (1.0..=10000.0).contains(&value) => {}
        _ => sink.error("wrong-type", "\"weight\" must be a whole number from 1 to 10000: twice the weight, twice as likely.", node.start, node.end),
    }
}

fn boolean(sink: &mut Sink, node: &Node, what: &str) {
    if !matches!(node.value, Value::Bool(_)) {
        sink.error("wrong-type", format!("\"{what}\" must be true or false."), node.start, node.end);
    }
}

fn colour(sink: &mut Sink, node: &Node) {
    let ok = node.as_str().is_some_and(|text| {
        let hex = text.strip_prefix('#').unwrap_or(text);

        hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())
    });

    if !ok {
        sink.error("bad-colour", "A colour is written as #RRGGBB, for example #FFAA00.", node.start, node.end);
    }
}

fn strings(sink: &mut Sink, node: &Node, what: &str) {
    let ok = node.as_array().is_some_and(|items| items.iter().all(|item| item.as_str().is_some()));

    if !ok {
        sink.error("wrong-type", format!("\"{what}\" must be a list of text, such as [\"long\"]."), node.start, node.end);
    }
}

/// The members of an object as (name, value), or nothing after saying it must be one.
fn object_members<'a>(sink: &mut Sink, node: &'a Node, what: &str, example: &str) -> Vec<(&'a str, &'a Node)> {
    match node.as_object() {
        Some(members) => members.iter().map(|m| (m.key.as_str(), &m.value)).collect(),
        None => {
            sink.error("wrong-type", format!("\"{what}\" must be an object: {example}."), node.start, node.end);
            Vec::new()
        }
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn list(items: &[String]) -> String {
    if items.is_empty() { "none".to_string() } else { items.join(", ") }
}

#[cfg(test)]
mod tests {
    use crate::check::{check_text, collect_facts, PackFacts};
    use crate::reference::Reference;

    const JENNY_HAIR: &str = "data/mypack/skeleton_parts/jenny/hair/long.json";

    fn codes(rel: &str, text: &str, facts: &PackFacts) -> Vec<String> {
        check_text(rel, text, &Reference::builtin(), facts).into_iter().map(|d| d.code).collect()
    }

    #[test]
    fn a_part_for_jenny_passes() {
        let text = r#"{ "model": "pleasurehorizons:strut/models/hair/long.strutmodel", "layers": { "main": "pleasurehorizons:textures/hair/long.png" }, "abilities": { "colours": "hair" } }"#;

        assert!(codes(JENNY_HAIR, text, &PackFacts::default()).is_empty());
    }

    #[test]
    fn a_part_checks_its_slot_group_and_textures_against_the_skeleton() {
        let facts = PackFacts::default();

        assert!(codes("data/mypack/skeleton_parts/jenny/wings/a.json", r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" } }"#, &facts).contains(&"unknown-slot".to_string()));
        assert!(codes(JENNY_HAIR, r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "main": "pleasurehorizons:a.png" } }"#, &facts).contains(&"no-colour-group".to_string()));
        assert!(codes(JENNY_HAIR, r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "main": "pleasurehorizons:a.png" }, "abilities": { "colours": "fur" } }"#, &facts).contains(&"unknown-colour-group".to_string()));
        assert!(codes(JENNY_HAIR, r#"{ "model": "pleasurehorizons:a.strutmodel" }"#, &facts).contains(&"no-textures".to_string()));
        assert!(codes(JENNY_HAIR, r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" }, "variants": [] }"#, &facts).contains(&"layers-and-variants".to_string()));
        assert!(codes(JENNY_HAIR, r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" }, "abilities": { "generated": false, "customisable": false } }"#, &facts).contains(&"never-given".to_string()));
        assert!(codes(JENNY_HAIR, r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" }, "abilities": { "kept_on": true } }"#, &facts).contains(&"kept-on-not-clothing".to_string()));
        assert!(codes("data/mypack/skeleton_parts/jenny/accessory/necklace.json", r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" }, "abilities": { "kept_on": true } }"#, &facts).is_empty());
        assert!(codes("data/mypack/skeleton_parts/fox/hair/a.json", r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" } }"#, &facts).contains(&"unknown-skeleton".to_string()));
        assert!(codes("data/mypack/skeleton_parts/jenny/a.json", r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "detail": "pleasurehorizons:a.png" } }"#, &facts).contains(&"part-folder".to_string()));
    }

    #[test]
    fn a_part_checks_its_rules_fitted_models_and_what_it_hides() {
        let facts = PackFacts::default();
        let top = "data/mypack/skeleton_parts/jenny/top/crop.json";
        let detail = r#""layers": { "detail": "pleasurehorizons:a.png" }"#;

        assert!(codes(top, &format!(r#"{{ "fitted": [{{ "when": ["breasts:shape_3"], "model": "pleasurehorizons:big.strutmodel" }}], {detail}, "needs": ["long"], "conflicts": ["headwear:*"], "occupies": ["bottom"], "hides": {{ "slots": ["hair"], "bones": ["nippleL"] }} }}"#), &facts).is_empty());
        assert!(codes(top, &format!(r#"{{ "model": "pleasurehorizons:a.strutmodel", {detail}, "needs": ["*"] }}"#), &facts).contains(&"bad-rule".to_string()));
        assert!(codes(top, &format!(r#"{{ "model": "pleasurehorizons:a.strutmodel", {detail}, "needs": ["wings:big"] }}"#), &facts).contains(&"unknown-slot".to_string()));
        assert!(codes(top, &format!(r#"{{ "model": "pleasurehorizons:a.strutmodel", {detail}, "fitted": [{{ "when": [], "model": "pleasurehorizons:b.strutmodel" }}] }}"#), &facts).contains(&"no-rules".to_string()));
        assert!(codes(top, &format!(r#"{{ "model": "pleasurehorizons:a.strutmodel", {detail}, "occupies": ["cape"] }}"#), &facts).contains(&"unknown-slot".to_string()));
        assert!(codes(top, &format!(r#"{{ "model": "pleasurehorizons:a.strutmodel", {detail}, "hides": {{ "slots": ["top"] }} }}"#), &facts).contains(&"own-slot".to_string()));
    }

    #[test]
    fn a_skeleton_checks_its_slots_colours_and_base() {
        let facts = PackFacts::default();
        let rel = "data/mypack/skeletons/fox.json";

        assert!(codes(rel, r#"{ "slots": [{ "id": "hair" }, { "id": "hair" }] }"#, &facts).contains(&"duplicate-id".to_string()));
        assert!(codes(rel, r#"{ "slots": [{ "id": "Hair" }] }"#, &facts).contains(&"bad-name".to_string()));
        assert!(codes(rel, r##"{ "colours": { "hair": [{ "id": "red", "main": "red" }] } }"##, &facts).contains(&"bad-colour".to_string()));
        assert!(codes(rel, r#"{ "colours": { "hair": [] } }"#, &facts).contains(&"empty-group".to_string()));
        assert!(codes(rel, r#"{ "base_colours": "skin" }"#, &facts).contains(&"unknown-colour-group".to_string()));
        assert!(codes(rel, r#"{ "model": "mypack:a.strutmodel", "base_layers": { "main": "mypack:a.png" } }"#, &facts).contains(&"no-colour-group".to_string()));
        assert!(codes(rel, r#"{ "body": { "hips": [1.2, 0.8] } }"#, &facts).contains(&"range-order".to_string()));
        assert!(codes(rel, r#"{ "body": { "butt": [0.8, 1.2] }, "body_bones": { "hips": ["hip"] } }"#, &facts).contains(&"unknown-body-number".to_string()));
        assert!(codes(rel, r#"{ "model": "mypack:a.strutmodel" }"#, &facts).contains(&"missing-asset".to_string()));
    }

    #[test]
    fn a_part_on_a_skeleton_of_the_pack_is_checked_against_it() {
        let dir = std::env::temp_dir().join(format!("pc-skeleton-{}", std::process::id()));
        let skeletons = dir.join("data/mypack/skeletons");

        std::fs::create_dir_all(&skeletons).unwrap();
        std::fs::write(skeletons.join("fox.json"), r##"{ "model": "mypack:fox.strutmodel", "slots": [{ "id": "tail" }, { "id": "cape", "clothing": true }], "colours": { "fur": [{ "id": "red", "main": "#CC4422" }] } }"##).unwrap();

        let facts = collect_facts(&dir);
        let fox = facts.skeletons.get("mypack:fox").expect("the pack's skeleton is known");

        assert_eq!(fox.slots, vec!["tail".to_string(), "cape".to_string()]);
        assert!(fox.clothing.contains("cape"));
        assert!(codes("data/mypack/skeleton_parts/fox/tail/bushy.json", r#"{ "model": "pleasurehorizons:a.strutmodel", "layers": { "main": "pleasurehorizons:a.png" }, "abilities": { "colours": "fur" } }"#, &facts).is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }
}
