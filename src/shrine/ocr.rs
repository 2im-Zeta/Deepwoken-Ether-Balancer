use image::{imageops::FilterType, DynamicImage, GrayImage, ImageFormat, RgbaImage};
use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const MAX_OCR_DIM: u32 = 1800;
const MAX_THUMB_DIM: u32 = 220;
const CLIPBOARD_RETRY_ATTEMPTS: usize = 8;
const CLIPBOARD_RETRY_DELAY_MS: u64 = 20;
const SCREEN_SCAN_HIDE_DELAY_MS: u64 = 150;
const DEFAULT_MAX_OCR_IMAGE_DIM: u32 = 4096;

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub full_png: Vec<u8>,
    pub thumb_rgba: Vec<u8>,
    pub thumb_size: [usize; 2],
    pub orig_size: [u32; 2],
    pub label: String,
}

#[derive(Debug, Clone, Default)]
pub struct BatchLoadResult {
    pub images: Vec<LoadedImage>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

/// Physical pixel bounding box relative to the scanned monitor's top-left corner `(0, 0)`.
#[derive(Debug, Clone, Default)]
pub struct OcrBox {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone)]
pub struct ScreenScanResult {
    pub monitor: MonitorInfo,
    pub boxes: Vec<OcrBox>,
    pub raw_names: Vec<String>,
}

#[derive(Debug, Clone)]
struct WordSpan {
    text: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Debug, Clone)]
struct LineSegment {
    text: String,
    words: Vec<WordSpan>,
}

fn is_supported_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp"
            )
        })
}

fn fix_all_zero_alpha(rgba: &mut RgbaImage) {
    if rgba.width() == 0 || rgba.height() == 0 {
        return;
    }
    if rgba.pixels().all(|p| p[3] == 0) {
        for p in rgba.pixels_mut() {
            p[3] = 255;
        }
    }
}

fn build_loaded_image(img: DynamicImage, label: String) -> Result<LoadedImage, String> {
    let orig_w = img.width();
    let orig_h = img.height();
    if orig_w == 0 || orig_h == 0 {
        return Err("Ảnh rỗng (kích thước 0×0).".to_string());
    }

    // Some screenshot tools/BMP clipboard sources leave every pixel's alpha channel at 0.
    let mut rgba = img.into_rgba8();
    fix_all_zero_alpha(&mut rgba);
    let normalized = DynamicImage::ImageRgba8(rgba);

    let ocr_img = if orig_w > MAX_OCR_DIM || orig_h > MAX_OCR_DIM {
        normalized.resize(MAX_OCR_DIM, MAX_OCR_DIM, FilterType::Triangle)
    } else {
        normalized
    };
    let mut buf = Cursor::new(Vec::new());
    ocr_img
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Không mã hóa được ảnh PNG: {}", e))?;

    let thumb_img = if ocr_img.width() > MAX_THUMB_DIM || ocr_img.height() > MAX_THUMB_DIM {
        ocr_img.resize(MAX_THUMB_DIM, MAX_THUMB_DIM, FilterType::Triangle)
    } else {
        ocr_img
    };
    let thumb_w = thumb_img.width().max(1) as usize;
    let thumb_h = thumb_img.height().max(1) as usize;
    let thumb_rgba = thumb_img.into_rgba8().into_raw();

    Ok(LoadedImage {
        full_png: buf.into_inner(),
        thumb_rgba,
        thumb_size: [thumb_w, thumb_h],
        orig_size: [orig_w, orig_h],
        label,
    })
}

fn load_image_file(path: &Path) -> Result<LoadedImage, String> {
    let img = image::open(path)
        .map_err(|e| format!("Không mở/giải mã được ảnh '{}': {}", path.display(), e))?;
    let label = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("screenshot.png")
        .to_string();
    build_loaded_image(img, label)
}

fn format_clipboard_error(err: &arboard::Error) -> String {
    match err {
        arboard::Error::ClipboardOccupied => {
            "Clipboard đang bị ứng dụng khác giữ (vd. Snipping Tool/Discord) — hãy thử bấm dán lại sau 1 giây."
                .to_string()
        }
        arboard::Error::ConversionFailure => {
            "Không giải mã được định dạng ảnh trong Clipboard — thử lưu thành PNG rồi kéo thả vào đây."
                .to_string()
        }
        arboard::Error::ContentNotAvailable => {
            "Clipboard hiện không có ảnh — hãy chụp Win+Shift+S, copy ảnh hoặc copy file .png/.jpg rồi dán."
                .to_string()
        }
        arboard::Error::ClipboardNotSupported => {
            "Hệ thống hiện không hỗ trợ đọc ảnh từ Clipboard — hãy chọn hoặc kéo thả file ảnh."
                .to_string()
        }
        _ => format!("Không đọc được ảnh từ Clipboard: {}", err),
    }
}

