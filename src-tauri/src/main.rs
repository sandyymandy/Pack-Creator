#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! The Pack Creator's window. The logic is in `pc_core`; this file lends it to the page as commands, and holds which project is open.
//!
//! The page never names a place on disk after the project is opened: it names files relative to the project, and `pc_core` refuses anything that leaves it.

mod actors;
mod app_update;
mod blockbench;
mod clipboard;
mod examples;
mod marketplace;
mod scene_templates;
mod wizard;

use base64::Engine;
use pc_core::check::{self, PackFacts};
use pc_core::diagnostics::Diagnostic;
use pc_core::fs_ops::{self, Content, Entry};
use pc_core::import::{self, Note};
use pc_core::layout::{locate, FileKind, Located};
use pc_core::project::{self, NewProject, ProjectMeta, CONTENTS};
use pc_core::recent::{self, RecentView};
use pc_core::reference::Reference;
use pc_core::templates::{self, GirlSpec};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

struct Opened {
    root: PathBuf,
    meta: ProjectMeta,
}

pub struct App {
    reference: Reference,
    recent_file: PathBuf,
    current: Mutex<Option<Opened>>,
    /// The old resource pack being looked at in the import dialog, kept so a zip is unpacked once and not for every girl.
    old: Mutex<Option<(String, pc_core::oldpack::OldPack)>>,
}

pub type Reply<T> = Result<T, String>;

pub fn text<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

impl App {
    fn open(&self) -> Reply<(PathBuf, ProjectMeta)> {
        self.current.lock().unwrap().as_ref().map(|o| (o.root.clone(), o.meta.clone())).ok_or_else(|| "No project is open.".to_string())
    }
}

#[derive(Serialize)]
struct OpenedProject {
    root: String,
    meta: ProjectMeta,
}

#[derive(Serialize)]
struct ContentOption {
    id: &'static str,
    label: &'static str,
}

#[derive(Serialize)]
struct Written {
    located: Located,
    diagnostics: Vec<Diagnostic>,
    /// What the file looks like now, so the page does not mistake its own save for a change made elsewhere.
    stamp: Option<String>,
}

// =================================================================
// Home
// =================================================================

#[tauri::command(async)]
fn list_recent(app: State<App>) -> Vec<RecentView> {
    recent::list(&app.recent_file)
}

#[tauri::command(async)]
fn forget_recent(app: State<App>, path: String) -> Reply<()> {
    recent::forget(&app.recent_file, &path).map_err(text)
}

#[tauri::command(async)]
fn default_projects_dir(handle: tauri::AppHandle) -> String {
    let base = handle.path().document_dir().unwrap_or_else(|_| PathBuf::from("."));

    base.join("Pleasure Horizons Packs").to_string_lossy().to_string()
}

#[tauri::command(async)]
fn contents_options() -> Vec<ContentOption> {
    CONTENTS.iter().map(|(id, label)| ContentOption { id, label }).collect()
}

#[tauri::command(async)]
fn namespace_problem(namespace: String) -> Option<String> {
    project::namespace_problem(&namespace)
}

#[tauri::command(async)]
fn create_project(app: State<App>, request: NewProject) -> Reply<OpenedProject> {
    /* The folder that holds the packs is made on the first project. */
    std::fs::create_dir_all(&request.parent).map_err(text)?;

    let (root, meta) = project::create(&request).map_err(text)?;

    remember(&app, root, meta)
}

#[tauri::command(async)]
fn open_project(app: State<App>, path: String) -> Reply<OpenedProject> {
    let root = PathBuf::from(path);
    let meta = project::open(&root).map_err(text)?;

    /* The view of the mod is brought up to date with the mod: folders it gained since are linked in. */
    if let Some(resources) = meta.mod_source.as_ref().map(PathBuf::from) {
        pc_core::modview::build(&resources, &root).map_err(text)?;
    }

    remember(&app, root, meta)
}

/// Whether the program runs in the Windows account of the person who works on the mod: working on the mod is only offered there.
fn on_mod_developers_account() -> bool {
    std::env::var("USERPROFILE").is_ok_and(|profile| profile.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(r"C:\Users\Sandyy"))
}

#[tauri::command(async)]
fn mod_work_available() -> bool {
    on_mod_developers_account()
}

/// Opens the mod itself (its `src/main/resources`) as a project, to fix the game's own content in place: a folder that looks like a pack is made of it, with its folders linked
/// to the real ones, so every file edited is a file of the mod's repository and nothing else is added to it.
#[tauri::command(async)]
fn open_mod(app: State<App>, path: String) -> Reply<OpenedProject> {
    if !on_mod_developers_account() {
        return Err("Working on the mod is not available here.".into());
    }

    let views = app.recent_file.parent().map(|p| p.join("mod-views")).ok_or("The program's data folder is not known.")?;
    let (root, meta) = project::open_mod(&PathBuf::from(path), &views).map_err(text)?;

    remember(&app, root, meta)
}

fn remember(app: &App, root: PathBuf, meta: ProjectMeta) -> Reply<OpenedProject> {
    recent::touch(&app.recent_file, &root, &meta.name).map_err(text)?;

    let opened = OpenedProject { root: root.to_string_lossy().to_string(), meta: meta.clone() };

    *app.current.lock().unwrap() = Some(Opened { root, meta });
    Ok(opened)
}

#[tauri::command(async)]
fn close_project(app: State<App>) {
    *app.current.lock().unwrap() = None;
}

// =================================================================
// Files
// =================================================================

#[tauri::command(async)]
fn list_dir(app: State<App>, rel: String) -> Reply<Vec<Entry>> {
    let (root, _) = app.open()?;

    fs_ops::list_dir(&root, &rel).map_err(text)
}

#[tauri::command(async)]
fn list_files(app: State<App>) -> Reply<Vec<String>> {
    let (root, meta) = app.open()?;

    /* A folder made in the view of the mod goes into the mod. */
    if let Some(resources) = meta.mod_source.as_ref().map(PathBuf::from) {
        let _ = pc_core::modview::adopt(&resources, &root);
    }

    Ok(check::walk(&root))
}

#[tauri::command(async)]
fn locate_file(rel: String) -> Located {
    locate(&rel)
}

#[tauri::command(async)]
fn read_file(app: State<App>, rel: String) -> Reply<Content> {
    if let Some(path) = examples::strip(&rel) {
        return examples::text(path).map(|text| Content::Text { text }).ok_or_else(|| format!("{rel} is not one of the examples."));
    }

    let (root, _) = app.open()?;

    fs_ops::read(&root, &rel).map_err(text)
}

/// A picture as a data URL, for the viewer. Only PNGs, and only up to 16 MiB.
#[tauri::command(async)]
fn read_image(app: State<App>, rel: String) -> Reply<String> {
    if let Some(path) = examples::strip(&rel) {
        let bytes = examples::bytes(path).ok_or_else(|| format!("{rel} is not one of the examples."))?;

        return Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)));
    }

    let (root, _) = app.open()?;
    let bytes = fs_ops::read_bytes(&root, &rel, 16 * 1024 * 1024).map_err(text)?;

    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// One step of the project's undo history (`pc_core::journal`): made when it is created, kept when it is dropped (so an early return with `?` still keeps what was done up to
/// there). Name what an operation is about (`of`), or that it may change any file a repair can (`tracked`), and add the paths it makes that were not known before (`made`).
struct Step {
    pending: Option<pc_core::journal::Pending>,
    created: Vec<String>,
}

impl Step {
    fn of(root: &std::path::Path, label: &str, scope: &[String]) -> Step {
        Step { pending: pc_core::journal::begin(root, label, scope), created: Vec::new() }
    }

    fn tracked(root: &std::path::Path, label: &str) -> Step {
        Step { pending: pc_core::journal::begin_tracked(root, label), created: Vec::new() }
    }

    fn made(&mut self, rel: impl Into<String>) {
        self.created.push(rel.into());
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        if let Some(pending) = self.pending.take() {
            let _ = pending.finish(&self.created);
        }
    }
}

