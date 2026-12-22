# Instinct and personality files

## Instincts

`data/<namespace>/girl_instincts/<id>.json`. An instinct is a behaviour a girl can be given, such as `archer` or `skittish`. The game ships thirty, and your pack can add its own. (Packs made earlier call them traits and keep them in `girl_traits/`; that still works. A *trait* in the game now means something about a girl as a person: see the personality section below.)

```json
{
  "category": "movement",
  "description": "What she does, in a sentence.",
  "params": {},
  "goals": []
}
```

## Using instincts on a girl

A girl uses an instinct in her `pleasurehorizons:ai` component, one entry per category. An instinct is a name, an object with a `type` and settings, or (where a category takes several) a list:

```json
"pleasurehorizons:ai": {
  "instincts": {
    "movement": "pleasurehorizons:walker",
    "combat": { "type": "pleasurehorizons:archer", "max_range": 20 }
  }
}
```

The key is `instincts` (`traits` in older packs still works). The girl form lists the instincts by category with their settings, so you rarely write this by hand. A category you leave out gives her its default.

## The categories

| Category | How many | Default | Decides |
|---|---|---|---|
| `movement` | one | walker | On foot, flying or swimming |
| `temperament` | one | defensive | How she meets strangers and trouble |
| `combat` | one | brawler | How she fights |
| `loadout` | one | unequipped | What she spawns with, from a loot table |
| `interaction` | several | tameable, affectionate, collar | What a player can do with her |
| `routine` | one | sleeper | When she sleeps and what she does idle |
| `territory` | one | roamer | Where she stays |
| `work` | one | worker | Whether a settler does her settlement's work |

Every instinct the game ships, with its settings, is on the [Traits](ref:traits) page.

## Writing your own

- `category` is one of the categories above.
- `description` is what the form shows beside it.
- `params` are settings the trait takes. Each has a `type`, a `default`, optional `min` and `max`, and a `description` the form shows. Goals refer to them as `$name`, so the person using the trait can change them in the girl form.
- `goals` are the things she does, each a goal id with its settings and optional conditions. Every goal the game offers is in [Goals](ref:goals).
- `capabilities` switch abilities on or off: `movement`, `fall_damage`, `accepts_collar`, `can_be_tamed`, `takes_gifts` and `loadout`.
- `stacks`, `removes`, `removes_behaviours`, `removes_activities`, `settings`, `add`, `schedule` and `targets` refine how it combines with the girl's other traits.

### A small example

A trait that makes a girl wander slowly whenever she is awake and free:

```json
{
  "category": "territory",
  "description": "Strolls about at an easy pace.",
  "params": {
    "speed": { "type": "number", "default": 0.6, "min": 0.1, "max": 4.0, "description": "How fast she strolls." }
  },
  "goals": [
    { "priority": 5, "goal": "wander", "when": "free_and_awake", "speed": "$speed" }
  ]
}
```

Each goal has a `priority` (lower runs first), the `goal` id, an optional `when` condition, and that goal's own settings. A setting can be a fixed value or a `$name` taken from `params`. The Goals page lists each goal's settings.

## Conditions

A goal can carry a condition so it only runs sometimes: `tamed`, `untamed`, `not_sleeping`, `free_and_awake`, `following_and_tamed` and `following_tamed_and_awake`.

## Goals and behaviours

Wild girls run **goals**. Settlers and Kobolds run a **brain** of behaviours, which is why the reference has both lists. A trait can add to either, but the behaviours are written in the game, so a pack chooses among them rather than writing new ones.

## Personality files

`data/<namespace>/personalities/<id>.json`. A personality is an archetype that leans how a girl's likes, kinks and traits are rolled when she first spawns, and nothing else. The game ships `shy`, `bold`, `motherly`, `bratty` and `stoic`; a girl names one in her `pleasurehorizons:personality` component (`"personality": "shy"`), and a personality of your pack is offered there as well.

```json
{
  "taste": { "calm": 2, "kind": 2, "bold": -2 },
  "kinks": { "romantic": 2, "exhibitionist": -2 },
  "traits": { "possessive": 1.5, "shameless": 0.3 }
}
```

- `taste` leans what she likes in talk and gifts, by tag: `food`, `nature`, `luxury`, `work`, `adventure`, `kind`, `bold`, `playful`, `honest`, `calm`, `social` and `romantic`. Each is a whole number from -2 (dislikes) to 2 (loves).
- `kinks` leans her kinks the same way: `romantic`, `oral`, `anal`, `rough`, `breeding`, `cumflation`, `toys`, `dominant`, `submissive` and `exhibitionist`. A scene is judged by its kinks alone: a favourite makes her want it, a hard limit makes her refuse it.
- `traits` is how much likelier (or less) she is to roll each trait: 1 is as usual, 2 twice as likely, 0 never. The traits are `possessive`, `open`, `charming`, `shameless`, `fertile`, `infertile`, `insatiable`, `hard_worker` and `lazy`. A girl has at most one trait for each slot: heart (`possessive`, `open`, `charming`, `shameless`), body (`fertile`, `infertile`, `insatiable`) and work (`hard_worker`, `lazy`).

A leaning outside -2 to 2 is cut back to it; an id the game does not have is an error. The same component can also fix a girl's `kinks` and `traits` outright, over her roll (a kink 2 is a favourite, -2 a hard limit).

## Common problems

- **An unknown goal**: the id is misspelt, or it is a brain behaviour rather than a goal.
- **A `$name` that is not declared**: add it to `params`.
- **Two traits fighting**: only categories marked "several" can hold more than one.
