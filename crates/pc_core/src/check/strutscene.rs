//! A scene layout (`strut/scenes/<scene>.strutscene`): who fills which role of the scene, and what each clip is. Checked as text, so every problem is shown on the line it is on.
//! What the layout needs from other files (the role folders, the clips in them, the skeletons of the girls) is checked with the pack, in `roles.rs`.

use super::values::{is_identifier, quoted, unknown_key};
use crate::diagnostics::Sink;
use crate::json_ast::{Member, Node};

pub const PHASES: [&str; 8] = ["intro", "slow", "fast", "cum", "lay_on_bed", "bed_idle", "loop", "solo_intro"];
pub const SIDES: [&str; 4] = ["L", "R", "L_swap", "R_swap"];
pub const LOOPS: [&str; 4] = ["once", "loop", "hold", "any"];
const ROLE_KEYS: [&str; 4] = ["clipSet", "skeleton", "compatible", "required"];
const CLIP_KEYS: [&str; 6] = ["length", "loop", "phase", "variant", "side", "animation"];

fn text_of<'a>(member: &'a Member) -> Option<&'a str> {
    member.value.as_str()
}

fn nearest(wanted: &str, options: &[&str]) -> Option<String> {
    let lower = wanted.to_ascii_lowercase();

    options.iter().find(|o| o.to_ascii_lowercase() == lower || o.starts_with(&lower) || lower.starts_with(*o)).map(|o| o.to_string())
}

/// A skeleton id that is wrong only by its capital letters or the spaces round it: the same id as it has to be written.
fn tidied_id(id: &str) -> Option<String> {
    let fixed = id.trim().to_ascii_lowercase();

    (fixed != id && fixed.contains(':') && is_identifier(&fixed)).then_some(fixed)
}

/// Reports a skeleton id that is not one, with the repair when it is only a matter of capitals.
fn bad_skeleton_id(sink: &mut Sink, id: &str, message: String, start: usize, end: usize) {
    match tidied_id(id) {
        Some(fixed) => sink.report_safe_fix(crate::diagnostics::Severity::Error, "bad-skeleton-id", message, start, end, format!("Change to \"{fixed}\""), quoted(&fixed)),
        None => sink.error("bad-skeleton-id", message, start, end),
    }
}

pub fn check(sink: &mut Sink, root: &Node, rel: &str, reference: &crate::reference::Reference) {
    let Some(members) = root.as_object() else {
        sink.error("wrong-type", format!("A scene layout is an object ({{ ... }}) with \"roles\" and \"clips\", not {}.", root.describe()), root.start, root.end);
        return;
    };

    for member in members {
        if !["roles", "clips", "settings"].contains(&member.key.as_str()) {
            unknown_key(sink, member, ["roles", "clips", "settings"], "a scene layout");
        }
    }

    let scene = rel.rsplit('/').next().unwrap_or("").trim_end_matches(".strutscene");

    match root.get("roles") {
        None => sink.error("missing-field", "A scene layout needs \"roles\": who plays in the scene (host, male).", root.start, root.start + 1),
        Some(roles) => roles_of(sink, &roles.value, scene),
    }

    if let Some(clips) = root.get("clips") {
        clips_of(sink, &clips.value, scene);
    }

    /* The scene's settings (what the scene's data file used to hold) are checked as a scene file is: the same keys, the same values. */
    if let Some(settings) = root.get("settings") {
        if settings.value.as_object().is_some() {
            super::scene::check(sink, &settings.value, reference);
        } else {
            sink.error("wrong-type", format!("\"settings\" is an object with the scene's settings (type, requires_affection, tags...), not {}.", settings.value.describe()), settings.value.start, settings.value.end);
        }
    }
}