/// What a path is called in a step's name.
fn short(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

/// Saves a file and checks it, so the page shows the problems of what was just saved.
#[tauri::command(async)]
fn write_file(app: State<App>, rel: String, text_value: String) -> Reply<Written> {
    let (root, _) = app.open()?;
    let previous = match fs_ops::read(&root, &rel) {
        Ok(Content::Text { text }) => Some(text),
        _ => None,
    };

    fs_ops::write_text(&root, &rel, &text_value).map_err(text)?;
    pc_core::history::record_now(&root, &rel, previous.as_deref(), &text_value);
    pc_core::journal::record_text(&root, &rel, previous.as_deref(), &text_value);

    let facts = check::collect_facts(&root);

    Ok(Written { located: locate(&rel), diagnostics: pc_core::ignore::filter(&root, check::check_text(&rel, &text_value, &app.reference, &facts)), stamp: fs_ops::stamp(&root, &rel) })
}

/// The earlier versions kept of a file, newest first.
#[tauri::command(async)]
fn file_history(app: State<App>, rel: String) -> Reply<Vec<pc_core::history::Version>> {
    let (root, _) = app.open()?;

    Ok(pc_core::history::list(&root, &rel))
}

#[tauri::command(async)]
fn read_version(app: State<App>, rel: String, id: u64) -> Reply<String> {
    let (root, _) = app.open()?;

    pc_core::history::read(&root, &rel, id).map_err(text)
}

/// Checks text that is not saved yet (what is being typed).
#[tauri::command(async)]
fn check_text(app: State<App>, rel: String, text_value: String) -> Reply<Vec<Diagnostic>> {
    let (root, _) = app.open()?;
    let facts = check::collect_facts(&root);

    Ok(pc_core::ignore::filter(&root, check::check_text(&rel, &text_value, &app.reference, &facts)))
}

/// The stamps of some files (nothing for one that is gone), to notice changes made by other programs.
#[tauri::command(async)]
fn stamps(app: State<App>, rels: Vec<String>) -> Reply<Vec<Option<String>>> {
    let (root, _) = app.open()?;

    Ok(rels.iter().map(|rel| fs_ops::stamp(&root, rel)).collect())
}

#[tauri::command(async)]
fn check_project(app: State<App>) -> Reply<ProjectProblems> {
    let (root, _) = app.open()?;
    let (files, pack) = check::check_project_layers(&root, &app.reference);

    Ok(ProjectProblems { files: pc_core::ignore::filter(&root, files), pack: pc_core::ignore::filter(&root, pack) })
}

/// The problems of a pack in two parts: what each file's own check gives (replaced as a file is typed in), and what comes from the pack as a whole.
#[derive(Serialize)]
struct ProjectProblems {
    files: Vec<Diagnostic>,
    pack: Vec<Diagnostic>,
}

#[tauri::command(async)]
fn create_entry(app: State<App>, rel: String, is_dir: bool) -> Reply<()> {
    let (root, _) = app.open()?;
    let _step = Step::of(&root, &format!("New {}", short(&rel)), &[rel.clone()]);

    if is_dir { fs_ops::create_dir(&root, &rel) } else { fs_ops::create_file(&root, &rel, "") }.map_err(text)
}

#[tauri::command(async)]
fn rename_entry(app: State<App>, from: String, to: String) -> Reply<()> {
    let (root, _) = app.open()?;
    let _step = Step::of(&root, &format!("Rename {} to {}", short(&from), short(&to)), &[from.clone(), to.clone()]);

    fs_ops::rename(&root, &from, &to).map_err(text)
}

/// The files a move would overwrite when the target already exists (a folder moved onto one of the same name is merged into it).
#[tauri::command(async)]
fn move_conflicts(app: State<App>, from: String, to: String) -> Reply<Vec<String>> {
    let (root, _) = app.open()?;

    fs_ops::move_conflicts(&root, &from, &to).map_err(text)
}

/// Moves a file or folder, merging into a folder of the same name; files already there are replaced or left as they are.
#[tauri::command(async)]
fn merge_move_entry(app: State<App>, from: String, to: String, replace: bool) -> Reply<fs_ops::Merged> {
    let (root, _) = app.open()?;
    let _step = Step::of(&root, &format!("Move {}", short(&from)), &[from.clone(), to.clone()]);

    fs_ops::merge_move(&root, &from, &to, replace).map_err(text)
}

// =================================================================
// Drag between Pack Creator windows
// =================================================================

/// What a window of the Pack Creator tells the others about the entry being dragged out of it: where it is, so a window it is dropped on can copy it. The drag itself carries only
/// the entry's path as text (that crosses between windows); this record says which pack the path is in.
#[derive(Serialize, serde::Deserialize, Clone)]
struct DragRecord {
    /// The folder of the pack the entry is in.
    root: String,
    rel: String,
    is_dir: bool,
    /// When the drag began, in milliseconds since 1970.
    at: u64,
}

fn drag_file() -> PathBuf {
    std::env::temp_dir().join("packcreator-drag.json")
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// A drag out of this window begins: the entry is written where the other windows can find it.
#[tauri::command(async)]
fn drag_begin(app: State<App>, rel: String, is_dir: bool) -> Reply<()> {
    let (root, _) = app.open()?;
    let record = DragRecord { root: root.display().to_string(), rel, is_dir, at: now_ms() };

    std::fs::write(drag_file(), serde_json::to_string(&record).map_err(text)?).map_err(text)
}

/// The drag out of this window is over (dropped or not): the record is removed, if it is this window's.
#[tauri::command(async)]
fn drag_end(app: State<App>) -> Reply<()> {
    let (root, _) = app.open()?;

    if let Ok(raw) = std::fs::read_to_string(drag_file()) {
        if serde_json::from_str::<DragRecord>(&raw).is_ok_and(|r| std::fs::canonicalize(&r.root).ok() == std::fs::canonicalize(&root).ok()) {
            let _ = std::fs::remove_file(drag_file());
        }
    }

    Ok(())
}

/// The entry another window of the Pack Creator is dragging, when one began a moment ago in a pack other than this one.
#[tauri::command(async)]
fn drag_peek(app: State<App>) -> Reply<Option<DragRecord>> {
    let (root, _) = app.open()?;
    let Ok(raw) = std::fs::read_to_string(drag_file()) else { return Ok(None) };
    let Ok(record) = serde_json::from_str::<DragRecord>(&raw) else { return Ok(None) };

    /* A drag lasts seconds; an old record is a drag that ended somewhere else. */
    let fresh = now_ms().saturating_sub(record.at) < 5 * 60 * 1000;
    let other = std::fs::canonicalize(&record.root).ok() != std::fs::canonicalize(&root).ok();
    let is_pack = PathBuf::from(&record.root).join(pc_core::project::META_DIR).is_dir() || PathBuf::from(&record.root).join("pack.mcmeta").is_file();

    Ok((fresh && other && is_pack).then_some(record))
}

/// The files that copying a dragged entry into a folder of this pack would overwrite.
#[tauri::command(async)]
fn drag_copy_conflicts(app: State<App>, record: DragRecord, folder: String) -> Reply<Vec<String>> {
    let (root, _) = app.open()?;

    fs_ops::copy_from_conflicts(&PathBuf::from(&record.root), &record.rel, &root, &folder).map_err(text)
}

/// Copies a dragged entry of another pack into a folder of this one, merging folders; a file already there is replaced or left as it is.
#[tauri::command(async)]
fn drag_copy(app: State<App>, record: DragRecord, folder: String, replace: bool) -> Reply<fs_ops::Copied> {
    let (root, _) = app.open()?;
    let name = short(&record.rel).to_string();
    let _step = Step::of(&root, &format!("Copy {name} from another window"), &[if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") }]);

    fs_ops::copy_from_pack(&PathBuf::from(&record.root), &record.rel, &root, &folder, replace).map_err(text)
}

/// Problems set aside on purpose.
#[tauri::command(async)]
fn ignored_list(app: State<App>) -> Reply<Vec<pc_core::ignore::Rule>> {
    let (root, _) = app.open()?;

    Ok(pc_core::ignore::load(&root))
}

/// Starts ignoring a problem: this one (its file and message too), a kind in one file (the file only), or a kind everywhere (neither).
#[tauri::command(async)]
fn ignore_add(app: State<App>, code: String, file: Option<String>, message: Option<String>) -> Reply<()> {
    let (root, _) = app.open()?;

    pc_core::ignore::add(&root, pc_core::ignore::Rule { code, file, message }).map_err(text)
}

#[tauri::command(async)]
fn ignore_remove(app: State<App>, index: usize) -> Reply<()> {
    let (root, _) = app.open()?;

    pc_core::ignore::remove(&root, index).map_err(text)
}

// =================================================================
// Repairs, and the skeleton id of one file
// =================================================================

/// Makes every certain repair of the pack's problems (or of one file's): the quick fixes marked safe and the whole-file actions.
#[tauri::command(async)]
fn fix_all_problems(app: State<App>, rel: Option<String>) -> Reply<pc_core::fixes::Applied> {
    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, &match rel.as_deref() { Some(file) if !file.is_empty() => format!("Fix problems in {}", short(file)), _ => "Fix problems in the pack".to_string() });

    Ok(pc_core::fixes::fix_all(&root, &app.reference, rel.as_deref()))
}

/// Does what a problem's repair button says to its file.
#[tauri::command(async)]
fn apply_problem_action(app: State<App>, rel: String, action: String) -> Reply<String> {
    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, &format!("Repair {}", short(&rel)));

    pc_core::fixes::apply_action(&root, &rel, &action).map_err(text)
}

/// The skeleton id of a model or an animation file, whose it is, and the ids to choose from.
#[tauri::command(async)]
fn skeleton_file(app: State<App>, rel: String) -> Reply<pc_core::skeleton_ids::FileSkeleton> {
    let (root, _) = app.open()?;

    pc_core::skeleton_ids::of_file(&root, &rel).map_err(text)
}

/// Gives a model or animation file a skeleton id (and the other files of the same girl too, with `with_others`).
#[tauri::command(async)]
fn skeleton_set_file(app: State<App>, rel: String, id: String, with_others: bool) -> Reply<pc_core::skeleton_ids::Written> {
    let (root, _) = app.open()?;
    let _step = if with_others { Step::tracked(&root, &format!("Skeleton id of {} and its files", short(&rel))) } else { Step::of(&root, &format!("Skeleton id of {}", short(&rel)), &[rel.clone()]) };

    pc_core::skeleton_ids::set_file(&root, &rel, &id, with_others).map_err(text)
}

#[tauri::command(async)]
fn delete_entry(app: State<App>, rel: String) -> Reply<()> {
    let (root, _) = app.open()?;
    let _step = Step::of(&root, &format!("Delete {}", short(&rel)), &[rel.clone()]);

    fs_ops::delete(&root, &rel).map_err(text)
}

// =================================================================
// New files
// =================================================================

#[derive(Deserialize)]
struct NewFile {
    kind: FileKind,
    id: String,
    /// For a girl.
    name: Option<String>,
    archetype: Option<String>,
    body_type: Option<String>,
    tame_item: Option<String>,
    /// A scene's type, a trait's category or a dialogue's topic.
    option: Option<String>,
}

/// What a new scene holds: its layout, with the settings of a plain scene of this type (no second data file).
fn scene_body(namespace: &str, id: &str, scene_type: &str) -> String {
    pc_core::scene_settings::new_scene(namespace, id, scene_type).1
}

/// Makes a new girl, scene, trait or dialogue file in the pack's own namespace, and gives back its path. A scene is its layout, with its settings in it.
#[tauri::command(async)]
fn new_file(app: State<App>, request: NewFile) -> Reply<String> {
    let (root, meta) = app.open()?;
    let rel = templates::path_for(&meta, &request.kind, &request.id).map_err(text)?;
    let option = request.option.clone().unwrap_or_default();

    let body = match request.kind {
        FileKind::Girl => {
            let name = request.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| request.id.clone());
            let body_type = request.body_type.clone().ok_or("Choose a body type: it decides which scenes fit her.")?;

            templates::girl(&GirlSpec {
                id: &request.id,
                name: &name,
                archetype: request.archetype.as_deref().unwrap_or("settler"),
                body_type: &body_type,
                tame_item: request.tame_item.as_deref().filter(|t| !t.is_empty()).unwrap_or("minecraft:allium"),
                hitbox_height: 1.8,
            })
        }
        FileKind::Scene => scene_body(&meta.namespace, &request.id, if option.is_empty() { "on_player" } else { &option }),
        FileKind::Trait => templates::trait_file(if option.is_empty() { "interaction" } else { &option }),
        FileKind::Dialogue => templates::dialogue(if option.is_empty() { "chat" } else { &option }),
        FileKind::Social => templates::social(if option.is_empty() { "line" } else { &option }),
        _ => return Err("That kind of file cannot be made from a template.".into()),
    };

    let _step = Step::of(&root, &format!("New {}", short(&rel)), &[rel.clone()]);

    fs_ops::create_file(&root, &rel, &body).map_err(text)?;
    Ok(rel)
}

// =================================================================
// Getting a pack out
// =================================================================

/// Saves the pack as a zip. Returns how many files went in.
#[tauri::command(async)]
fn export_zip(app: State<App>, destination: String) -> Reply<usize> {
    let (root, _) = app.open()?;

    pc_core::export::zip_pack(&root, &PathBuf::from(destination)).map_err(text_of)
}

/// Copies the pack into a world's datapacks folder. Returns where it went.
#[tauri::command(async)]
fn install_pack(app: State<App>, world: String) -> Reply<String> {
    let (root, meta) = app.open()?;
    let folder = project::folder_name(&meta.name);

    pc_core::export::install(&root, &PathBuf::from(world), &folder).map(|p| p.to_string_lossy().to_string()).map_err(text_of)
}

/// Where Minecraft keeps its worlds, when that folder is there, to start the world picker in.
#[tauri::command(async)]
fn saves_dir() -> Option<String> {
    let appdata = std::env::var("APPDATA").ok()?;
    let saves = PathBuf::from(appdata).join(".minecraft").join("saves");

    saves.is_dir().then(|| saves.to_string_lossy().to_string())
}

// =================================================================
// Finding, copying, showing
// =================================================================

#[derive(Serialize)]
struct SearchHit {
    rel: String,
    line: usize,
    column: usize,
    /// The line the match is on, trimmed.
    preview: String,
    /// Where the match is in that preview (characters), to show it marked.
    start: usize,
    length: usize,
}

/// Looks for text in every text file of the pack (up to 500 matches).
#[tauri::command(async)]
fn search_text(app: State<App>, query: String, case_sensitive: bool) -> Reply<Vec<SearchHit>> {
    let (root, _) = app.open()?;
    let mut hits = Vec::new();

    if query.is_empty() {
        return Ok(hits);
    }

    let needle: Vec<char> = if case_sensitive { query.chars().collect() } else { query.to_lowercase().chars().collect() };

    'files: for rel in check::walk(&root) {
        let Ok(path) = fs_ops::resolve(&root, &rel) else { continue };

        if std::fs::metadata(&path).map_or(true, |m| m.len() > 4 * 1024 * 1024) {
            continue;
        }

        let Ok(text) = std::fs::read_to_string(&path) else { continue };

        for (index, line) in text.lines().enumerate() {
            let chars: Vec<char> = if case_sensitive { line.chars().collect() } else { line.to_lowercase().chars().collect() };
            let original: Vec<char> = line.chars().collect();

            /* Lower casing can change a line's length (rare letters); then the match is skipped rather than marked in the wrong place. */
            if chars.len() != original.len() || chars.len() < needle.len() {
                continue;
            }

            let mut at = 0;

            while at + needle.len() <= chars.len() {
                if chars[at..at + needle.len()] == needle[..] {
                    /* The preview starts a little before the match, so a long line still shows it. */
                    let from = at.saturating_sub(40);
                    let preview: String = original[from..(at + needle.len() + 80).min(original.len())].iter().collect();

                    hits.push(SearchHit { rel: rel.clone(), line: index + 1, column: at + 1, preview, start: at - from, length: needle.len() });

                    if hits.len() >= 500 {
                        break 'files;
                    }

                    at += needle.len();
                } else {
                    at += 1;
                }
            }
        }
    }

    Ok(hits)
}

/// Replaces text in the named files; gives the number of places changed.
#[tauri::command(async)]
fn replace_in_files(app: State<App>, query: String, replacement: String, case_sensitive: bool, files: Vec<String>) -> Reply<usize> {
    let (root, _) = app.open()?;
    let _step = Step::of(&root, &format!("Replace \"{query}\" with \"{replacement}\" in {} file{}", files.len(), if files.len() == 1 { "" } else { "s" }), &files);
    let mut count = 0;

    if query.is_empty() {
        return Ok(0);
    }

    for rel in files {
        let Ok(Content::Text { text }) = fs_ops::read(&root, &rel) else { continue };
        let (changed, n) = if case_sensitive {
            (text.replace(&query, &replacement), text.matches(&query).count())
        } else {
            /* Case-blind: find the matches in a lower-cased copy and cut the same characters from the original. */
            let lower: Vec<char> = text.to_lowercase().chars().collect();
            let original: Vec<char> = text.chars().collect();
            let needle: Vec<char> = query.to_lowercase().chars().collect();

            if lower.len() != original.len() {
                continue;
            }

            let mut out = String::new();
            let mut at = 0;
            let mut n = 0;

            while at < original.len() {
                if at + needle.len() <= lower.len() && lower[at..at + needle.len()] == needle[..] {
                    out.push_str(&replacement);
                    at += needle.len();
                    n += 1;
                } else {
                    out.push(original[at]);
                    at += 1;
                }
            }

            (out, n)
        };

        if n > 0 {
            fs_ops::write_text(&root, &rel, &changed).map_err(text_of)?;
            pc_core::history::record_now(&root, &rel, Some(&text), &changed);
            count += n;
        }
    }

    Ok(count)
}

