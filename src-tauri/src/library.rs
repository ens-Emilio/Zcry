use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const INDEX_FILENAME: &str = "index.json";
const IMAGES_DIR: &str = "images";
const BACKUP_FORMAT_VERSION: u32 = 1;

static BATCH_OCR_CANCELLED: AtomicBool = AtomicBool::new(false);

fn default_max_days() -> u32 {
    90
}

fn default_max_mb() -> u64 {
    512
}

fn default_trash_retention_days() -> u32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LibrarySettings {
    pub enabled: bool,
    pub custom_dir: Option<String>,
    #[serde(default = "default_max_days")]
    pub max_days: u32,
    #[serde(default = "default_max_mb")]
    pub max_mb: u64,
    #[serde(default = "default_trash_retention_days")]
    pub trash_retention_days: u32,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            custom_dir: None,
            max_days: default_max_days(),
            max_mb: default_max_mb(),
            trash_retention_days: default_trash_retention_days(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub created_at: u64,
    pub image_path: String,
    pub ocr_text: String,
    pub tags: Vec<String>,
    pub collection_id: Option<String>,
    pub sort_order: i64,
    pub favorite: bool,
    pub content_hash: String,
    pub dhash: u64,
    pub trashed_at: Option<u64>,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct LibraryIndex {
    version: u32,
    items: Vec<LibraryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaveCaptureResult {
    pub item: LibraryItem,
    pub duplicate_of: Option<String>,
    pub is_duplicate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SimilarCaptureMatch {
    pub item: LibraryItem,
    pub distance: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionReport {
    pub removed_by_age: usize,
    pub removed_by_size: usize,
    pub remaining_count: usize,
    pub remaining_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryBackupEntry {
    pub item: LibraryItem,
    pub image_base64: String,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryBackupArchive {
    pub format_version: u32,
    pub exported_at: u64,
    pub entries: Vec<LibraryBackupEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub restored_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LoadedLibraryImage {
    pub item: LibraryItem,
    pub image_base64: String,
    pub mime_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownExportResult {
    pub markdown_path: String,
    pub attachment_path: String,
    pub relative_link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflictReport {
    pub library_dir: String,
    pub has_conflicts: bool,
    pub conflict_files: Vec<String>,
    pub missing_images: Vec<String>,
    pub duplicate_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchItemError {
    pub id: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchExportResult {
    pub exported_paths: Vec<String>,
    pub errors: Vec<BatchItemError>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchOcrProgress {
    pub total: usize,
    pub processed: usize,
    pub current_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchOcrFileResult {
    pub path: String,
    pub text: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchOcrResult {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub results: Vec<BatchOcrFileResult>,
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn settings_file_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zeroflow")
        .join("library.json")
}

pub fn default_library_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zeroflow")
        .join("library")
}

pub fn resolve_library_dir(settings: &LibrarySettings) -> PathBuf {
    if let Some(custom) = settings.custom_dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        PathBuf::from(custom)
    } else {
        default_library_dir()
    }
}

pub fn load_library_settings() -> LibrarySettings {
    match fs::read_to_string(settings_file_path()) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => LibrarySettings::default(),
    }
}

pub fn save_library_settings(settings: &LibrarySettings) -> Result<(), String> {
    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("serialize library settings: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("write library settings: {e}"))
}

#[tauri::command]
pub fn get_library_settings() -> LibrarySettings {
    load_library_settings()
}

#[tauri::command]
pub fn set_library_settings(settings: LibrarySettings) -> Result<(), String> {
    save_library_settings(&settings)
}

fn active_library_dir() -> Result<PathBuf, String> {
    let settings = load_library_settings();
    if !settings.enabled {
        return Err("local capture library is disabled".into());
    }
    Ok(resolve_library_dir(&settings))
}

fn load_index(library_dir: &Path) -> Result<LibraryIndex, String> {
    let path = library_dir.join(INDEX_FILENAME);
    if !path.exists() {
        return Ok(LibraryIndex {
            version: 1,
            items: Vec::new(),
        });
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("read library index: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("parse library index: {e}"))
}

fn save_index(library_dir: &Path, index: &LibraryIndex) -> Result<(), String> {
    fs::create_dir_all(library_dir.join(IMAGES_DIR))
        .map_err(|e| format!("create library directories: {e}"))?;
    let json = serde_json::to_string_pretty(index)
        .map_err(|e| format!("serialize library index: {e}"))?;
    let tmp_path = library_dir.join("index.json.tmp");
    let final_path = library_dir.join(INDEX_FILENAME);
    fs::write(&tmp_path, json).map_err(|e| format!("write temp index: {e}"))?;
    fs::rename(&tmp_path, &final_path).map_err(|e| format!("replace library index: {e}"))
}

fn decode_base64_image(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim();
    let payload = trimmed
        .split_once(";base64,")
        .map(|(_, data)| data)
        .unwrap_or(trimmed);
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| format!("invalid base64 image: {e}"))
}

fn detect_image_extension(bytes: &[u8]) -> (&'static str, &'static str) {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("png", "image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        ("jpg", "image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        ("webp", "image/webp")
    } else {
        ("png", "image/png")
    }
}

pub fn compute_content_hash(bytes: &[u8]) -> String {
    let mut crc = crc32fast::Hasher::new();
    crc.update(bytes);
    let crc32 = crc.finalize();

    // Combine CRC32 with 64-bit FNV-1a and length to avoid 32-bit collisions.
    let mut fnv: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        fnv ^= u64::from(b);
        fnv = fnv.wrapping_mul(0x100000001b3);
    }
    format!("{crc32:08x}-{fnv:016x}-{}", bytes.len())
}

pub fn compute_dhash(bytes: &[u8]) -> Result<u64, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("decode image for dhash: {e}"))?;
    let small = img.resize_exact(9, 8, FilterType::Triangle).to_luma8();
    let mut hash: u64 = 0;
    for y in 0..8 {
        for x in 0..8 {
            let left = small.get_pixel(x, y)[0];
            let right = small.get_pixel(x + 1, y)[0];
            if left > right {
                hash |= 1_u64 << (y * 8 + x);
            }
        }
    }
    Ok(hash)
}

pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.iter().any(|existing: &String| existing.eq_ignore_ascii_case(trimmed)) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn resolve_item_image_path(library_dir: &Path, image_path: &str) -> Result<PathBuf, String> {
    let rel = Path::new(image_path);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("invalid library image path".into());
    }
    Ok(library_dir.join(rel))
}

fn sanitize_slug(raw: &str, fallback: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn sanitize_filename(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(format!("invalid filename: {raw}"));
    }
    Ok(name.to_string())
}

pub fn save_capture_to_library_in(
    library_dir: &Path,
    image_base64: &str,
    ocr_text: &str,
    tags: Vec<String>,
    collection_id: Option<String>,
    now_secs: Option<u64>,
) -> Result<SaveCaptureResult, String> {
    let bytes = decode_base64_image(image_base64)?;
    if bytes.is_empty() {
        return Err("cannot save empty image".into());
    }
    let content_hash = compute_content_hash(&bytes);
    let dhash = compute_dhash(&bytes)?;

    let mut index = load_index(library_dir)?;
    if let Some(existing) = index.items.iter().find(|item| {
        item.trashed_at.is_none()
            && item.content_hash == content_hash
            && resolve_item_image_path(library_dir, &item.image_path)
                .ok()
                .and_then(|p| fs::read(p).ok())
                .as_deref()
                == Some(bytes.as_slice())
    }) {
        return Ok(SaveCaptureResult {
            item: existing.clone(),
            duplicate_of: Some(existing.id.clone()),
            is_duplicate: true,
        });
    }

    fs::create_dir_all(library_dir.join(IMAGES_DIR))
        .map_err(|e| format!("create library image dir: {e}"))?;

    let id = Uuid::new_v4().to_string();
    let (ext, _) = detect_image_extension(&bytes);
    let rel_path = format!("{IMAGES_DIR}/{id}.{ext}");
    let abs_path = library_dir.join(&rel_path);
    fs::write(&abs_path, &bytes).map_err(|e| format!("write capture image: {e}"))?;

    let clean_collection = collection_id
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty());
    let next_sort_order = match clean_collection.as_deref() {
        Some(col) => {
            index
                .items
                .iter()
                .filter(|item| item.collection_id.as_deref() == Some(col))
                .map(|item| item.sort_order)
                .max()
                .unwrap_or(-1)
                + 1
        }
        None => 0,
    };

    let item = LibraryItem {
        id,
        created_at: now_secs.unwrap_or_else(now_epoch_secs),
        image_path: rel_path,
        ocr_text: ocr_text.trim().to_string(),
        tags: normalize_tags(tags),
        collection_id: clean_collection,
        sort_order: next_sort_order,
        favorite: false,
        content_hash,
        dhash,
        trashed_at: None,
        revision: 1,
    };

    index.items.push(item.clone());
    save_index(library_dir, &index)?;

    Ok(SaveCaptureResult {
        item,
        duplicate_of: None,
        is_duplicate: false,
    })
}

#[tauri::command]
pub fn save_capture_to_library(
    image_base64: String,
    ocr_text: String,
    tags: Vec<String>,
    collection_id: Option<String>,
) -> Result<SaveCaptureResult, String> {
    let dir = active_library_dir()?;
    save_capture_to_library_in(&dir, &image_base64, &ocr_text, tags, collection_id, None)
}

pub fn search_library_in(
    library_dir: &Path,
    query: Option<&str>,
    tag: Option<&str>,
    collection_id: Option<&str>,
    favorites_only: bool,
    include_trash: bool,
) -> Result<Vec<LibraryItem>, String> {
    let index = load_index(library_dir)?;
    let query_tokens: Vec<String> = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|q| q.split_whitespace().map(|t| t.to_ascii_lowercase()).collect())
        .unwrap_or_default();
    let tag_filter = tag.map(str::trim).filter(|s| !s.is_empty());
    let collection_filter = collection_id.map(str::trim).filter(|s| !s.is_empty());

    let mut matches: Vec<LibraryItem> = index
        .items
        .into_iter()
        .filter(|item| {
            if !include_trash && item.trashed_at.is_some() {
                return false;
            }
            if favorites_only && !item.favorite {
                return false;
            }
            if let Some(target_col) = collection_filter {
                if item.collection_id.as_deref() != Some(target_col) {
                    return false;
                }
            }
            if let Some(target_tag) = tag_filter {
                if !item
                    .tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(target_tag))
                {
                    return false;
                }
            }
            if !query_tokens.is_empty() {
                let hay = item.ocr_text.to_ascii_lowercase();
                if !query_tokens.iter().all(|tok| hay.contains(tok)) {
                    return false;
                }
            }
            true
        })
        .collect();

    if collection_filter.is_some() {
        matches.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
    } else {
        matches.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    }

    Ok(matches)
}

#[tauri::command]
pub fn search_library(
    query: Option<String>,
    tag: Option<String>,
    collection_id: Option<String>,
    favorites_only: bool,
    include_trash: bool,
) -> Result<Vec<LibraryItem>, String> {
    let dir = active_library_dir()?;
    search_library_in(
        &dir,
        query.as_deref(),
        tag.as_deref(),
        collection_id.as_deref(),
        favorites_only,
        include_trash,
    )
}

pub fn tag_library_items_in(
    library_dir: &Path,
    ids: &[String],
    add_tags: &[String],
    remove_tags: &[String],
) -> Result<Vec<LibraryItem>, String> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let adds = normalize_tags(add_tags.to_vec());
    let removes: Vec<String> = remove_tags
        .iter()
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();

    let mut index = load_index(library_dir)?;
    let mut updated = Vec::new();
    for item in &mut index.items {
        if !id_set.contains(item.id.as_str()) {
            continue;
        }
        let mut changed = false;
        for add in &adds {
            if !item.tags.iter().any(|t| t.eq_ignore_ascii_case(add)) {
                item.tags.push(add.clone());
                changed = true;
            }
        }
        if !removes.is_empty() {
            let before = item.tags.len();
            item.tags
                .retain(|t| !removes.contains(&t.to_ascii_lowercase()));
            if item.tags.len() != before {
                changed = true;
            }
        }
        if changed {
            item.revision += 1;
        }
        updated.push(item.clone());
    }
    save_index(library_dir, &index)?;
    Ok(updated)
}

#[tauri::command]
pub fn tag_library_items(
    ids: Vec<String>,
    add_tags: Vec<String>,
    remove_tags: Vec<String>,
) -> Result<Vec<LibraryItem>, String> {
    let dir = active_library_dir()?;
    tag_library_items_in(&dir, &ids, &add_tags, &remove_tags)
}

pub fn reorder_collection_in(
    library_dir: &Path,
    collection_id: &str,
    ordered_ids: &[String],
) -> Result<Vec<LibraryItem>, String> {
    let col = collection_id.trim();
    if col.is_empty() {
        return Err("collection_id cannot be empty".into());
    }
    let mut index = load_index(library_dir)?;
    let order_pos: HashMap<&str, i64> = ordered_ids
        .iter()
        .enumerate()
        .map(|(idx, id)| (id.as_str(), idx as i64))
        .collect();
    let mut next_tail = ordered_ids.len() as i64;

    for item in &mut index.items {
        if let Some(&pos) = order_pos.get(item.id.as_str()) {
            item.collection_id = Some(col.to_string());
            item.sort_order = pos;
            item.revision += 1;
        } else if item.collection_id.as_deref() == Some(col) {
            item.sort_order = next_tail;
            next_tail += 1;
            item.revision += 1;
        }
    }

    save_index(library_dir, &index)?;
    search_library_in(library_dir, None, None, Some(col), false, false)
}

#[tauri::command]
pub fn reorder_collection(
    collection_id: String,
    ordered_ids: Vec<String>,
) -> Result<Vec<LibraryItem>, String> {
    let dir = active_library_dir()?;
    reorder_collection_in(&dir, &collection_id, &ordered_ids)
}

pub fn toggle_favorite_in(library_dir: &Path, id: &str) -> Result<LibraryItem, String> {
    let mut index = load_index(library_dir)?;
    let item = index
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("library item not found: {id}"))?;
    item.favorite = !item.favorite;
    item.revision += 1;
    let cloned = item.clone();
    save_index(library_dir, &index)?;
    Ok(cloned)
}

#[tauri::command]
pub fn toggle_favorite(id: String) -> Result<LibraryItem, String> {
    let dir = active_library_dir()?;
    toggle_favorite_in(&dir, &id)
}

pub fn move_to_trash_in(
    library_dir: &Path,
    ids: &[String],
    now_secs: Option<u64>,
) -> Result<Vec<LibraryItem>, String> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let ts = now_secs.unwrap_or_else(now_epoch_secs);
    let mut index = load_index(library_dir)?;
    let mut updated = Vec::new();
    for item in &mut index.items {
        if id_set.contains(item.id.as_str()) {
            if item.trashed_at.is_none() {
                item.trashed_at = Some(ts);
                item.revision += 1;
            }
            updated.push(item.clone());
        }
    }
    save_index(library_dir, &index)?;
    Ok(updated)
}

#[tauri::command]
pub fn move_to_trash(ids: Vec<String>) -> Result<Vec<LibraryItem>, String> {
    let dir = active_library_dir()?;
    move_to_trash_in(&dir, &ids, None)
}

pub fn restore_from_trash_in(
    library_dir: &Path,
    ids: &[String],
) -> Result<Vec<LibraryItem>, String> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut index = load_index(library_dir)?;
    let mut updated = Vec::new();
    for item in &mut index.items {
        if id_set.contains(item.id.as_str()) {
            if item.trashed_at.is_some() {
                item.trashed_at = None;
                item.revision += 1;
            }
            updated.push(item.clone());
        }
    }
    save_index(library_dir, &index)?;
    Ok(updated)
}

#[tauri::command]
pub fn restore_from_trash(ids: Vec<String>) -> Result<Vec<LibraryItem>, String> {
    let dir = active_library_dir()?;
    restore_from_trash_in(&dir, &ids)
}

fn item_file_size(library_dir: &Path, item: &LibraryItem) -> u64 {
    resolve_item_image_path(library_dir, &item.image_path)
        .ok()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0)
}

fn remove_item_image_file(library_dir: &Path, item: &LibraryItem) {
    if let Ok(path) = resolve_item_image_path(library_dir, &item.image_path) {
        let _ = fs::remove_file(path);
    }
}

pub fn apply_retention_policy_with_max_bytes(
    library_dir: &Path,
    max_days: u32,
    max_bytes: u64,
    now_secs: u64,
) -> Result<RetentionReport, String> {
    let mut index = load_index(library_dir)?;
    let mut removed_by_age = 0;

    if max_days > 0 {
        let cutoff = now_secs.saturating_sub(u64::from(max_days) * 86_400);
        let mut kept = Vec::with_capacity(index.items.len());
        for item in index.items {
            let expired = item.created_at < cutoff
                || item.trashed_at.is_some_and(|trashed| trashed < cutoff);
            if expired {
                remove_item_image_file(library_dir, &item);
                removed_by_age += 1;
            } else {
                kept.push(item);
            }
        }
        index.items = kept;
    }

    let mut removed_by_size = 0;
    if max_bytes > 0 {
        let mut total_bytes: u64 = index
            .items
            .iter()
            .map(|item| item_file_size(library_dir, item))
            .sum();

        if total_bytes > max_bytes {
            // Prune trashed items first, then oldest items by created_at.
            index.items.sort_by(|a, b| {
                b.trashed_at
                    .is_some()
                    .cmp(&a.trashed_at.is_some())
                    .then_with(|| a.created_at.cmp(&b.created_at))
            });
            let mut kept = Vec::new();
            for item in index.items {
                if total_bytes > max_bytes {
                    let sz = item_file_size(library_dir, &item);
                    remove_item_image_file(library_dir, &item);
                    total_bytes = total_bytes.saturating_sub(sz);
                    removed_by_size += 1;
                } else {
                    kept.push(item);
                }
            }
            index.items = kept;
        }
    }

    let remaining_bytes: u64 = index
        .items
        .iter()
        .map(|item| item_file_size(library_dir, item))
        .sum();
    let remaining_count = index.items.len();
    save_index(library_dir, &index)?;

    Ok(RetentionReport {
        removed_by_age,
        removed_by_size,
        remaining_count,
        remaining_bytes,
    })
}

pub fn apply_retention_policy_in(
    library_dir: &Path,
    max_days: u32,
    max_mb: u64,
    now_secs: u64,
) -> Result<RetentionReport, String> {
    let max_bytes = max_mb.saturating_mul(1024 * 1024);
    apply_retention_policy_with_max_bytes(library_dir, max_days, max_bytes, now_secs)
}

#[tauri::command]
pub fn apply_retention_policy(max_days: u32, max_mb: u64) -> Result<RetentionReport, String> {
    let dir = active_library_dir()?;
    apply_retention_policy_in(&dir, max_days, max_mb, now_epoch_secs())
}

pub fn find_similar_captures_in(
    library_dir: &Path,
    image_base64: &str,
    max_distance: u32,
) -> Result<Vec<SimilarCaptureMatch>, String> {
    let bytes = decode_base64_image(image_base64)?;
    let target_dhash = compute_dhash(&bytes)?;
    let index = load_index(library_dir)?;

    let mut results: Vec<SimilarCaptureMatch> = index
        .items
        .into_iter()
        .filter(|item| item.trashed_at.is_none())
        .filter_map(|item| {
            let distance = hamming_distance(item.dhash, target_dhash);
            if distance <= max_distance {
                Some(SimilarCaptureMatch { item, distance })
            } else {
                None
            }
        })
        .collect();

    results.sort_by(|a, b| {
        a.distance
            .cmp(&b.distance)
            .then_with(|| b.item.created_at.cmp(&a.item.created_at))
    });
    Ok(results)
}

#[tauri::command]
pub fn find_similar_captures(
    image_base64: String,
    max_distance: u32,
) -> Result<Vec<SimilarCaptureMatch>, String> {
    let dir = active_library_dir()?;
    find_similar_captures_in(&dir, &image_base64, max_distance)
}

pub fn backup_library_in(library_dir: &Path, dest_path: &Path) -> Result<usize, String> {
    let index = load_index(library_dir)?;
    let mut entries = Vec::with_capacity(index.items.len());
    for item in index.items {
        let img_path = resolve_item_image_path(library_dir, &item.image_path)?;
        let bytes = fs::read(&img_path)
            .map_err(|e| format!("read image for backup ({}): {e}", img_path.display()))?;
        let extension = img_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_string();
        let image_base64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        entries.push(LibraryBackupEntry {
            item,
            image_base64,
            extension,
        });
    }

    let archive = LibraryBackupArchive {
        format_version: BACKUP_FORMAT_VERSION,
        exported_at: now_epoch_secs(),
        entries,
    };
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create backup dir: {e}"))?;
    }
    let count = archive.entries.len();
    let json = serde_json::to_string_pretty(&archive)
        .map_err(|e| format!("serialize backup archive: {e}"))?;
    fs::write(dest_path, json).map_err(|e| format!("write backup archive: {e}"))?;
    Ok(count)
}

#[tauri::command]
pub fn backup_library(dest_path: String) -> Result<usize, String> {
    let dir = active_library_dir()?;
    backup_library_in(&dir, Path::new(&dest_path))
}

pub fn restore_library_in(library_dir: &Path, src_path: &Path) -> Result<RestoreReport, String> {
    let text = fs::read_to_string(src_path).map_err(|e| format!("read backup archive: {e}"))?;
    let archive: LibraryBackupArchive =
        serde_json::from_str(&text).map_err(|e| format!("parse backup archive: {e}"))?;
    if archive.format_version != BACKUP_FORMAT_VERSION {
        return Err(format!(
            "unsupported backup format version: {}",
            archive.format_version
        ));
    }

    fs::create_dir_all(library_dir.join(IMAGES_DIR))
        .map_err(|e| format!("create library image dir: {e}"))?;
    let mut index = load_index(library_dir)?;
    let mut existing_by_id: HashMap<String, usize> = index
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.id.clone(), i))
        .collect();

    let mut restored_count = 0;
    let mut skipped_count = 0;

    for entry in archive.entries {
        let safe_id = sanitize_slug(&entry.item.id, "");
        if safe_id.is_empty() {
            return Err("invalid item id in backup archive".into());
        }
        let ext = sanitize_slug(&entry.extension, "png");
        let bytes = decode_base64_image(&entry.image_base64)?;

        if let Some(&idx) = existing_by_id.get(&entry.item.id) {
            if entry.item.revision <= index.items[idx].revision {
                skipped_count += 1;
                continue;
            }
            let rel_path = format!("{IMAGES_DIR}/{safe_id}.{ext}");
            fs::write(library_dir.join(&rel_path), &bytes)
                .map_err(|e| format!("restore image file: {e}"))?;
            let mut updated_item = entry.item;
            updated_item.image_path = rel_path;
            index.items[idx] = updated_item;
            restored_count += 1;
        } else {
            let rel_path = format!("{IMAGES_DIR}/{safe_id}.{ext}");
            fs::write(library_dir.join(&rel_path), &bytes)
                .map_err(|e| format!("restore image file: {e}"))?;
            let mut restored_item = entry.item;
            restored_item.image_path = rel_path;
            existing_by_id.insert(restored_item.id.clone(), index.items.len());
            index.items.push(restored_item);
            restored_count += 1;
        }
    }

    save_index(library_dir, &index)?;
    Ok(RestoreReport {
        restored_count,
        skipped_count,
    })
}