fn read_clipboard_image() -> Result<LoadedImage, String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Không mở được Clipboard: {}", e))?;

    let mut last_err = None;
    let mut img_opt = None;
    for attempt in 0..=CLIPBOARD_RETRY_ATTEMPTS {
        match clipboard.get_image() {
            Ok(img) => {
                img_opt = Some(img);
                break;
            }
            Err(arboard::Error::ClipboardOccupied) if attempt < CLIPBOARD_RETRY_ATTEMPTS => {
                last_err = Some(arboard::Error::ClipboardOccupied);
                thread::sleep(Duration::from_millis(CLIPBOARD_RETRY_DELAY_MS));
            }
            Err(e) => {
                last_err = Some(e);
                break;
            }
        }
    }

    if let Some(img_data) = img_opt {
        if img_data.width == 0 || img_data.height == 0 {
            return Err("Ảnh trong Clipboard rỗng (0×0).".to_string());
        }
        let (Ok(w), Ok(h)) = (u32::try_from(img_data.width), u32::try_from(img_data.height)) else {
            return Err("Kích thước ảnh trong Clipboard vượt giới hạn hợp lệ.".to_string());
        };
        let label = format!("Clipboard {}×{}", w, h);
        let rgba = RgbaImage::from_raw(w, h, img_data.bytes.into_owned())
            .ok_or_else(|| "Dữ liệu ảnh trong Clipboard không hợp lệ.".to_string())?;
        return build_loaded_image(DynamicImage::ImageRgba8(rgba), label);
    }

    // Fallback: user copied image file(s) in Windows File Explorer (CF_HDROP).
    if !matches!(last_err, Some(arboard::Error::ClipboardOccupied)) {
        if let Ok(paths) = clipboard.get().file_list() {
            if !paths.is_empty() {
                if let Some(img_path) = paths
                    .into_iter()
                    .find(|p| is_supported_image_path(p) && p.is_file())
                {
                    return load_image_file(&img_path);
                }
                return Err(
                    "Clipboard đang chứa file nhưng không phải ảnh (.png/.jpg/.jpeg/.webp/.bmp)."
                        .to_string(),
                );
            }
        }
    }

    match last_err {
        Some(err) => Err(format_clipboard_error(&err)),
        None => Err(format_clipboard_error(&arboard::Error::ContentNotAvailable)),
    }
}

pub fn spawn_clipboard_load_thread() -> Receiver<Result<LoadedImage, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(read_clipboard_image());
    });
    rx
}

pub fn spawn_files_load_thread(paths: Vec<PathBuf>) -> Receiver<BatchLoadResult> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut out = BatchLoadResult::default();
        for path in paths {
            if !is_supported_image_path(&path) {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file");
                out.errors.push(format!(
                    "Bỏ qua '{}' — chỉ hỗ trợ ảnh .png/.jpg/.jpeg/.webp/.bmp.",
                    name
                ));
                continue;
            }
            match load_image_file(&path) {
                Ok(img) => out.images.push(img),
                Err(e) => out.errors.push(e),
            }
        }
        let _ = tx.send(out);
    });
    rx
}

fn preprocess_to_luma(png_bytes: &[u8]) -> Result<GrayImage, String> {
    let img = image::load_from_memory(png_bytes)
        .map_err(|e| format!("Không giải mã được ảnh để chạy OCR: {}", e))?;
    let orig_w = img.width();
    let orig_h = img.height();
    if orig_w == 0 || orig_h == 0 {
        return Err("Ảnh rỗng (kích thước 0×0).".to_string());
    }

    let mut gray = img.into_luma8();
    let mut sum: u64 = 0;
    let mut count: u64 = 0;
    for p in gray.pixels() {
        sum += p[0] as u64;
        count += 1;
    }
    let avg = if count > 0 {
        sum as f64 / count as f64
    } else {
        255.0
    };

    // Deepwoken screenshots usually have light/cream text on dark backgrounds.
    if avg < 120.0 {
        for p in gray.pixels_mut() {
            p[0] = 255u8.saturating_sub(p[0]);
        }
    }

    let mut min_l = 255u8;
    let mut max_l = 0u8;
    for p in gray.pixels() {
        if p[0] < min_l {
            min_l = p[0];
        }
        if p[0] > max_l {
            max_l = p[0];
        }
    }
    let span = max_l.saturating_sub(min_l);
    if span > 20 {
        let span_f = span as f32;
        for p in gray.pixels_mut() {
            let stretched = ((p[0].saturating_sub(min_l)) as f32 * 255.0 / span_f).round();
            p[0] = stretched.clamp(0.0, 255.0) as u8;
        }
    }

    if orig_w.min(orig_h) < 600 && orig_w.max(orig_h) <= 2048 {
        Ok(DynamicImage::ImageLuma8(gray)
            .resize_exact(orig_w * 2, orig_h * 2, FilterType::CatmullRom)
            .into_luma8())
    } else {
        Ok(gray)
    }
}