fn copy_recursively(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;

        for entry in std::fs::read_dir(from)? {
            let entry = entry?;

            copy_recursively(&entry.path(), &to.join(entry.file_name()))?;
        }

        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Copies a file or folder beside itself (`name_copy.json`, `name_copy_2.json`), and gives the new path.
#[tauri::command(async)]
fn duplicate_entry(app: State<App>, rel: String) -> Reply<String> {
    let (root, _) = app.open()?;
    let source = fs_ops::resolve(&root, &rel).map_err(text_of)?;
    let (parent, name) = rel.rsplit_once('/').map(|(p, n)| (format!("{p}/"), n.to_string())).unwrap_or((String::new(), rel.clone()));
    let (stem, ext) = if source.is_dir() { (name.clone(), String::new()) } else { name.rsplit_once('.').map(|(s, e)| (s.to_string(), format!(".{e}"))).unwrap_or((name.clone(), String::new())) };
    let mut candidate = format!("{parent}{stem}_copy{ext}");
    let mut n = 2;

    while fs_ops::resolve(&root, &candidate).map_err(text_of)?.exists() {
        candidate = format!("{parent}{stem}_copy_{n}{ext}");
        n += 1;
    }

    let target = fs_ops::resolve(&root, &candidate).map_err(text_of)?;
    let mut step = Step::of(&root, &format!("Duplicate {}", short(&rel)), &[]);

    step.made(candidate.clone());
    copy_recursively(&source, &target).map_err(|e| format!("{rel} could not be copied: {e}"))?;
    Ok(candidate)
}

/// A file that came from outside: where it goes inside the folder it is put in, and its bytes as base64.
#[derive(Deserialize)]
struct Incoming {
    rel: String,
    data: String,
}

/// The first free name for something put into `folder`: its own if that is free, else `name (2)`, `name (3)` ... (before the extension, for a file).
fn free_name(root: &std::path::Path, folder: &str, name: &str, is_dir: bool) -> Result<String, String> {
    let (stem, ext) = if is_dir { (name.to_string(), String::new()) } else { name.rsplit_once('.').map(|(s, e)| (s.to_string(), format!(".{e}"))).unwrap_or((name.to_string(), String::new())) };
    let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
    let mut candidate = name.to_string();
    let mut n = 2;

    while fs_ops::resolve(root, &format!("{prefix}{candidate}")).map_err(text_of)?.exists() {
        candidate = format!("{stem} ({n}){ext}");
        n += 1;
    }

    Ok(candidate)
}

/// Puts files from outside the Pack Creator (dragged in from Explorer, or pasted) into a folder of the pack. A dropped folder keeps the folders inside it. Nothing that is already
/// there is replaced: a name that is taken gets ` (2)` after it, as Explorer does.
///
/// @return the names (relative to the pack) of what was made at the top: one for each dropped file or folder
#[tauri::command(async)]
fn import_files(app: State<App>, folder: String, files: Vec<Incoming>) -> Reply<Vec<String>> {
    let (root, _) = app.open()?;
    let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
    let mut tops: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut made = Vec::new();
    let mut step = Step::of(&root, "Add files to the pack", &[]);

    for file in files {
        let parts: Vec<&str> = file.rel.split('/').filter(|part| !part.is_empty()).collect();

        let Some(first) = parts.first() else { continue };

        for part in &parts {
            if let Some(problem) = fs_ops::name_problem(part) {
                return Err(format!("{} cannot be put in the pack: {problem}", file.rel));
            }
        }

        /* The top name is decided once for everything under it, so a dropped folder lands in one place and does not split over names. */
        let top = match tops.get(*first) {
            Some(top) => top.clone(),
            None => {
                let chosen = free_name(&root, &folder, first, parts.len() > 1)?;

                made.push(format!("{prefix}{chosen}"));
                step.made(format!("{prefix}{chosen}"));
                tops.insert(first.to_string(), chosen.clone());
                chosen
            }
        };

        let inside = if parts.len() > 1 { format!("/{}", parts[1..].join("/")) } else { String::new() };
        let rel = format!("{prefix}{top}{inside}");
        let bytes = base64::engine::general_purpose::STANDARD.decode(file.data.as_bytes()).map_err(|e| format!("{} could not be read: {e}", file.rel))?;
        let target = fs_ops::resolve(&root, &rel).map_err(text_of)?;

        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{rel} could not be made: {e}"))?;
        }

        fs_ops::write_bytes(&root, &rel, &bytes).map_err(text)?;
    }

    Ok(made)
}

/// Copies a file or folder of the pack into another folder of it (a copy and paste in the tree). The name is its own if it is free there, else ` (2)` after it.
#[tauri::command(async)]
fn copy_into(app: State<App>, rel: String, folder: String) -> Reply<String> {
    let (root, _) = app.open()?;
    let source = fs_ops::resolve(&root, &rel).map_err(text_of)?;
    let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();

    if source.is_dir() && (folder == rel || folder.starts_with(&format!("{rel}/"))) {
        return Err(format!("{rel} cannot be copied into itself."));
    }

    let chosen = free_name(&root, &folder, &name, source.is_dir())?;
    let target_rel = if folder.is_empty() { chosen } else { format!("{folder}/{chosen}") };
    let target = fs_ops::resolve(&root, &target_rel).map_err(text_of)?;
    let mut step = Step::of(&root, &format!("Copy {name}"), &[]);

    step.made(target_rel.clone());
    copy_recursively(&source, &target).map_err(|e| format!("{rel} could not be copied: {e}"))?;
    Ok(target_rel)
}

/// Puts files and folders of the pack on the Windows clipboard, so they can be pasted into Explorer or another program: a copy, or a cut (the pasting program moves them).
#[tauri::command(async)]
fn copy_to_clipboard(app: State<App>, rels: Vec<String>, cut: bool) -> Reply<()> {
    let (root, _) = app.open()?;
    let mut paths = Vec::new();

    for rel in &rels {
        paths.push(fs_ops::resolve(&root, rel).map_err(text_of)?);
    }

    clipboard::put_files(&paths, cut).map_err(|e| format!("Nothing was copied: {e}."))
}

/// Shows a file or folder of the pack in Windows Explorer.
#[tauri::command(async)]
fn reveal_in_explorer(app: State<App>, rel: String) -> Reply<()> {
    use std::os::windows::process::CommandExt;

    let (root, _) = app.open()?;
    let path = if rel.is_empty() { root.clone() } else { fs_ops::resolve(&root, &rel).map_err(text_of)? };
    let argument = if path.is_dir() { path.display().to_string() } else { format!("/select,{}", path.display()) };

    std::process::Command::new("explorer").raw_arg(argument.replace('/', "\\")).spawn().map_err(|e| format!("Explorer could not be opened: {e}"))?;
    Ok(())
}

// =================================================================
// The scene simulator
// =================================================================

#[derive(Serialize)]
struct BundledModel {
    model: pc_core::strut_model::Model,
    texture: String,
}

/// The game's own bed (`girl_bed`), shipped with the Pack Creator so the simulator lies her on the same bed as the game.
#[tauri::command(async)]
fn bundled_bed() -> Reply<BundledModel> {
    let model = pc_core::strut_model::read(include_bytes!("../resources/girl_bed.strutmodel")).map_err(text)?;

    Ok(BundledModel { model, texture: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(include_bytes!("../resources/girl_bed.png"))) })
}

/// The game's armour texture (the atlas every armour model is painted on), as a data URL.
#[tauri::command(async)]
fn bundled_armour_texture() -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(include_bytes!("../resources/armor.png")))
}

/// The base mod's male model, which every scene of the new layout plays together with the girl.
#[tauri::command(async)]
fn bundled_male() -> pc_core::strut_model::Model {
    pc_core::scene_split::male_model()
}

#[derive(Serialize)]
struct SimGirl {
    id: String,
    file: String,
    body_type: Option<String>,
    /// The path of her skeleton's id (`dragon` for `mypack:dragon`) when she has one of the pack's own; the files made for her skeleton are named with it.
    skeleton: Option<String>,
    /// The full id of her skeleton (`pleasurehorizons:bia`): her model's, else the game's skeleton of her body type. A scene's layout says which skeletons may fill its roles.
    skeleton_id: Option<String>,
    /// One of the game's own base girls, shipped with the Pack Creator as an example.
    example: bool,
    /// Whether she has a model to show (a girl without one cannot be simulated).
    has_model: bool,
}

fn body_type_of(text: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v["components"]["pleasurehorizons:body"]["body_type"].as_str().map(String::from))
}

/// The game's base girls, to try scenes on.
#[tauri::command(async)]
fn example_girls() -> Vec<SimGirl> {
    let mut girls: Vec<SimGirl> = examples::names()
        .into_iter()
        .filter_map(|name| {
            let id = name.strip_prefix("data/pleasurehorizons/girls/")?.strip_suffix(".json")?.to_string();

            let body_type = examples::text(&name).and_then(|t| body_type_of(&t));
            let model = examples::bytes(&format!("assets/pleasurehorizons/{}", pc_core::paths::girl_model("nude", &id))).or_else(|| examples::bytes(&format!("assets/pleasurehorizons/{}", pc_core::paths::girl_model_old("nude", &id)))).and_then(|b| pc_core::strut_model::read(&b).ok()).and_then(|m| m.skeleton_id);
            let skeleton_id = model.or_else(|| body_type.as_ref().map(|b| format!("pleasurehorizons:{b}")));

            Some(SimGirl { body_type, skeleton_id, skeleton: None, file: format!("{}{name}", examples::PREFIX), id, example: true, has_model: true })
        })
        .collect();

    girls.sort_by(|a, b| a.id.cmp(&b.id));
    girls
}

#[derive(Serialize)]
struct ExampleScene {
    id: String,
    file: String,
}

/// The game's own scenes, to play on the girls they fit.
#[tauri::command(async)]
fn example_scenes() -> Vec<ExampleScene> {
    let mut scenes: Vec<ExampleScene> = examples::names()
        .into_iter()
        .filter_map(|name| {
            let id = name.strip_prefix("data/pleasurehorizons/scenes/")?.strip_suffix(".json")?.to_string();

            Some(ExampleScene { id, file: format!("{}{name}", examples::PREFIX) })
        })
        .collect();

    scenes.sort_by(|a, b| a.id.cmp(&b.id));
    scenes
}

/// The girls of this pack, for the scene simulator to choose from.
#[tauri::command(async)]
fn sim_girls(app: State<App>) -> Reply<Vec<SimGirl>> {
    let (root, _) = app.open()?;
    let mut girls = Vec::new();
    let all_files = check::walk(&root);

    for rel in all_files.iter() {
        let rel = rel.clone();
        let located = locate(&rel);

        if located.kind != FileKind::Girl {
            continue;
        }

        let body_type = match fs_ops::read(&root, &rel) {
            Ok(Content::Text { text }) => body_type_of(&text),
            _ => None,
        };

        let id = located.id.unwrap_or_default();
        let has_model = ["nude", "dressed"].iter().any(|kind| all_files.iter().any(|f| f.ends_with(&format!("/{}", pc_core::paths::girl_model(kind, &id))) || f.ends_with(&format!("/{}", pc_core::paths::girl_model_old(kind, &id)))));

        let skeleton = pc_core::skeleton_ids::girl_skeleton_in(&root, &all_files, &id).filter(|s| pc_core::skeleton_ids::is_custom(s)).map(|s| s.split_once(':').map_or(s.clone(), |(_, p)| p.to_string()));

        let skeleton_id = pc_core::skeleton_ids::girl_skeleton_in(&root, &all_files, &id).or_else(|| body_type.as_ref().map(|b| format!("pleasurehorizons:{b}")));

        girls.push(SimGirl { id, file: rel, body_type, skeleton, skeleton_id, example: false, has_model });
    }

    Ok(girls)
}

#[derive(Serialize)]
struct SimFiles {
    nude: Option<String>,
    dressed: Option<String>,
    texture: Option<String>,
    /// The animation files she plays a scene from, in the game's lookup order (hers for the scene, the shared one, her base file, the shared base).
    animations: Vec<String>,
    /// Her event bindings in layers, the skeleton's first and hers after (hers win): empty for a girl whose bindings are one file.
    binding_layers: Vec<String>,
    /// For a scene in the new layout (one with a layout file): the male's clip files, in the order they are looked up. Empty for a scene that is not split.
    male_animations: Vec<String>,
    bindings: Option<String>,
    sounds_json: Vec<String>,
}

/// The path of the skeleton a girl's model carries (`jenny` for `pleasurehorizons:jenny`): from the model's own id, or her body type when it has none.
fn skeleton_path(root: &std::path::Path, from_zip: bool, model: Option<String>, body_type: Option<&str>) -> Option<String> {
    let from_model = (!from_zip).then_some(()).and(model).and_then(|rel| std::fs::read(root.join(rel)).ok()).and_then(|b| pc_core::strut_model::read(&b).ok()).and_then(|m| m.skeleton_id);

    from_model.map(|id| id.split_once(':').map_or(id.clone(), |(_, p)| p.to_string())).or_else(|| body_type.filter(|b| !b.is_empty()).map(str::to_string))
}