#[tauri::command]
pub fn restore_library(src_path: String) -> Result<RestoreReport, String> {
    let dir = active_library_dir()?;
    restore_library_in(&dir, Path::new(&src_path))
}

pub fn load_library_image_in(
    library_dir: &Path,
    id: &str,
) -> Result<LoadedLibraryImage, String> {
    let index = load_index(library_dir)?;
    let item = index
        .items
        .into_iter()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("library item not found: {id}"))?;
    let path = resolve_item_image_path(library_dir, &item.image_path)?;
    let bytes = fs::read(&path).map_err(|e| format!("read library image: {e}"))?;
    let (_, mime_type) = detect_image_extension(&bytes);
    let image_base64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(LoadedLibraryImage {
        item,
        image_base64,
        mime_type: mime_type.to_string(),
    })
}

#[tauri::command]
pub fn load_library_image(id: String) -> Result<LoadedLibraryImage, String> {
    let dir = active_library_dir()?;
    load_library_image_in(&dir, &id)
}

pub fn export_markdown_note_in(
    dest_dir: &Path,
    title: &str,
    image_bytes: &[u8],
    ocr_text: &str,
) -> Result<MarkdownExportResult, String> {
    if image_bytes.is_empty() {
        return Err("cannot export markdown note with empty image".into());
    }
    let display_title = if title.trim().is_empty() {
        "Capture"
    } else {
        title.trim()
    };
    let slug = sanitize_slug(display_title, "capture");
    let (ext, _) = detect_image_extension(image_bytes);
    let assets_dir = dest_dir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| format!("create markdown assets dir: {e}"))?;

    let relative_link = format!("assets/{slug}.{ext}");
    let attachment_path = dest_dir.join(&relative_link);
    fs::write(&attachment_path, image_bytes)
        .map_err(|e| format!("write markdown attachment: {e}"))?;

    let markdown_path = dest_dir.join(format!("{slug}.md"));
    let mut md = format!("# {display_title}\n\n![{display_title}]({relative_link})\n");
    let clean_ocr = ocr_text.trim();
    if !clean_ocr.is_empty() {
        md.push_str("\n## OCR\n\n");
        md.push_str(clean_ocr);
        md.push('\n');
    }
    fs::write(&markdown_path, md).map_err(|e| format!("write markdown note: {e}"))?;

    Ok(MarkdownExportResult {
        markdown_path: markdown_path.to_string_lossy().into_owned(),
        attachment_path: attachment_path.to_string_lossy().into_owned(),
        relative_link,
    })
}