#[cfg(test)]
fn preprocess_for_ocr(png_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let prepared = preprocess_to_luma(png_bytes)?;
    let mut buf = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(prepared)
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Không mã hóa được ảnh tiền xử lý OCR: {}", e))?;
    Ok(buf.into_inner())
}

#[cfg(windows)]
fn gray_to_bgra(gray: &GrayImage) -> Vec<u8> {
    let mut bgra = Vec::with_capacity((gray.width() as usize) * (gray.height() as usize) * 4);
    for p in gray.pixels() {
        let v = p[0];
        bgra.extend_from_slice(&[v, v, v, 255]);
    }
    bgra
}

fn collect_ocr_lines_with_db(
    raw_text: &str,
    db: &[super::TalentDef],
    split_merged: bool,
) -> Result<Vec<String>, String> {
    let mut collected = Vec::new();
    let mut seen = BTreeSet::new();
    for name in super::comparator::parse_talent_lines(raw_text) {
        let items = if split_merged {
            super::comparator::split_merged_line_against_db(&name, db)
        } else {
            vec![name]
        };
        for item in items {
            let nk = super::normalize_talent_key(&item);
            if !nk.is_empty() && seen.insert(nk) {
                collected.push(item);
            }
        }
    }
    if collected.is_empty() {
        return Err(
            "Windows OCR không đọc được tên talent nào từ ảnh — thử cắt sát vùng tên talent hoặc nhập text tay."
                .to_string(),
        );
    }
    Ok(collected)
}

#[cfg(test)]
fn collect_ocr_lines(raw_text: &str) -> Result<Vec<String>, String> {
    collect_ocr_lines_with_db(raw_text, &[], false)
}

fn words_bounds(words: &[WordSpan]) -> (f32, f32, f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for w in words {
        min_x = min_x.min(w.x);
        min_y = min_y.min(w.y);
        max_x = max_x.max(w.x + w.w);
        max_y = max_y.max(w.y + w.h);
    }
    if !min_x.is_finite() {
        return (0.0, 0.0, 1.0, 1.0);
    }
    (min_x, min_y, (max_x - min_x).max(1.0), (max_y - min_y).max(1.0))
}

fn scaled_ocr_box(text: String, x: f32, y: f32, w: f32, h: f32, sx: f32, sy: f32) -> OcrBox {
    OcrBox {
        text,
        x: (x * sx).round() as i32,
        y: (y * sy).round() as i32,
        w: (w * sx).round().max(1.0) as i32,
        h: (h * sy).round().max(1.0) as i32,
    }
}

fn split_words_into_segments(mut words: Vec<WordSpan>, split_words: bool, fallback_text: String) -> Vec<LineSegment> {
    if words.is_empty() {
        let trimmed = fallback_text.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        return vec![LineSegment {
            text: trimmed.to_string(),
            words: Vec::new(),
        }];
    }

    words.sort_by(|a, b| a.x.total_cmp(&b.x));
    if !split_words || words.len() <= 1 {
        let txt = fallback_text.trim();
        let text = if txt.is_empty() {
            words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            txt.to_string()
        };
        return vec![LineSegment { text, words }];
    }

    let mut segments = Vec::new();
    let mut cur_words: Vec<WordSpan> = vec![words[0].clone()];
    let mut prev = words[0].clone();

    for cur in words.into_iter().skip(1) {
        let gap = cur.x - (prev.x + prev.w);
        let ref_h = ((prev.h + cur.h) * 0.5).max(10.0);
        if gap > ref_h * 0.90 {
            let txt = cur_words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if !txt.trim().is_empty() {
                segments.push(LineSegment {
                    text: txt.trim().to_string(),
                    words: cur_words,
                });
            }
            cur_words = vec![cur.clone()];
        } else {
            cur_words.push(cur.clone());
        }
        prev = cur;
    }

    let txt = cur_words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    if !txt.trim().is_empty() {
        segments.push(LineSegment {
            text: txt.trim().to_string(),
            words: cur_words,
        });
    }

    segments
}

fn token_pair_score(a: &str, b: &str) -> f64 {
    if a == b {
        1.0
    } else {
        0.55 * strsim::jaro_winkler(a, b) + 0.45 * strsim::normalized_levenshtein(a, b)
    }
}