/// The files of one girl that a simulation of one scene needs.
#[tauri::command(async)]
fn sim_files(app: State<App>, scene_id: String, girl_id: String, example: Option<bool>, body_type: Option<String>) -> Reply<SimFiles> {
    /* An example girl's files are in the zip, under the names the game keeps them by. */
    let from_zip = example == Some(true);
    let (root, files): (PathBuf, Vec<String>) = if from_zip {
        (PathBuf::new(), examples::names())
    } else {
        let (root, _) = app.open()?;
        let files = check::walk(&root);

        (root, files)
    };

    let _ = root;
    let tag = |f: &String| if from_zip { format!("{}{f}", examples::PREFIX) } else { f.clone() };
    let find = |suffix: String| files.iter().find(|f| (from_zip || f.contains("/asset_sync/")) && f.ends_with(&suffix)).map(tag);
    let at = |suffix: String| files.iter().find(|f| f.ends_with(&suffix)).map(tag);
    /* A file where format 3 keeps it, or where it was kept before (a pack not yet updated, or the examples). */
    let find_either = |new: String, old: String| find(format!("/{new}")).or_else(|| find(format!("/{old}")));
    let mut animations = Vec::new();

    /* The files the game looks a clip up in, in its order: her own file of the scene, the file for her skeleton (her body type: `<scene>.<skeleton>.strutanim`), the shared file of the
       scene, then her base file and the shared base. Her own beats her skeleton's, which beats the shared one. */
    /* A scene in the new layout has a layout file and a folder for each role: the girl's clips come from her own file, then her skeleton's; the male's from the file made for
       her (when the male moves differently with her), then the male's. */
    let mut male_animations = Vec::new();
    let mut order = Vec::new();

    if at(format!("/strut/scenes/{scene_id}.strutscene")).is_some() {
        let skeleton = skeleton_path(&root, from_zip, find_either(pc_core::paths::girl_model("nude", &girl_id), pc_core::paths::girl_model_old("nude", &girl_id)).or_else(|| find_either(pc_core::paths::girl_model("dressed", &girl_id), pc_core::paths::girl_model_old("dressed", &girl_id))), body_type.as_deref());

        order.push(format!("/strut/animations/scenes/{scene_id}/host/characters/{girl_id}.strutanim"));
        order.push(format!("/strut/animations/scenes/{scene_id}/host/owners/{girl_id}.strutanim"));

        if let Some(skeleton) = skeleton {
            order.push(format!("/strut/animations/scenes/{scene_id}/host/skeletons/{skeleton}.strutanim"));
        }

        for suffix in [format!("/strut/animations/scenes/{scene_id}/male/characters/{girl_id}.strutanim"), format!("/strut/animations/scenes/{scene_id}/male/owners/{girl_id}.strutanim"), format!("/strut/animations/scenes/{scene_id}/male/skeletons/male.strutanim")] {
            if let Some(found) = find(suffix) {
                male_animations.push(found);
            }
        }
    }

    order.push(format!("/strut/animations/scenes/{scene_id}-{girl_id}.strutanim"));

    if let Some(body) = body_type.as_deref().filter(|body| !body.is_empty()) {
        order.push(format!("/strut/animations/scenes/{scene_id}.{body}.strutanim"));
    }

    order.push(format!("/strut/animations/scenes/{scene_id}.strutanim"));
    /* Her everyday clips: her own file, her skeleton's (the clip set `base`), then the older single files. */
    order.push(format!("/strut/animations/base/characters/{girl_id}.strutanim"));
    order.push(format!("/strut/animations/base/owners/{girl_id}.strutanim"));

    if let Some(skeleton) = skeleton_path(&root, from_zip, find_either(pc_core::paths::girl_model("nude", &girl_id), pc_core::paths::girl_model_old("nude", &girl_id)).or_else(|| find_either(pc_core::paths::girl_model("dressed", &girl_id), pc_core::paths::girl_model_old("dressed", &girl_id))), body_type.as_deref()) {
        order.push(format!("/strut/animations/base/skeletons/{skeleton}.strutanim"));
    }

    order.push(format!("/{}", pc_core::paths::girl_base(&girl_id)));
    order.push(format!("/{}", pc_core::paths::girl_base_old(&girl_id)));
    order.push(format!("/{}", pc_core::paths::SHARED_BASE));
    order.push(format!("/{}", pc_core::paths::SHARED_BASE_OLD));

    for suffix in order {
        if let Some(found) = find(suffix) {
            animations.push(found);
        }
    }

    /* The game's shared animations (the scene's own file and the base file) are in the game's jar, not in a pack: a girl without clips of her own plays them, so they are
       taken from the examples when the pack has none. */
    if !from_zip {
        for suffix in [format!("/strut/animations/scenes/{scene_id}.strutanim"), format!("/{}", pc_core::paths::SHARED_BASE), format!("/{}", pc_core::paths::SHARED_BASE_OLD)] {
            if !animations.iter().any(|a| a.ends_with(&suffix)) {
                if let Some(shared) = examples::names().into_iter().find(|n| n.ends_with(&suffix)) {
                    animations.push(format!("{}{shared}", examples::PREFIX));
                }
            }
        }
    }

    /* A pack's cues may play the game's own sounds (`pleasurehorizons:misc.pounding`): their definitions come first, so the pack's override them. */
    let mut sounds_json: Vec<String> = if from_zip { Vec::new() } else { examples::names().into_iter().filter(|n| n.ends_with("/sounds.json")).map(|n| format!("{}{n}", examples::PREFIX)).collect() };

    sounds_json.extend(if from_zip { at("/sounds.json".into()).into_iter().collect::<Vec<_>>() } else { files.iter().filter(|f| f.contains("/asset_sync/") && f.ends_with("/sounds.json")).cloned().collect::<Vec<_>>() });

    Ok(SimFiles {
        nude: find_either(pc_core::paths::girl_model("nude", &girl_id), pc_core::paths::girl_model_old("nude", &girl_id)),
        dressed: find_either(pc_core::paths::girl_model("dressed", &girl_id), pc_core::paths::girl_model_old("dressed", &girl_id)),
        texture: find(format!("/textures/entities/{girl_id}.png")),
        animations,
        male_animations,
        binding_layers: {
            let mut layers = Vec::new();

            if let Some(skeleton) = skeleton_path(&root, from_zip, find_either(pc_core::paths::girl_model("nude", &girl_id), pc_core::paths::girl_model_old("nude", &girl_id)).or_else(|| find_either(pc_core::paths::girl_model("dressed", &girl_id), pc_core::paths::girl_model_old("dressed", &girl_id))), body_type.as_deref()) {
                layers.extend(find(format!("/strut/event_bindings/skeletons/{skeleton}.json")));
            }

            layers.extend(find(format!("/strut/event_bindings/characters/{girl_id}.json")).or_else(|| find(format!("/strut/event_bindings/owners/{girl_id}.json"))));
            layers
        },
        bindings: find(format!("/strut/event_bindings/girls/{girl_id}.json")),
        sounds_json,
    })
}

/// A file of the pack as a data URL (a sound to play).
#[tauri::command(async)]
fn read_asset(app: State<App>, rel: String) -> Reply<String> {
    if let Some(path) = examples::strip(&rel) {
        let bytes = examples::bytes(path).ok_or_else(|| format!("{rel} is not one of the examples."))?;

        return Ok(format!("data:audio/ogg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)));
    }

    let (root, _) = app.open()?;
    let bytes = fs_ops::read_bytes(&root, &rel, 32 * 1024 * 1024).map_err(text)?;
    let mime = if rel.ends_with(".ogg") { "audio/ogg" } else if rel.ends_with(".png") { "image/png" } else { "application/octet-stream" };

    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

// =================================================================
// The game's log
// =================================================================

#[derive(Serialize)]
struct GameLogEntry {
    #[serde(flatten)]
    entry: pc_core::gamelog::Entry,
    /// The file of this pack the message is about, when there is one.
    file: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameLogView {
    path: String,
    /// How long ago the log was last written.
    age_seconds: Option<u64>,
    entries: Vec<GameLogEntry>,
    offer: Option<pc_core::gamelog::AssetOffer>,
    /// The files this pack has under asset sync, to compare with what the game offered.
    pack_files: usize,
}

/// The usual place of the game's log, when it is there.
#[tauri::command(async)]
fn game_log_default() -> Option<String> {
    let appdata = std::env::var("APPDATA").ok()?;
    let log = PathBuf::from(appdata).join(".minecraft").join("logs").join("latest.log");

    log.is_file().then(|| log.to_string_lossy().to_string())
}

/// Reads the end of the game's log and picks out what it says about Pleasure Horizons and Strut, tying each message to the pack file it names.
#[tauri::command(async)]
fn read_game_log(app: State<App>, path: String) -> Reply<GameLogView> {
    use std::io::{Read, Seek, SeekFrom};

    let (root, _) = app.open()?;
    let mut file = std::fs::File::open(&path).map_err(|e| format!("{path} could not be opened: {e}"))?;
    let metadata = file.metadata().map_err(text)?;
    let limit: u64 = 8 * 1024 * 1024;

    if metadata.len() > limit {
        file.seek(SeekFrom::Start(metadata.len() - limit)).map_err(text)?;
    }

    let mut bytes = Vec::new();

    file.read_to_end(&mut bytes).map_err(text)?;

    let report = pc_core::gamelog::parse(&String::from_utf8_lossy(&bytes));
    let entries = report
        .entries
        .into_iter()
        .map(|entry| {
            let file = entry.resource.as_deref().and_then(|id| id.split_once(':')).map(|(ns, rest)| format!("data/{ns}/{rest}")).filter(|rel| fs_ops::resolve(&root, rel).map_or(false, |p| p.is_file()));

            GameLogEntry { entry, file }
        })
        .collect();
    let pack_files = check::walk(&root).iter().filter(|f| f.contains("/asset_sync/")).count();
    let age_seconds = metadata.modified().ok().and_then(|m| m.elapsed().ok()).map(|d| d.as_secs());

    Ok(GameLogView { path, age_seconds, entries, offer: report.offer, pack_files })
}

// =================================================================
// The viewer
// =================================================================

/// What the viewer needs around one model or animation file: the girl it is for, her models, her texture and her animation files in this pack.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewerFiles {
    id: String,
    models: Vec<String>,
    texture: Option<String>,
    /// Her armour models (one for each slot) and the armour texture the pack has, if it has one.
    armour: Vec<String>,
    armour_texture: Option<String>,
    animations: Vec<String>,
    /// For an animation file made for a skeleton (`.../skeletons/<skeleton>.strutanim`, which is no girl's own): the girls who are on that skeleton, to show it on.
    girls: Vec<ViewerGirl>,
}

/// A girl a skeleton's animation can be shown on: her model files and her texture.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewerGirl {
    id: String,
    models: Vec<String>,
    texture: Option<String>,
    /// One of the game's own girls, shipped with the program.
    example: bool,
}

/// Works out the girl a model or animation file is for from its name (`strut/models/nude/<id>.strutmodel`, `strut/animations/base.<id>.strutanim`,
/// `strut/animations/scenes/<scene>-<id>.strutanim`) and finds her other files in the pack.
#[tauri::command(async)]
fn viewer_files(app: State<App>, rel: String) -> Reply<ViewerFiles> {
    let (root, _) = app.open()?;
    let name = rel.rsplit('/').next().unwrap_or("");
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    let armour = rel.contains("/strut/models/armour/");
    let id = if armour {
        rel.rsplit('/').nth(1).unwrap_or(stem).to_string()
    } else if rel.contains("/strut/models/") {
        stem.to_string()
    } else if let Some((_, girl)) = stem.rsplit_once('-') {
        girl.to_string()
    } else if let Some(girl) = stem.strip_prefix("base.") {
        girl.to_string()
    } else {
        stem.to_string()
    };

    let files = check::walk(&root);
    let in_sync = |f: &String, part: &str| f.contains("/asset_sync/") && f.contains(part);
    let mut models: Vec<String> = Vec::new();

    for kind in ["nude", "dressed"] {
        let (wanted, old) = (format!("/{}", pc_core::paths::girl_model(kind, &id)), format!("/{}", pc_core::paths::girl_model_old(kind, &id)));

        models.extend(files.iter().filter(|f| f.ends_with(&wanted) || f.ends_with(&old)).cloned());
    }

    /* Armour is painted on the armour atlas, not on the girl's skin: the pack's own, or the game's (the viewer has that built in). */
    let texture = if armour { files.iter().find(|f| f.ends_with("/textures/armor/armor.png")).cloned() } else { files.iter().find(|f| f.ends_with(&format!("/textures/entities/{id}.png"))).cloned() };
    let animations: Vec<String> = files
        .iter()
        .filter(|f| in_sync(f, "/strut/animations/") && f.ends_with(".strutanim"))
        .filter(|f| {
            let n = f.rsplit('/').next().unwrap_or("");

            n == format!("{id}.strutanim") && f.contains("/animations/base/characters/") || n == format!("base.{id}.strutanim") || n.ends_with(&format!("-{id}.strutanim")) || n == "base.strutanim" || f.contains(&format!("/scenes/")) && f.contains(&format!("/characters/{id}.strutanim"))
        })
        .cloned()
        .collect();

    let armour: Vec<String> = if armour { Vec::new() } else { files.iter().filter(|f| f.contains(&format!("/strut/models/armour/{id}/")) && f.ends_with(".strutmodel")).cloned().collect() };
    let armour_texture = files.iter().find(|f| f.ends_with("/textures/armor/armor.png")).cloned();

    /* A file for a skeleton is for every girl on it: the girls of the pack and the game's own who have that skeleton are offered to show it on. */
    let mut girls: Vec<ViewerGirl> = Vec::new();

    if rel.ends_with(".strutanim") && rel.contains("/skeletons/") && !rel.contains("/male/") {
        let path_of = |id: &str| id.split_once(':').map_or(id.to_string(), |(_, p)| p.to_string());
        let plan = pc_core::skeleton_ids::plan(&root, &Default::default());
        let mut found: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

        for a in plan.assignments.iter().filter(|a| a.kind == pc_core::skeleton_ids::Kind::Model && path_of(&a.id) == stem && a.rel.contains("/strut/models/entities/girls/")) {
            found.insert(a.character.clone());
        }

        for girl in found {
            let girl_models: Vec<String> = ["nude", "dressed"].iter().flat_map(|kind| files.iter().filter(|f| f.ends_with(&format!("/{}", pc_core::paths::girl_model(kind, &girl))) || f.ends_with(&format!("/{}", pc_core::paths::girl_model_old(kind, &girl)))).cloned().collect::<Vec<_>>()).collect();

            girls.push(ViewerGirl { texture: files.iter().find(|f| f.ends_with(&format!("/textures/entities/{girl}.png"))).cloned(), id: girl, models: girl_models, example: false });
        }

        for name in examples::names() {
            let Some(girl) = name.strip_prefix("data/pleasurehorizons/girls/").and_then(|n| n.strip_suffix(".json")) else { continue };

            if girls.iter().any(|g| g.id == girl) {
                continue;
            }

            let nude = format!("assets/pleasurehorizons/{}", pc_core::paths::girl_model("nude", girl));
            let old = format!("assets/pleasurehorizons/{}", pc_core::paths::girl_model_old("nude", girl));
            let Some(bytes) = examples::bytes(&nude).or_else(|| examples::bytes(&old)) else { continue };
            let own = pc_core::strut_model::read(&bytes).ok().and_then(|m| m.skeleton_id);
            let body = examples::text(&name).and_then(|t| body_type_of(&t));
            let skeleton = own.or_else(|| body.map(|b| format!("pleasurehorizons:{b}")));

            if skeleton.map_or(false, |s| path_of(&s) == stem) {
                let used = if examples::bytes(&nude).is_some() { nude } else { old };
                let dressed = format!("assets/pleasurehorizons/{}", pc_core::paths::girl_model("dressed", girl));
                let mut models = vec![format!("{}{used}", examples::PREFIX)];

                if examples::bytes(&dressed).is_some() {
                    models.push(format!("{}{dressed}", examples::PREFIX));
                }

                girls.push(ViewerGirl { id: girl.to_string(), models, texture: Some(format!("{}assets/pleasurehorizons/textures/entities/{girl}.png", examples::PREFIX)), example: true });
            }
        }
    }

    Ok(ViewerFiles { id: id.clone(), models, texture, armour, armour_texture, animations, girls })
}

/// The skeleton id every model and animation file of the pack should have, and the grouping of them. `choices` maps a girl or skeleton to an id a person picked instead.
#[tauri::command(async)]
fn skeleton_plan(app: State<App>, choices: std::collections::BTreeMap<String, String>) -> Reply<pc_core::skeleton_ids::Plan> {
    let (root, _) = app.open()?;

    Ok(pc_core::skeleton_ids::plan(&root, &choices))
}

/// Writes the skeleton ids of the plan (made with the same `choices`) into the models and animation files, keeping a copy of each original in `.packcreator/backups`.
#[tauri::command(async)]
fn skeleton_apply(app: State<App>, choices: std::collections::BTreeMap<String, String>) -> Reply<pc_core::skeleton_ids::Written> {
    let (root, _) = app.open()?;
    let plan = pc_core::skeleton_ids::plan(&root, &choices);
    let _step = Step::tracked(&root, "Give the models and animations their skeleton ids");

    pc_core::skeleton_ids::apply(&root, &plan.assignments).map_err(text)
}

/// Converts the pack to one model per participant (see `pc_core::pack_split`). With `apply` false it only says what it would do.
#[tauri::command(async)]
fn split_scenes(app: State<App>, apply: bool) -> Reply<pc_core::pack_split::Report> {
    let (root, _) = app.open()?;
    let _step = apply.then(|| Step::tracked(&root, "Update the pack"));

    pc_core::migrate::update(&root, apply).map_err(text)
}

/// What can be fixed in the models of the pack (see `pc_core::model_fixes`).
#[tauri::command(async)]
fn model_fixes_scan(app: State<App>) -> Reply<Vec<pc_core::model_fixes::Item>> {
    let (root, _) = app.open()?;

    Ok(pc_core::model_fixes::scan(&root))
}

/// Applies the chosen fixes, keeping what they replace so they can be undone with `undo_split_scenes`.
#[tauri::command(async)]
fn model_fixes_apply(app: State<App>, chosen: Vec<pc_core::model_fixes::Selection>) -> Reply<pc_core::model_fixes::Outcome> {
    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, "Fix the models");

    pc_core::model_fixes::apply(&root, &chosen).map_err(text)
}

/// Whether the pack is in an older format than this tool writes, and what updating it would do.
#[tauri::command(async)]
fn migration_status(app: State<App>) -> Reply<pc_core::migrate::Status> {
    let (root, _) = app.open()?;
    let meta = project::open(&root).map_err(text)?;

    Ok(pc_core::migrate::status(&root, &meta))
}

/// Puts back what a conversion (named by its stamp) changed.
#[tauri::command(async)]
fn undo_split_scenes(app: State<App>, stamp: String) -> Reply<usize> {
    let (root, _) = app.open()?;

    pc_core::pack_split::undo_split(&root, &stamp).map_err(text)
}

// =================================================================
// The undo history
// =================================================================

/// The steps of the project's undo history, oldest first, and how many are done.
#[tauri::command(async)]
fn journal_view(app: State<App>) -> Reply<pc_core::journal::View> {
    let (root, _) = app.open()?;

    Ok(pc_core::journal::view(&root))
}

/// Takes back the last step (None when there is none).
#[tauri::command(async)]
fn journal_undo(app: State<App>) -> Reply<Option<pc_core::journal::Applied>> {
    let (root, _) = app.open()?;

    pc_core::journal::undo(&root).map_err(text)
}

/// Does again the step taken back last (None when there is none).
#[tauri::command(async)]
fn journal_redo(app: State<App>) -> Reply<Option<pc_core::journal::Applied>> {
    let (root, _) = app.open()?;

    pc_core::journal::redo(&root).map_err(text)
}

/// Goes to the state after `cursor` steps.
#[tauri::command(async)]
fn journal_goto(app: State<App>, cursor: usize) -> Reply<Option<pc_core::journal::Applied>> {
    let (root, _) = app.open()?;

    pc_core::journal::goto(&root, cursor).map_err(text)
}

/// Removes clips from an animation file. A copy of the file as it was is kept in the project's `.packcreator/backups` folder, and the new file must read back before it replaces the old.
#[tauri::command(async)]
fn delete_clips(app: State<App>, rel: String, clips: Vec<String>) -> Reply<Vec<pc_core::strut_anim::Clip>> {
    let (root, _) = app.open()?;
    let bytes = fs_ops::read_bytes(&root, &rel, 64 * 1024 * 1024).map_err(text)?;
    let edited = pc_core::strut_anim::remove_clips(&bytes, &clips).map_err(|e| format!("{rel} was not changed: {e}"))?;
    let left = pc_core::strut_anim::read(&edited).map_err(|e| format!("{rel} was not changed: the file did not read back ({e})"))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let folder = root.join(project::META_DIR).join("backups").join(rel.replace(['/', '\\', ':'], "~"));
    let _step = Step::of(&root, &format!("Delete {} clip{} of {}", clips.len(), if clips.len() == 1 { "" } else { "s" }, short(&rel)), &[rel.clone()]);

    std::fs::create_dir_all(&folder).map_err(text)?;
    std::fs::write(folder.join(format!("{stamp}.strutanim")), &bytes).map_err(text)?;
    fs_ops::write_bytes(&root, &rel, &edited).map_err(text)?;

    Ok(left)
}

/// Renames clips of an animation file (`renames` is old name, new name). A copy of the file as it was is kept in the project's backups, and a scene layout that lists a clip under
/// its old name is changed to the new one, so the scene keeps finding it.
#[tauri::command(async)]
fn rename_clips(app: State<App>, rel: String, renames: Vec<(String, String)>) -> Reply<Vec<pc_core::strut_anim::Clip>> {
    let (root, _) = app.open()?;
    let bytes = fs_ops::read_bytes(&root, &rel, 64 * 1024 * 1024).map_err(text)?;
    let edited = pc_core::strut_anim::rename_clips(&bytes, &renames).map_err(|e| format!("{rel} was not changed: {e}"))?;
    let left = pc_core::strut_anim::read(&edited).map_err(|e| format!("{rel} was not changed: the file did not read back ({e})"))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let folder = root.join(project::META_DIR).join("backups").join(rel.replace(['/', '\\', ':'], "~"));
    let _step = Step::tracked(&root, &format!("Rename clips of {}", short(&rel)));

    std::fs::create_dir_all(&folder).map_err(text)?;
    std::fs::write(folder.join(format!("{stamp}.strutanim")), &bytes).map_err(text)?;
    fs_ops::write_bytes(&root, &rel, &edited).map_err(text)?;

    /* A layout names its clips: follow the rename. */
    for layout in check::walk(&root).into_iter().filter(|f| f.contains("/strut/scenes/") && f.ends_with(".strutscene")) {
        let Some(mut json) = std::fs::read_to_string(root.join(&layout)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
        let mut changed = false;

        if let Some(clips) = json.get_mut("clips").and_then(|c| c.as_object_mut()) {
            for (old, new) in &renames {
                if let Some(mut entry) = clips.remove(old) {
                    let name = new.trim().to_string();

                    /* The phase, variant and side come from the name, as the game reads them; an intro plays once. */
                    if let (Some((phase, side, variant)), Some(object)) = (pc_core::layers::clip_parts(&name), entry.as_object_mut()) {
                        object.insert("phase".into(), serde_json::json!(phase));
                        object.insert("variant".into(), serde_json::json!(variant));

                        match side {
                            Some(side) => object.insert("side".into(), serde_json::json!(side)),
                            None => object.remove("side"),
                        };

                        if phase == "intro" || phase == "solo_intro" {
                            object.insert("loop".into(), serde_json::json!("once"));
                        }
                    }

                    clips.insert(name, entry);
                    changed = true;
                }
            }
        }

        if changed {
            let _ = fs_ops::write_bytes(&root, &layout, (serde_json::to_string_pretty(&json).unwrap_or_default() + "\n").as_bytes());
        }
    }

    Ok(left)
}

/// Every scene with who it is for and its animation files.
#[tauri::command(async)]
fn scene_scopes(app: State<App>) -> Reply<Vec<pc_core::scope::SceneScope>> {
    let (root, _) = app.open()?;

    Ok(pc_core::scope::scopes(&root))
}

#[tauri::command(async)]
fn scene_make_skeleton_wide(app: State<App>, scene: String, girl: String) -> Reply<Vec<String>> {
    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, &format!("Make {scene} work for every girl on {girl}'s skeleton"));

    pc_core::scope::make_skeleton_wide(&root, &scene, &girl).map_err(text)
}

#[tauri::command(async)]
fn scene_make_girl_specific(app: State<App>, scene: String, girl: String, keep_original: bool) -> Reply<Vec<String>> {
    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, &format!("Make {scene} specific to {girl}"));

    pc_core::scope::make_girl_specific(&root, &scene, &girl, keep_original).map_err(text)
}

