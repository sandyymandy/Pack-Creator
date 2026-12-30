//! The pack's page on the marketplace, and the `.phpack` file it is sent in.
//!
//! The page is kept with the project in `.packcreator/marketplace`: `listing.json` (the words) and `pictures/` (`thumbnail.png`, then `1.png` to `8.png` in
//! the order they show; any of those may be a GIF instead, `2.gif`, which plays in the game). None of it is part of the pack, so a zip or a world copy of the pack leaves it out.
//!
//! A `.phpack` is a zip of `listing.json`, `stamp.json`, `pictures/` and `pack/` (the pack's own files). Its checks here are the ones the game makes when it reads
//! one (`PhpackFile`, `Listing` and `Stamp` in the mod), so a file this exports is one the game and the marketplace take. `contents` is counted from the pack's
//! files the way the game counts it, and `stamp.json` holds the hash of `pack/` the way the game works it out (`PackHash`).

use crate::check::walk;
use crate::error::{Error, Result};
use crate::project::{ProjectMeta, META_DIR};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Where the page is kept, under the project's folder.
pub const DIR: &str = "marketplace";
pub const LISTING: &str = "listing.json";
pub const PICTURES: &str = "pictures";
pub const THUMBNAIL: &str = "thumbnail.png";
pub const EXTENSION: &str = "phpack";

/// The game's limits (`Listing` and `PhpackFile`).
pub const FORMAT: u32 = 1;
pub const THUMBNAIL_SIZE: u32 = 512;
pub const PICTURE_SIZE: u32 = 1920;
/// A gallery GIF's largest side (`PhpackFile.GIF_SIZE`).
pub const GIF_SIZE: u32 = 1280;
/// The most a picture may weigh: the marketplace sends no bigger one (`PhpackFile.MAX_PICTURE_BYTES`).
pub const MAX_PICTURE_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_PICTURES: usize = 8;
pub const MAX_TAGS: usize = 10;
pub const MAX_CREDITS: usize = 20;
const MAX_ENTRIES: usize = 20_000;
const MAX_UNPACKED: u64 = 1 << 30;
const MAX_NAME: usize = 240;

/// The slots of a skeleton that hold clothing; a part in any other slot is a body part (`ContentKind.CLOTHING_SLOTS` in the mod).
const CLOTHING_SLOTS: [&str; 7] = ["underwear", "bottom", "top", "shoes", "headwear", "facewear", "accessory"];

/// The kinds of thing a pack can hold, in the order the game lists them, with the words for one and for many.
pub const KINDS: [(&str, &str, &str); 6] = [
    ("girls", "girl", "girls"),
    ("parts", "part", "parts"),
    ("clothing", "outfit piece", "outfit pieces"),
    ("scenes", "scene", "scenes"),
    ("skins", "skin", "skins"),
    ("other", "other", "other"),
];

// =================================================================
// The page
// =================================================================

/// The words of the page, as `listing.json` holds them (without `format` and `contents`, which are filled in when it is exported).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Page {
    pub id: String,
    pub version: String,
    pub name: String,
    pub author: String,
    pub summary: String,
    pub description: String,
    pub changes: String,
    /// The versions of Pleasure Horizons it works with, such as `>=1.0.0 <2.0.0`. Empty for any.
    pub ph: String,
    pub tags: Vec<String>,
    pub credits: Vec<String>,
    pub dependencies: Vec<Need>,
}

/// Another pack this one needs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Need {
    pub id: String,
    /// The versions of it that do, such as `>=1.0.0`.
    pub version: String,
}

/// A picture of the page.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Picture {
    /// `thumbnail.png`, or `1.png` to `8.png` (each may be `.gif` instead).
    pub name: String,
    /// None when it is not a PNG (or, for a `.gif`, not a GIF).
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Pictures {
    pub thumbnail: Option<Picture>,
    pub gallery: Vec<Picture>,
}

/// Something that stops the export, or only worth knowing.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Problem {
    /// Which part of the page it is about: `name`, `summary`, `thumbnail`, `1.png`, `pack` and so on.
    pub field: String,
    pub message: String,
    /// True when it stops the export.
    pub error: bool,
}

/// The folder the page is kept in.
pub fn folder(root: &Path) -> PathBuf {
    root.join(META_DIR).join(DIR)
}