fn find_word_span_for_item(
    item: &str,
    seg_words: &[WordSpan],
    seg_norms: &[String],
    cursor: usize,
) -> Option<(usize, usize)> {
    let item_norms: Vec<String> = item
        .split_whitespace()
        .map(super::normalize_talent_key)
        .filter(|k| !k.is_empty())
        .collect();
    if item_norms.is_empty() || cursor >= seg_words.len() {
        return None;
    }

    let m = item_norms.len();
    if cursor + m <= seg_words.len() {
        for start in cursor..=(seg_words.len() - m) {
            if seg_norms[start..start + m] == item_norms[..] {
                return Some((start, start + m));
            }
        }
    }

    let target = item_norms.join(" ");
    let mut best: Option<(usize, usize, f64)> = None;
    let min_len = m.saturating_sub(1).max(1);
    let max_len = m + 1;
    for start in cursor..seg_words.len() {
        let max_end = (start + max_len).min(seg_words.len());
        let min_end = (start + min_len).min(seg_words.len());
        for end in min_end..=max_end {
            let candidate = seg_norms[start..end]
                .iter()
                .filter(|k| !k.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            if candidate.is_empty() {
                continue;
            }
            let score = token_pair_score(&target, &candidate);
            if score >= 0.68 && best.as_ref().is_none_or(|(_, _, bs)| score > *bs) {
                best = Some((start, end, score));
            }
        }
    }
    best.map(|(s, e, _)| (s, e))
}

fn map_split_items_to_boxes(
    seg_words: &[WordSpan],
    items: &[String],
    sx: f32,
    sy: f32,
) -> Vec<OcrBox> {
    if items.is_empty() || seg_words.is_empty() {
        return Vec::new();
    }

    let (seg_x, seg_y, seg_w, seg_h) = words_bounds(seg_words);
    if items.len() == 1 && seg_words.len() <= 2 {
        return vec![scaled_ocr_box(items[0].clone(), seg_x, seg_y, seg_w, seg_h, sx, sy)];
    }

    let seg_norms: Vec<String> = seg_words
        .iter()
        .map(|w| super::normalize_talent_key(&w.text))
        .collect();
    let total_chars: usize = items
        .iter()
        .map(|s| s.chars().count().max(1))
        .sum::<usize>()
        .max(1);

    let mut out = Vec::with_capacity(items.len());
    let mut cursor = 0usize;
    let mut char_offset = 0usize;

    for item in items {
        let item_chars = item.chars().count().max(1);
        let box_rect = if let Some((start, end)) =
            find_word_span_for_item(item, seg_words, &seg_norms, cursor)
        {
            cursor = end;
            let (bx, by, bw, bh) = words_bounds(&seg_words[start..end]);
            scaled_ocr_box(item.clone(), bx, by, bw, bh, sx, sy)
        } else {
            let frac_start = char_offset as f32 / total_chars as f32;
            let frac_w = item_chars as f32 / total_chars as f32;
            let bx = seg_x + seg_w * frac_start;
            let bw = (seg_w * frac_w).max(8.0);
            scaled_ocr_box(item.clone(), bx, seg_y, bw, seg_h, sx, sy)
        };
        char_offset += item_chars;
        out.push(box_rect);
    }

    out
}

#[cfg(any(windows, test))]
fn extract_boxes_and_names(
    segments: Vec<LineSegment>,
    db: &[super::TalentDef],
    sx: f32,
    sy: f32,
) -> (Vec<OcrBox>, Vec<String>) {
    let mut boxes = Vec::new();
    let mut raw_names = Vec::new();
    let mut seen_names = BTreeSet::new();

    for seg in segments {
        let parsed = super::comparator::parse_talent_lines(&seg.text);
        if parsed.is_empty() {
            continue;
        }
        let mut expanded = Vec::new();
        for candidate in parsed {
            expanded.extend(super::comparator::split_merged_line_against_db(&candidate, db));
        }
        if expanded.is_empty() {
            continue;
        }
        for item in &expanded {
            let nk = super::normalize_talent_key(item);
            if !nk.is_empty() && seen_names.insert(nk) {
                raw_names.push(item.clone());
            }
        }
        boxes.extend(map_split_items_to_boxes(&seg.words, &expanded, sx, sy));
    }

    (boxes, raw_names)
}

/// Offline OCR tuned for Deepwoken talent grid screenshots (splits horizontally spaced pills
/// using word bounding-box gaps and extracts known talent names from merged rows).
pub fn spawn_local_ocr_thread(images_png: Vec<Vec<u8>>) -> Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = run_windows_ocr(&images_png, true);
        let _ = tx.send(res);
    });
    rx
}

/// Offline OCR tuned for Deepwoken stat sheets (keeps each line intact so `"Strength:    40"`
/// stays together for `parse_ingame_build_text`).
pub fn spawn_local_stats_ocr_thread(
    images_png: Vec<Vec<u8>>,
) -> Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = run_windows_ocr(&images_png, false);
        let _ = tx.send(res);
    });
    rx
}

/// Lists connected display monitors (primary monitor sorted first).
pub fn list_monitors() -> Vec<MonitorInfo> {
    list_monitors_impl()
}

/// Waits 150ms (allowing an active overlay to hide), captures the target monitor via Win32 GDI,
/// runs native WinRT OCR, and returns matched bounding boxes plus deduplicated raw names.
pub fn spawn_screen_scan_thread(monitor_index: usize) -> Receiver<Result<ScreenScanResult, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(SCREEN_SCAN_HIDE_DELAY_MS));
        let _ = tx.send(scan_monitor_impl(monitor_index));
    });
    rx
}

