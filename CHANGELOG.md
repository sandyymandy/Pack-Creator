# Changelog

## 1.5.0

Undo for the whole project, the game's bed in Blockbench, and fixes to saving scenes from Blockbench.

- **The game's bed in Blockbench.** The Pack Creator's link plugin (the bed is the game's, so it is not in the Strut Toolkit) can draw the game's own bed, with its model and texture, in the viewport as a reference, in a model or in Strut Scenes: where a scene on a bed puts it, with the scene's `bed_alignment_offset` read from the scene as soon as it has one and written back when changed in the panel, or where a sleeping girl lies, on a single or a double bed. It is not part of the model and is not exported.
- **One undo history for the whole project.** Ctrl+Z and Ctrl+Y (or Ctrl+Shift+Z) now work the same wherever the focus is, in the editor too, and take back the last thing done to the project's files: typing, a rename, a move, a delete (the file comes back), a new file, a duplicate, an import, a repair, a skeleton id, a clip rename, the pack update. Each step keeps what every file was and became, so nothing is lost by undoing, and a new step after an undo replaces the steps that were undone, as in Blender. The Undo history (in the tools menu) lists every step, newest first, and goes back to any of them with a click. Typing is one step until you pause for two seconds. If another program changed a file after the step, its text is kept in the file's history before the undo writes over it.
- **The male's loop mode is not compared.** "A clip is not the same length in both roles" no longer fires because the male's clip loops and the host's plays once: the scene loops as the host's clip does. A different length is still reported.
- **The viewer remembers what each file was showing.** Switch to another tab and back and the file is on the same clip, at the same place on the timeline (paused there), at the same speed, with the same girl, model and animation file. Two animation files can be compared by switching between them.
- **Saving a scene from Blockbench writes only what it opened.** A scene whose host role had both `skeletons/jenny.strutanim` and `characters/slime.strutanim` opened the slime's file first, because it took the first character file, and a model chosen without looking at the skeleton. It now opens the file of the layout's own skeleton with a girl on that skeleton, and the male takes a girl's own clips only when she was opened from hers. Saving writes only the files that were opened (and the layout), and says which files it left alone.
- **A scene can switch the physics off.** The new `disable_physics` setting (strut/073) is in the layout's settings form, checked, and allowed in a girl's overrides.
- **A layout using another scene's folder is an error.** A clipSet such as `scenes/anal/host` in `anal_downed.strutscene` played another scene's animations without a word; it is now reported, with a quick fix to the layout's own folder.
- **The viewer's floor is where Blockbench's is.** The grid sits at the model's own ground level (y = 0 of its coordinates) and is centred on its origin, widening to reach a big model, instead of under the lowest part of whatever is drawn. The quick-fix list (Alt+Enter) no longer shows a choice twice when two problems sit on the same text, and a clip whose length differs from the layout's is one problem, not one for each role.
- **Smoother, still quick.** Colours ease between states (buttons, tabs, rows, chips, inputs), a press answers at once, dialogs, toasts, menus and panels fade and settle in within 100 to 180 ms, start-page cards lift, the arrow of a folder turns, and the start page and a project fade in. Only opacity and transform move, and a system set to reduce motion gets none.

## 1.4.0

Scene layouts in the editor and in Blockbench, a friendlier Problems panel, merging folders, and fixes for scenes that found no clips.

- **Right click a problem.** The Problems list has its own menu (in place of the browser's): Go to the Problem, the problem's fix, Fix All in This File, Ignore, Ignore in This File, Ignore This Kind of Problem, Show File in the Tree, Copy Message and Copy Path. In the editor, Alt+Enter (the lightbulb) offers the same three Ignore choices beside the fixes.
- **Go to a problem shows the file in the tree.** Clicking a problem (or Go to it) opens the file and also opens the folders down to it in the file tree, selects it and scrolls it into view.
- **Ignore a problem.** The Problems panel has Ignore (this problem), Ignore in this file and Ignore this kind for a problem that is a fact of the pack and not a mistake, and Ignored… lists what is set aside with Stop ignoring; they are kept with the project. The warning that two girls on one skeleton are built differently is gone: it is often not a problem. A folder that was open in the tree and is renamed or moved no longer gives an error ("could not be read or written") after the rename.
- **Fix problems like a code editor does.** Problems have a **Fix** button when the repair is obvious, **Fix all (N)** in the Problems header makes every certain repair in the pack (and **Fix all in this file** one file's), and the editor's lightbulb (Ctrl+.) offers **Fix all certain problems in this file**. New repairs: a scene layout's `length` that does not match the clip's real length in ticks, a length that is not a whole number, a skeleton id written with capital letters, a phase that differs from the clip's name, a comma before a closing bracket, a model or animation file with no skeleton id (the id is written), and an animation made for a model with other bones (stamped again). A guess is never made by Fix all.
- **The viewer's bottom is one bar.** The play bar, the cues row and the physics row are now a single bar: Play, the slider, the time, the speed and Loop, with **Cues** and **Physics** buttons that open panels above it (the cues as chips to jump to, with Edit cues…; the physics panel as it was, still running when closed), like the View menu. The list of animation files at the top is gone from an animation's own view (it only repeated names such as slime.strutanim); a model that has several files keeps it, with each named by where it is (scene · role · name).
- **Ctrl+D duplicates** what is selected in the file tree (beside itself, as `name_copy.json`), like the menu's Duplicate, and only while the tree has the focus.
- **A skeleton's animations show on a girl.** An animation file made for a skeleton (`scenes/<scene>/host/skeletons/<skeleton>.strutanim`, or `base/skeletons/...`) is no girl's own, so the viewer showed nothing. It now offers every girl on that skeleton, from the pack and from the game's own, in a list at the top, and plays the clips on the first.
- **Move tabs around, like a browser.** Press a tab and drag it sideways: it follows the pointer above the others, which slide out of its way, and it glides into its place when you let go (the bar scrolls if you reach its end; a tab is passed when the dragged tab's edge crosses its middle, so a wide tab can always be taken to the front or the end). The tab you press becomes the open one. Move Left and Move Right in the tab's menu and Ctrl+Shift+PageUp and PageDown still move the open tab one place.
- **Select several in the file tree.** Ctrl+click adds or removes a row, Shift+click selects the run from the last plain click (with Ctrl, it is added), Shift+Up and Down extend it, Ctrl+A selects every row in view. Copy, cut, paste, duplicate, delete (one confirmation for the lot), Fix Problems Here and dragging onto a folder act on the whole selection, and a right click on part of a selection gives a menu for all of it.
- **Rename in the tree like Explorer.** Click a selected file or folder, wait a moment, and its name becomes a text box in the row (the name without its ending is selected); Enter keeps the new name, Escape or a refused name keeps the old one. F2 and the menu's Rename do the same. A double click still opens.
- **The simulator only offers girls a scene fits.** A scene's layout says which skeletons may fill its host role (its `skeleton` and `compatible`); the girl list shows only girls on those skeletons (and the scene list only scenes that fit the girl chosen), so a scene made for one rig is no longer played on, say, the bee. Her skeleton is her model's own id.
- **A scene is one file.** The mod now reads a scene's settings (type, affection, `min_stage`, cum threshold, tags, who it is for) from the `"settings"` object of its layout, so the Pack Creator no longer makes `data/<namespace>/scenes/<scene>.json`. A new scene is a layout with its settings in it; the layout's Form (and the editor's suggestions and checks) work on the settings, and everything else in the layout, and any key the form does not know, is kept as it is. A pack that still has scene data files is told so (`scene-json-legacy`), **Fix** or **Update the pack** (pack format 6) moves the settings into the layouts (the file's own keys fill in what the layout lacks, then the data file goes to the Recycle Bin), importing does it as it goes, and a layout with no settings is flagged (`layout-without-settings`). "Who each scene is for", the simulator and the scene reference all read the layout's settings too. The scene reference gained `min_stage`.
- **Keys act on the pane that has the focus.** A single click on a file in the tree opens it but leaves the keyboard focus in the tree, so Ctrl+C, Ctrl+X, Ctrl+V (a duplicate, when pasted in the same folder), F2, Delete and Ctrl+Z act on the file; click in the editor and the same keys are the editor's (a copy of text). The tree takes the arrow keys and Enter, its selection is bright only while it has the focus, and a double click or Enter opens a file and moves to the editor. Alt+Enter and the path shortcuts follow the focus too.
- **Work on the mod itself.** The start page has **Work on the mod**: it opens the mod's `src/main/resources` as a project (its `assets/<namespace>` shown as `data/<namespace>/asset_sync`, through a view folder of links outside the repository), so the base game's girls, scenes, models, animations and sounds are edited, checked and repaired in place with everything else the program has, and Git sees only the files you changed. It is one click after the first time. The checks skip asset sync's rules and the "game already has this line" warning for it. The scene reference gained `min_stage`.
- **Right click menus look like Visual Studio Code's.** The file tree and tab menus have a dark panel with each choice's shortcut at the right edge, thin lines between groups (New, this file's tools, Cut/Copy/Paste, paths, Rename/Delete), a New flyout, and keyboard control. New shortcuts: **Alt+Enter** (repair; in the editor a menu of the fixes under the cursor), **Ctrl+Alt+Enter** (every certain repair of the file, or of the pack outside the editor), **Shift+Alt+C** and **Shift+Alt+R** (copy the path, show in Explorer); the Problems list works with the arrow keys, Enter and Alt+Enter.
- **More repairs.** A scene's missing layout is made from its role folders, clips the layout does not list are added to it, a wrong `pack_format` is set (Fix all), a number that is out of its range or not whole, a girl's id that is not her file's name or has capitals, and an id with capitals can be changed with one click.
- **The problem list updates much faster.** The check of a pack now runs on all the machine's cores (a pack of 19,000 files went from 2.6 seconds to under 1, and a first check from over a minute to about one second), a repair removes its problems from the list at once and checks straight away, and the open files are looked at less when the window is in the background.
- **Change the skeleton id of one file.** Right-click a model or animation file, **Skeleton id…** (also a dock tool): type or pick an id, and give the girl's other files the same id in one go. The viewer shows a model's id.
- **Drag files between Pack Creator windows.** Drag from the tree of one window onto a folder in the tree of another: the file or folder is copied (merging with a folder of the same name, and asking about files in the way).
- **The top and bottom faces of a cube are no longer mirrored in the viewer.** The game runs their image from the east side to the west side, the viewer ran it the other way. It showed on models with limbs built lying down (an arm's long faces end up as its sides), whose arm textures looked the wrong way round in the Pack Creator but right in the game and in Blockbench.
- **Girls with a skeleton of their own.** A girl who is not built on one of the game's skeletons can have one of the pack's own (`mypack:dragon`): the new girl wizard has **A skeleton of her own** (her models get the id, and the bone comparison with the game's skeletons is skipped), the import list has an **own skeleton** box per girl, and **Skeleton ids** shows which skeletons are the game's and which are the pack's, takes the same id for girls who share one, and sets aside an id that is not an id. A skeleton of the pack's own is no longer turned back into the game's by the body type when ids are written or the pack is updated, "Make skeleton-wide" and "Make hers only" use her skeleton's name, the simulator and scene tools list it.
- **Updates install themselves.** When a newer Pack Creator is out, the note at the bottom right has an **Install update** button: it saves your work, downloads the release, checks it (its checksum, and that it is a program), puts it in place of the running program and restarts. If the folder does not allow changes it says so and offers the download instead. Settings' Check now shows the same note.
- **Save a scene back to the pack.** A scene opened in Blockbench from its layout has **Save scene to the pack** (File menu, Ctrl+Shift+S): the clips of every role and the layout are written into the pack, each file where the Pack Creator keeps it, and a girl's own clips go back into her own file. Problems that stop an export are shown and nothing is written.
- **Edit a scene in Blockbench:** a `.strutscene` has an Edit in Blockbench button that opens the scene in Strut Scenes (the host and the male on one timeline with their clips and the layout's phases), and a male animation opens on the base mod's male model. A toolkit that cannot open a whole scene yet gets each role as a project of its own, and what could not be done is said and written to `.packcreator/blockbench.log`. Needs the next Strut Toolkit release.
- **Scene layouts (`.strutscene`) in the editor:** JSON highlighting, completion and hover help (skeleton ids, clip sets and the scene's clips are offered from the pack), and checks on the line they are on: roles, clip names, lengths, loop modes, phases, variants and sides.
- **Armour wearers, sets and looks complete** from the pack: bone names, wearers, sets and textures.
- **A friendlier Problems panel:** grouped by file, a plain title for each problem, a "what to do" strip, a Fix button, search, a "this file" view and Copy.
- **Three checks that mirror how the game finds clips:** `scene-finds-no-clips` (none of the layout's clips is in the host's files), `layout-clip-missing` and `clip-not-in-layout`. A scene whose clips and layout disagree is now reported here, not found out in the game.
- Suggest names also puts the scene's name in the middle (`animation.chloe.intro` in the sagittarius scene becomes `animation.sagittarius.intro`), and a layout's clip with another scene's name has a quick fix.
- **Folders merge:** a folder dragged or cut onto one of the same name goes inside it, as in Windows, and asks whether to replace or skip files that have the same name. A merge cannot be undone with Ctrl+Z.
- **The 3D viewer** draws only when something changes (and not while the window is hidden), which should stop it getting in the way of Alt+Tab and Win+Tab.
- **"Who each scene is for" reads the current layout:** a scene in role folders lists its host and male files instead of saying it has no animation file.
- **Fixed a wrong problem:** a clip in `scenes/<scene>/host/characters/<girl>.strutanim` was said to need the girl's name (`animation.<girl>.`); it is held to `animation.<scene>.` now, whichever layout the file is in. A clip that was renamed because of that message can be renamed back in Animations….
- **Cleanup:** removed code nothing used any more (an old path helper, a few unused functions and a type), and the docs no longer point at the removed Fix arms button.
- **More reliable problems:** a file checked as it is typed gives the same problems as the check of the whole pack, the pack-wide ones are kept apart, and a slow check can no longer paint over newer text.

## 1.3.0

Armour, a tools dock, and fixes for the models and scenes of imported girls.

### Armour
- **Armour is cut out of the girls' models.** The armour bones of an old model (`armorChest`, `armorPantsUpL`, `armorShoesR`...) become the four slot models the game wears (`strut/models/armour/<girl>/head|chest|legs|feet`), taken from her dressed model (or the nude one if only that has it) and removed from both of her models. A set and a wearer file that extend the game's are written for her.
- **Armour previews** use the game's armour texture (or the pack's own `textures/armor/armor.png`), in the viewer and when opened in Blockbench.
- **Wear her armour in the viewer:** the View menu has head, chest, legs and feet checkboxes that put each slot on her model, following her bones.
- **Armour wearer form:** wearer files open as a form (the wearer it starts from, the bones each slot hides, its damps) with a JSON view beside it.

### Fixing models and scenes
- **Fix the models** (new tool): lists what can be fixed, per girl (armour, the lower-arm bones, the old male rig). Apply everything or pick, and undo it. Imports and the pack update apply the armour and arm fixes on their own. The old Fix arms button in the viewer is gone.
- **Scenes whose girl's model has already lost the old male rig** (an earlier import) can now be converted: the update uses the old rig to check every bone is posed as before, then writes the role files and the layout.
- **Rename animations:** the Animations dialog lets you rename clips as well as remove them. Suggest names adds the `animation.` prefix and calls `start` `intro`. A scene layout that lists a clip follows the rename, with its phase, variant and side.

### The app
- **Tools dock:** the top bar's many buttons moved into a dock that slides in from the right (the three dots, or Ctrl+J), with each tool's name and what it does, in groups. Customize reorders the tools and pins any of them to the top bar.
- **The viewer's toolbar** is tidied: the display options (shading, smoothing, brightness, grid, scene rig, armour) are in a View menu.
- **Preview a girl** from her girl file with one button.
- **Import:** the old resource pack can be picked as a folder or a zip (two buttons), and a pack with one girl asks for her profile file instead of a folder.
- **New project from old girls** on the home page: makes the project and opens the import straight away.

### Fixes
- The player's skin is drawn only on the male's own body, no longer on the girl's armour, items or cameras.
- The male's penis shows again in the scene simulator (his meshes and the armatures that move them were left out).
- Armour models are visible in the viewer (their bones were hidden as scene rig).

## 1.2.0

One model per participant, and a lot of tooling around it. **Packs made before this are offered an update when you open them** (it shows what it will do first, and has an Undo for the scene conversion). See the "Pack formats" page in the docs.

### Scenes and animations
- **The male is his own model.** A scene is now played by the girl and the base mod's male model together, each from its own clip files, with a layout file per scene (`strut/scenes/<scene>.strutscene`) saying who fills which role. The old male skeleton (`steve`) inside every girl's model is gone.
- **Skeleton ids** on every model and animation file, with a **Skeleton ids** button to review the grouping and give a girl whose model is built differently an id of her own.
- **Update the pack** (new top-bar button, also opens by itself on an older pack): converts scenes in place, checking that every bone is posed exactly as before; layers event bindings and everyday animations by skeleton and character; moves files to the game's new folders (`entities`, `blocks`, `items`); renames `owners` to `characters`; moves scenes Blockbench exported under `assets/` into `asset_sync`. Pack format is now **5**.
- Importing an old girl ends with the same update, so imports come out in the current layout.
- The scene **simulator** plays the girl and the male together, and reads the new layout (it was broken for scenes in it before this release).

### Blockbench
- Uses **your own Blockbench** profile and plugins, and reuses a Blockbench that is already open.
- The **Strut Toolkit updates itself** from its GitHub releases. A start that hung on "Starting..." now times out.
- **Strut Scenes:** the Pack Creator gives Blockbench the game's characters (every base girl, the male with his skin, and your pack's girls) as presets, and the game's scene kinds (on a bed, on the player, solo, downed, one animation) as templates. **Register actors** in the Blockbench window writes them.

### Checks
- New checks for layouts, role folders and skeleton ids (`scene-without-layout`, `role-without-files`, `girl-not-in-role`, `old-and-new-scene-files`, `unused-male-rig`, and more), `male-missing-clip` (the male has no clip of a name the girl plays), `stale-fingerprint`, and `sound-event-number`. The "Checks" docs page lists them all.

### The app
- **Checks GitHub for a newer Pack Creator** when it starts, with what is new and a download; Settings has **Check now**.
- Opening a pack, the viewer and the importer are much faster, and the window fits the screen with a zoom setting.
- The import window was redesigned.
- Every top-bar button has its own icon.
- A longer **tour** and new docs: Pack formats, Blockbench and Strut Scenes, Checks, the male; the window, tools and troubleshooting pages are brought up to date.

### Fixes
- Top and bottom cube faces are drawn the right way up, the player skin no longer leaks onto girls' models, and the bed offset shows in the import preview.
- Animation playback is much smoother, and the plugin update picks up a release uploaded again under the same tag.
- A girl with extra scene clips (variants) keeps them for the male as well, so he no longer stands still while she moves.
- Animation files are stamped again with the bones of their girl's model, which clears the "authored against a different skeleton" warning.