fn pictures_folder(root: &Path) -> PathBuf {
    folder(root).join(PICTURES)
}

/// The page, or a first one made from the project's name, author and description when there is none yet.
pub fn read(root: &Path, meta: &ProjectMeta) -> Result<Page> {
    let path = folder(root).join(LISTING);

    if !path.is_file() {
        return Ok(first_page(meta));
    }

    let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;

    serde_json::from_str(&text).map_err(|e| Error::invalid(format!("{} can't be read: {e}", path.display())))
}

/// Keeps the page.
pub fn write(root: &Path, page: &Page) -> Result<()> {
    let dir = folder(root);

    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;

    let path = dir.join(LISTING);
    let text = serde_json::to_string_pretty(page).map_err(|e| Error::Other(e.to_string()))? + "\n";

    fs::write(&path, text).map_err(|e| Error::io(&path, e))
}

fn first_page(meta: &ProjectMeta) -> Page {
    let id: String = meta.name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    let id = id.trim_matches('_').chars().take(64).collect::<String>();
    let summary = meta.description.lines().next().unwrap_or("").chars().take(140).collect();

    Page {
        id: if id.is_empty() { meta.namespace.clone() } else { id },
        version: "1.0.0".into(),
        name: meta.name.chars().take(60).collect(),
        author: meta.author.chars().take(40).collect(),
        summary,
        changes: "First release.".into(),
        ..Page::default()
    }
}

// =================================================================
// Pictures
// =================================================================

/// The page's pictures: the thumbnail, then the gallery in order.
pub fn pictures(root: &Path) -> Pictures {
    let dir = pictures_folder(root);

    Pictures {
        thumbnail: picture(&dir, THUMBNAIL),
        gallery: (1..=MAX_PICTURES).map_while(|n| gallery_name(&dir, n).and_then(|name| picture(&dir, &name))).collect(),
    }
}

/// The name the gallery's picture `n` has on disk: `n.png` or `n.gif`.
fn gallery_name(dir: &Path, n: usize) -> Option<String> {
    ["png", "gif"].iter().map(|ext| format!("{n}.{ext}")).find(|name| dir.join(name).is_file())
}

fn is_gif(name: &str) -> bool {
    name.ends_with(".gif")
}

fn picture(dir: &Path, name: &str) -> Option<Picture> {
    let path = dir.join(name);
    let size = fs::metadata(&path).ok().filter(|m| m.is_file())?.len();
    let found = image_size(&path, is_gif(name));

    Some(Picture { name: name.into(), width: found.map(|s| s.0), height: found.map(|s| s.1), size })
}

/// The bytes of one of the pictures.
pub fn picture_bytes(root: &Path, name: &str) -> Result<Vec<u8>> {
    let path = pictures_folder(root).join(picture_name(name)?);

    fs::read(&path).map_err(|e| Error::io(&path, e))
}

/// Puts a PNG in as the thumbnail (`thumbnail.png`), or a PNG or GIF in place of a gallery picture (`3.png`) or after the gallery's last (`new`). Returns its
/// name, whose ending follows what the picture is: a GIF put in place of `3.png` becomes `3.gif`.
pub fn put_picture(root: &Path, slot: &str, bytes: &[u8]) -> Result<String> {
    let gif = gif_head(bytes).is_some();

    if png_head(bytes).is_none() && !gif {
        return Err(Error::invalid("That isn't a PNG or a GIF. Save it as one of those first."));
    }

    if slot == THUMBNAIL && gif {
        return Err(Error::invalid("The thumbnail must be a PNG: it shows still on the pack's card. A GIF can go in the gallery."));
    }

    let ext = if gif { "gif" } else { "png" };
    let dir = pictures_folder(root);
    let name = if slot == "new" {
        let count = pictures(root).gallery.len();

        if count >= MAX_PICTURES {
            return Err(Error::invalid(format!("The gallery has its {MAX_PICTURES} pictures already. Remove one first.")));
        }
        format!("{}.{ext}", count + 1)
    } else if slot == THUMBNAIL {
        THUMBNAIL.to_string()
    } else {
        let old = picture_name(slot)?;
        let number = old.split('.').next().unwrap_or_default().to_string();
        let name = format!("{number}.{ext}");

        if old != name && dir.join(old).is_file() {
            fs::remove_file(dir.join(old)).map_err(|e| Error::io(dir.join(old), e))?;
        }
        name
    };

    fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    fs::write(dir.join(&name), bytes).map_err(|e| Error::io(dir.join(&name), e))?;
    Ok(name)
}