#[cfg(windows)]
fn create_ocr_engine() -> Result<windows::Media::Ocr::OcrEngine, String> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Media::Ocr::OcrEngine;

    let en_engine = Language::CreateLanguage(&HSTRING::from("en-US"))
        .ok()
        .and_then(|lang| OcrEngine::TryCreateFromLanguage(&lang).ok());
    en_engine
        .or_else(|| OcrEngine::TryCreateFromUserProfileLanguages().ok())
        .ok_or_else(|| {
            "Windows chưa cài gói ngôn ngữ OCR (English US). Mở Settings → Time & Language → Language & region → Add a language (English United States, bật OCR), hoặc nhập text tay."
                .to_string()
        })
}

#[cfg(windows)]
fn downscale_bgra_if_needed(
    bgra: &[u8],
    width: u32,
    height: u32,
    max_dim: u32,
) -> (Option<Vec<u8>>, u32, u32, f32, f32) {
    let limit = max_dim.max(1);
    if width <= limit && height <= limit {
        return (None, width, height, 1.0, 1.0);
    }
    let scale = (limit as f32 / width as f32).min(limit as f32 / height as f32);
    let new_w = ((width as f32 * scale).round() as u32).clamp(1, limit);
    let new_h = ((height as f32 * scale).round() as u32).clamp(1, limit);
    let mut rgba = bgra.to_vec();
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    if let Some(src) = RgbaImage::from_raw(width, height, rgba) {
        let mut resized = DynamicImage::ImageRgba8(src)
            .resize_exact(new_w, new_h, FilterType::Triangle)
            .into_rgba8()
            .into_raw();
        for px in resized.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        return (
            Some(resized),
            new_w,
            new_h,
            width as f32 / new_w as f32,
            height as f32 / new_h as f32,
        );
    }
    (None, width, height, 1.0, 1.0)
}

#[cfg(windows)]
fn recognize_bgra_with_engine(
    engine: &windows::Media::Ocr::OcrEngine,
    bgra: &[u8],
    width: u32,
    height: u32,
    split_words: bool,
) -> Result<(Vec<LineSegment>, f32, f32), String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;

    if width == 0 || height == 0 {
        return Err("Ảnh OCR rỗng (0×0).".to_string());
    }
    let max_dim = OcrEngine::MaxImageDimension().unwrap_or(DEFAULT_MAX_OCR_IMAGE_DIM);
    let (scaled_buf, ocr_w, ocr_h, sx, sy) = downscale_bgra_if_needed(bgra, width, height, max_dim);
    let bytes = scaled_buf.as_deref().unwrap_or(bgra);

    let buffer = CryptographicBuffer::CreateFromByteArray(bytes)
        .map_err(|e| format!("Không tạo được buffer ảnh OCR: {}", e))?;
    let sbmp = SoftwareBitmap::CreateCopyFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        ocr_w as i32,
        ocr_h as i32,
    )
    .map_err(|e| format!("Không tạo được SoftwareBitmap OCR: {}", e))?;

    let async_op = engine
        .RecognizeAsync(&sbmp)
        .map_err(|e| format!("Windows OCR gặp lỗi khi khởi chạy nhận dạng: {}", e))?;
    let result = async_op
        .get()
        .map_err(|e| format!("Windows OCR gặp lỗi khi xử lý ảnh: {}", e))?;
    let lines = result
        .Lines()
        .map_err(|e| format!("Không đọc được danh sách dòng OCR: {}", e))?;

    let mut segments = Vec::new();
    for line in lines {
        let fallback_text = line.Text().map(|s| s.to_string_lossy()).unwrap_or_default();
        let mut word_spans = Vec::new();
        if let Ok(words) = line.Words() {
            for word in words {
                let text = word.Text().map(|s| s.to_string_lossy()).unwrap_or_default();
                if text.trim().is_empty() {
                    continue;
                }
                if let Ok(rect) = word.BoundingRect() {
                    word_spans.push(WordSpan {
                        text,
                        x: rect.X,
                        y: rect.Y,
                        w: rect.Width,
                        h: rect.Height,
                    });
                }
            }
        }
        segments.extend(split_words_into_segments(word_spans, split_words, fallback_text));
    }

    Ok((segments, sx, sy))
}

#[cfg(windows)]
fn run_windows_ocr(images_png: &[Vec<u8>], split_words: bool) -> Result<Vec<String>, String> {
    if images_png.is_empty() {
        return Err(
            "Chưa có ảnh nào để quét — dán ảnh Ctrl+V, kéo thả hoặc chọn file ảnh trước."
                .to_string(),
        );
    }

    let engine = create_ocr_engine()?;
    let mut raw_lines = Vec::new();

    for png in images_png {
        let gray = preprocess_to_luma(png)?;
        let bgra = gray_to_bgra(&gray);
        let (segments, _, _) =
            recognize_bgra_with_engine(&engine, &bgra, gray.width(), gray.height(), split_words)?;
        for seg in segments {
            let txt = seg.text.trim();
            if !txt.is_empty() {
                raw_lines.push(txt.to_string());
            }
        }
    }

    collect_ocr_lines_with_db(&raw_lines.join("\n"), super::talents_db(), split_words)
}