#[tauri::command]
pub fn export_markdown_note(
    dest_dir: String,
    title: String,
    image_bytes: Vec<u8>,
    ocr_text: String,
) -> Result<MarkdownExportResult, String> {
    export_markdown_note_in(Path::new(&dest_dir), &title, &image_bytes, &ocr_text)
}

pub fn save_to_named_folder_in(
    folder_path: &Path,
    filename: &str,
    bytes: &[u8],
) -> Result<String, String> {
    if folder_path.as_os_str().is_empty() {
        return Err("destination folder path cannot be empty".into());
    }
    let safe_name = sanitize_filename(filename)?;
    fs::create_dir_all(folder_path).map_err(|e| format!("create named folder: {e}"))?;
    let dest = folder_path.join(safe_name);
    fs::write(&dest, bytes).map_err(|e| format!("write to named folder: {e}"))?;
    Ok(dest.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn save_to_named_folder(
    folder_path: String,
    filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    save_to_named_folder_in(Path::new(&folder_path), &filename, &bytes)
}

fn is_sync_conflict_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains(".sync-conflict-")
        || lower.contains("conflicted copy")
        || lower.contains(".conflict.")
}

fn collect_conflict_files(dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| format!("read sync dir: {e}"))? {
        let entry = entry.map_err(|e| format!("read sync entry: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_conflict_files(&path, out)?;
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if is_sync_conflict_filename(name) {
                out.push(path.to_string_lossy().into_owned());
            }
        }
    }
    Ok(())
}

pub fn check_sync_conflicts_in(library_dir: &Path) -> Result<SyncConflictReport, String> {
    let mut conflict_files = Vec::new();
    collect_conflict_files(library_dir, &mut conflict_files)?;
    conflict_files.sort();

    let index = load_index(library_dir)?;
    let mut seen_ids = HashSet::new();
    let mut duplicate_ids = Vec::new();
    let mut missing_images = Vec::new();

    for item in &index.items {
        if !seen_ids.insert(item.id.clone()) && !duplicate_ids.contains(&item.id) {
            duplicate_ids.push(item.id.clone());
        }
        if item.trashed_at.is_none() {
            let missing = match resolve_item_image_path(library_dir, &item.image_path) {
                Ok(p) => !p.exists(),
                Err(_) => true,
            };
            if missing {
                missing_images.push(item.id.clone());
            }
        }
    }

    let has_conflicts =
        !conflict_files.is_empty() || !missing_images.is_empty() || !duplicate_ids.is_empty();

    Ok(SyncConflictReport {
        library_dir: library_dir.to_string_lossy().into_owned(),
        has_conflicts,
        conflict_files,
        missing_images,
        duplicate_ids,
    })
}

#[tauri::command]
pub fn check_sync_conflicts(library_dir: String) -> Result<SyncConflictReport, String> {
    check_sync_conflicts_in(Path::new(&library_dir))
}

fn unix_secs_to_ymd(secs: u64) -> (i64, u32, u32) {
    // Howard Hinnant civil-from-days algorithm in pure arithmetic.
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn unix_secs_to_hms(secs: u64) -> (u64, u64, u64) {
    let secs_of_day = secs % 86_400;
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let sec = secs_of_day % 60;
    (hour, min, sec)
}

fn render_export_filename(
    template: &str,
    item: &LibraryItem,
    index_one_based: usize,
    width: u32,
    height: u32,
    ext: &str,
) -> Result<String, String> {
    let (year, month, day) = unix_secs_to_ymd(item.created_at);
    let (hour, min, sec) = unix_secs_to_hms(item.created_at);
    let date_str = format!("{year:04}-{month:02}-{day:02}");
    let time_str = format!("{hour:02}{min:02}{sec:02}");
    let counter_str = format!("{index_one_based:03}");
    let safe_id = sanitize_slug(&item.id, "item");
    let rendered = template
        .replace("{index}", &counter_str)
        .replace("{counter}", &counter_str)
        .replace("{id}", &safe_id)
        .replace("{date}", &date_str)
        .replace("{time}", &time_str)
        .replace("{timestamp}", &item.created_at.to_string())
        .replace("{width}", &width.to_string())
        .replace("{height}", &height.to_string());
    let base = sanitize_slug(&rendered, &format!("capture-{index_one_based:03}"));
    Ok(format!("{base}.{ext}"))
}

pub fn batch_export_library_in(
    library_dir: &Path,
    ids: &[String],
    dest_dir: &Path,
    format: &str,
    template: Option<&str>,
) -> Result<BatchExportResult, String> {
    if ids.is_empty() {
        return Err("no library items selected for export".into());
    }
    let normalized_fmt = format.trim().to_ascii_lowercase();
    if !matches!(
        normalized_fmt.as_str(),
        "png" | "jpeg" | "jpg" | "webp" | "original"
    ) {
        return Err(format!("unsupported export format: {format}"));
    }
    let tpl = template
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("{index}_{id}");

    fs::create_dir_all(dest_dir).map_err(|e| format!("create batch export dir: {e}"))?;
    let index = load_index(library_dir)?;
    let by_id: HashMap<&str, &LibraryItem> =
        index.items.iter().map(|i| (i.id.as_str(), i)).collect();

    let mut exported_paths = Vec::new();
    let mut errors = Vec::new();

    for (idx, id) in ids.iter().enumerate() {
        let Some(&item) = by_id.get(id.as_str()) else {
            errors.push(BatchItemError {
                id: id.clone(),
                error: "item not found".into(),
            });
            continue;
        };
        let img_path = match resolve_item_image_path(library_dir, &item.image_path) {
            Ok(p) => p,
            Err(e) => {
                errors.push(BatchItemError {
                    id: id.clone(),
                    error: e,
                });
                continue;
            }
        };
        let raw_bytes = match fs::read(&img_path) {
            Ok(b) => b,
            Err(e) => {
                errors.push(BatchItemError {
                    id: id.clone(),
                    error: format!("read image: {e}"),
                });
                continue;
            }
        };
        let decoded = match image::load_from_memory(&raw_bytes) {
            Ok(img) => img,
            Err(e) => {
                errors.push(BatchItemError {
                    id: id.clone(),
                    error: format!("decode image: {e}"),
                });
                continue;
            }
        };

        let (out_bytes, ext) = match normalized_fmt.as_str() {
            "png" => {
                let mut buf = Vec::new();
                if let Err(e) = decoded
                    .to_rgba8()
                    .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png)
                {
                    errors.push(BatchItemError {
                        id: id.clone(),
                        error: format!("encode png: {e}"),
                    });
                    continue;
                }
                (buf, "png")
            }
            "jpeg" | "jpg" => {
                let mut buf = Vec::new();
                if let Err(e) = decoded
                    .to_rgb8()
                    .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Jpeg)
                {
                    errors.push(BatchItemError {
                        id: id.clone(),
                        error: format!("encode jpeg: {e}"),
                    });
                    continue;
                }
                (buf, "jpg")
            }
            "webp" => {
                let mut buf = Vec::new();
                if let Err(e) = decoded
                    .to_rgba8()
                    .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::WebP)
                {
                    errors.push(BatchItemError {
                        id: id.clone(),
                        error: format!("encode webp: {e}"),
                    });
                    continue;
                }
                (buf, "webp")
            }
            _ => {
                let (orig_ext, _) = detect_image_extension(&raw_bytes);
                (raw_bytes, orig_ext)
            }
        };

        let filename = match render_export_filename(
            tpl,
            item,
            idx + 1,
            decoded.width(),
            decoded.height(),
            ext,
        ) {
            Ok(name) => name,
            Err(e) => {
                errors.push(BatchItemError {
                    id: id.clone(),
                    error: e,
                });
                continue;
            }
        };
        let dest_file = dest_dir.join(filename);
        if let Err(e) = fs::write(&dest_file, out_bytes) {
            errors.push(BatchItemError {
                id: id.clone(),
                error: format!("write export: {e}"),
            });
            continue;
        }
        exported_paths.push(dest_file.to_string_lossy().into_owned());
    }

    Ok(BatchExportResult {
        exported_paths,
        errors,
    })
}