/// Takes a picture off. The gallery's later pictures move up, so it stays `1.png` to `n.png`.
pub fn remove_picture(root: &Path, name: &str) -> Result<()> {
    let dir = pictures_folder(root);
    let name = picture_name(name)?;

    fs::remove_file(dir.join(name)).map_err(|e| Error::io(dir.join(name), e))?;

    if name == THUMBNAIL {
        return Ok(());
    }

    let order: Vec<String> = (1..=MAX_PICTURES + 1).filter_map(|n| gallery_name(&dir, n)).filter(|n| n != name).collect();

    renumber(&dir, &order)
}

/// Puts the gallery in this order, named by the pictures' present names.
pub fn order_pictures(root: &Path, order: &[String]) -> Result<()> {
    let have: Vec<String> = pictures(root).gallery.into_iter().map(|p| p.name).collect();
    let mut sorted_have = have.clone();
    let mut sorted_order = order.to_vec();

    sorted_have.sort();
    sorted_order.sort();

    if sorted_have != sorted_order {
        return Err(Error::invalid("The gallery changed while it was being sorted. Try again."));
    }

    renumber(&pictures_folder(root), order)
}

/// Renames the pictures in `order` to `1.png`, `2.gif`... (each keeping its ending) through names of their own first, so none is written over.
fn renumber(dir: &Path, order: &[String]) -> Result<()> {
    let ext = |name: &str| if is_gif(name) { "gif" } else { "png" };

    for (i, name) in order.iter().enumerate() {
        fs::rename(dir.join(name), dir.join(format!(".moving-{i}.{}", ext(name)))).map_err(|e| Error::io(dir.join(name), e))?;
    }

    for (i, name) in order.iter().enumerate() {
        let from = dir.join(format!(".moving-{i}.{}", ext(name)));

        fs::rename(&from, dir.join(format!("{}.{}", i + 1, ext(name)))).map_err(|e| Error::io(&from, e))?;
    }

    Ok(())
}

/// A picture's name when it is one the page can have: never a path.
fn picture_name(name: &str) -> Result<&str> {
    let gallery = ["png", "gif"].iter().any(|ext| {
        name.strip_suffix(&format!(".{ext}")).and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=MAX_PICTURES).contains(&n) && name == format!("{n}.{ext}"))
    });

    if name == THUMBNAIL || gallery {
        Ok(name)
    } else {
        Err(Error::invalid(format!("{name} is not one of the page's pictures.")))
    }
}

fn image_size(path: &Path, gif: bool) -> Option<(u32, u32)> {
    let mut head = [0u8; 24];
    let mut file = fs::File::open(path).ok()?;
    let read = file.read(&mut head).ok()?;

    if gif { gif_head(&head[..read]) } else { png_head(&head[..read]) }
}

/// The width and height a GIF says it has, or None when the bytes are not a GIF (`GifSize` in the mod).
fn gif_head(head: &[u8]) -> Option<(u32, u32)> {
    if head.len() < 10 || (&head[..6] != b"GIF87a" && &head[..6] != b"GIF89a") {
        return None;
    }

    let size = (u16::from_le_bytes([head[6], head[7]]) as u32, u16::from_le_bytes([head[8], head[9]]) as u32);

    (size.0 > 0 && size.1 > 0).then_some(size)
}

/// The width and height a PNG says it has, or None when the bytes are not a PNG (`PngSize` in the mod).
fn png_head(head: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    if head.len() < 24 || head[..8] != SIGNATURE {
        return None;
    }

    Some((u32::from_be_bytes(head[16..20].try_into().ok()?), u32::from_be_bytes(head[20..24].try_into().ok()?)))
}

// =================================================================
// What's inside
// =================================================================

/// What the pack holds, counted from its files the way the game counts it (`ContentKind.count`): by kind, only kinds it has. A pack with none of them holds one
/// "other".
pub fn contents(root: &Path) -> BTreeMap<String, u32> {
    count(&walk(root))
}

