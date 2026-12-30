//! The pack's marketplace page (`pc_core::marketplace`): the words and pictures the page is edited with, and the export to a `.phpack`.

use crate::{text_of, App, Reply};
use base64::Engine;
use pc_core::check;
use pc_core::diagnostics::Severity;
use pc_core::marketplace::{self, Exported, Page, Pictures, Problem};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{Manager, State};

/// Everything the page shows at once.
#[derive(Serialize)]
pub struct MarketView {
    page: Page,
    pictures: Pictures,
    /// What's inside, by kind (`parts`: 3), counted from the files.
    contents: BTreeMap<String, u32>,
    /// The same in words: "3 parts".
    contents_text: String,
    problems: Vec<Problem>,
    /// `<id>-<version>.phpack`.
    file_name: String,
    /// The folder it is exported to.
    export_dir: String,
    /// When this version was exported there before, in seconds since 1970.
    exported_before: Option<u64>,
}

/// Where `.phpack` files are saved: `Documents\Pack Creator exports`.
fn export_dir(handle: &tauri::AppHandle) -> PathBuf {
    handle.path().document_dir().unwrap_or_else(|_| PathBuf::from(".")).join("Pack Creator exports")
}

fn view(handle: &tauri::AppHandle, root: &Path, page: Page) -> MarketView {
    let contents = marketplace::contents(root);
    let dir = export_dir(handle);

    MarketView {
        pictures: marketplace::pictures(root),
        contents_text: marketplace::describe(&contents),
        contents,
        problems: marketplace::problems(root, &page),
        file_name: marketplace::file_name(&page),
        export_dir: dir.to_string_lossy().to_string(),
        exported_before: marketplace::exported_before(&dir, &page),
        page,
    }
}

fn current(handle: &tauri::AppHandle, app: &App) -> Reply<MarketView> {
    let (root, meta) = app.open()?;
    let page = marketplace::read(&root, &meta).map_err(text_of)?;

    Ok(view(handle, &root, page))
}

/// The page as it is kept, or a first one made from the project.
#[tauri::command(async)]
pub fn market_page(handle: tauri::AppHandle, app: State<App>) -> Reply<MarketView> {
    current(&handle, &app)
}

/// Keeps the page's words.
#[tauri::command(async)]
pub fn market_save(handle: tauri::AppHandle, app: State<App>, page: Page) -> Reply<MarketView> {
    let (root, _) = app.open()?;

    marketplace::write(&root, &page).map_err(text_of)?;
    Ok(view(&handle, &root, page))
}

/// One of the page's pictures as a data URL.
#[tauri::command(async)]
pub fn market_picture(app: State<App>, name: String) -> Reply<String> {
    let (root, _) = app.open()?;
    let bytes = marketplace::picture_bytes(&root, &name).map_err(text_of)?;

    let mime = if name.ends_with(".gif") { "image/gif" } else { "image/png" };

    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Puts a picture in, from a PNG or GIF on disk (`path`) or from one the page made smaller (`data`, base64). `slot` is `thumbnail.png`, a gallery picture's name, or
/// `new` for the end of the gallery.
#[tauri::command(async)]
pub fn market_put_picture(handle: tauri::AppHandle, app: State<App>, slot: String, path: Option<String>, data: Option<String>) -> Reply<MarketView> {
    let (root, _) = app.open()?;
    let bytes = match (path, data) {
        (Some(path), _) => {
            let size = fs::metadata(&path).map_err(text_of)?.len();

            if size > 32 * 1024 * 1024 {
                return Err(format!("{path} is {} MB; a picture can be at most 32 MB.", size / 1_048_576));
            }
            fs::read(&path).map_err(text_of)?
        }
        (None, Some(data)) => base64::engine::general_purpose::STANDARD.decode(data.trim_start_matches("data:image/png;base64,")).map_err(text_of)?,
        (None, None) => return Err("No picture was given.".into()),
    };

    marketplace::put_picture(&root, &slot, &bytes).map_err(text_of)?;
    current(&handle, &app)
}

/// Takes a picture off the page.
#[tauri::command(async)]
pub fn market_remove_picture(handle: tauri::AppHandle, app: State<App>, name: String) -> Reply<MarketView> {
    let (root, _) = app.open()?;

    marketplace::remove_picture(&root, &name).map_err(text_of)?;
    current(&handle, &app)
}

/// Puts the gallery in a new order.
#[tauri::command(async)]
pub fn market_order_pictures(handle: tauri::AppHandle, app: State<App>, order: Vec<String>) -> Reply<MarketView> {
    let (root, _) = app.open()?;

    marketplace::order_pictures(&root, &order).map_err(text_of)?;
    current(&handle, &app)
}

/// The pack's own errors (those its checks give, less the ones the user set aside), as the export lists them.
#[derive(Serialize)]
pub struct PackError {
    file: String,
    line: u32,
    message: String,
}

fn pack_errors(app: &App, root: &Path) -> Vec<PackError> {
    let (files, pack) = check::check_project_layers(root, &app.reference);

    pc_core::ignore::filter(root, files)
        .into_iter()
        .chain(pc_core::ignore::filter(root, pack))
        .filter(|d| matches!(d.severity, Severity::Error))
        .map(|d| PackError { file: d.file, line: d.line, message: d.message })
        .collect()
}

/// What the export would find: the pack's own errors (the page's are in [`MarketView`]).
#[tauri::command(async)]
pub fn market_pack_errors(app: State<App>) -> Reply<Vec<PackError>> {
    let (root, _) = app.open()?;

    Ok(pack_errors(&app, &root))
}

/// Writes `<id>-<version>.phpack` into the exports folder. Refuses while the pack or its page has an error.
#[tauri::command(async)]
pub fn market_export(handle: tauri::AppHandle, app: State<App>) -> Reply<Exported> {
    let (root, meta) = app.open()?;
    let errors = pack_errors(&app, &root);

    if !errors.is_empty() {
        return Err(format!("The pack has {} error{} to fix first.", errors.len(), if errors.len() == 1 { "" } else { "s" }));
    }

    let page = marketplace::read(&root, &meta).map_err(text_of)?;

    marketplace::export(&root, &page, &export_dir(&handle), env!("CARGO_PKG_VERSION")).map_err(text_of)
}

/// Shows an exported file in Windows Explorer. Only files in the exports folder.
#[tauri::command(async)]
pub fn market_show_export(handle: tauri::AppHandle, path: String) -> Reply<()> {
    use std::os::windows::process::CommandExt;

    let path = PathBuf::from(path);

    if !path.starts_with(export_dir(&handle)) || !path.is_file() {
        return Err("That file isn't in the exports folder any more.".into());
    }

    std::process::Command::new("explorer").raw_arg(format!("/select,{}", path.display())).spawn().map_err(|e| format!("Explorer could not be opened: {e}"))?;
    Ok(())
}