#[tauri::command(async)]
fn read_model(app: State<App>, rel: String) -> Reply<pc_core::strut_model::Model> {
    let bytes = match examples::strip(&rel) {
        Some(path) => examples::bytes(path).ok_or_else(|| format!("{rel} is not one of the examples."))?,
        None => {
            let (root, _) = app.open()?;

            fs_ops::read_bytes(&root, &rel, 64 * 1024 * 1024).map_err(text)?
        }
    };

    pc_core::strut_model::read(&bytes).map_err(|e| format!("{rel} cannot be read: {e}"))
}

/// What adding the basic soft bones to a model's physics file did.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicsAdded {
    /// The physics file written.
    path: String,
    /// The bones put in it.
    added: Vec<String>,
}

/// Puts the basic physics (chest, belly, cheeks, ass, found by name: flesh for a bone of meshes, a spring bone for a bone of cubes) in the physics file of a model, making the file if there is none. Bones the file already has are left alone.
#[tauri::command(async)]
fn add_basic_physics(app: State<App>, rel: String) -> Reply<PhysicsAdded> {
    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, &format!("Add basic physics to {}", short(&rel)));
    let path = if rel.contains("/strut/models/") && rel.ends_with(".strutmodel") {
        pc_core::paths::physics_of(&rel)
    } else {
        return Err(format!("{rel} is not a model in a pack's strut/models folder."));
    };
    let bytes = fs_ops::read_bytes(&root, &rel, 64 * 1024 * 1024).map_err(text)?;
    let model = pc_core::strut_model::read(&bytes).map_err(|e| format!("{rel} cannot be read: {e}"))?;
    let bones = pc_core::oldpack::physics_bones(&model);
    let existing = match fs_ops::read(&root, &path) {
        Ok(Content::Text { text }) => Some(text),
        _ => None,
    };

    match pc_core::oldpack::add_basic_physics(existing.as_deref(), &bones).map_err(text)? {
        Some((new_text, added)) => {
            fs_ops::write_text(&root, &path, &new_text).map_err(text)?;
            pc_core::history::record_now(&root, &path, existing.as_deref(), &new_text);

            Ok(PhysicsAdded { path, added })
        }
        None => Err("Nothing to add: no bone of this model has a name the basic physics knows (boobL, boobR, belly, cheekL, cheekR, assL, assR...), or its physics file already has them all.".to_string()),
    }
}

#[tauri::command(async)]
fn read_animation(app: State<App>, rel: String) -> Reply<Vec<pc_core::strut_anim::Clip>> {
    let bytes = match examples::strip(&rel) {
        Some(path) => examples::bytes(path).ok_or_else(|| format!("{rel} is not one of the examples."))?,
        None => {
            let (root, _) = app.open()?;

            fs_ops::read_bytes(&root, &rel, 64 * 1024 * 1024).map_err(text)?
        }
    };

    pc_core::strut_anim::read(&bytes).map_err(|e| format!("{rel} cannot be read: {e}"))
}

/// Replaces the cues (events) of one clip in an animation file. Only the events change; the keyframes are copied as they were.
#[tauri::command(async)]
fn save_clip_events(app: State<App>, rel: String, clip: String, events: Vec<pc_core::strut_anim::Event>) -> Reply<Vec<pc_core::strut_anim::Clip>> {
    let (root, _) = app.open()?;
    let _step = Step::of(&root, &format!("Edit the cues of {clip} in {}", short(&rel)), &[rel.clone()]);
    let bytes = fs_ops::read_bytes(&root, &rel, 64 * 1024 * 1024).map_err(text)?;
    let edited = pc_core::strut_anim::edit_events(&bytes, &[pc_core::strut_anim::ClipEvents { clip, events }]).map_err(|e| format!("{rel} was not changed: {e}"))?;

    /* What was written must read back: a file the game cannot read is never left behind. */
    let clips = pc_core::strut_anim::read(&edited).map_err(|e| format!("{rel} was not changed: the edited file did not read back ({e})"))?;

    fs_ops::write_bytes(&root, &rel, &edited).map_err(text)?;
    Ok(clips)
}

/// Every cue name the game's animations and this pack's animations fire, for suggestions while a cue is typed.
#[tauri::command(async)]
fn cue_names(app: State<App>) -> Reply<Vec<String>> {
    let (root, _) = app.open()?;
    let facts = check::collect_facts(&root);
    let mut names: std::collections::BTreeSet<String> = app.reference.known_cues.iter().cloned().collect();

    names.extend(facts.cues.iter().cloned());
    Ok(names.into_iter().collect())
}

// =================================================================
// Blockbench
// =================================================================

#[tauri::command]
async fn blockbench_status() -> Reply<blockbench::Status> {
    tauri::async_runtime::spawn_blocking(blockbench::status).await.map_err(text)
}

#[tauri::command(async)]
fn install_blockbench() -> Reply<()> {
    blockbench::clear_install_failure();
    blockbench::install()
}

/// Starts Blockbench with the Strut Toolkit loaded, without opening anything.
#[tauri::command]
async fn prepare_blockbench() -> Reply<()> {
    tauri::async_runtime::spawn_blocking(blockbench::prepare).await.map_err(text)?
}

/// Looks for a newer release of the Strut Toolkit on GitHub and downloads it.
#[tauri::command]
async fn update_toolkit() -> Reply<String> {
    tauri::async_runtime::spawn_blocking(blockbench::update_plugin).await.map_err(text)?
}