fn count(paths: &[String]) -> BTreeMap<String, u32> {
    let mut counts = BTreeMap::new();

    for path in paths {
        if let Some(kind) = classify(path) {
            *counts.entry(kind.to_string()).or_insert(0) += 1;
        }
    }

    if counts.is_empty() {
        counts.insert("other".into(), 1);
    }

    counts
}

fn classify(path: &str) -> Option<&'static str> {
    if !path.ends_with(".json") {
        return None;
    }

    let parts: Vec<&str> = path.split('/').collect();

    if parts.len() < 4 || parts[0] != "data" {
        return None;
    }

    match parts[2] {
        "girls" => Some("girls"),
        "scene_definitions" => Some("scenes"),
        "skins" => Some("skins"),
        "skeleton_parts" if parts.len() >= 6 => Some(if CLOTHING_SLOTS.contains(&parts[4]) { "clothing" } else { "parts" }),
        _ => None,
    }
}

/// "3 parts and 2 outfit pieces", in the game's order.
pub fn describe(contents: &BTreeMap<String, u32>) -> String {
    let words: Vec<String> = KINDS
        .iter()
        .filter_map(|(key, one, many)| contents.get(*key).map(|n| if *n == 1 { format!("1 {one}") } else { format!("{n} {many}") }))
        .collect();

    match words.len() {
        0 => "nothing".into(),
        1 => words[0].clone(),
        n => format!("{} and {}", words[..n - 1].join(", "), words[n - 1]),
    }
}

// =================================================================
// Checks
// =================================================================

/// What is wrong with the page and its pictures, and with the pack's files as a `.phpack` holds them, the way the game would say it. The pack's own checks (its
/// girls, scenes and so on) are not here; the export runs those as well.
pub fn problems(root: &Path, page: &Page) -> Vec<Problem> {
    let mut found = Vec::new();
    let mut error = |field: &str, message: String| found.push(Problem { field: field.into(), message, error: true });

    text(&mut error, "name", "The name", &page.name, 60, true);
    text(&mut error, "author", "The author", &page.author, 40, true);
    text(&mut error, "summary", "The summary", &page.summary, 140, true);
    text(&mut error, "description", "The description", &page.description, 4000, false);
    text(&mut error, "changes", "What's new", &page.changes, 1000, false);

    if page.id.is_empty() {
        error("id", "The id is empty. It names the pack on the marketplace, and stays the same for every version.".into());
    } else if !is_id(&page.id) {
        error("id", format!("The id \"{}\" may only have lower-case letters, digits, _ - and ., up to 64.", page.id));
    }

    if !is_version(&page.version) {
        error("version", format!("The version \"{}\" must be three numbers, such as 1.0.0.", page.version));
    }

    if !page.ph.trim().is_empty() && !is_range(&page.ph) {
        error("ph", format!("\"{}\" is not a version range. Give versions such as 1.0.0.", page.ph));
    }

    if page.tags.len() > MAX_TAGS {
        error("tags", format!("It has {} tags; at most {MAX_TAGS}.", page.tags.len()));
    }

    for tag in &page.tags {
        if !is_tag(tag) {
            error("tags", format!("The tag \"{tag}\" may only have lower-case letters, digits, spaces, _ and -, up to 24."));
        }
    }

    if page.credits.len() > MAX_CREDITS {
        error("credits", format!("It has {} credit lines; at most {MAX_CREDITS}.", page.credits.len()));
    }

    for (i, line) in page.credits.iter().enumerate() {
        if line.trim().is_empty() {
            error("credits", format!("Credit line {} is empty.", i + 1));
        } else if line.chars().count() > 120 {
            error("credits", format!("Credit line {} is {} characters; at most 120.", i + 1, line.chars().count()));
        }
    }

    for need in &page.dependencies {
        if !is_id(&need.id) {
            error("dependencies", format!("\"{}\" is not a pack id.", need.id));
        } else if need.id == page.id {
            error("dependencies", "The pack can't need itself.".into());
        } else if !need.version.trim().is_empty() && !is_range(&need.version) {
            error("dependencies", format!("The versions of {} it needs, \"{}\", are not a range.", need.id, need.version));
        }
    }

    let pictures = pictures(root);

    match &pictures.thumbnail {
        None => error("thumbnail", "It has no thumbnail. Browse shows it on the pack's card.".into()),
        Some(p) => picture_problem(&mut error, "thumbnail", p, "The thumbnail", THUMBNAIL_SIZE, true),
    }

    for p in &pictures.gallery {
        let number = p.name.split('.').next().unwrap_or_default();

        picture_problem(&mut error, &p.name, p, &format!("Gallery picture {number}"), if is_gif(&p.name) { GIF_SIZE } else { PICTURE_SIZE }, false);
    }

    for p in pictures.thumbnail.iter().chain(pictures.gallery.iter()) {
        if p.size > MAX_PICTURE_BYTES {
            error(&p.name, format!("{} is {:.1} MB; a picture can be at most {} MB.", p.name, p.size as f64 / 1_048_576.0, MAX_PICTURE_BYTES / 1_048_576));
        }
    }

    let files = walk(root);

    if !files.iter().any(|f| f == "pack.mcmeta") {
        error("pack", "The pack has no pack.mcmeta, so it isn't a data pack.".into());
    }

    if files.len() > MAX_ENTRIES {
        error("pack", format!("The pack has {} files; at most {MAX_ENTRIES}.", files.len()));
    }

    for file in &files {
        if !safe_name(&format!("pack/{file}")) {
            error("pack", format!("{file} has a name the game won't take: no : or \\, and at most {} characters with its folders.", MAX_NAME - 5));
        }
    }

    let total: u64 = files.iter().filter_map(|f| fs::metadata(root.join(f)).ok()).map(|m| m.len()).sum();

    if total > MAX_UNPACKED {
        error("pack", format!("The pack is {} MB; at most {} MB.", total / 1_048_576, MAX_UNPACKED / 1_048_576));
    }

    found
}