#[tauri::command]
pub fn batch_export_library(
    ids: Vec<String>,
    dest_dir: String,
    format: String,
    template: Option<String>,
) -> Result<BatchExportResult, String> {
    let dir = active_library_dir()?;
    batch_export_library_in(&dir, &ids, Path::new(&dest_dir), &format, template.as_deref())
}

fn is_supported_ocr_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp"
            )
        })
        .unwrap_or(false)
}

pub fn batch_ocr_folder_with<F, P>(
    folder: &Path,
    lang_tag: &str,
    cancel: &AtomicBool,
    mut on_progress: P,
    mut ocr_fn: F,
) -> Result<BatchOcrResult, String>
where
    P: FnMut(BatchOcrProgress),
    F: FnMut(&[u8], &str) -> Result<String, String>,
{
    if !folder.is_dir() {
        return Err(format!("not a directory: {}", folder.display()));
    }
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|e| format!("read folder: {e}"))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && is_supported_ocr_image(p))
        .collect();
    files.sort();

    let total = files.len();
    let mut results = Vec::new();
    let mut succeeded = 0;
    let mut failed = 0;
    let mut cancelled = false;

    for (idx, path) in files.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        let path_str = path.to_string_lossy().into_owned();
        on_progress(BatchOcrProgress {
            total,
            processed: idx,
            current_file: path_str.clone(),
        });

        match fs::read(path)
            .map_err(|e| format!("read file: {e}"))
            .and_then(|bytes| ocr_fn(&bytes, lang_tag))
        {
            Ok(text) => {
                succeeded += 1;
                results.push(BatchOcrFileResult {
                    path: path_str,
                    text: Some(text),
                    error: None,
                });
            }
            Err(err) => {
                failed += 1;
                results.push(BatchOcrFileResult {
                    path: path_str,
                    text: None,
                    error: Some(err),
                });
            }
        }
    }

    Ok(BatchOcrResult {
        total,
        succeeded,
        failed,
        cancelled,
        results,
    })
}