/// Looks on GitHub for a newer Pack Creator.
#[tauri::command]
async fn check_app_update() -> Reply<app_update::Update> {
    tauri::async_runtime::spawn_blocking(app_update::check).await.map_err(text)?
}

/// Downloads the update's file into the Downloads folder and shows it in Explorer.
#[tauri::command]
async fn download_app_update(url: String, name: String) -> Reply<String> {
    tauri::async_runtime::spawn_blocking(move || app_update::download(&url, &name)).await.map_err(text)?
}

/// Installs the update: downloads it, checks it, replaces the running program with it and starts the new one, and closes this one. On a failure nothing is changed.
#[tauri::command]
async fn install_app_update(app: tauri::AppHandle, url: String, name: String, digest: Option<String>) -> Reply<()> {
    tauri::async_runtime::spawn_blocking(move || app_update::install(&url, &name, digest.as_deref())).await.map_err(text)??;

    /* A moment for the new program to take over, then this one closes. */
    std::thread::sleep(std::time::Duration::from_millis(400));
    app.exit(0);
    Ok(())
}

/// Opens a page of the Pack Creator's own GitHub in the browser.
#[tauri::command(async)]
fn open_release_page(url: String) -> Reply<()> {
    app_update::open_page(&url)
}

/// Writes the actor presets the Strut Toolkit's animation workspace offers: the base mod's characters and the male, and the characters of the open pack (all of them when `girls`
/// is empty, otherwise the ones named; none when `with_pack` is false). A Blockbench that is open is told at once.
#[tauri::command]
async fn register_actors(app: State<'_, App>, girls: Vec<String>, with_pack: bool) -> Reply<actors::Summary> {
    let opened = if with_pack { Some(app.open()?) } else { None };

    tauri::async_runtime::spawn_blocking(move || actors::register(opened.as_ref().map(|(root, meta)| (root.as_path(), meta)), &girls)).await.map_err(text)?
}

/// Opens a model (with the texture, and an animation file on it when one is given) in Blockbench. The files are named relative to the project.
#[tauri::command]
async fn open_in_blockbench(app: State<'_, App>, model: String, texture: Option<String>, animation: Option<String>) -> Reply<()> {
    let (root, _) = app.open()?;
    /* Armour with no armour texture in the pack opens on the game's, written next to the Blockbench files. */
    let male = model == "bundled:male";
    let texture = match texture {
        Some(t) => Some(fs_ops::resolve(&root, &t).map_err(text)?),
        None if male => Some(bundled_male_files().map_err(text)?.1),
        None if model.contains("/strut/models/armour/") => {
            let path = blockbench::data_dir().join("armor.png");

            std::fs::create_dir_all(blockbench::data_dir()).map_err(text)?;
            std::fs::write(&path, include_bytes!("../resources/armor.png")).map_err(text)?;
            Some(path)
        }
        None => None,
    };
    let job = blockbench::Job {
        model: if male { bundled_male_files().map_err(text)?.0 } else { fs_ops::resolve(&root, &model).map_err(text)? },
        texture,
        animation: animation.map(|a| fs_ops::resolve(&root, &a)).transpose().map_err(text)?,
    };

    tauri::async_runtime::spawn_blocking(move || blockbench::open(&job)).await.map_err(text)?
}

/// The base mod's male model and his skin, written next to the Blockbench files so Blockbench can open them from a path.
fn bundled_male_files() -> std::io::Result<(PathBuf, PathBuf)> {
    let folder = blockbench::data_dir();

    std::fs::create_dir_all(&folder)?;

    let (model, skin) = (folder.join("male.strutmodel"), folder.join("male.png"));

    /* With his skeleton id, so Blockbench does not say his animations are for a skeleton the model has no id for. */
    let bytes = pc_core::strut_model::set_skeleton_id(pc_core::scene_split::male_model_bytes(), Some(pc_core::scene_split::MALE_ID)).unwrap_or_else(|_| pc_core::scene_split::male_model_bytes().to_vec());

    std::fs::write(&model, bytes)?;
    std::fs::write(&skin, include_bytes!("../resources/male_skin.png"))?;
    Ok((model, skin))
}

/// What opening a scene in Blockbench did: `scene` (one scene in Strut Scenes) or `pieces` (a project for each role, because the installed toolkit cannot open a whole scene), and
/// what the person should know.
#[derive(Serialize)]
struct SceneOpened {
    mode: String,
    notes: Vec<String>,
}

/// One role of a scene, with the files to open it with.
struct SceneActor {
    role: String,
    name: String,
    skeleton: String,
    model: PathBuf,
    texture: Option<PathBuf>,
    animation: Option<PathBuf>,
    /// The character whose own clip file the clips are in (`namespace:girl`), so saving writes them back there.
    character: Option<String>,
}

/// Opens a scene (its `.strutscene` layout) in Blockbench: every role with its model, texture and clips. When the Strut Toolkit cannot open a whole scene, each role is opened as
/// a project of its own, and what could not be done is said and written to `.packcreator/blockbench.log`.
#[tauri::command]
async fn open_scene_in_blockbench(app: State<'_, App>, rel: String) -> Reply<SceneOpened> {
    use base64::Engine;

    let (root, _) = app.open()?;
    let log = |line: &str| {
        use std::io::Write;

        let file = root.join(project::META_DIR).join("blockbench.log");

        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        if let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
            let _ = writeln!(out, "{} {rel}: {line}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
        }
    };

    let (layout, actors, mut notes) = match scene_actors(&root, &rel) {
        Ok(found) => found,
        Err(e) => {
            log(&e);
            return Err(e);
        }
    };

    let file_value = |path: &std::path::Path| -> Result<serde_json::Value, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{} could not be read: {e}", path.display()))?;

        Ok(serde_json::json!({
            "name": path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            "path": path.display().to_string().replace('\\', "/"),
            "b64": base64::engine::general_purpose::STANDARD.encode(bytes),
        }))
    };

    let mut list = Vec::new();

    for actor in &actors {
        list.push(serde_json::json!({
            "role": actor.role,
            "name": actor.name,
            "skeleton": actor.skeleton,
            "model": file_value(&actor.model)?,
            "texture": actor.texture.as_ref().map(|t| t.display().to_string().replace('\\', "/")),
            "animation": actor.animation.as_ref().map(|a| file_value(a)).transpose()?,
            "character": actor.character,
        }));
    }

    /* Saving writes only the files that were opened (and the layout): a file that was not part of the scene as it was opened is never overwritten. */
    let pack = root.display().to_string().replace('\\', "/");
    let mut writable: Vec<String> = actors
        .iter()
        .map(|a| match &a.animation {
            Some(file) => file.display().to_string().replace('\\', "/"),
            None => {
                let (namespace, path) = a.skeleton.split_once(':').unwrap_or(("pleasurehorizons", "none"));

                format!("{pack}/data/{namespace}/asset_sync/strut/animations/scenes/{}/{}/skeletons/{path}.strutanim", layout.0, a.role)
            }
        })
        .collect();

    writable.push(root.join(&rel).display().to_string().replace('\\', "/"));

    let data = serde_json::json!({ "scene": layout.0, "layout": layout.1, "actors": list, "packRoot": pack, "writable": writable, "layout_file": root.join(&rel).display().to_string().replace('\\', "/") });
    let whole = tauri::async_runtime::spawn_blocking(move || blockbench::open_scene(&data)).await.map_err(text)?;

    match whole {
        Ok(answer) if answer == "ok" => return Ok(SceneOpened { mode: "scene".into(), notes }),
        Ok(answer) if answer == "unsupported" => {
            log("the installed Strut Toolkit has no StrutScenes.importScene: the roles were opened one by one");
            notes.push("The installed Strut Toolkit cannot open a whole scene yet, so each role was opened as a project of its own. Edit the clips there and save them to the pack; the layout stays in its file.".into());
        }
        Ok(answer) => {
            log(&format!("the toolkit could not open the scene: {answer}"));
            notes.push(format!("The Strut Toolkit could not open the scene ({answer}), so each role was opened as a project of its own."));
        }
        Err(e) => {
            log(&format!("Blockbench could not be reached: {e}"));
            return Err(format!("Blockbench could not be reached: {e}"));
        }
    }

    /* The pieces: a project for each role, with its clips on it. */
    for actor in actors {
        let name = actor.name.clone();
        let job = blockbench::Job { model: actor.model, texture: actor.texture, animation: actor.animation };
        let result = tauri::async_runtime::spawn_blocking(move || blockbench::open(&job)).await.map_err(text)?;

        if let Err(e) = result {
            log(&format!("{name} could not be opened: {e}"));
            notes.push(format!("{name} could not be opened in Blockbench: {e}"));
        }
    }

    Ok(SceneOpened { mode: "pieces".into(), notes })
}

/// `namespace:girl` for a clip file in a role's `characters` folder (`data/<namespace>/asset_sync/.../characters/<girl>.strutanim`), None for any other file.
fn character_of(path: &std::path::Path) -> Option<String> {
    let text = path.display().to_string().replace('\\', "/");
    let (before, _) = text.split_once("/asset_sync/")?;
    let namespace = before.rsplit('/').next()?;
    let girl = text.rsplit_once("/characters/")?.1.strip_suffix(".strutanim")?;

    (!namespace.is_empty() && !girl.contains('/')).then(|| format!("{namespace}:{girl}"))
}

/// Reads a scene's layout and finds, for each of its roles, who plays it and the files: the host is a girl of the pack who has clips in the scene, the male is the base mod's male.
#[allow(clippy::type_complexity)]
fn scene_actors(root: &std::path::Path, rel: &str) -> Result<((String, String), Vec<SceneActor>, Vec<String>), String> {
    let scene = rel.rsplit('/').next().unwrap_or("").trim_end_matches(".strutscene").to_string();
    let layout_text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel} could not be read: {e}"))?;
    let layout: serde_json::Value = serde_json::from_str(&layout_text).map_err(|e| format!("{rel} is not valid JSON, so it cannot be opened: {e}"))?;
    let roles = layout.get("roles").and_then(|r| r.as_object()).ok_or_else(|| format!("{rel} has no \"roles\", so there is nobody to open."))?;
    let files = check::walk(root);
    let mut actors = Vec::new();
    let mut notes = Vec::new();
    let mut host_girl: Option<String> = None;

    /* The host first, so the male can be given his clips for her. */
    let mut order: Vec<(&String, &serde_json::Value)> = roles.iter().collect();

    order.sort_by_key(|(role, definition)| definition.get("skeleton").and_then(|s| s.as_str()) == Some(pc_core::scene_split::MALE_ID) || role.as_str() == "male");

    for (role, definition) in order {
        let skeleton = definition.get("skeleton").and_then(|s| s.as_str()).unwrap_or("").to_string();
        let folder = format!("/strut/animations/scenes/{scene}/{role}/");
        let in_role: Vec<&String> = files.iter().filter(|f| f.contains(&folder) && f.ends_with(".strutanim")).collect();
        let characters: Vec<&String> = in_role.iter().copied().filter(|f| f.contains("/characters/")).collect();
        let skeletons: Vec<&String> = in_role.iter().copied().filter(|f| f.contains("/skeletons/")).collect();

        if skeleton == pc_core::scene_split::MALE_ID || role == "male" {
            let (model, skin) = bundled_male_files().map_err(|e| e.to_string())?;
            let hers = host_girl.as_ref().and_then(|g| characters.iter().copied().find(|f| f.ends_with(&format!("/characters/{g}.strutanim"))));
            let animation = hers.or_else(|| skeletons.first().copied()).map(|f| root.join(f));

            if animation.is_none() {
                notes.push(format!("The role {role} has no animation file, so it was opened without clips."));
            }

            let character = animation.as_ref().and_then(|a| character_of(a));

            actors.push(SceneActor { role: role.clone(), name: "Male".into(), skeleton, model, texture: Some(skin), animation, character });
            continue;
        }

        /* A girl. The role's own skeleton file is what a layout is for, so it is what opens (with a girl who has that skeleton): a character's file is a copy made for her alone, and
           opening it by chance would edit hers while the person thinks it is the skeleton's. Only a role with no file for its skeleton opens a character's. */
        let skeleton_path = skeleton.split_once(':').map(|(_, path)| path.to_string()).unwrap_or_default();
        let skeleton_file = (!skeleton_path.is_empty()).then(|| skeletons.iter().copied().find(|f| f.ends_with(&format!("/skeletons/{skeleton_path}.strutanim")))).flatten();
        let model_girls: Vec<String> = files.iter().filter(|f| f.contains("/strut/models/entities/girls/nude/") && f.ends_with(".strutmodel")).filter_map(|f| f.rsplit('/').next()).map(|n| n.trim_end_matches(".strutmodel").to_string()).collect();
        let has_own_file = |girl: &String| characters.iter().any(|f| f.ends_with(&format!("/characters/{girl}.strutanim")));
        let named = if skeleton_file.is_some() {
            /* A girl on this skeleton who has no file of her own in the role, else any girl on it. */
            let on_skeleton: Vec<&String> = model_girls.iter().filter(|g| pc_core::skeleton_ids::girl_skeleton_in(root, &files, g).as_deref() == Some(skeleton.as_str())).collect();

            on_skeleton.iter().copied().find(|g| !has_own_file(g)).or_else(|| on_skeleton.first().copied()).cloned()
        } else {
            characters.first().and_then(|f| f.rsplit('/').next()).map(|n| n.trim_end_matches(".strutanim").to_string())
        };
        let any = || model_girls.first().cloned();
        let Some(girl) = named.or_else(any) else {
            notes.push(format!("The role {role} has no girl with a model in this pack, so it was left out."));
            continue;
        };
        let find_model = |variant: &str| files.iter().find(|f| f.ends_with(&format!("/{}", pc_core::paths::girl_model(variant, &girl))) || f.ends_with(&format!("/{}", pc_core::paths::girl_model_old(variant, &girl))));
        let Some(model) = find_model("nude").or_else(|| find_model("dressed")) else {
            notes.push(format!("{girl} has no model in this pack, so the role {role} was left out."));
            continue;
        };
        let texture = files.iter().find(|f| f.ends_with(&format!("/textures/entities/{girl}.png"))).map(|f| root.join(f));
        let animation = skeleton_file.or_else(|| characters.iter().copied().find(|f| f.ends_with(&format!("/characters/{girl}.strutanim")))).or_else(|| skeletons.first().copied()).map(|f| root.join(f));

        if animation.is_none() {
            notes.push(format!("The role {role} has no animation file, so {girl} was opened without clips."));
        }

        /* What is not opened is said, so it is clear what saving will and will not touch. */
        let left: Vec<String> = in_role.iter().copied().filter(|f| animation.as_ref().map(|a| !a.ends_with(f.as_str())).unwrap_or(true)).filter_map(|f| f.rsplit('/').next().map(|n| n.trim_end_matches(".strutanim").to_string())).collect();

        if animation.is_some() && !left.is_empty() {
            notes.push(format!("The role {role} opened {}; the files of {} are not part of it and stay as they are.", animation.as_ref().and_then(|a| a.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), left.join(", ")));
        }

        /* The male takes his clips from the girl's own file only when she was opened from one. */
        host_girl = animation.as_ref().and_then(|a| character_of(a)).map(|_| girl.clone());

        let character = animation.as_ref().and_then(|a| character_of(a));

        actors.push(SceneActor { role: role.clone(), name: girl, skeleton, model: root.join(model), texture, animation, character });
    }

    if actors.is_empty() {
        return Err(format!("{rel} has no role that can be opened: nobody in the pack plays it."));
    }

    Ok(((scene, layout_text), actors, notes))
}