#[cfg(not(windows))]
fn run_windows_ocr(images_png: &[Vec<u8>], _split_words: bool) -> Result<Vec<String>, String> {
    if images_png.is_empty() {
        return Err("Chưa có ảnh nào để quét.".to_string());
    }
    let _ = preprocess_to_luma(&images_png[0])?;
    Err(
        "OCR offline hiện chỉ hỗ trợ Windows (Windows.Media.Ocr) — vui lòng nhập text tay."
            .to_string(),
    )
}

#[cfg(windows)]
fn list_monitors_impl() -> Vec<MonitorInfo> {
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

    unsafe extern "system" fn enum_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let out = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmonitor, (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>())
            .as_bool()
        {
            let rc = info.monitorInfo.rcMonitor;
            let width = (rc.right - rc.left).max(0) as u32;
            let height = (rc.bottom - rc.top).max(0) as u32;
            let end = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let raw_name = String::from_utf16_lossy(&info.szDevice[..end]);
            let name = raw_name
                .strip_prefix(r"\\.\")
                .unwrap_or(&raw_name)
                .to_string();
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
            out.push(MonitorInfo {
                index: 0,
                name,
                x: rc.left,
                y: rc.top,
                width,
                height,
                is_primary,
            });
        }
        BOOL(1)
    }

    let mut monitors: Vec<MonitorInfo> = Vec::new();
    // SAFETY: enum_proc only writes into the valid stack-owned `monitors` Vec for the duration of EnumDisplayMonitors.
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_proc),
            LPARAM((&mut monitors as *mut Vec<MonitorInfo>) as isize),
        );
    }

    monitors.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.x.cmp(&b.x))
            .then_with(|| a.y.cmp(&b.y))
    });
    for (idx, m) in monitors.iter_mut().enumerate() {
        m.index = idx;
        if m.name.is_empty() {
            m.name = format!("Monitor {}", idx + 1);
        }
    }
    monitors
}

#[cfg(not(windows))]
fn list_monitors_impl() -> Vec<MonitorInfo> {
    Vec::new()
}

#[cfg(windows)]
fn capture_monitor_bgra(mon: &MonitorInfo) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HBITMAP, HDC, HGDIOBJ, SRCCOPY,
    };

    struct ScreenDcGuard(HDC);
    impl Drop for ScreenDcGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = ReleaseDC(HWND::default(), self.0);
                }
            }
        }
    }
    struct MemDcGuard(HDC);
    impl Drop for MemDcGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = DeleteDC(self.0);
                }
            }
        }
    }
    struct BmpGuard(HBITMAP);
    impl Drop for BmpGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.0 .0));
                }
            }
        }
    }

    if mon.width == 0 || mon.height == 0 {
        return Err("Kích thước màn hình không hợp lệ (0×0).".to_string());
    }
    let w_i32 =
        i32::try_from(mon.width).map_err(|_| "Chiều rộng màn hình vượt giới hạn i32.".to_string())?;
    let h_i32 =
        i32::try_from(mon.height).map_err(|_| "Chiều cao màn hình vượt giới hạn i32.".to_string())?;
    let byte_len = (mon.width as usize)
        .checked_mul(mon.height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "Kích thước ảnh chụp màn hình quá lớn.".to_string())?;

    // SAFETY: All GDI handles are checked and released via RAII guards before returning.
    unsafe {
        let screen_dc = ScreenDcGuard(GetDC(HWND::default()));
        if screen_dc.0.is_invalid() {
            return Err("Không lấy được DC màn hình để chụp.".to_string());
        }
        let mem_dc = MemDcGuard(CreateCompatibleDC(screen_dc.0));
        if mem_dc.0.is_invalid() {
            return Err("Không tạo được Memory DC để chụp màn hình.".to_string());
        }
        let bmp = BmpGuard(CreateCompatibleBitmap(screen_dc.0, w_i32, h_i32));
        if bmp.0.is_invalid() {
            return Err("Không tạo được bitmap tương thích để chụp màn hình.".to_string());
        }

        let old_obj = SelectObject(mem_dc.0, HGDIOBJ(bmp.0 .0));
        let blt_res = BitBlt(
            mem_dc.0,
            0,
            0,
            w_i32,
            h_i32,
            screen_dc.0,
            mon.x,
            mon.y,
            SRCCOPY,
        );
        let _ = SelectObject(mem_dc.0, old_obj);
        blt_res.map_err(|e| format!("Không chụp được màn hình bằng BitBlt: {}", e))?;

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w_i32,
            biHeight: -h_i32, // Negative height requests top-down BGRA pixel order.
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };

        let mut bgra = vec![0u8; byte_len];
        let copied = GetDIBits(
            screen_dc.0,
            bmp.0,
            0,
            mon.height,
            Some(bgra.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if copied == 0 {
            return Err("GetDIBits không trả về dữ liệu pixel màn hình.".to_string());
        }
        for px in bgra.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Ok(bgra)
    }
}

