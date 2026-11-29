//! Working on the mod itself. The game's own content is the mod's `src/main/resources`: its data is in `data/<namespace>/...` and what a pack ships through asset sync (models,
//! textures, animations, sounds) is in `assets/<namespace>/...`. A pack keeps the same files under `data/<namespace>/asset_sync/...`, and everything in the Pack Creator knows that
//! layout, so the mod is shown as a pack: a **view** folder (outside the mod's repository) in which `data/<namespace>/<section>` and `data/<namespace>/asset_sync` are directory
//! junctions to the real folders. Reading, saving, renaming, checking and the viewer all work on the real files; the repository gets nothing but the files that were edited.
//! A folder made in the view is moved into the mod and linked in its place (`adopt`).

use crate::error::{Error, Result};
use crate::layout::ASSET_SYNC;
use std::fs;
use std::path::{Path, PathBuf};

/// What a mod's `resources` folder is called inside a mod project.
const RESOURCES: [&str; 3] = ["src", "main", "resources"];

/// The `resources` folder of a mod, from the folder the person chose: the mod's project folder, or the resources folder itself.
pub fn resources_of(chosen: &Path) -> Result<PathBuf> {
    let inside = RESOURCES.iter().fold(chosen.to_path_buf(), |path, part| path.join(part));
    let resources = if inside.is_dir() { inside } else { chosen.to_path_buf() };

    if resources.join("data").is_dir() || resources.join("assets").is_dir() {
        Ok(resources)
    } else {
        Err(Error::invalid(format!("{} is not a mod's resources folder: it has no data or assets folder. Choose the mod's folder or its src/main/resources.", chosen.display())))
    }
}

/// Whether a path is a link made for the view (a junction) and not a real folder or file.
pub fn is_link(path: &Path) -> bool {
    fs::read_link(path).is_ok()
}

/// Makes `link` a junction to `target` (a directory link, which Windows allows without special rights).
fn link(link: &Path, target: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;

    /* mklink wants back slashes only. */
    let back = |path: &Path| path.display().to_string().replace('/', "\\");
    let out = std::process::Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(back(link)).arg(back(target)).creation_flags(0x0800_0000).output().map_err(|e| Error::Other(format!("The link to {} could not be made: {e}", target.display())))?;

    if out.status.success() {
        Ok(())
    } else {
        Err(Error::Other(format!("The link {} to {} could not be made: {}", link.display(), target.display(), String::from_utf8_lossy(&out.stdout).trim())))
    }
}

/// Removes a link only (never what it points to).
fn unlink(path: &Path) {
    let _ = fs::remove_dir(path);
}

fn names_in(dir: &Path, only_dirs: bool) -> Vec<String> {
    fs::read_dir(dir)
        .map(|entries| entries.flatten().filter(|e| !only_dirs || fs::metadata(e.path()).is_ok_and(|m| m.is_dir())).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with('.')).collect())
        .unwrap_or_default()
}

