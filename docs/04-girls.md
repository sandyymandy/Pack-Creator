# Girl files

`data/<namespace>/girls/<id>.json`. The id is lower case letters, digits and underscores (`amber`). The smallest girl:

```json
{
  "id": "amber",
  "type": "settler",
  "components": {
    "pleasurehorizons:identity": { "name": "Amber" },
    "pleasurehorizons:body": { "body_type": "jenny", "hitbox_height": 1.8 },
    "pleasurehorizons:taste": { "tame_item": "minecraft:allium" }
  }
}
```

The girl form writes this for you. Every field, its range and its default is in [Girl components](ref:components); this page explains how they fit together.

## Type

The `type` picks what kind of girl she is, and with it the components she must have:

- `settler`: lives in a settlement, works a job, can be recruited by contract.
- `wild`: found in the world, follows a gift she likes, can be tamed.
- `merchant`: visits settlements to trade. Merchants are found by visiting, so their tame item does not have to be unique.

All three need `identity`, `body` and `taste`. The checks tell you which one is missing.

## Components

Her file is a set of **components**, each a block of settings named like `pleasurehorizons:body`. A field you leave out takes its default. The ones you will use most:

| Component | What it sets |
|---|---|
| `identity` | Her name, and the two colours of her spawn egg |
| `body` | Her skeleton (`body_type`), height, how a held item sits in her hand, flat lighting, whether she refuses single beds |
| `stats` | Health, speed (0.2 is a walking player), attack damage, and how large her belly can grow |
| `taste` | The `tame_item` she follows and accepts. Each wild girl should have her own |
| `dialogue` | The lines she says when given a gift she likes or loves |
| `ai` | Her instincts, and the brain preset they start from |
| `personality` | Her archetype (`shy`, `bold`, `motherly`, `bratty`, `stoic` or one of your pack's), and any kinks or traits fixed outright |
| `holes` | The bones of her vagina, anal hole and mouth, which fluid leaves from and plugs sit in |
| `inflation` | Which bones swell, and by how much, as her belly fills ([cumflation](doc:girls)) |
| `scenes` | Scene ids that are hers, offered whatever her taste says |
| `spawn` | Where and when a wild girl appears by herself |
| `merchant` | How often a merchant visits, how she wanders, and how she dresses as trust grows |

### Cumflation

A scene that ends inside her leaves a **load** in her, in one of three chambers: the womb, the stomach (oral scenes, which digests rather than leaks) or the bowel (anal scenes). The scene's `fills` setting picks the chamber ([scene settings](doc:scenes)). The load fills her belly (it swells, and the weight shows in how she walks and works), leaks out of her when she is not plugged, and is absorbed over time. A girl who is into it (the `cumflation` kink) is not slowed by being full. A pack decides three things for a girl:

- **Whether she can be filled at all.** `supports_cumflation` in `identity` is true unless you set it to false, which keeps the load off her. `supports_pregnancy` does the same for pregnancy.
- **Where it goes in and out.** `holes` names the bone of each hole: `vaginal` (default `vagina`), `anal` (default `asshole`) and `oral` (default `mouth`). Leaking and plugs use these bones, so each has to be a bone of her model. The checks warn about a name her model does not have, and say so when she has neither a `vagina` nor an `asshole` bone and no `holes`.
- **How her body swells.** `inflation` lists channels, each a `bone`, a `scale` [x, y, z] gained for each resting belly of growth, an optional `offset` [x, y, z] in model pixels, and an optional `from`: the growth at which that bone starts (a chest that only swells past 1.5 bellies). With no `inflation` her `belly` bone alone grows evenly. `belly` sets how the two-part belly (`ball` for the womb, `fat` for the stomach) is fitted: `size`, `offset`, `ball`, `fat`.

```json
"pleasurehorizons:holes": { "vaginal": "vagina", "anal": "asshole", "oral": "mouth" },
"pleasurehorizons:inflation": {
  "channels": [
    { "bone": "belly", "scale": [1.0, 1.0, 1.0] },
    { "bone": "hip", "scale": [0.02, 0.0, 0.015] },
    { "bone": "boobs", "scale": [0.03, 0.02, 0.03], "from": 1.5 }
  ],
  "belly": { "size": 1.0, "ball": 1.0, "fat": 1.0 }
}
```

`stats` sets how large her belly can grow. A scene says it is about cumflation by listing the `cumflation` kink ([scene settings](doc:scenes)), and the fluid itself comes from the `cumin` cue of its animations ([cues](doc:cues)).

### Body, and the held item

`hitbox_height` is her height in blocks. If a sword or tool sits wrong in her hand, nudge it with `held_item_offset` (model pixels), `held_item_rotation` (degrees) and `held_item_scale`. Those are added to where the game holds it, so zero is the game's default, not "nothing".

`shading` chooses how she is lit: `soft`, `vanilla` (the game's own two lights), `toon` (flat tones with a clean edge) or `flat` (no side darker than another), or `default` to use the setting the player chose in the game's config. Use `flat` when the texture already has shading painted in and the game's lighting makes one side too dark.

### Spawning

`weight` is her chance against the other wild girls who fit the place; **0 means she never spawns on her own** (spawn egg and shrine only). `biomes` takes ids (`minecraft:swamp`) or tags (`#minecraft:is_forest`); empty means anywhere. `time` is `any`, `day` or `night`. `group_min`, `group_max` and `max_nearby` stop a village of one girl from becoming a crowd.

## Skeleton (body type)

`body_type` is the base model her animations were made for. The game's skeletons are `jenny`, `bia`, `ellie`, `luna`, `goblin`, `galath` and `kobold`. The skeleton decides which scenes fit her: a scene lists the body types it works with. Several girls can share one, and a scene's animation can be written once for a whole skeleton ([scene animations](doc:animations)).

A skeleton is a promise about **bones**. If your model's bones differ from the skeleton's, the scene animations will not drive her correctly. The new girl wizard checks this for you.

### A skeleton of her own

A girl who is not built on any of the game's skeletons (a dragon, a centaur, a rig with other bones) has a skeleton **of the pack's own**: an id such as `mypack:dragon`, written into her nude and dressed models and into every animation file made for her. The game compares these ids, not the body type, to decide who plays a clip or fills a scene role.

- **New girl wizard:** on the skeleton step choose **A skeleton of her own** and type the id (empty makes one from your pack's namespace and her id). Her models carry it from the start, and the bone comparison with the game's skeletons is skipped.
- **Importing:** tick **own skeleton** next to a girl in the import list. Her models and animation files get the id.
- **Body type is still needed.** The game requires `body_type` in every girl file; for her own skeleton it is only a fallback, so pick the closest of the game's skeletons.
- **Several girls can share one** by using the same id: type it next to each in **Skeleton ids**.
- **Her scenes:** a scene's layout lists her skeleton in a role's `skeleton` or `compatible`, and her clips go in `<role>/skeletons/<name>.strutanim` (`dragon` for `mypack:dragon`) or in her own `characters/<girl>.strutanim`. Ctrl+Space in a layout lists the skeletons of the pack.
- A skeleton of the pack's own is kept when ids are written again or the pack is updated: the body type never turns it back into one of the game's.

## Her files

A girl's own model, texture, animations and cues are always looked up in the `pleasurehorizons` namespace, whatever namespace your data uses. The checks warn if you put them anywhere else. The whole set is described in [assets](doc:assets).

## Instincts

A girl's behaviour comes from instincts, grouped in categories: movement, temperament, combat, loadout, interaction, routine, territory and work. She has **one** instinct in each category that allows only one, and may have several in `interaction`. A category she leaves out gets its default, so a girl with no traits at all still walks, defends herself, sleeps and roams. See [instinct files](doc:traits) and the [Traits](ref:traits) reference.

## Common problems

- **"missing required component"**: add `identity`, `body` and `taste`.
- **A model, texture or animation warning**: the file is missing or in the wrong namespace.
- **Two wild girls with one tame item**: she cannot be told apart. Give each her own.
- **She spawns everywhere or nowhere**: check `weight` and `biomes` in `spawn`.