fn run_leptess_ocr_text(bytes: &[u8], lang_tag: &str) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("decode image: {e}"))?;
    let mut png = Vec::new();
    img.to_rgba8()
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("encode png: {e}"))?;
    let lang = if lang_tag.trim().is_empty() {
        "eng"
    } else {
        lang_tag.trim()
    };
    let mut api = leptess::LepTess::new(None, lang)
        .map_err(|e| format!("tesseract init ({lang}): {e}"))?;
    api.set_image_from_mem(&png)
        .map_err(|e| format!("tesseract set image: {e}"))?;
    let _ = api.set_variable(leptess::Variable::TesseditPagesegMode, "6");
    api.set_fallback_source_resolution(150);
    let text = api
        .get_utf8_text()
        .map_err(|e| format!("tesseract text: {e}"))?;
    Ok(text.trim().to_string())
}

#[tauri::command]
pub fn cancel_batch_ocr() {
    BATCH_OCR_CANCELLED.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn batch_ocr_folder(
    folder_path: String,
    lang_tag: String,
) -> Result<BatchOcrResult, String> {
    BATCH_OCR_CANCELLED.store(false, Ordering::SeqCst);
    let path = PathBuf::from(folder_path);
    tokio::task::block_in_place(move || {
        batch_ocr_folder_with(&path, &lang_tag, &BATCH_OCR_CANCELLED, |_| {}, run_leptess_ocr_text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_png_bytes(width: u32, height: u32, pattern: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let img = ImageBuffer::from_fn(width, height, |x, y| Rgba(pattern(x, y)));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    fn to_base64(bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[test]
    fn library_is_disabled_by_default_and_resolves_xdg_or_custom_dir() {
        let defaults = LibrarySettings::default();
        assert!(!defaults.enabled);
        assert!(resolve_library_dir(&defaults)
            .ends_with(Path::new("zeroflow").join("library")));

        let custom = LibrarySettings {
            enabled: true,
            custom_dir: Some("/tmp/syncthing-zeroflow".into()),
            ..Default::default()
        };
        assert_eq!(
            resolve_library_dir(&custom),
            PathBuf::from("/tmp/syncthing-zeroflow")
        );
    }

    #[test]
    fn save_capture_detects_exact_duplicates_via_crc_and_bytes() {
        let dir = TempDir::new("zf_dup");
        let img = make_png_bytes(16, 16, |x, y| [(x * 16) as u8, (y * 16) as u8, 80, 255]);
        let b64 = to_base64(&img);

        let first = save_capture_to_library_in(
            dir.path(),
            &b64,
            "Invoice #42",
            vec!["finance".into()],
            None,
            Some(1_700_000_000),
        )
        .unwrap();
        assert!(!first.is_duplicate);
        assert_eq!(first.duplicate_of, None);

        let second = save_capture_to_library_in(
            dir.path(),
            &b64,
            "Invoice #42 duplicate",
            vec!["finance".into()],
            None,
            Some(1_700_000_100),
        )
        .unwrap();
        assert!(second.is_duplicate);
        assert_eq!(second.duplicate_of.as_deref(), Some(first.item.id.as_str()));
        assert_eq!(
            search_library_in(dir.path(), None, None, None, false, false)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn search_tags_collections_favorites_and_trash_work_together() {
        let dir = TempDir::new("zf_search");
        let img1 = to_base64(&make_png_bytes(12, 12, |x, _| [(x * 20) as u8, 10, 20, 255]));
        let img2 = to_base64(&make_png_bytes(12, 12, |_, y| [10, (y * 20) as u8, 200, 255]));

        let a = save_capture_to_library_in(
            dir.path(),
            &img1,
            "Rust compiler borrow checker error",
            vec!["rust".into(), "cli".into()],
            Some("proj-a".into()),
            Some(100),
        )
        .unwrap()
        .item;
        let b = save_capture_to_library_in(
            dir.path(),
            &img2,
            "Wayland portal screenshot dialog",
            vec!["linux".into()],
            Some("proj-a".into()),
            Some(200),
        )
        .unwrap()
        .item;

        // OCR full-text search (052)
        let ocr_hits = search_library_in(
            dir.path(),
            Some("borrow RUST"),
            None,
            None,
            false,
            false,
        )
        .unwrap();
        assert_eq!(ocr_hits.len(), 1);
        assert_eq!(ocr_hits[0].id, a.id);

        // Tag add/remove + tag search (053)
        tag_library_items_in(
            dir.path(),
            std::slice::from_ref(&b.id),
            &["Wayland".into(), "linux".into()],
            &["linux".into()],
        )
        .unwrap();
        let tagged =
            search_library_in(dir.path(), None, Some("wayland"), None, false, false).unwrap();
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].id, b.id);
        assert_eq!(tagged[0].tags, vec!["Wayland".to_string()]);

        // Reorder collection (054)
        let reordered =
            reorder_collection_in(dir.path(), "proj-a", &[b.id.clone(), a.id.clone()]).unwrap();
        assert_eq!(
            reordered.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            vec![b.id.as_str(), a.id.as_str()]
        );

        // Favorites (055)
        let fav = toggle_favorite_in(dir.path(), &a.id).unwrap();
        assert!(fav.favorite);
        let favs = search_library_in(dir.path(), None, None, None, true, false).unwrap();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].id, a.id);

        // Trash & restore (058)
        move_to_trash_in(dir.path(), std::slice::from_ref(&a.id), Some(300)).unwrap();
        assert_eq!(
            search_library_in(dir.path(), None, None, None, false, false)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            search_library_in(dir.path(), None, None, None, false, true)
                .unwrap()
                .len(),
            2
        );
        restore_from_trash_in(dir.path(), std::slice::from_ref(&a.id)).unwrap();
        assert_eq!(
            search_library_in(dir.path(), None, None, None, false, false)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn retention_policy_prunes_by_age_and_storage_size() {
        let dir = TempDir::new("zf_retention");
        let img1 = to_base64(&make_png_bytes(32, 32, |x, y| [(x + y) as u8, 0, 0, 255]));
        let img2 = to_base64(&make_png_bytes(32, 32, |x, y| [0, (x * 4 + y) as u8, 50, 255]));
        let img3 = to_base64(&make_png_bytes(32, 32, |x, y| [50, 10, (y * 6 + x) as u8, 255]));

        let old = save_capture_to_library_in(dir.path(), &img1, "old", vec![], None, Some(100))
            .unwrap()
            .item;
        let mid = save_capture_to_library_in(
            dir.path(),
            &img2,
            "mid",
            vec![],
            None,
            Some(10 * 86_400),
        )
        .unwrap()
        .item;
        let recent = save_capture_to_library_in(
            dir.path(),
            &img3,
            "new",
            vec![],
            None,
            Some(12 * 86_400),
        )
        .unwrap()
        .item;

        let sz_recent = item_file_size(dir.path(), &recent);
        let report = apply_retention_policy_with_max_bytes(
            dir.path(),
            5,
            sz_recent,
            13 * 86_400,
        )
        .unwrap();
        assert_eq!(report.removed_by_age, 1);
        assert_eq!(report.removed_by_size, 1);
        assert_eq!(report.remaining_count, 1);
        assert!(!dir.path().join(&old.image_path).exists());
        assert!(!dir.path().join(&mid.image_path).exists());
        assert!(dir.path().join(&recent.image_path).exists());
    }

    #[test]
    fn similar_captures_matches_within_dhash_hamming_distance() {
        let dir = TempDir::new("zf_similar");
        let gradient = make_png_bytes(36, 32, |x, y| [(x * 7) as u8, (y * 4) as u8, 128, 255]);
        let slightly_brighter = make_png_bytes(36, 32, |x, y| {
            [(x * 7).saturating_add(3) as u8, (y * 4) as u8, 128, 255]
        });
        let reversed = make_png_bytes(36, 32, |x, y| {
            [(255_u32.saturating_sub(x * 7)) as u8, (y * 4) as u8, 0, 255]
        });

        let saved_grad = save_capture_to_library_in(
            dir.path(),
            &to_base64(&gradient),
            "gradient",
            vec![],
            None,
            Some(100),
        )
        .unwrap()
        .item;
        save_capture_to_library_in(
            dir.path(),
            &to_base64(&reversed),
            "reversed",
            vec![],
            None,
            Some(200),
        )
        .unwrap();

        let matches =
            find_similar_captures_in(dir.path(), &to_base64(&slightly_brighter), 4).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].item.id, saved_grad.id);
        assert!(matches[0].distance <= 4);
    }

    #[test]
    fn backup_restore_and_load_library_image_round_trip() {
        let src_dir = TempDir::new("zf_backup_src");
        let dst_dir = TempDir::new("zf_backup_dst");
        let archive_dir = TempDir::new("zf_backup_arc");
        let archive_path = archive_dir.path().join("library-backup.json");

        let img = make_png_bytes(16, 16, |x, y| [(x * 10) as u8, (y * 10) as u8, 255, 255]);
        let saved = save_capture_to_library_in(
            src_dir.path(),
            &to_base64(&img),
            "backup ocr",
            vec!["tag1".into()],
            Some("col1".into()),
            Some(500),
        )
        .unwrap()
        .item;

        let loaded = load_library_image_in(src_dir.path(), &saved.id).unwrap();
        assert_eq!(loaded.mime_type, "image/png");
        assert_eq!(decode_base64_image(&loaded.image_base64).unwrap(), img);

        let exported_count = backup_library_in(src_dir.path(), &archive_path).unwrap();
        assert_eq!(exported_count, 1);

        let report1 = restore_library_in(dst_dir.path(), &archive_path).unwrap();
        assert_eq!(report1.restored_count, 1);
        assert_eq!(report1.skipped_count, 0);

        let report2 = restore_library_in(dst_dir.path(), &archive_path).unwrap();
        assert_eq!(report2.restored_count, 0);
        assert_eq!(report2.skipped_count, 1);

        let restored_loaded = load_library_image_in(dst_dir.path(), &saved.id).unwrap();
        assert_eq!(restored_loaded.item.ocr_text, "backup ocr");
        assert_eq!(
            decode_base64_image(&restored_loaded.image_base64).unwrap(),
            img
        );
    }

    #[test]
    fn markdown_export_named_folder_batch_export_and_sync_conflicts_work() {
        let dir = TempDir::new("zf_exports");
        let lib_dir = dir.path().join("lib");
        fs::create_dir_all(&lib_dir).unwrap();
        let img = make_png_bytes(20, 10, |x, y| [(x * 12) as u8, (y * 20) as u8, 90, 255]);
        let item = save_capture_to_library_in(
            &lib_dir,
            &to_base64(&img),
            "Hello Markdown",
            vec![],
            None,
            Some(1_700_000_000),
        )
        .unwrap()
        .item;

        // 096 Markdown note export
        let md_dir = dir.path().join("notes");
        let md_res =
            export_markdown_note_in(&md_dir, "Design Review!", &img, "Button text").unwrap();
        assert_eq!(md_res.relative_link, "assets/design-review.png");
        assert!(Path::new(&md_res.attachment_path).exists());
        let md_content = fs::read_to_string(&md_res.markdown_path).unwrap();
        assert!(md_content.contains("![Design Review!](assets/design-review.png)"));
        assert!(md_content.contains("Button text"));

        // 097 Named folder save
        let named_dir = dir.path().join("invoices");
        let saved_file = save_to_named_folder_in(&named_dir, "receipt.png", &img).unwrap();
        assert_eq!(fs::read(&saved_file).unwrap(), img);
        assert!(save_to_named_folder_in(&named_dir, "../escape.png", &img).is_err());

        // 069 Batch export
        let batch_dir = dir.path().join("batch");
        let batch_res = batch_export_library_in(
            &lib_dir,
            &[item.id.clone(), "missing-id".into()],
            &batch_dir,
            "jpeg",
            Some("{date}_{index}_{width}x{height}"),
        )
        .unwrap();
        assert_eq!(batch_res.exported_paths.len(), 1);
        assert_eq!(batch_res.errors.len(), 1);
        assert!(batch_res.exported_paths[0].ends_with("2023-11-14-001-20x10.jpg"));
        assert!(Path::new(&batch_res.exported_paths[0]).exists());

        let webp_batch_res = batch_export_library_in(
            &lib_dir,
            &[item.id.clone()],
            &batch_dir,
            "webp",
            Some("{date}_{index}_{width}x{height}"),
        )
        .unwrap();
        assert_eq!(webp_batch_res.exported_paths.len(), 1);
        assert!(webp_batch_res.errors.is_empty());
        assert!(webp_batch_res.exported_paths[0].ends_with("2023-11-14-001-20x10.webp"));
        let webp_bytes = fs::read(&webp_batch_res.exported_paths[0]).unwrap();
        assert!(webp_bytes.len() >= 12);
        assert_eq!(&webp_bytes[0..4], b"RIFF");
        assert_eq!(&webp_bytes[8..12], b"WEBP");

        // 098 Sync conflicts
        assert!(!check_sync_conflicts_in(&lib_dir).unwrap().has_conflicts);
        fs::write(
            lib_dir.join("index.sync-conflict-20261214.json"),
            b"{}",
        )
        .unwrap();
        let conflict = check_sync_conflicts_in(&lib_dir).unwrap();
        assert!(conflict.has_conflicts);
        assert_eq!(conflict.conflict_files.len(), 1);
    }

    #[test]
    fn batch_ocr_folder_reports_progress_per_file_errors_and_cancellation() {
        let dir = TempDir::new("zf_batch_ocr");
        let png = make_png_bytes(8, 8, |_, _| [255, 255, 255, 255]);
        fs::write(dir.path().join("01_ok.png"), &png).unwrap();
        fs::write(dir.path().join("02_bad.jpg"), b"corrupt").unwrap();
        fs::write(dir.path().join("03_after.png"), &png).unwrap();
        fs::write(dir.path().join("ignored.txt"), b"not an image").unwrap();

        let cancel = AtomicBool::new(false);
        let mut progress_events = Vec::new();
        let res = batch_ocr_folder_with(
            dir.path(),
            "eng",
            &cancel,
            |p| progress_events.push(p),
            |bytes, _| {
                if bytes == b"corrupt" {
                    Err("decode error".into())
                } else {
                    Ok("recognized".into())
                }
            },
        )
        .unwrap();
        assert_eq!(res.total, 3);
        assert_eq!(res.succeeded, 2);
        assert_eq!(res.failed, 1);
        assert!(!res.cancelled);
        assert_eq!(progress_events.len(), 3);
        assert!(res.results[1].error.as_deref() == Some("decode error"));

        let cancel2 = AtomicBool::new(false);
        let res_cancelled = batch_ocr_folder_with(
            dir.path(),
            "eng",
            &cancel2,
            |_| {},
            |_, _| {
                cancel2.store(true, Ordering::SeqCst);
                Ok("first".into())
            },
        )
        .unwrap();
        assert!(res_cancelled.cancelled);
        assert_eq!(res_cancelled.results.len(), 1);
    }

    #[test]
    fn render_export_filename_replaces_time_and_counter_placeholders() {
        let item = LibraryItem {
            id: "cap-1".into(),
            created_at: 1_700_000_000, // 2023-11-14 22:13:20 UTC
            image_path: "images/cap-1.png".into(),
            ocr_text: String::new(),
            tags: Vec::new(),
            collection_id: None,
            sort_order: 0,
            favorite: false,
            content_hash: String::new(),
            dhash: 0,
            trashed_at: None,
            revision: 1,
        };
        let filename = render_export_filename(
            "{date}_{time}_{width}x{height}_{counter}",
            &item,
            7,
            1280,
            720,
            "png",
        )
        .unwrap();
        assert_eq!(filename, "2023-11-14-221320-1280x720-007.png");
    }
}