fn text(error: &mut impl FnMut(&str, String), field: &str, label: &str, value: &str, max: usize, needed: bool) {
    let length = value.chars().count();

    if needed && value.trim().is_empty() {
        error(field, format!("{label} is empty."));
    } else if length > max {
        error(field, format!("{label} is {length} characters; at most {max}."));
    }
}

fn picture_problem(error: &mut impl FnMut(&str, String), field: &str, p: &Picture, label: &str, max: u32, square: bool) {
    match (p.width, p.height) {
        (Some(w), Some(h)) if w > max || h > max => error(field, format!("{label} is {w} × {h}; at most {max} px a side.")),
        (Some(w), Some(h)) if square && w != h => error(field, format!("{label} is {w} × {h}; it must be square.")),
        (Some(_), Some(_)) => {}
        _ => error(field, format!("{label} is not a {}.", if is_gif(&p.name) { "GIF" } else { "PNG" })),
    }
}

/// `[a-z0-9_.-]{1,64}`.
pub fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c))
}

/// Three numbers, such as `1.0.0`, at most 32 characters.
pub fn is_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();

    version.len() <= 32 && parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// `[a-z0-9 _-]{1,24}`.
fn is_tag(tag: &str) -> bool {
    !tag.is_empty() && tag.len() <= 24 && tag.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || " _-".contains(c))
}

/// A range the game reads (`VersionRange.parse`): `*`, or comparisons such as `>=1.0.0 <2.0.0`, each a version of one to three numbers. At most 64 characters.
pub fn is_range(text: &str) -> bool {
    let text = text.trim();

    if text.len() > 64 {
        return false;
    }

    if text == "*" {
        return true;
    }

    !text.is_empty()
        && text.split_whitespace().all(|part| {
            let number = part.trim_start_matches(['>', '<', '=']);
            let operator = &part[..part.len() - number.len()];
            let pieces: Vec<&str> = number.split('.').collect();

            ["", ">=", "<=", ">", "<", "="].contains(&operator)
                && (1..=3).contains(&pieces.len())
                && pieces.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        })
}

/// A name the game takes inside a `.phpack` (`PhpackFile.safeName`).
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('/')
        && !name.contains(['\\', ':', '\0'])
        && name.split('/').all(|part| part != ".." && part != ".")
}

// =================================================================
// The hash
// =================================================================

