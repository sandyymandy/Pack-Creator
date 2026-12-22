# Checks for scenes and animations

The **Problems** panel names each check by a short code. These are the ones for scenes, layouts and animation files. Each says what is wrong and what to do.

| Code | Means | Do |
|---|---|---|
| `old-scene-gate` | A scene sets `requires_affection` or `min_stage`, which the game no longer reads | Use `min_bond` (4 to 6): scenes need Friends with benefits |
| `unknown-id` | A personality names a taste tag, kink or trait the game does not have | Use one the message lists ([personality files](doc:traits)) |
| `hole-unknown-bone` | A bone named in `holes` is not a bone of her model | Use a bone the message lists ([cumflation](doc:girls)) |
| `inflation-unknown-bone` | An `inflation` channel names a bone her model lacks, so nothing grows | Use a bone the message lists |
| `holes-not-found` | Her models have no `vagina` or `asshole` bone and no `holes` component, so nothing can leak from her | Add `holes` naming her bones, or set `supports_cumflation` to false |
| `scene-without-animation` | A scene the pack adds has no animation | Add the scene's layout and role folders ([scene animations](doc:animations)) |
| `scene-json-legacy` | A scene still has its settings in a data file (`data/<namespace>/scenes/<scene>.json`) | **Fix** moves them into the layout's `settings` (made if the scene has none) |
| `layout-without-settings` | A scene layout has no `settings`: the game has nothing to read the scene's type and affection from | Fill them in (the layout's Form), or **Fix** moves them in from the scene's data file |
| `scene-without-layout` | A scene has role folders but no `strut/scenes/<scene>.strutscene` | Make the layout (the **Update the pack** window writes it; Blockbench's export writes it too) |
| `bad-layout` | The layout is not valid JSON, or has no `roles` | Restore it from History, or export the scene again |
| `role-without-files` | A role of a scene has no animation files | Add the role's folder with its files |
| `role-without-file-for-skeleton` | Nothing in a role plays for a skeleton the layout allows | Add `<role>/skeletons/<skeleton>.strutanim`, or a character file for a girl who has it |
| `girl-not-in-role` | A girl's file is for a role her skeleton is not allowed in | Give her the right skeleton id, or add her skeleton to the role's `compatible` list |
| `old-and-new-scene-files` | A single old scene file lies beside the new role folder; the game reads the folder, so the old file is never played | Delete the old file |
| `character-clip-not-in-skeleton` | One character's file has clips her skeleton's file for the role does not | Add the clip to the skeleton's file, or remove it |
| `male-missing-clip` | The girl has a clip the male has no clip of the same name for, so he stands still while she moves | Give the male a clip of that name, in `male/characters/<girl>.strutanim` or his skeleton file |
| `clip-differs-between-roles` | The same clip has a different length or loop mode for two roles | Make them agree; the roles play one clip together |
| `layout-clip-length` | The layout says a clip is a different length from the file's | Export the scene again, or fix the number |
| `animation-without-skeleton-id` | An animation file does not say which skeleton it was made for | **Skeleton ids**, then write the ids |
| `model-without-skeleton-id` | A model has no skeleton id, so it cannot fill a role that names one | The same |
| `stale-fingerprint` | An animation was made for a model with different bones (a rig was cut out of the model since), so the game warns it was "authored against a different skeleton" | **Update the pack** stamps it again |
| `unused-male-rig` | A model still carries the old male skeleton (`steve`) although every scene is split | **Update the pack** takes it out |
| `sound-event-number` | A sound event in a clip has something after the sound's name that is not a number (`name, volume, pitch`) | Fix the event, or make a second sound its own event |

A clip of **no length** in a character's file is on purpose, not a mistake: it is how a girl says her scene has none of that clip (a character who goes straight into the action has an empty `intro`, which stands in for her skeleton's). The length checks above (`layout-clip-length`, `clip-differs-between-roles`) and `clip-without-motion` leave such a clip out.

## Quick checks of your own

- A scene plays but stops halfway for the male: look for `male-missing-clip`.
- The game log says a clip is "authored against a different skeleton": look for `stale-fingerprint`.
- A girl does not take part in a scene she should: look for `girl-not-in-role` and `model-without-skeleton-id`.


## The Problems panel

The panel at the bottom lists what the checks found, grouped by file. Each problem has a plain title and its message; click one to go to it and see **what to do** in the strip on the right. When the check knows the repair, a **Fix** button makes it (the same as the lightbulb in the editor). Search narrows the list by words in the title, message, code or file, **This file** shows only the file in the editor, and **Copy** puts what is listed on the clipboard.

A file is checked as you type, and the problems that come from the pack as a whole (a scene's layout and its role folders) are kept apart, so the list does not jump when you type or when a check of the whole pack finishes.

## Scene layouts

A scene layout (`strut/scenes/<scene>.strutscene`) opens in the editor like the other files, with problems on the line they are on, completion for its keys and hover help. Ctrl+Space inside `skeleton` offers the skeleton ids of the pack, inside `clipSet` the folders of the scene, and as a clip's name the clips the scene's animation files have. The checks cover the roles (skeleton, clipSet, compatible), the clip names (`animation.<scene>.<part>`, the part being intro, slow, fast, cum, lay_on_bed, bed_idle, loop or solo_intro), lengths, loop modes, phases, variants and sides.

Armour wearers, sets and looks complete too: Ctrl+Space inside `covers` lists the bones of her models.