// =================================================================
// Importing
// =================================================================

#[derive(Serialize)]
struct ImportResult {
    girl: String,
    written: Vec<String>,
    notes: Vec<Note>,
}

/// Brings an old girl's profile into the pack: her girl file, a scene file for each old scene, and the scene names in the pack's language file.
#[tauri::command(async)]
fn import_profile(app: State<App>, path: String, body_type: String) -> Reply<ImportResult> {
    let (root, meta) = app.open()?;
    let _step = Step::tracked(&root, "Import a girl's profile");
    let file = PathBuf::from(&path);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{path} could not be read: {e}"))?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let existing: Vec<String> = check::walk(&root)
        .iter()
        .filter_map(|rel| {
            let located = locate(rel);

            matches!(located.kind, FileKind::Scene | FileKind::StrutScene).then(|| located.id).flatten()
        })
        .collect();
    let imported = import::import_profile(&text, &stem, &body_type, &meta.namespace, &existing, &app.reference).map_err(text_of)?;

    for (rel, _) in &imported.files {
        if root.join(rel).exists() {
            return Err(format!("{rel} already exists in the pack. Rename or remove it first."));
        }
    }

    for (rel, body) in &imported.files {
        fs_ops::create_file(&root, rel, body).map_err(text_of)?;
    }

    /* A scene is one file: the settings of the scenes just made go into their layouts, and the report names the layouts. */
    let (_, not_moved) = pc_core::scene_settings::move_all(&root);
    let mut written: Vec<String> = imported.files.iter().map(|(rel, _)| {
        let located = locate(rel);

        match (located.kind, located.namespace, located.id) {
            (FileKind::Scene, Some(namespace), Some(id)) if !not_moved.iter().any(|f| f.starts_with(rel.as_str())) => pc_core::scene_settings::layout_rel(&namespace, &id),
            _ => rel.clone(),
        }
    }).collect();

    if !imported.lang.is_empty() {
        let lang_rel = "data/pleasurehorizons/asset_sync/lang/en_us.json".to_string();
        let mut lang: serde_json::Map<String, serde_json::Value> = match fs_ops::read(&root, &lang_rel) {
            Ok(Content::Text { text }) => serde_json::from_str(&text).unwrap_or_default(),
            _ => Default::default(),
        };

        for (key, value) in &imported.lang {
            lang.insert(key.clone(), serde_json::Value::String(value.clone()));
        }

        let body = serde_json::to_string_pretty(&lang).unwrap() + "
";

        if root.join(&lang_rel).exists() {
            fs_ops::write_text(&root, &lang_rel, &body).map_err(text_of)?;
        } else {
            fs_ops::create_file(&root, &lang_rel, &body).map_err(text_of)?;
        }

        written.push(lang_rel);
    }

    Ok(ImportResult { girl: imported.files[0].0.clone(), written, notes: imported.notes })
}

fn text_of<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

/// Merges entries into a JSON object file of the pack (a language file, sounds.json), making it if it is not there. An entry the file already has is kept as it is.
fn merge_object(root: &std::path::Path, rel: &str, entries: &std::collections::BTreeMap<String, serde_json::Value>, replace: bool) -> Result<(), String> {
    let mut object: serde_json::Map<String, serde_json::Value> = match fs_ops::read(root, rel) {
        Ok(Content::Text { text }) => serde_json::from_str(&text).unwrap_or_default(),
        _ => Default::default(),
    };

    for (key, value) in entries {
        if replace || !object.contains_key(key) {
            object.insert(key.clone(), value.clone());
        }
    }

    let body = serde_json::to_string_pretty(&object).unwrap() + "\n";

    if root.join(rel).exists() { fs_ops::write_text(root, rel, &body) } else { fs_ops::create_file(root, rel, &body) }.map_err(text_of)
}

#[derive(Serialize)]
struct OldPackInfo {
    girls: Vec<String>,
    namespace: String,
    /// The pack was made for the old mod (one model, one animation file) and was rewritten into the usual layout on opening.
    rewritten: bool,
}

/// The girls an old resource pack (a folder or a zip) holds.
#[tauri::command(async)]
fn old_pack_girls(app: State<App>, path: String) -> Reply<OldPackInfo> {
    /* Opened into the one held for the dialog, so a zip is unpacked once and not again for every look at a girl. */
    app.with_old_pack(&path, |pack| Ok(OldPackInfo { girls: pack.girls.clone(), namespace: pack.namespace.clone(), rewritten: pack.rewritten }))
}

/// Converts one model (`.geo.json`) or animation (`.animation.json`) file into the pack as a `.strutmodel` or `.strutanim` for a girl. Nothing is overwritten.
///
/// `role` is `model_nude`, `model_dressed`, `animation_base`, `animation_scene` (with `scene`) or `animation_keep`. `stamp` is the `.geo.json` her animation was made for.
#[tauri::command(async)]
fn convert_file(app: State<App>, source: String, role: String, girl: String, scene: Option<String>, stamp: Option<String>) -> Reply<ImportResult> {
    use pc_core::convert::standalone::{convert, Role};

    let (root, _) = app.open()?;
    let _step = Step::tracked(&root, "Convert a file");
    let path = PathBuf::from(&source);
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{source} could not be read: {e}"))?;
    let stamp_text = match stamp.filter(|s| !s.trim().is_empty()) {
        Some(file) => Some(std::fs::read_to_string(&file).map_err(|e| format!("{file} could not be read: {e}"))?),
        None => None,
    };
    let role = match role.as_str() {
        "model_nude" => Role::ModelNude,
        "model_dressed" => Role::ModelDressed,
        "animation_base" => Role::AnimationBase,
        "animation_scene" => Role::AnimationScene(scene.unwrap_or_default()),
        _ => Role::AnimationKeep,
    };
    let output = convert(&text, &name, &role, &girl, stamp_text.as_deref()).map_err(text_of)?;
    let target = fs_ops::resolve(&root, &output.rel).map_err(text_of)?;

    if target.exists() {
        return Err(format!("{} already exists in the pack. Delete or rename it first, then convert again.", output.rel));
    }

    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(text_of)?;
    }

    std::fs::write(&target, &output.bytes).map_err(|e| format!("{} could not be written: {e}", output.rel))?;

    Ok(ImportResult { girl: String::new(), written: vec![output.rel], notes: output.notes })
}

// =================================================================
// Reviewing an old girl before she is imported
// =================================================================

impl App {
    /// Runs something on the old pack at this path, opening it the first time (and again when the path changes).
    fn with_old_pack<T>(&self, path: &str, work: impl FnOnce(&pc_core::oldpack::OldPack) -> Reply<T>) -> Reply<T> {
        let mut held = self.old.lock().unwrap();

        if held.as_ref().map(|(open, _)| open.as_str()) != Some(path) {
            *held = Some((path.to_string(), pc_core::oldpack::open(&PathBuf::from(path)).map_err(text_of)?));
        }

        work(&held.as_ref().unwrap().1)
    }
}

/// What is in one old girl's pack, and the scenes to start from (her profile's, else found from her clip names).
#[tauri::command(async)]
fn old_pack_look(app: State<App>, path: String, girl: String, profile: Option<String>) -> Reply<pc_core::review::GirlLook> {
    let profile_text = match profile.filter(|p| !p.trim().is_empty()) {
        Some(file) => Some(std::fs::read_to_string(&file).map_err(|e| format!("{file} could not be read: {e}"))?),
        None => None,
    };

    app.with_old_pack(&path, |pack| pc_core::review::look(pack, &girl, profile_text.as_deref()).map_err(text_of))
}

/// One of her models, converted, for the 3D view.
#[tauri::command(async)]
fn old_pack_model(app: State<App>, path: String, girl: String, kind: String) -> Reply<pc_core::strut_model::Model> {
    app.with_old_pack(&path, |pack| pc_core::review::model(pack, &girl, &kind).map_err(text_of))
}

/// Her texture as a data URL, if she has one.
#[tauri::command(async)]
fn old_pack_texture(app: State<App>, path: String, girl: String) -> Reply<Option<String>> {
    app.with_old_pack(&path, |pack| Ok(pc_core::review::texture(pack, &girl).map(|bytes| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))))
}

/// Every clip of her animation file, converted, to play on her model.
#[tauri::command(async)]
fn old_pack_clips(app: State<App>, path: String, girl: String) -> Reply<Vec<pc_core::strut_anim::Clip>> {
    app.with_old_pack(&path, |pack| pc_core::review::clips(pack, &girl).map_err(text_of))
}

/// The scenes found from the names of a girl's clips.
#[tauri::command(async)]
fn detect_scenes(clips: Vec<String>) -> Vec<pc_core::review::ScenePlan> {
    pc_core::review::detect(&clips)
}

/// The body type whose skeleton (of the game's own base girls) is most like these bones, or nothing when none is close enough to say.
#[tauri::command(async)]
fn guess_body_type(bones: Vec<String>) -> Option<String> {
    use std::collections::BTreeSet;

    let names: BTreeSet<&str> = bones.iter().map(String::as_str).collect();
    let mut best: Option<(String, f64)> = None;

    for name in examples::names() {
        let Some(id) = name.strip_prefix("data/pleasurehorizons/girls/").and_then(|n| n.strip_suffix(".json")) else { continue };
        let Some(body) = examples::text(&name).and_then(|t| body_type_of(&t)) else { continue };
        let Some(model_path) = examples::names().into_iter().find(|n| n.ends_with(&format!("/nude/{id}.strutmodel")) && !n.contains("/armour/")) else { continue };
        let Some(model) = examples::bytes(&model_path).and_then(|b| pc_core::strut_model::read(&b).ok()) else { continue };
        let theirs: BTreeSet<&str> = model.group_bones.iter().map(|b| b.name.as_str()).collect();
        let score = names.intersection(&theirs).count() as f64 * 2.0 / (names.len() + theirs.len()).max(1) as f64;

        if best.as_ref().map_or(true, |(_, top)| score > *top) {
            best = Some((body, score));
        }
    }

    /* Under about half alike is a guess not worth showing. */
    best.filter(|(_, score)| *score >= 0.5).map(|(body, _)| body)
}

#[derive(Serialize)]
struct CueCount {
    token: String,
    count: usize,
}

/// The cues a girl's old animations fire, for deciding what each becomes.
#[tauri::command(async)]
fn old_pack_cues(app: State<App>, path: String, girl: String) -> Reply<Vec<CueCount>> {
    app.with_old_pack(&path, |pack| Ok(pc_core::oldpack::scan_cues(pack, &girl).map_err(text_of)?.into_iter().map(|(token, count)| CueCount { token, count }).collect()))
}

/// For each girl id, her old profile if the folder holds `<id>.json` (the old config keeps one file for each girl).
#[tauri::command(async)]
fn find_profiles(folder: String, ids: Vec<String>) -> Vec<Option<String>> {
    ids.iter().map(|id| [id.clone(), id.to_lowercase()].iter().map(|n| PathBuf::from(&folder).join(format!("{n}.json"))).find(|p| p.is_file()).map(|p| p.display().to_string())).collect()
}

#[derive(Deserialize)]
struct GirlJob {
    girl: String,
    profile: Option<String>,
    /// The game's body type, or for a girl with a skeleton of her own the closest one (the game falls back on it).
    body_type: String,
    /// A skeleton of the pack's own for her (empty: made from the pack's namespace and her id); absent when she is on the game's skeleton of her body type.
    #[serde(default)]
    skeleton: Option<String>,
    /// The scenes the person settled on in the review, replacing the ones her profile lists.
    scenes: Option<Vec<pc_core::review::ScenePlan>>,
}

#[derive(Deserialize)]
struct CueRuleArg {
    token: String,
    /// marker, sound, custom or leave_out
    action: String,
    value: Option<String>,
    authority: u32,
}