/// Makes the view folder, or brings it up to date: a link for every folder the mod has (and none for one it no longer has), and the `pack.mcmeta` the checks need.
pub fn build(resources: &Path, view: &Path) -> Result<()> {
    let data = view.join("data");

    fs::create_dir_all(&data).map_err(|e| Error::io(&data, e))?;

    let mcmeta = view.join("pack.mcmeta");

    if !mcmeta.is_file() {
        let text = serde_json::json!({ "pack": { "pack_format": crate::check::PACK_FORMAT, "description": "Pleasure Horizons: the mod's own resources (src/main/resources)" } });

        fs::write(&mcmeta, serde_json::to_string_pretty(&text).unwrap_or_default() + "\n").map_err(|e| Error::io(&mcmeta, e))?;
    }

    /* The namespaces the mod has, in its data or its assets. */
    let mut namespaces: Vec<String> = names_in(&resources.join("data"), true);

    for namespace in names_in(&resources.join("assets"), true) {
        if !namespaces.contains(&namespace) {
            namespaces.push(namespace);
        }
    }

    for namespace in &namespaces {
        let home = data.join(namespace);
        let real_data = resources.join("data").join(namespace);
        let real_assets = resources.join("assets").join(namespace);

        fs::create_dir_all(&home).map_err(|e| Error::io(&home, e))?;

        /* A link for each section of the namespace's data. */
        let mut wanted: Vec<(String, PathBuf)> = names_in(&real_data, true).into_iter().map(|name| (name.clone(), real_data.join(&name))).collect();

        if real_assets.is_dir() {
            wanted.push((ASSET_SYNC.to_string(), real_assets));
        }

        for (name, target) in &wanted {
            let at = home.join(name);

            if is_link(&at) {
                continue;
            }

            if at.exists() {
                /* A real folder of the same name made in the view: what it holds goes into the mod first. */
                adopt_folder(&at, target)?;
                continue;
            }

            link(&at, target)?;
        }

        /* A link to a folder the mod no longer has goes. */
        for name in names_in(&home, false) {
            let at = home.join(&name);

            if is_link(&at) && !wanted.iter().any(|(n, _)| *n == name) {
                unlink(&at);
            }
        }
    }

    /* A namespace folder that the mod no longer has. */
    for name in names_in(&data, true) {
        if !namespaces.contains(&name) && fs::read_dir(data.join(&name)).map(|mut e| e.next().is_none()).unwrap_or(false) {
            let _ = fs::remove_dir(data.join(&name));
        }
    }

    Ok(())
}

/// Moves a real folder made in the view into the mod (`target`), merging with what is there, and links it in its place.
fn adopt_folder(made: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target).map_err(|e| Error::io(target, e))?;
    merge_into(made, target)?;
    let _ = fs::remove_dir_all(made);

    link(made, target)
}

fn merge_into(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;

    for entry in fs::read_dir(from).map_err(|e| Error::io(from, e))?.flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));

        if source.is_dir() {
            merge_into(&source, &target)?;
        } else if !target.exists() {
            fs::copy(&source, &target).map_err(|e| Error::io(&source, e))?;
        }
    }

    Ok(())
}