fn roles_of(sink: &mut Sink, roles: &Node, scene: &str) {
    let Some(list) = roles.as_object() else {
        sink.error("wrong-type", format!("\"roles\" is an object with one entry for each role, not {}.", roles.describe()), roles.start, roles.end);
        return;
    };

    if !list.iter().any(|r| r.key == "host") {
        sink.warn("layout-no-host", "The scene has no \"host\" role: the host is the girl the scene is about, and the game has nobody to put in it.", roles.start, roles.start + 1);
    }

    for role in list {
        let Some(fields) = role.value.as_object() else {
            sink.error("wrong-type", format!("The role \"{}\" is an object ({{ \"clipSet\": ..., \"skeleton\": ... }}), not {}.", role.key, role.value.describe()), role.value.start, role.value.end);
            continue;
        };

        for field in fields {
            if !ROLE_KEYS.contains(&field.key.as_str()) {
                unknown_key(sink, field, ROLE_KEYS, &format!("the role \"{}\"", role.key));
            }
        }

        if let Some(skeleton) = role.value.get("skeleton") {
            match text_of(skeleton) {
                Some(id) if is_identifier(id) && id.contains(':') => {}
                Some(id) => bad_skeleton_id(sink, id, format!("\"{id}\" is not a skeleton id. It looks like pleasurehorizons:jenny: a namespace, a colon and a name."), skeleton.value.start, skeleton.value.end),
                None => sink.error("wrong-type", "\"skeleton\" is text, such as \"pleasurehorizons:jenny\".", skeleton.value.start, skeleton.value.end),
            }
        } else {
            sink.warn("role-no-skeleton", format!("The role \"{}\" has no \"skeleton\": the game cannot tell which models may fill it.", role.key), role.value.start, role.value.start + 1);
        }

        if let Some(set) = role.value.get("clipSet") {
            match text_of(set) {
                Some(path) if path.starts_with("scenes/") && !path.ends_with('/') => {
                    /* The folder is the scene's own: scenes/<this scene>/<role>. Another scene's folder plays that scene's animations here. */
                    let folder = path.split('/').nth(1).unwrap_or("");

                    if !scene.is_empty() && folder != scene {
                        let fixed = format!("scenes/{scene}/{}", role.key);
                        let message = format!("The clip set \"{path}\" is the folder of another scene ({folder}), but this layout is for \"{scene}\". Its animations would be played here instead of this scene's own.");

                        sink.report(crate::diagnostics::Severity::Error, "clip-set-other-scene", message, set.value.start, set.value.end, Some(crate::diagnostics::QuickFix::new(format!("Change to \"{fixed}\""), quoted(&fixed))));
                    }
                }
                Some(path) => sink.warn("bad-clip-set", format!("\"{path}\" is not a clip set of a scene. It is a folder like \"scenes/<scene>/{}\".", role.key), set.value.start, set.value.end),
                None => sink.error("wrong-type", "\"clipSet\" is text: the folder of the role's animation files, such as \"scenes/<scene>/host\".", set.value.start, set.value.end),
            }
        } else {
            sink.warn("role-no-clip-set", format!("The role \"{}\" has no \"clipSet\": add the folder its animation files are in, such as \"scenes/<scene>/{}\".", role.key, role.key), role.value.start, role.value.start + 1);
        }

        if let Some(compatible) = role.value.get("compatible") {
            match compatible.value.as_array() {
                Some(items) => {
                    for item in items {
                        match item.as_str() {
                            Some(id) if is_identifier(id) && id.contains(':') => {}
                            Some(id) => bad_skeleton_id(sink, id, format!("\"{id}\" is not a skeleton id (pleasurehorizons:jenny)."), item.start, item.end),
                            None => sink.error("wrong-type", "A skeleton id is text.", item.start, item.end),
                        }
                    }
                }
                None => sink.error("wrong-type", "\"compatible\" is a list of skeleton ids that may fill the role as well.", compatible.value.start, compatible.value.end),
            }
        }

        if let Some(required) = role.value.get("required") {
            if !matches!(required.value.value, crate::json_ast::Value::Bool(_)) {
                sink.error("wrong-type", "\"required\" is true or false.", required.value.start, required.value.end);
            }
        }
    }
}