/// The hash of the pack's files as `pack/` holds them (`PackHash.of` in the mod): over the files sorted by the bytes of their paths, for each its path, a zero
/// byte, its length as eight bytes (high first) and its bytes.
pub fn hash(root: &Path, files: &[String]) -> Result<String> {
    let mut sorted: Vec<&String> = files.iter().collect();
    let mut digest = Sha256::new();

    sorted.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));

    for rel in sorted {
        let bytes = fs::read(root.join(rel)).map_err(|e| Error::io(root.join(rel), e))?;

        digest.update(rel.as_bytes());
        digest.update([0u8]);
        digest.update((bytes.len() as u64).to_be_bytes());
        digest.update(&bytes);
    }

    Ok(digest.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// =================================================================
// Export
// =================================================================

/// What the export wrote.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Exported {
    pub path: String,
    pub size: u64,
    pub files: usize,
    pub contents: String,
}

/// The name the file is saved under: `<id>-<version>.phpack`.
pub fn file_name(page: &Page) -> String {
    format!("{}-{}.{EXTENSION}", page.id, page.version)
}

/// When this version was exported to `dir` before, in seconds since 1970.
pub fn exported_before(dir: &Path, page: &Page) -> Option<u64> {
    let modified = fs::metadata(dir.join(file_name(page))).ok()?.modified().ok()?;

    modified.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Writes `<id>-<version>.phpack` into `dir`, replacing one of the same name. It refuses while the page has an error; the caller runs the pack's own checks
/// first (`creator` is the Pack Creator's version, for `stamp.json`).
pub fn export(root: &Path, page: &Page, dir: &Path, creator: &str) -> Result<Exported> {
    let errors: Vec<String> = problems(root, page).into_iter().filter(|p| p.error).map(|p| p.message).collect();

    if !errors.is_empty() {
        return Err(Error::invalid(format!("It can't be exported yet: {}", errors.join(" "))));
    }

    if dir.starts_with(root) && !dir.starts_with(root.join(META_DIR)) {
        return Err(Error::invalid("Save the file outside the pack's folder, or it would be packed into itself."));
    }

    let files = walk(root);
    let contents = count(&files);
    let sha256 = hash(root, &files)?;
    let pictures = pictures(root);

    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;

    let destination = dir.join(file_name(page));
    let partial = dir.join(format!(".{}.part", file_name(page)));
    let file = fs::File::create(&partial).map_err(|e| Error::io(&partial, e))?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut add = |name: &str, bytes: &[u8], options: zip::write::SimpleFileOptions| -> Result<()> {
        writer.start_file(name, options).map_err(|e| Error::Other(format!("{name} could not be added: {e}")))?;
        writer.write_all(bytes).map_err(|e| Error::io(&partial, e))
    };

    add("listing.json", listing_json(page, &contents).as_bytes(), options)?;
    add("stamp.json", stamp_json(creator, &sha256).as_bytes(), options)?;

    for picture in pictures.thumbnail.iter().chain(pictures.gallery.iter()) {
        add(&format!("pictures/{}", picture.name), &picture_bytes(root, &picture.name)?, stored)?;
    }

    for rel in &files {
        let bytes = fs::read(root.join(rel)).map_err(|e| Error::io(root.join(rel), e))?;

        add(&format!("pack/{rel}"), &bytes, options)?;
    }

    drop(add);
    writer.finish().map_err(|e| Error::Other(format!("The file could not be finished: {e}")))?;
    fs::rename(&partial, &destination).map_err(|e| Error::io(&destination, e))?;

    let size = fs::metadata(&destination).map(|m| m.len()).unwrap_or(0);

    Ok(Exported { path: destination.to_string_lossy().to_string(), size, files: files.len(), contents: describe(&contents) })
}

/// `listing.json` as the game reads it: the page with `format` and `contents` added and empty optional fields left out.
fn listing_json(page: &Page, contents: &BTreeMap<String, u32>) -> String {
    let mut object = Map::new();
    let mut counts = Map::new();

    for (key, _, _) in KINDS {
        if let Some(n) = contents.get(key) {
            counts.insert(key.into(), json!(n));
        }
    }

    object.insert("format".into(), json!(FORMAT));
    object.insert("id".into(), json!(page.id));
    object.insert("version".into(), json!(page.version));
    object.insert("name".into(), json!(page.name.trim()));
    object.insert("author".into(), json!(page.author.trim()));
    object.insert("summary".into(), json!(page.summary.trim()));

    if !page.description.trim().is_empty() {
        object.insert("description".into(), json!(page.description.trim()));
    }

    if !page.changes.trim().is_empty() {
        object.insert("changes".into(), json!(page.changes.trim()));
    }

    if !page.ph.trim().is_empty() {
        object.insert("ph".into(), json!(page.ph.trim()));
    }

    object.insert("tags".into(), json!(page.tags));
    object.insert("credits".into(), json!(page.credits.iter().map(|c| c.trim()).collect::<Vec<_>>()));
    object.insert("contents".into(), Value::Object(counts));
    object.insert(
        "dependencies".into(),
        Value::Array(page.dependencies.iter().map(|d| json!({ "id": d.id, "version": if d.version.trim().is_empty() { "*" } else { d.version.trim() } })).collect()),
    );

    serde_json::to_string_pretty(&Value::Object(object)).unwrap_or_default() + "\n"
}

fn stamp_json(creator: &str, sha256: &str) -> String {
    let made = now_iso();

    serde_json::to_string_pretty(&json!({ "creator": creator, "checks": "passed", "made": made, "sha256": sha256 })).unwrap_or_default() + "\n"
}

/// The time now as `2026-12-30T12:00:00Z`.
fn now_iso() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    /* Days since 1970 to a date (Howard Hinnant's civil_from_days). */
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_512: [u8; 24] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 2, 0, 0, 0, 2, 0];

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = PNG_512.to_vec();

        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        bytes
    }

    fn pack() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        for (rel, text) in [
            ("pack.mcmeta", "{}"),
            ("data/sample/skeleton_parts/jenny/hair/long.json", "{}"),
            ("data/sample/skeleton_parts/jenny/hair/bob.json", "{}"),
            ("data/sample/skeleton_parts/jenny/top/shirt.json", "{}"),
            ("data/pleasurehorizons/girls/jenny.json", "{}"),
            ("data/sample/asset_sync/textures/a.png", "x"),
        ] {
            fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
            fs::write(root.join(rel), text).unwrap();
        }

        dir
    }

    fn page() -> Page {
        Page { id: "sample_hair".into(), version: "1.0.0".into(), name: "Sample hair".into(), author: "Someone".into(), summary: "Hair.".into(), ..Page::default() }
    }

    #[test]
    fn counts_like_the_game() {
        let dir = pack();
        let counted = contents(dir.path());

        assert_eq!(counted.get("parts"), Some(&2));
        assert_eq!(counted.get("clothing"), Some(&1));
        assert_eq!(counted.get("girls"), Some(&1));
        assert_eq!(describe(&counted), "1 girl, 2 parts and 1 outfit piece");
        assert_eq!(count(&["pack.mcmeta".into()]).get("other"), Some(&1));
    }

    #[test]
    fn ranges_and_ids() {
        assert!(is_range(">=1.0.0 <2.0.0"));
        assert!(is_range("*"));
        assert!(is_range("1.2"));
        assert!(!is_range(">=1.0.0.0"));
        assert!(!is_range("=>1.0"));
        assert!(is_id("sample_hair-2.x"));
        assert!(!is_id("Sample"));
        assert!(is_version("10.0.3"));
        assert!(!is_version("1.0"));
    }

    #[test]
    fn hash_follows_the_game() {
        let dir = tempfile::tempdir().unwrap();

        fs::write(dir.path().join("b"), "22").unwrap();
        fs::write(dir.path().join("a"), "1").unwrap();

        let mut expected = Sha256::new();

        expected.update(b"a\0\0\0\0\0\0\0\0\x011");
        expected.update(b"b\0\0\0\0\0\0\0\0\x0222");

        let expected: String = expected.finalize().iter().map(|b| format!("{b:02x}")).collect();

        assert_eq!(hash(dir.path(), &["b".into(), "a".into()]).unwrap(), expected);
    }

    #[test]
    fn pictures_keep_their_order() {
        let dir = pack();
        let root = dir.path();

        put_picture(root, THUMBNAIL, &png(512, 512)).unwrap();

        for size in [100, 200, 300] {
            put_picture(root, "new", &png(size, size)).unwrap();
        }

        order_pictures(root, &["3.png".into(), "1.png".into(), "2.png".into()]).unwrap();
        assert_eq!(pictures(root).gallery.iter().map(|p| p.width.unwrap()).collect::<Vec<_>>(), vec![300, 100, 200]);

        remove_picture(root, "1.png").unwrap();
        assert_eq!(pictures(root).gallery.iter().map(|p| (p.name.clone(), p.width.unwrap())).collect::<Vec<_>>(), vec![("1.png".into(), 100), ("2.png".into(), 200)]);
        assert!(put_picture(root, "../x.png", &png(1, 1)).is_err());
        assert!(put_picture(root, "new", b"not a png at all, no, not one bit").is_err());
    }

    fn gif(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = b"GIF89a".to_vec();

        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0x3B]);
        bytes
    }

    #[test]
    fn the_gallery_takes_gifs() {
        let dir = pack();
        let root = dir.path();

        assert!(put_picture(root, THUMBNAIL, &gif(512, 512)).is_err(), "the thumbnail stays a PNG");
        put_picture(root, "new", &png(100, 100)).unwrap();
        assert_eq!(put_picture(root, "new", &gif(200, 100)).unwrap(), "2.gif");
        put_picture(root, "new", &png(300, 300)).unwrap();
        assert_eq!(pictures(root).gallery.iter().map(|p| (p.name.clone(), p.width.unwrap())).collect::<Vec<_>>(),
            vec![("1.png".into(), 100), ("2.gif".into(), 200), ("3.png".into(), 300)]);

        order_pictures(root, &["2.gif".into(), "3.png".into(), "1.png".into()]).unwrap();
        assert_eq!(pictures(root).gallery.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), vec!["1.gif", "2.png", "3.png"]);

        assert_eq!(put_picture(root, "2.png", &gif(1500, 10)).unwrap(), "2.gif", "a GIF in place of a PNG takes its number");
        assert!(!pictures_folder(root).join("2.png").exists());

        let page = page();
        let problems = problems(root, &page);

        assert!(problems.iter().any(|p| p.field == "2.gif" && p.message.contains("at most 1280")), "{problems:?}");

        remove_picture(root, "1.gif").unwrap();
        assert_eq!(pictures(root).gallery.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), vec!["1.gif", "2.png"]);
    }

    #[test]
    fn problems_and_export() {
        let dir = pack();
        let root = dir.path();
        let out = tempfile::tempdir().unwrap();
        let mut page = page();

        page.ph = ">=0.9.0".into();
        page.tags = vec!["hair".into(), "Bad Tag".into()];

        let found = problems(root, &page);

        assert!(found.iter().any(|p| p.field == "thumbnail"));
        assert!(found.iter().any(|p| p.field == "tags"));
        assert!(export(root, &page, out.path(), "0.4.0").is_err());

        page.tags = vec!["hair".into()];
        put_picture(root, THUMBNAIL, &png(600, 600)).unwrap();
        assert!(problems(root, &page).iter().any(|p| p.field == "thumbnail" && p.message.contains("at most 512")));

        put_picture(root, THUMBNAIL, &png(512, 512)).unwrap();
        put_picture(root, "new", &png(1920, 1080)).unwrap();
        assert!(problems(root, &page).is_empty());

        let done = export(root, &page, out.path(), "0.4.0").unwrap();

        assert!(done.path.ends_with("sample_hair-1.0.0.phpack"));
        assert!(exported_before(out.path(), &page).is_some());

        let mut zip = zip::ZipArchive::new(fs::File::open(&done.path).unwrap()).unwrap();
        let names: Vec<String> = zip.file_names().map(String::from).collect();

        assert!(names.contains(&"pack/pack.mcmeta".to_string()));
        assert!(names.contains(&"pictures/thumbnail.png".to_string()));
        assert!(names.contains(&"pictures/1.png".to_string()));
        assert!(!names.iter().any(|n| n.contains(".packcreator")));

        let mut listing = String::new();

        zip.by_name("listing.json").unwrap().read_to_string(&mut listing).unwrap();

        let listing: Value = serde_json::from_str(&listing).unwrap();

        assert_eq!(listing["format"], 1);
        assert_eq!(listing["contents"]["parts"], 2);
        assert_eq!(listing["ph"], ">=0.9.0");
        assert!(listing.get("description").is_none());

        let mut stamp = String::new();

        zip.by_name("stamp.json").unwrap().read_to_string(&mut stamp).unwrap();

        let stamp: Value = serde_json::from_str(&stamp).unwrap();

        assert_eq!(stamp["sha256"], hash(root, &walk(root)).unwrap());
        assert_eq!(stamp["checks"], "passed");
        assert!(stamp["made"].as_str().unwrap().ends_with('Z'));
    }
}
