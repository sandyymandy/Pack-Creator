//! Plain-language explanations of the problems the checks report. A problem has a code (`unknown-field`); this gives each code a short title and what to do about it, so the
//! list of problems reads as advice and not as a log. Codes without an entry keep the message they were reported with.

use crate::diagnostics::Diagnostic;

/// The title and the advice for a code.
pub fn explain(code: &str) -> Option<(&'static str, &'static str)> {
    Some(match code {
        "syntax" => ("The file is not valid JSON", "A comma, bracket or quote is missing or extra at this place. Fix the spot the squiggle points at; everything else in the file is checked again once it reads."),
        "wrong-type" => ("A value of the wrong kind", "The game expects a different kind of value here (text, a number, a list, an object). The message says which."),
        "unknown-field" | "unknown-key" | "unknown-setting" => ("A name the game does not know", "The name is misspelt or is not used here, so the game ignores it. Use the lightbulb for the nearest real name, or press Ctrl+Space to see the ones that exist."),
        "missing-field" => ("Something required is missing", "Add the setting the message names. Ctrl+Space inside the braces lists what can go there."),
        "duplicate-key" => ("The same name twice", "Only one of them is used. Remove the one you do not mean."),
        "bad-choice" => ("Not one of the allowed words", "The value has to be one of a fixed list. The lightbulb offers the closest, or Ctrl+Space lists them all."),
        "bad-id" => ("An id written the wrong way", "Ids use lower case letters, digits and _ - . / only, with an optional namespace and colon (pleasurehorizons:jenny)."),
        "id-differs-from-file" => ("The id does not match the file name", "Rename the file or change the id so they agree; the game finds the file by its name."),
        "unknown-component" => ("A component the game does not have", "Check the spelling, or remove it. Components are listed with Ctrl+Space."),
        "missing-component" => ("A required component is missing", "The girl needs this component to be loaded. Add it with the settings it requires."),
        "unknown-trait" => ("A trait that does not exist", "Add the trait file to the pack, or use one of the game's traits."),
        "unknown-goal" | "unknown-node" => ("A behaviour the game does not have", "Check the spelling against the list the editor offers (Ctrl+Space)."),
        "unknown-type" => ("A type the game does not have", "Use one of the types the editor offers."),
        "conflicting-fields" => ("Two settings that do not go together", "Remove one of them; the message says which."),
        "not-whole" | "too-large" | "too-small" => ("A number outside what is allowed", "Change the number to fit the range the message gives."),
        "bad-colour" => ("Not a colour", "Write a colour as #RRGGBB, for example #FF88AA."),
        "bad-vec3" => ("Not three numbers", "Write the value as a list of three numbers, [x, y, z]."),
        "bad-placeholder" => ("A placeholder the game does not fill", "Use the placeholders the message lists, in curly braces, such as {name}."),
        "empty-text" | "empty-scene" => ("Nothing written here", "Add the text, or remove the empty entry."),
        "unknown-line" | "unreachable-line" | "no-reply" => ("A dialogue line that goes nowhere", "Point it at a line id that exists, or add the missing line."),
        "unknown-condition" | "ignored-condition" => ("A condition the game ignores", "Use a condition the editor offers, or remove it."),
        "unknown-reaction" | "unknown-sound" => ("A sound or reaction that does not exist", "Add it to sounds.json or use one that exists. Ctrl+Space lists them."),
        "missing-sound-file" => ("A sound event with no sound file", "Add the .ogg file the event names, or remove the event."),
        "unknown-cue" => ("A cue no animation fires", "Add the cue to an animation (the viewer's Edit cues), or remove the binding."),
        "sound-event-number" => ("A sound event ending in a number", "The game numbers the files itself: name the event without the number."),
        "wrong-category" => ("In the wrong place", "Move the entry to the group the message names."),
        "pack-format" => ("The pack format is not the one this game version reads", "Set pack_format in pack.mcmeta to the number the message gives."),
        "missing-mcmeta" => ("The pack has no pack.mcmeta", "Minecraft will not load a pack without one. Make the file with a pack_format and a description."),
        "girl-without-files" => ("A girl with no model, texture or animations", "She will show as the placeholder girl. Import her art, or add the files under asset_sync."),
        "girl-files-missing" => ("A girl is missing some of her files", "Add the files the message lists, or import them."),
        "scene-without-animation" => ("A scene with nothing to play", "Add an animation for it, or build the scene in Blockbench's Strut Scenes. Until then it is offered and nothing plays."),
        "scene-without-layout" => ("A scene with no layout file", "Run Update the pack, or make strut/scenes/<scene>.strutscene in Blockbench's Strut Scenes."),
        "scene-finds-no-clips" => ("The scene finds no clips", "The game plays only the clips the layout lists, by name. Make the clip names in the animation files and in the layout the same (the Animations… dialog renames them and follows into the layout)."),
        "layout-clip-missing" => ("A clip the layout lists is in no file", "Add the clip to the host's animation file, or take it out of the layout."),
        "clip-not-in-layout" => ("A clip the layout does not list", "The game ignores it. Add it to \"clips\" in the layout with its length, loop mode and phase, or remove it from the file."),
        "role-without-files" => ("A role with no animation files", "Add animation files in the folder the role's clipSet names, or take the role out of the layout."),
        "role-without-file-for-skeleton" => ("No animation for one of the skeletons", "Add a file for that skeleton (or a girl who has it) in the role's folder."),
        "girl-not-in-role" => ("A girl who cannot fill the role", "Her skeleton is not the one the role asks for. Add it to \"compatible\" in the layout, or change her skeleton id."),
        "old-and-new-scene-files" => ("A scene in both layouts", "Delete the old single file (scenes/<scene>-<girl>.strutanim) or run Update the pack."),
        "unused-male-rig" => ("The old male rig is still in a model", "Every scene is converted, so the rig is not used. Fix the models (armour, arms, male rig) takes it out."),
        "clip-differs-between-roles" => ("A clip is not the same length in both roles", "The host and the male play the same clip; give both the same length or they drift apart."),
        "character-clip-not-in-skeleton" => ("A girl has a clip her skeleton's file lacks", "Add it to the skeleton's file too, or the other girls on it cannot play the scene as she does."),
        "layout-clip-length" => ("The layout's length is not the clip's", "Change \"length\" in the layout to the clip's real length in ticks (20 to a second)."),
        "male-missing-clip" => ("The male has no clip the girl plays", "He stands still while she moves. Add the clip to his file."),
        "scene-json-legacy" => ("Scene settings in a second file", "A scene is one layout file now: its settings go in the \"settings\" object of strut/scenes/<scene>.strutscene and the data file under scenes/ is removed. Fix moves them for you."),
        "layout-without-settings" => ("A scene layout with no settings", "The game reads the scene's type, affection and the rest from the layout's \"settings\" object. Add one (the Settings form of the layout does) or move them in from the scene's data file."),
        "clip-bones-not-in-model" => ("Keys for bones the model does not have", "Her animation file has clips with keys on bones her model lacks (the male's torso, say). They are another character's keys that ended up in her file, so the clip does not move her as intended. Move them to that character's file, or remove them from hers in the Animations list."),
        "clip-without-motion" => ("A clip that moves nothing", "A clip with no keys on any bone leaves the girl or the male standing at rest while it plays. Exporting a scene from the editor does this for a role nobody animated there. Animate the role and export again, or put the earlier file back."),
        "stale-fingerprint" => ("An animation made for another version of the model", "Run Update the pack: it stamps the animation again with the bones of the model."),
        "animation-without-skeleton-id" | "model-without-skeleton-id" => ("A file with no skeleton id", "Run Skeleton ids to write the id the game uses to tell which rig the file is for."),
        "bad-layout" => ("A scene layout that cannot be read", "Fix the JSON of the layout; the message says where."),
        "layout-no-host" => ("A scene with no host", "Add a \"host\" role: the girl the scene is about."),
        "role-no-skeleton" => ("A role with no skeleton", "Add \"skeleton\" with the id of the rig that fills the role."),
        "clip-set-other-scene" => ("A clip set of another scene", "A layout plays the animation files in its own scene's folder: scenes/<this scene>/<role>. Point clipSet there, or move the layout if it is the other scene."),
        "role-no-clip-set" | "bad-clip-set" => ("A role with no usable clip set", "clipSet is the folder of the role's animation files, such as \"scenes/hug/host\"."),
        "bad-skeleton-id" => ("Not a skeleton id", "A skeleton id looks like pleasurehorizons:jenny. Ctrl+Space lists the ones in this pack."),
        "clip-name" | "clip-name-scene" => ("A clip with an unusual name", "The game looks for animation.<scene>.<part>. Rename the clip in its file (Animations… in the viewer) and in the layout."),
        "clip-name-part" => ("A clip the game cannot tell the part of", "The end of the name has to be intro, slow, fast, cum, lay_on_bed, bed_idle, loop or solo_intro (with a number for variants). Rename it."),
        "bad-length" => ("A length that is not a whole number of ticks", "Use a whole number of ticks, at least 1 (20 ticks is a second)."),
        "bad-variant" => ("A variant that is not a number", "Variants are whole numbers from 1."),
        "layout-phase-differs" => ("The layout and the name disagree", "The game reads the name; the lightbulb makes the layout agree with it."),
        "side-not-slow" => ("A side on a clip that is not slow", "Only slow clips have a side. Remove it, or make the clip a slow one."),
        "bad-animation" | "no-clips" => ("An animation file with a problem", "Open it in the viewer; the message says what is wrong with it. Importing the girl again rewrites it."),
        "armour-extends-missing" => ("Armour that starts from one that does not exist", "Use the id of a wearer or set in this pack or the game's (pleasurehorizons:girl)."),
        "armour-unknown-slot" => ("Not an armour slot", "The slots are head, chest, legs and feet."),
        "armour-unknown-bone" | "merchant-unknown-bone" | "physics-unknown-bone" => ("A bone her model does not have", "Check the name against her model (the viewer, or Ctrl+Space in the file lists them)."),
        "armour-texture-missing" => ("The armour texture is not in the pack", "Add the texture file, or use the game's pleasurehorizons:textures/armor/armor.png."),
        "not-synced" | "wrong-asset-namespace" | "bad-asset-path" | "path-too-long" | "reserved-namespace" => ("A file in a place players will not get it", "Move it under data/<namespace>/asset_sync/ with a valid path, so the game sends it to players."),
        "not-a-png" | "png-too-large" | "file-too-large" => ("A file that is not usable as it is", "Replace it with a valid, smaller file."),
        "needs-conversion" | "keyframe-events-unused" => ("A file of the old kind", "Import the girl again, or run Update the pack."),
        _ => return None,
    })
}

/// Fills in the title and the advice of every problem whose code is known.
pub fn fill(items: &mut [Diagnostic]) {
    for item in items.iter_mut() {
        if let Some((title, help)) = explain(&item.code) {
            item.title = title.to_string();
            item.help = Some(help.to_string());
        } else if item.title.is_empty() {
            item.title = item.code.replace('-', " ");
        }
    }
}
