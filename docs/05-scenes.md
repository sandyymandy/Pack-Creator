# Scene files

A scene is **one file**: its layout, `data/<namespace>/asset_sync/strut/scenes/<scene_id>.strutscene`. Beside its roles and clips ([scene animations](doc:animations)), the layout holds the scene's settings, which say when it can play, who it fits and how it behaves, in a `"settings"` object. (Scenes used to have a second file, `data/<namespace>/scenes/<scene_id>.json`, with these settings in it. A pack that still has one is told to move them in, and **Fix** does it; a new scene never makes the second file.)

```json
{
  "settings": {
    "type": "on_bed",
    "min_bond": 4,
    "kinks": ["romantic"]
  },
  "roles": { "host": { "clipSet": "scenes/hug/host", "skeleton": "pleasurehorizons:jenny" }, "male": { "clipSet": "scenes/hug/male", "skeleton": "pleasurehorizons:male" } },
  "clips": {}
}
```

Every setting, its range and its meaning is in [Scene settings](ref:scene). Open the layout in the editor and its **Form** shows the settings (the roles and clips are made in Blockbench with **Edit in Blockbench**, or in the JSON view); a setting the form does not know is kept as it is. `min_bond` (4 to 6) is the bond level she needs with the player before the scene is offered. Scenes are for Friends with benefits, which starts at bond 4, so 4 is the default and the lowest. `requires_affection` and `min_stage` no longer do anything; the checks warn about them.

## Type

`type` is where and how the scene plays:

| Type | Plays |
|---|---|
| `on_bed` | On a bed the girl goes to |
| `on_player` | On the player |
| `stationary_intro` | Where she stands, after an intro animation |
| `stationary_contact` | Where she stands, with the player brought into contact |
| `stationary` | Where she stands, with no intro |
| `downed` | While she is downed |
| `player_downed` | While the player is downed |
| `player_animation` | Needs the player (she goes to them and they ride her), but plays one animation only: the `loop` clip, `amount_of_loops` times (`1`, or the setting left out, for a single shot), and then the scene is over. No intro, no thrusting |

Pick the type by what the animations assume. A bed scene is positioned by the bed, so `bed_alignment_offset` moves her along it; a stationary scene starts where she is.

## Who gets it

- `body_types` limits the scene to girls built on those skeletons. Empty means every body.
- `supported_girls` gives the scene only to those girls. `unsupported_girls` gives it to everyone but those. Use one, not both.
- `girl_overrides` replaces any setting of the scene for one girl, by her id. Use it when one girl needs a different threshold or bed offset without a second scene file.
- `min_bond` is the bond level she needs before she agrees (4 to 6).

## Kinks and tags

`kinks` is what the scene is about: `romantic`, `oral`, `anal`, `rough`, `breeding`, `cumflation`, `toys`, `dominant`, `submissive` and `exhibitionist`. A girl judges a scene by these alone: a favourite makes her want it, her hard limit makes her refuse it.

`fills` is which of her chambers the scene's finishes fill: `womb` (the default), `stomach` for an oral scene or `bowel` for an anal one (`vaginal`, `oral` and `anal` mean the same). A cue can name its own chamber and then wins: `cumflate:stomach:40`, `cumflate_anal_30`.

`tags` is what the scene appeals to in talk and gifts terms. The tags are `food`, `nature`, `luxury`, `work`, `adventure`, `kind`, `bold`, `playful`, `honest`, `calm`, `social` and `romantic`.

## Behaviour switches

| Setting | Meaning |
|---|---|
| `needs_to_strip` | She is undressed first, on the `becomenude` cue |
| `hide_player` | The player's body is hidden |
| `counts_towards_impregnation` | The scene can lead to a pregnancy |
| `bed_alignment_offset` | How far along the bed she is moved |
| `amount_of_loops` | How many loops the scene plays |
| `replace_default_animations` | Her own scene file replaces the shared one |
| `display_name` | The name shown in the scene menu, as a language key |

## The pace game

During a scene the player sets the pace and keeps their own edge from running away; the game picks the slow or the fast clip from it. `minigame` either keeps the classic hold-the-key bar (`"classic"`) or gives a block of numbers that replaces the feel read from the clips: `slow_band` and `fast_band` as `[low, high]`, `slow_seconds`, `fast_seconds`, `blend_seconds` and `fill_seconds`. Leave it out and the feel is read from the animation clips themselves, so most scenes need nothing here.

`cum_threshold` is how far along the scene must be before it can end.

The simulator plays exactly this, so tune it there: change a number, press Simulate, feel it.

## Keyframe events

With `use_keyframe_events` on, the scene's clips change on the cues in the animation itself. The sounds and chat lines of a cue come from the girl's event bindings ([cues](doc:cues)).

## Physics

`disable_physics` turns the girl's physics (breasts, hair, tails) off while the scene plays, whatever the player's config says, and back on when it ends. It can also go in one girl's `girl_overrides`, to switch it off for her alone.

## Naming

The file name is the scene's id. The scene's layout (`strut/scenes/<scene>.strutscene`) and its animation folder (`strut/animations/scenes/<scene>/`) are named for it too, and the clips inside must be named `animation.<scene>.<part>`, so renaming a scene means renaming those as well. The checks flag a clip that does not follow the pattern.