#[cfg(windows)]
fn scan_monitor_impl(monitor_index: usize) -> Result<ScreenScanResult, String> {
    let monitors = list_monitors_impl();
    let monitor = monitors
        .get(monitor_index)
        .or_else(|| monitors.first())
        .cloned()
        .ok_or_else(|| "Không tìm thấy màn hình nào để quét.".to_string())?;

    let bgra = capture_monitor_bgra(&monitor)?;
    let engine = create_ocr_engine()?;
    let (segments, sx, sy) =
        recognize_bgra_with_engine(&engine, &bgra, monitor.width, monitor.height, true)?;
    let (boxes, raw_names) = extract_boxes_and_names(segments, super::talents_db(), sx, sy);

    Ok(ScreenScanResult {
        monitor,
        boxes,
        raw_names,
    })
}

#[cfg(not(windows))]
fn scan_monitor_impl(_monitor_index: usize) -> Result<ScreenScanResult, String> {
    Err("Quét màn hình trực tiếp hiện chỉ hỗ trợ Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_png_for_test(img: DynamicImage) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png)
            .expect("encode test png");
        buf.into_inner()
    }

    #[test]
    fn preprocess_for_ocr_inverts_dark_keeps_bright_and_upscales_small() {
        // Dark image with light text block -> inverted to light bg with dark text, upscaled 2x.
        let mut dark = image::GrayImage::from_pixel(300, 150, image::Luma([25]));
        for y in 10..18 {
            for x in 10..18 {
                dark.put_pixel(x, y, image::Luma([235]));
            }
        }
        let dark_out = preprocess_for_ocr(&encode_png_for_test(DynamicImage::ImageLuma8(dark)))
            .expect("preprocess dark");
        let dec_dark = image::load_from_memory(&dark_out)
            .expect("decode dark")
            .into_luma8();
        assert_eq!((dec_dark.width(), dec_dark.height()), (600, 300));
        assert!(dec_dark.get_pixel(300, 150)[0] > 200);
        assert!(dec_dark.get_pixel(28, 28)[0] < 40);

        // Bright image with dark text block -> stays light bg with dark text, not upscaled (>= 600px min side).
        let mut bright = image::GrayImage::from_pixel(700, 620, image::Luma([240]));
        for y in 50..58 {
            for x in 50..58 {
                bright.put_pixel(x, y, image::Luma([20]));
            }
        }
        let bright_out = preprocess_for_ocr(&encode_png_for_test(DynamicImage::ImageLuma8(bright)))
            .expect("preprocess bright");
        let dec_bright = image::load_from_memory(&bright_out)
            .expect("decode bright")
            .into_luma8();
        assert_eq!((dec_bright.width(), dec_bright.height()), (700, 620));
        assert!(dec_bright.get_pixel(350, 310)[0] > 200);
        assert!(dec_bright.get_pixel(54, 54)[0] < 40);

        // Flat dark solid image -> inverted cleanly without division-by-zero blowup.
        let flat_dark = image::GrayImage::from_pixel(100, 80, image::Luma([30]));
        let flat_out = preprocess_for_ocr(&encode_png_for_test(DynamicImage::ImageLuma8(flat_dark)))
            .expect("preprocess flat dark");
        let dec_flat = image::load_from_memory(&flat_out)
            .expect("decode flat dark")
            .into_luma8();
        assert_eq!((dec_flat.width(), dec_flat.height()), (200, 160));
        assert_eq!(dec_flat.get_pixel(100, 80)[0], 225);
    }

    #[test]
    fn collect_ocr_lines_parses_artifacts_dedupes_and_rejects_empty() {
        let parsed = collect_ocr_lines(
            "1. Ghost [Advanced] | Exoskeleton (Rare)\n- [ ] ghost!\nReinforced Armor - Advanced",
        )
        .expect("parsed ocr lines");
        assert_eq!(parsed, vec!["Ghost", "Exoskeleton", "Reinforced Armor"]);
        assert!(collect_ocr_lines("   \n[Rare]\n").is_err());
    }

    #[test]
    fn fix_all_zero_alpha_sets_opaque_only_when_entirely_transparent() {
        let mut all_zero = RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 0]));
        fix_all_zero_alpha(&mut all_zero);
        assert!(all_zero
            .pixels()
            .all(|p| *p == image::Rgba([10, 20, 30, 255])));

        let mut mixed = RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 0]));
        mixed.put_pixel(1, 1, image::Rgba([10, 20, 30, 128]));
        fix_all_zero_alpha(&mut mixed);
        assert_eq!(*mixed.get_pixel(0, 0), image::Rgba([10, 20, 30, 0]));
        assert_eq!(*mixed.get_pixel(1, 1), image::Rgba([10, 20, 30, 128]));
    }

    #[test]
    fn build_loaded_image_downscales_ocr_and_thumbnail_and_rejects_empty() {
        let empty = DynamicImage::ImageRgba8(RgbaImage::new(0, 0));
        assert!(build_loaded_image(empty, "empty".into()).is_err());

        let big = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            2400,
            1200,
            image::Rgba([50, 90, 130, 0]),
        ));
        let loaded = build_loaded_image(big, "big.png".into()).expect("loaded big image");
        assert_eq!(loaded.label, "big.png");
        assert_eq!(loaded.orig_size, [2400, 1200]);
        assert_eq!(loaded.thumb_size, [220, 110]);
        assert_eq!(loaded.thumb_rgba.len(), 220 * 110 * 4);
        assert_eq!(loaded.thumb_rgba[3], 255);
        assert!(loaded.full_png.starts_with(&[137, 80, 78, 71]));
        let decoded = image::load_from_memory(&loaded.full_png).expect("decode full png");
        assert_eq!((decoded.width(), decoded.height()), (1800, 900));

        let small = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            120,
            60,
            image::Rgba([1, 2, 3, 255]),
        ));
        let small_loaded =
            build_loaded_image(small, "small.png".into()).expect("loaded small image");
        assert_eq!(small_loaded.orig_size, [120, 60]);
        assert_eq!(small_loaded.thumb_size, [120, 60]);
        assert_eq!(small_loaded.thumb_rgba.len(), 120 * 60 * 4);
    }

    #[test]
    fn supported_image_path_and_clipboard_error_messages() {
        for ok in ["a.png", "b.JPG", "c.jpeg", "d.WebP", "e.bmp"] {
            assert!(is_supported_image_path(Path::new(ok)), "expected ok: {}", ok);
        }
        for bad in ["a.txt", "b.json", "c", "d.gif"] {
            assert!(
                !is_supported_image_path(Path::new(bad)),
                "expected bad: {}",
                bad
            );
        }

        let m_occ = format_clipboard_error(&arboard::Error::ClipboardOccupied);
        let m_conv = format_clipboard_error(&arboard::Error::ConversionFailure);
        let m_empty = format_clipboard_error(&arboard::Error::ContentNotAvailable);
        let m_unsup = format_clipboard_error(&arboard::Error::ClipboardNotSupported);
        let m_unk = format_clipboard_error(&arboard::Error::Unknown {
            description: "boom".to_string(),
        });
        assert_ne!(m_occ, m_empty);
        assert_ne!(m_conv, m_empty);
        assert_ne!(m_unsup, m_empty);
        assert!(m_unk.contains("boom"));
    }

    #[test]
    fn word_gap_splitting_and_merged_box_mapping() {
        let words = vec![
            WordSpan { text: "Cold".into(), x: 10.0, y: 20.0, w: 30.0, h: 16.0 },
            WordSpan { text: "Front".into(), x: 46.0, y: 20.0, w: 36.0, h: 16.0 },
            WordSpan { text: "Ghost".into(), x: 130.0, y: 20.0, w: 42.0, h: 16.0 },
        ];
        let segs = split_words_into_segments(words, true, "Cold Front Ghost".into());
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].text, "Cold Front");
        assert_eq!(segs[1].text, "Ghost");

        // Tightly spaced merged line splits against DB with exact word-span boxes.
        let db = vec![
            super::super::TalentDef {
                name: "Cold Front".into(),
                ..Default::default()
            },
            super::super::TalentDef {
                name: "Ghost".into(),
                ..Default::default()
            },
        ];
        let merged = LineSegment {
            text: "Cold Front LS Ghost".into(),
            words: vec![
                WordSpan { text: "Cold".into(), x: 100.0, y: 50.0, w: 30.0, h: 16.0 },
                WordSpan { text: "Front".into(), x: 135.0, y: 50.0, w: 35.0, h: 16.0 },
                WordSpan { text: "LS".into(), x: 175.0, y: 50.0, w: 12.0, h: 16.0 },
                WordSpan { text: "Ghost".into(), x: 192.0, y: 50.0, w: 40.0, h: 16.0 },
            ],
        };
        let (boxes, names) = extract_boxes_and_names(vec![merged], &db, 1.0, 1.0);
        assert_eq!(names, vec!["Cold Front", "Ghost"]);
        assert_eq!(boxes.len(), 2);
        assert_eq!((boxes[0].x, boxes[0].w), (100, 70));
        assert_eq!((boxes[1].x, boxes[1].w), (192, 40));
    }
}