/// Folders made in the view (a new section of a namespace, a new namespace) are moved into the mod and linked. Cheap enough to run every few seconds. Returns how many it took in.
pub fn adopt(resources: &Path, view: &Path) -> Result<usize> {
    let data = view.join("data");
    let mut taken = 0;

    for namespace in names_in(&data, true) {
        let home = data.join(&namespace);

        if is_link(&home) {
            continue;
        }

        /* Anything real in a namespace folder of the view is new: a section folder (data) or asset_sync (assets). */
        for name in names_in(&home, true) {
            let at = home.join(&name);

            if is_link(&at) {
                continue;
            }

            let target = if name == ASSET_SYNC { resources.join("assets").join(&namespace) } else { resources.join("data").join(&namespace).join(&name) };

            adopt_folder(&at, &target)?;
            taken += 1;
        }
    }

    Ok(taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn the_mod_is_shown_as_a_pack_and_edits_reach_the_mod() {
        let dir = tempfile::tempdir().unwrap();
        let resources = dir.path().join("mod/src/main/resources");

        put(&resources, "data/pleasurehorizons/girls/amy.json", "{}");
        put(&resources, "data/pleasurehorizons/scenes/hug.json", "{}");
        put(&resources, "assets/pleasurehorizons/strut/models/entities/girls/nude/amy.strutmodel", "M");
        put(&resources, "assets/pleasurehorizons/lang/en_us.json", "{}");

        assert_eq!(resources_of(&dir.path().join("mod")).unwrap(), resources);
        assert_eq!(resources_of(&resources).unwrap(), resources);
        assert!(resources_of(dir.path()).is_err());

        /* Opening the mod makes the view and its project file, which says where the mod is. */
        let (view, meta) = crate::project::open_mod(&dir.path().join("mod"), &dir.path().join("views")).unwrap();

        assert_eq!(Path::new(meta.mod_source.as_deref().unwrap()), resources);
        assert_eq!(crate::project::mod_source(&view), Some(resources.clone()));

        /* It is a pack to the rest of the program, and the walk finds the files through the links. */
        let files = crate::check::walk(&view);

        assert!(files.contains(&"pack.mcmeta".to_string()));
        assert!(files.contains(&"data/pleasurehorizons/girls/amy.json".to_string()), "{files:?}");
        assert!(files.contains(&"data/pleasurehorizons/asset_sync/strut/models/entities/girls/nude/amy.strutmodel".to_string()));
        assert!(files.contains(&"data/pleasurehorizons/asset_sync/lang/en_us.json".to_string()));
        assert_eq!(crate::layout::locate("data/pleasurehorizons/asset_sync/strut/models/entities/girls/nude/amy.strutmodel").kind, crate::layout::FileKind::Model);

        /* A save in the view is a save in the mod. */
        crate::fs_ops::write_text(&view, "data/pleasurehorizons/girls/amy.json", "{ \"id\": \"amy\" }").unwrap();
        assert_eq!(fs::read_to_string(resources.join("data/pleasurehorizons/girls/amy.json")).unwrap(), "{ \"id\": \"amy\" }");

        /* The folders of the view are listed as folders. */
        let top = crate::fs_ops::list_dir(&view, "data/pleasurehorizons").unwrap();

        assert!(top.iter().all(|e| e.is_dir), "{top:?}");
        assert!(top.iter().any(|e| e.name == "asset_sync"));

        /* A folder made in the view and a new file in the mod's assets both come out right. */
        fs::create_dir_all(view.join("data/pleasurehorizons/stories")).unwrap();
        put(&view, "data/pleasurehorizons/stories/one.json", "S");

        assert_eq!(adopt(&resources, &view).unwrap(), 1);
        assert_eq!(fs::read_to_string(resources.join("data/pleasurehorizons/stories/one.json")).unwrap(), "S");
        assert!(is_link(&view.join("data/pleasurehorizons/stories")));
        assert_eq!(adopt(&resources, &view).unwrap(), 0);

        put(&resources, "data/pleasurehorizons/barks/b.json", "B");
        build(&resources, &view).unwrap();
        assert!(crate::check::walk(&view).contains(&"data/pleasurehorizons/barks/b.json".to_string()));

        /* A folder the mod lost loses its link, and the mod keeps what it has. */
        fs::remove_dir_all(resources.join("data/pleasurehorizons/barks")).unwrap();
        build(&resources, &view).unwrap();
        assert!(!view.join("data/pleasurehorizons/barks").exists());
        assert!(resources.join("data/pleasurehorizons/girls/amy.json").is_file());
    }

    /// Opens a real mod (`MOD_DIR`) as a project, checks it and prints what the checks say, by code: for seeing how the program takes the mod.
    #[test]
    #[ignore]
    fn try_the_real_mod() {
        let chosen = PathBuf::from(std::env::var("MOD_DIR").unwrap());
        let views = std::env::temp_dir().join(format!("pc-mod-views-{}", std::process::id()));
        let started = std::time::Instant::now();
        let (view, meta) = crate::project::open_mod(&chosen, &views).unwrap();

        println!("MOD opened {:?} as {:?} in {:?}", view, meta.name, started.elapsed());

        let started = std::time::Instant::now();
        let files = crate::check::walk(&view);

        println!("MOD {} files, walked in {:?}", files.len(), started.elapsed());

        let started = std::time::Instant::now();
        let problems = crate::check::check_project(&view, &crate::reference::Reference::builtin());
        let mut by_code: std::collections::BTreeMap<String, usize> = Default::default();

        for p in &problems {
            *by_code.entry(format!("{:?} {}", p.severity, p.code)).or_default() += 1;
        }

        println!("MOD {} problems in {:?}", problems.len(), started.elapsed());

        for (code, count) in by_code {
            println!("MOD   {count:5} {code}");
        }

        for p in problems.iter().filter(|p| std::env::var("MOD_CODE").map_or(true, |c| p.code == c)).take(8) {
            println!("MOD   e.g. {} [{}] {}", p.file, p.code, p.message.chars().take(110).collect::<String>());
        }

        /* The links go, and the mod stays. */
        let _ = fs::remove_dir_all(&views);
        assert!(chosen.exists());
    }
}
