use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage};
use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(windows)]
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_OCR_DIM: u32 = 1800;
const MAX_THUMB_DIM: u32 = 220;
const CLIPBOARD_RETRY_ATTEMPTS: usize = 8;
const CLIPBOARD_RETRY_DELAY_MS: u64 = 20;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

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

fn preprocess_for_ocr(png_bytes: &[u8]) -> Result<Vec<u8>, String> {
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

    let dyn_gray = DynamicImage::ImageLuma8(gray);
    let prepared = if orig_w.min(orig_h) < 600 && orig_w.max(orig_h) <= 2048 {
        dyn_gray.resize_exact(orig_w * 2, orig_h * 2, FilterType::CatmullRom)
    } else {
        dyn_gray
    };

    let mut buf = Cursor::new(Vec::new());
    prepared
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Không mã hóa được ảnh tiền xử lý OCR: {}", e))?;
    Ok(buf.into_inner())
}

fn collect_ocr_lines_with_db(raw_text: &str, db: &[super::TalentDef], split_merged: bool) -> Result<Vec<String>, String> {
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
pub fn spawn_local_stats_ocr_thread(images_png: Vec<Vec<u8>>) -> Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = run_windows_ocr(&images_png, false);
        let _ = tx.send(res);
    });
    rx
}

#[cfg(windows)]
struct TempFileGuard(Vec<PathBuf>);