fn clips_of(sink: &mut Sink, clips: &Node, scene: &str) {
    let Some(list) = clips.as_object() else {
        sink.error("wrong-type", format!("\"clips\" is an object with one entry for each clip, not {}.", clips.describe()), clips.start, clips.end);
        return;
    };

    for clip in list {
        let parts = crate::layers::clip_parts(&clip.key);

        if !clip.key.starts_with("animation.") {
            sink.warn("clip-name", format!("The clip \"{}\" should be called \"animation.{scene}.<part>\": the game looks for that shape, with a part such as intro, slow, fast or cum.", clip.key), clip.key_start, clip.key_end);
        } else if parts.is_none() {
            let last = clip.key.rsplit('.').next().unwrap_or("");
            let hint = if last.starts_with("start") { " \"start\" is called \"intro\" in the game." } else { "" };

            sink.warn("clip-name-part", format!("The game finds what a clip does from the end of its name, and \"{last}\" is none of intro, slow, fast, cum, lay_on_bed, bed_idle, loop or solo_intro, so it will not be played.{hint} Rename the clip in its animation file (Animations… in the viewer) and here."), clip.key_start, clip.key_end);
        } else if !clip.key.contains(&format!(".{scene}.")) && !scene.is_empty() {
            let part = clip.key.splitn(3, '.').nth(2).unwrap_or("");
            let message = format!("The clip \"{}\" is not named for this scene ({scene}). It works if its animation files really have it, but a clip is normally \"animation.{scene}.<part>\". If you rename it here, rename it in the animation files too (Animations… in the viewer).", clip.key);

            if part.is_empty() {
                sink.info("clip-name-scene", message, clip.key_start, clip.key_end);
            } else {
                let fixed = format!("animation.{scene}.{part}");

                sink.report(crate::diagnostics::Severity::Info, "clip-name-scene", message, clip.key_start, clip.key_end, Some(crate::diagnostics::QuickFix::new(format!("Change to \"{fixed}\""), quoted(&fixed))));
            }
        }

        let Some(fields) = clip.value.as_object() else {
            sink.error("wrong-type", format!("A clip is an object ({{ \"length\": 40, \"loop\": \"loop\" }}), not {}.", clip.value.describe()), clip.value.start, clip.value.end);
            continue;
        };

        for field in fields {
            if !CLIP_KEYS.contains(&field.key.as_str()) {
                unknown_key(sink, field, CLIP_KEYS, "a clip of a scene layout");
            }
        }

        if let Some(length) = clip.value.get("length") {
            match length.value.as_f64() {
                Some(n) if n >= 1.0 && n.fract() == 0.0 => {}
                Some(n) if n.is_finite() && n.abs() < 1e7 => {
                    let whole = n.round().max(1.0) as i64;

                    sink.report_safe_fix(crate::diagnostics::Severity::Error, "bad-length", "\"length\" is a whole number of ticks (20 to a second), at least 1.", length.value.start, length.value.end, format!("Change to {whole}"), whole.to_string());
                }
                Some(_) => sink.error("bad-length", "\"length\" is a whole number of ticks (20 to a second), at least 1.", length.value.start, length.value.end),
                None => sink.error("wrong-type", "\"length\" is a number of ticks (20 to a second).", length.value.start, length.value.end),
            }
        }

        if let Some(mode) = clip.value.get("loop") {
            match text_of(mode) {
                Some(m) if LOOPS.contains(&m) => {}
                Some(m) => match nearest(m, &LOOPS) {
                    Some(fix) => sink.error_with_fix("bad-choice", format!("\"{m}\" is not a loop mode. It is one of once, loop, hold or any. Did you mean \"{fix}\"?"), mode.value.start, mode.value.end, format!("Change to \"{fix}\""), quoted(&fix)),
                    None => sink.error("bad-choice", format!("\"{m}\" is not a loop mode. It is one of once, loop, hold or any."), mode.value.start, mode.value.end),
                },
                None => sink.error("wrong-type", "\"loop\" is text: once, loop, hold or any.", mode.value.start, mode.value.end),
            }
        }

        let phase = clip.value.get("phase");

        if let Some(phase_member) = phase {
            match text_of(phase_member) {
                Some(p) if PHASES.contains(&p) => {
                    if let Some((from_name, _, _)) = &parts {
                        if from_name != p {
                            sink.report_safe_fix(crate::diagnostics::Severity::Warning, "layout-phase-differs", format!("The name of the clip says its phase is \"{from_name}\", but the layout says \"{p}\". The game reads the name."), phase_member.value.start, phase_member.value.end, format!("Change to \"{from_name}\""), quoted(from_name));
                        }
                    }
                }
                Some(p) => match nearest(p, &PHASES) {
                    Some(fix) => sink.error_with_fix("bad-choice", format!("\"{p}\" is not a phase. Did you mean \"{fix}\"?"), phase_member.value.start, phase_member.value.end, format!("Change to \"{fix}\""), quoted(&fix)),
                    None => sink.error("bad-choice", format!("\"{p}\" is not a phase. The phases are {}.", PHASES.join(", ")), phase_member.value.start, phase_member.value.end),
                },
                None => sink.error("wrong-type", "\"phase\" is text: intro, slow, fast, cum...", phase_member.value.start, phase_member.value.end),
            }
        }

        if let Some(variant) = clip.value.get("variant") {
            match variant.value.as_f64() {
                Some(n) if n >= 1.0 && n.fract() == 0.0 => {}
                _ => sink.error("bad-variant", "\"variant\" is a whole number from 1: which of several clips of the same phase this is.", variant.value.start, variant.value.end),
            }
        }

        if let Some(side) = clip.value.get("side") {
            match text_of(side) {
                Some(s) if SIDES.contains(&s) => {
                    let is_slow = phase.and_then(|p| text_of(p)).map_or_else(|| parts.as_ref().map_or(false, |p| p.0 == "slow"), |p| p == "slow");

                    if !is_slow {
                        sink.warn("side-not-slow", "Only a slow clip has a side (L or R, and the swapped ones).", side.value.start, side.value.end);
                    }
                }
                Some(s) => sink.error("bad-choice", format!("\"{s}\" is not a side. It is L, R, L_swap or R_swap."), side.value.start, side.value.end),
                None => sink.error("wrong-type", "\"side\" is text: L, R, L_swap or R_swap.", side.value.start, side.value.end),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::check::{check_text, PackFacts};
    use crate::reference::Reference;

    fn codes(text: &str) -> Vec<String> {
        check_text("data/x/asset_sync/strut/scenes/hug.strutscene", text, &Reference::builtin(), &PackFacts::default()).into_iter().map(|d| d.code).collect()
    }

    #[test]
    fn a_good_layout_is_clean() {
        let text = r#"{ "roles": { "host": { "clipSet": "scenes/hug/host", "skeleton": "pleasurehorizons:jenny", "compatible": [], "required": true },
            "male": { "clipSet": "scenes/hug/male", "skeleton": "pleasurehorizons:male" } },
            "clips": { "animation.hug.intro": { "length": 40, "loop": "once", "phase": "intro", "variant": 1 }, "animation.hug.slow": { "length": 20, "loop": "loop", "phase": "slow" } } }"#;

        assert_eq!(codes(text), Vec::<String>::new());
    }

    #[test]
    fn each_mistake_is_named() {
        let text = r#"{ "roles": { "host": { "clipSet": "hug/host", "skeleton": "jenny" } },
            "clips": { "animation.hug.start": { "length": 0, "loop": "lop" }, "hug.slow": { "phase": "fast", "side": "X" } } }"#;
        let found = codes(text);

        for expected in ["bad-skeleton-id", "bad-clip-set", "clip-name-part", "bad-length", "bad-choice", "clip-name"] {
            assert!(found.iter().any(|c| c == expected), "{expected} in {found:?}");
        }
    }
}