/// Brings girls in from an old resource pack, each with her old profile if there is one. The pack is opened once; what it shares between girls (textures, sounds,
/// language files) comes with the first.
#[tauri::command(async)]
fn import_old_pack(app: State<App>, pack: String, jobs: Vec<GirlJob>, liquid: bool, physics_preset: bool, rules: Vec<CueRuleArg>) -> Reply<ImportResult> {
    use pc_core::convert::events::{CueAction, CueRule, Mapping};

    let (root, meta) = app.open()?;
    let _step = Step::tracked(&root, "Import from an old pack");
    let mut mapping = Mapping::new();

    for rule in rules {
        let action = match rule.action.as_str() {
            "sound" => CueAction::Sound,
            "custom" => CueAction::Custom,
            "leave_out" => CueAction::LeaveOut,
            _ => CueAction::Marker,
        };

        mapping.insert(rule.token.to_lowercase(), CueRule { action, value: rule.value, authority: rule.authority });
    }

    let several = jobs.len() > 1;
    let mut result = ImportResult { girl: String::new(), written: Vec::new(), notes: Vec::new() };

    /* The pack the dialog already opened (a zip is not unpacked again). */
    app.with_old_pack(&pack, |opened| {
    for (position, job) in jobs.into_iter().enumerate() {
        let one = import_one(&app, &root, &meta, opened, &job, liquid, physics_preset, &mapping, position > 0)?;

        if result.girl.is_empty() {
            result.girl = one.girl;
        }

        result.written.extend(one.written);
        result.notes.extend(one.notes.into_iter().map(|n| if several { Note { level: n.level, message: format!("{}: {}", job.girl, n.message) } } else { n }));
    }

    Ok(())
    })?;

    /* The last pass: what was brought in carries the old male rig in the girls' models and scene files, so the pack is converted to the new scene system (one model per
       participant), in place. The male is the base mod's own, so the old rig is not kept. */
    match pc_core::migrate::update(&root, true) {
        Ok(split) => {
            use pc_core::import::Level;

            if split.scenes > 0 || split.models_stripped > 0 {
                result.notes.push(Note { level: Level::Changed, message: format!("Converted to the new scene system: {} scenes now have a layout, the girls' scene animations are split into the girl's clips and the male's, and the old male rig was taken out of {} models.", split.scenes, split.models_stripped) });
            }

            if !split.dropped_bones.is_empty() {
                result.notes.push(Note { level: Level::Dropped, message: format!("Animation of old male bones with no counterpart in the new male model was left out: {}.", split.dropped_bones.iter().map(|(b, n)| format!("{b} ({n} files)")).collect::<Vec<_>>().join(", ")) });
            }

            if !split.approximate.is_empty() {
                result.notes.push(Note { level: Level::Review, message: format!("These male bones only come close to where they were, because the new male model differs: {}. Check the scenes in the viewer.", split.approximate.iter().map(|(b, by)| format!("{b} (up to {by:.2} off)")).collect::<Vec<_>>().join(", ")) });
            }

            for skipped in &split.skipped {
                result.notes.push(Note { level: Level::Review, message: format!("Left in the old form: {skipped}") });
            }

            result.written.extend(split.written);
        }
        Err(error) => result.notes.push(Note { level: pc_core::import::Level::Error, message: format!("The pack could not be converted to the new scene system: {}", text_of(error)) }),
    }

    Ok(result)
}

fn import_one(app: &App, root: &std::path::Path, meta: &ProjectMeta, opened: &pc_core::oldpack::OldPack, job: &GirlJob, liquid: bool, physics_preset: bool, rules: &pc_core::convert::events::Mapping, skip_shared: bool) -> Reply<ImportResult> {
    let girl = job.girl.clone();
    let body_type = job.body_type.clone();
    let profile_text = match job.profile.clone().filter(|p| !p.trim().is_empty()) {
        Some(path) => Some(std::fs::read_to_string(&path).map_err(|e| format!("{path} could not be read: {e}"))?),
        None => None,
    };
    let files = check::walk(root).into_iter().collect::<std::collections::HashSet<String>>();
    let scenes: Vec<String> = files
        .iter()
        .filter_map(|rel| {
            let located = locate(rel);

            matches!(located.kind, FileKind::Scene | FileKind::StrutScene).then(|| located.id).flatten()
        })
        .collect();
    let taken = pc_core::oldpack::taken_tame_items(root);
    let outcome = pc_core::oldpack::import_girl(
        opened,
        &pc_core::oldpack::Request { raw_id: &girl, profile: profile_text.as_deref(), body_type: &body_type, namespace: &meta.namespace, liquid, existing_files: &files, existing_scenes: &scenes, rules, physics_preset, skip_shared, taken_tame_items: &taken, scene_plan: job.scenes.as_deref() },
        &app.reference,
    )
    .map_err(text_of)?;

    /* The folders are made once each, then the files are written several at a time: a girl brings hundreds of sounds, and a folder of them is slow one by one. */
    let mut targets: Vec<(PathBuf, &Vec<u8>)> = Vec::with_capacity(outcome.files.len());
    let mut folders = std::collections::HashSet::new();

    for (rel, bytes) in &outcome.files {
        let path = fs_ops::resolve(&root, rel).map_err(text_of)?;

        if let Some(parent) = path.parent() {
            if folders.insert(parent.to_path_buf()) {
                std::fs::create_dir_all(parent).map_err(text_of)?;
            }
        }

        targets.push((path, bytes));
    }

    let failed = std::sync::Mutex::new(None::<String>);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let chunk = targets.len().div_ceil(threads).max(1);

    std::thread::scope(|scope| {
        for part in targets.chunks(chunk) {
            let failed = &failed;

            scope.spawn(move || {
                for (path, bytes) in part {
                    if let Err(error) = std::fs::write(path, bytes) {
                        failed.lock().unwrap().get_or_insert(format!("{} could not be written: {error}", path.display()));
                        return;
                    }
                }
            });
        }
    });

    if let Some(message) = failed.into_inner().unwrap() {
        return Err(message);
    }

    let mut written: Vec<String> = outcome.files.iter().map(|(rel, _)| rel.clone()).collect();

    for (rel, entries) in &outcome.merges {
        /* A language file takes the new entries over the old; sounds.json keeps what it already defines. */
        merge_object(&root, rel, entries, rel.contains("/lang/"))?;
        written.push(rel.clone());
    }

    let mut notes = outcome.notes;

    /* A girl who is not built on one of the game's skeletons gets one of her own: written into her models and her animation files (nothing else in the pack is touched). */
    if let Some(typed) = job.skeleton.as_deref().map(str::trim) {
        let stem = std::path::Path::new(&outcome.girl_file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| girl.clone());
        let wanted = if typed.is_empty() { format!("{}:{stem}", meta.namespace) } else if typed.contains(':') { typed.to_string() } else { format!("{}:{typed}", meta.namespace) };

        if !pc_core::skeleton_ids::is_custom(&wanted) {
            notes.push(Note { level: pc_core::import::Level::Error, message: format!("\"{wanted}\" is not a skeleton of her own (a game skeleton, or not an id), so she was left on the {body_type} skeleton. Give her an id such as mypack:{stem}.") });
        } else {
            let plan = pc_core::skeleton_ids::plan(root, &std::collections::BTreeMap::from([(stem.clone(), wanted.clone())]));
            let mine: Vec<_> = plan.assignments.into_iter().filter(|a| a.character == stem).collect();

            match pc_core::skeleton_ids::apply(root, &mine) {
                Ok(done) if done.failed.is_empty() => notes.push(Note { level: pc_core::import::Level::Changed, message: format!("She has the skeleton {wanted}, written into {} of her files. Her body type ({body_type}) is only what the game falls back on.", done.written) }),
                Ok(done) => notes.push(Note { level: pc_core::import::Level::Error, message: format!("The skeleton {wanted} could not be written into all her files: {}", done.failed.join("; ")) }),
                Err(error) => notes.push(Note { level: pc_core::import::Level::Error, message: format!("The skeleton {wanted} could not be written: {}", text_of(error)) }),
            }
        }
    }

    Ok(ImportResult { girl: outcome.girl_file, written, notes })
}

// =================================================================
// Reference
// =================================================================

#[derive(Serialize)]
struct Choices {
    archetypes: Vec<String>,
    body_types: Vec<String>,
    scene_types: Vec<String>,
    trait_categories: Vec<String>,
}

/// Everything the game says it has, for the guided forms.
#[tauri::command(async)]
fn reference(app: State<App>) -> Reference {
    app.reference.clone()
}

#[tauri::command(async)]
fn choices(app: State<App>) -> Choices {
    let reference = &app.reference;

    Choices {
        archetypes: reference.archetype_names(),
        body_types: reference.body_types(),
        scene_types: reference.scene_fields.iter().find(|f| f.name == "type").map(|f| f.options.clone()).unwrap_or_default(),
        trait_categories: reference.categories.keys().cloned().collect(),
    }
}

/// The JSON Schema the editor uses for a file, or nothing for a kind that has none.
#[tauri::command(async)]
fn schema_for(app: State<App>, rel: String) -> Reply<Option<serde_json::Value>> {
    let (root, _) = app.open()?;
    let facts: PackFacts = check::collect_facts(&root);
    let pack_traits: Vec<String> = facts.traits.keys().map(|id| id.rsplit_once(':').map(|(_, name)| name).unwrap_or(id).to_string()).collect();

    let kind = locate(&rel).kind;

    /* The files that name things of the pack are given a schema made from the pack. */
    let made = match kind {
        FileKind::StrutScene => Some(pc_core::schema_pack::strutscene(&pc_core::schema_pack::context(&root, &rel))),
        FileKind::ArmourWearer => Some(pc_core::schema_pack::wearer(&pc_core::schema_pack::context(&root, &rel))),
        FileKind::ArmourSet => Some(pc_core::schema_pack::armour_set(&pc_core::schema_pack::context(&root, &rel))),
        FileKind::ArmourLook => Some(pc_core::schema_pack::armour_look()),
        _ => None,
    };

    /* A scene layout holds the scene's settings: the same keys a scene file had. */
    let made = made.map(|mut schema| {
        if kind == FileKind::StrutScene {
            if let Some(properties) = schema.get_mut("properties").and_then(|p| p.as_object_mut()) {
                properties.insert("settings".into(), pc_core::schema::scene(&app.reference));
            }
        }

        schema
    });

    Ok(made.or_else(|| pc_core::schema::for_kind(&kind, &app.reference, &pack_traits)))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            std::thread::spawn(clear_stale_unpacked);
            std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(3)); app_update::clean_up(); });

            let data = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from("."));

            app.manage(App { reference: Reference::builtin(), recent_file: data.join("recent.json"), current: Mutex::new(None), old: Mutex::new(None) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_recent,
            forget_recent,
            default_projects_dir,
            contents_options,
            namespace_problem,
            create_project,
            open_project,
            close_project,
            list_dir,
            list_files,
            locate_file,
            read_file,
            stamps,
            read_image,
            write_file,
            bundled_armour_texture,
            model_fixes_scan,
            model_fixes_apply,
            open_mod,
            ignored_list,
            ignore_add,
            ignore_remove,
            mod_work_available,
            skeleton_plan,
            skeleton_apply,
            skeleton_file,
            skeleton_set_file,
            fix_all_problems,
            apply_problem_action,
            drag_begin,
            drag_end,
            drag_peek,
            drag_copy_conflicts,
            drag_copy,
            split_scenes,
            migration_status,
            undo_split_scenes,
            journal_view,
            journal_undo,
            journal_redo,
            journal_goto,
            file_history,
            read_version,
            check_text,
            check_project,
            create_entry,
            rename_entry,
            delete_entry,
            move_conflicts,
            merge_move_entry,
            import_files,
            copy_to_clipboard,
            copy_into,
            new_file,
            choices,
            reference,
            import_profile,
            viewer_files,
            read_model,
            add_basic_physics,
            read_animation,
            delete_clips,
            rename_clips,
            scene_scopes,
            scene_make_skeleton_wide,
            scene_make_girl_specific,
            save_clip_events,
            blockbench_status,
            game_log_default,
            sim_girls,
            search_text,
            replace_in_files,
            duplicate_entry,
            reveal_in_explorer,
            wizard::check_girl_models,
            wizard::create_girl,
            wizard::example_preview,
            example_girls,
            example_scenes,
            bundled_bed,
            bundled_male,
            sim_files,
            read_asset,
            read_game_log,
            install_blockbench,
            prepare_blockbench,
            update_toolkit,
            register_actors,
            check_app_update,
            download_app_update,
            install_app_update,
            open_release_page,
            open_in_blockbench,
            open_scene_in_blockbench,
            cue_names,
            old_pack_girls,
            old_pack_cues,
            old_pack_look,
            old_pack_model,
            old_pack_texture,
            old_pack_clips,
            guess_body_type,
            detect_scenes,
            find_profiles,
            import_old_pack,
            convert_file,
            export_zip,
            install_pack,
            marketplace::market_page,
            marketplace::market_save,
            marketplace::market_picture,
            marketplace::market_put_picture,
            marketplace::market_remove_picture,
            marketplace::market_order_pictures,
            marketplace::market_pack_errors,
            marketplace::market_export,
            marketplace::market_show_export,
            saves_dir,
            schema_for
        ])
        .build(tauri::generate_context!())
        .expect("the Pack Creator could not start")
        .run(|handle, event| {
            /* The old pack held for the import dialog was unpacked into a temporary folder; it is removed when the window closes. */
            if let tauri::RunEvent::Exit = event {
                if let Some(app) = handle.try_state::<App>() {
                    *app.old.lock().unwrap() = None;
                }
            }
        });
}

/// Removes the temporary folders of packs unpacked by an earlier run that did not get to clean up (it was closed in the middle of an import, or crashed).
fn clear_stale_unpacked() {
    let mine = std::process::id().to_string();
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else { return };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix("ph-oldpack-").or_else(|| name.strip_prefix("ph-fapcraft-")).or_else(|| name.strip_prefix("ph-toolkit-")) else { continue };

        /* Not this run's, and not touched for ten minutes (another window of the program may still be using it). */
        let old_enough = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(false, |age| age.as_secs() > 600);

        if rest.split('-').next() != Some(mine.as_str()) && old_enough {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