#[cfg(windows)]
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(windows)]
const WINDOWS_OCR_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[void][Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
[void][Windows.Storage.FileAccessMode,Windows.Storage,ContentType=WindowsRuntime]
[void][Windows.Storage.Streams.IRandomAccessStream,Windows.Storage.Streams,ContentType=WindowsRuntime]
[void][Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
[void][Windows.Graphics.Imaging.SoftwareBitmap,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
[void][Windows.Graphics.Imaging.BitmapPixelFormat,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
[void][Windows.Media.Ocr.OcrEngine,Windows.Media.Ocr,ContentType=WindowsRuntime]
[void][Windows.Media.Ocr.OcrResult,Windows.Media.Ocr,ContentType=WindowsRuntime]
[void][Windows.Globalization.Language,Windows.Globalization,ContentType=WindowsRuntime]

$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]
function Await($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}

$engine = $null
try {
    $enLang = [Windows.Globalization.Language]::new('en-US')
    $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($enLang)
} catch {}
if ($null -eq $engine) {
    $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
}
if ($null -eq $engine) {
    [Console]::Error.WriteLine('NO_OCR_LANGUAGE')
    exit 3
}

$splitWords = ($env:ZETA_OCR_SPLIT_WORDS -eq '1')
$pathsJson = $env:ZETA_OCR_PATHS_JSON
if ([string]::IsNullOrWhiteSpace($pathsJson)) {
    exit 0
}
$paths = ConvertFrom-Json $pathsJson
if ($paths -is [string]) { $paths = @($paths) }
foreach ($p in $paths) {
    $file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($p)) ([Windows.Storage.StorageFile])
    $stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
    try {
        $decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
        $sbmp = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
        try {
            if ($sbmp.BitmapPixelFormat -ne [Windows.Graphics.Imaging.BitmapPixelFormat]::Bgra8) {
                $conv = [Windows.Graphics.Imaging.SoftwareBitmap]::Convert($sbmp, [Windows.Graphics.Imaging.BitmapPixelFormat]::Bgra8)
                $sbmp.Dispose()
                $sbmp = $conv
            }
            $result = Await ($engine.RecognizeAsync($sbmp)) ([Windows.Media.Ocr.OcrResult])
            foreach ($line in $result.Lines) {
                $words = @($line.Words)
                if ($splitWords -and $words.Count -gt 1) {
                    $words = @($words | Sort-Object { $_.BoundingRect.X })
                    $seg = @($words[0].Text)
                    $prev = $words[0].BoundingRect
                    for ($i = 1; $i -lt $words.Count; $i++) {
                        $cur = $words[$i].BoundingRect
                        $gap = $cur.X - ($prev.X + $prev.Width)
                        $refH = [Math]::Max(10.0, ($prev.Height + $cur.Height) * 0.5)
                        if ($gap -gt ($refH * 0.90)) {
                            $txt = ($seg -join ' ').Trim()
                            if (-not [string]::IsNullOrWhiteSpace($txt)) {
                                [Console]::Out.WriteLine($txt)
                            }
                            $seg = @($words[$i].Text)
                        } else {
                            $seg += $words[$i].Text
                        }
                        $prev = $cur
                    }
                    $txt = ($seg -join ' ').Trim()
                    if (-not [string]::IsNullOrWhiteSpace($txt)) {
                        [Console]::Out.WriteLine($txt)
                    }
                } elseif (-not [string]::IsNullOrWhiteSpace($line.Text)) {
                    [Console]::Out.WriteLine($line.Text)
                }
            }
        } finally {
            $sbmp.Dispose()
        }
    } finally {
        $stream.Dispose()
    }
}
"#;

#[cfg(windows)]
fn run_windows_ocr(images_png: &[Vec<u8>], split_words: bool) -> Result<Vec<String>, String> {
    if images_png.is_empty() {
        return Err("Chưa có ảnh nào để quét — dán ảnh Ctrl+V, kéo thả hoặc chọn file ảnh trước.".to_string());
    }

    let pid = std::process::id();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir();
    let mut guard = TempFileGuard(Vec::with_capacity(images_png.len()));

    for (idx, png) in images_png.iter().enumerate() {
        let processed = preprocess_for_ocr(png)?;
        let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = temp_dir.join(format!("zeta_ocr_{}_{}_{}_{}.png", pid, stamp, seq, idx));
        std::fs::write(&path, processed)
            .map_err(|e| format!("Không ghi được file ảnh tạm để chạy OCR: {}", e))?;
        guard.0.push(path);
    }

    let paths_str: Vec<String> = guard
        .0
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let paths_json = serde_json::to_string(&paths_str)
        .map_err(|e| format!("Không serialize được danh sách ảnh OCR: {}", e))?;

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            WINDOWS_OCR_SCRIPT,
        ])
        .env("ZETA_OCR_PATHS_JSON", paths_json)
        .env("ZETA_OCR_SPLIT_WORDS", if split_words { "1" } else { "0" })
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Không khởi chạy được Windows OCR (PowerShell): {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if output.status.code() == Some(3) || stderr.contains("NO_OCR_LANGUAGE") {
            return Err(
                "Windows chưa cài gói ngôn ngữ OCR (English US). Mở Settings → Time & Language → Language & region → Add a language (English United States, bật OCR), hoặc nhập text tay."
                    .to_string(),
            );
        }
        let short: String = stderr
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(180)
            .collect();
        return Err(if short.is_empty() {
            "Windows OCR gặp lỗi khi xử lý ảnh — thử cắt nhỏ vùng danh sách talent hoặc nhập text tay.".to_string()
        } else {
            format!("Windows OCR gặp lỗi: {}", short)
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    collect_ocr_lines_with_db(&stdout, super::talents_db(), split_words)
}

#[cfg(not(windows))]
fn run_windows_ocr(images_png: &[Vec<u8>], _split_words: bool) -> Result<Vec<String>, String> {
    if images_png.is_empty() {
        return Err("Chưa có ảnh nào để quét.".to_string());
    }
    let _ = preprocess_for_ocr(&images_png[0])?;
    Err("OCR offline hiện chỉ hỗ trợ Windows (Windows.Media.Ocr) — vui lòng nhập text tay.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_png_for_test(img: DynamicImage) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png).expect("encode test png");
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
        let parsed = collect_ocr_lines("1. Ghost [Advanced] | Exoskeleton (Rare)\n- [ ] ghost!\nReinforced Armor - Advanced")
            .expect("parsed ocr lines");
        assert_eq!(parsed, vec!["Ghost", "Exoskeleton", "Reinforced Armor"]);
        assert!(collect_ocr_lines("   \n[Rare]\n").is_err());
    }

    #[test]
    fn fix_all_zero_alpha_sets_opaque_only_when_entirely_transparent() {
        let mut all_zero = RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 0]));
        fix_all_zero_alpha(&mut all_zero);
        assert!(all_zero.pixels().all(|p| *p == image::Rgba([10, 20, 30, 255])));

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

        let big = DynamicImage::ImageRgba8(RgbaImage::from_pixel(2400, 1200, image::Rgba([50, 90, 130, 0])));
        let loaded = build_loaded_image(big, "big.png".into()).expect("loaded big image");
        assert_eq!(loaded.label, "big.png");
        assert_eq!(loaded.orig_size, [2400, 1200]);
        assert_eq!(loaded.thumb_size, [220, 110]);
        assert_eq!(loaded.thumb_rgba.len(), 220 * 110 * 4);
        assert_eq!(loaded.thumb_rgba[3], 255);
        assert!(loaded.full_png.starts_with(&[137, 80, 78, 71]));
        let decoded = image::load_from_memory(&loaded.full_png).expect("decode full png");
        assert_eq!((decoded.width(), decoded.height()), (1800, 900));

        let small = DynamicImage::ImageRgba8(RgbaImage::from_pixel(120, 60, image::Rgba([1, 2, 3, 255])));
        let small_loaded = build_loaded_image(small, "small.png".into()).expect("loaded small image");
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
            assert!(!is_supported_image_path(Path::new(bad)), "expected bad: {}", bad);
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
}
