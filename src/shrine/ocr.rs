use base64::Engine;
use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage};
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

fn validate_ocr_request(api_key: &str, images_png: &[Vec<u8>]) -> Result<(), String> {
    if api_key.trim().is_empty() {
        return Err("Chưa nhập Gemini API Key (mở mục Cài đặt Gemini trong tab Shrine).".to_string());
    }
    if images_png.is_empty() {
        return Err("Chưa có ảnh nào để quét — dán ảnh Ctrl+V hoặc chọn file ảnh trước.".to_string());
    }
    Ok(())
}

fn redact_secret(text: &str, secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        text.to_string()
    } else {
        text.replace(trimmed, "[REDACTED]")
    }
}

fn compact_error_snippet(raw: &str, api_key: &str) -> String {
    let extracted = serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| raw.to_string());
    let collapsed = extracted.split_whitespace().collect::<Vec<_>>().join(" ");
    let redacted = redact_secret(&collapsed, api_key);
    redacted.chars().take(180).collect()
}

fn format_gemini_http_error(code: u16, body: &str, model: &str, api_key: &str) -> String {
    let snippet = compact_error_snippet(body, api_key);
    let suffix = if snippet.is_empty() {
        String::new()
    } else {
        format!(": {}", snippet)
    };
    match code {
        400 => format!(
            "Gemini API trả lỗi HTTP 400 (yêu cầu, API key hoặc model '{}' không hợp lệ){}",
            model, suffix
        ),
        401 | 403 => format!(
            "Gemini API từ chối xác thực (HTTP {}) — kiểm tra lại API key và quyền truy cập model '{}'.",
            code, model
        ),
        404 => format!(
            "Không tìm thấy model '{}' trên Gemini API (HTTP 404) — hãy chọn model khác trong Cài đặt Gemini.",
            model
        ),
        429 => "Gemini API đang giới hạn lượt gọi hoặc hết quota (HTTP 429) — đợi ít giây rồi thử lại.".to_string(),
        500..=599 => format!(
            "Máy chủ Gemini tạm thời gặp lỗi (HTTP {}) — vui lòng thử lại sau.",
            code
        ),
        _ => format!("Gemini API trả lỗi HTTP {}{}", code, suffix),
    }
}

fn extract_gemini_talents_from_response(val: &serde_json::Value) -> Result<Vec<String>, String> {
    let mut collected = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(cands) = val.get("candidates").and_then(|v| v.as_array()) {
        for c in cands {
            if let Some(ps) = c.pointer("/content/parts").and_then(|v| v.as_array()) {
                for p in ps {
                    if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                        for name in super::comparator::parse_talent_lines(t) {
                            let nk = super::normalize_talent_key(&name);
                            if !nk.is_empty() && seen.insert(nk) {
                                collected.push(name);
                            }
                        }
                    }
                }
            }
        }
    }
    if collected.is_empty() {
        if let Some(block_reason) = val
            .pointer("/promptFeedback/blockReason")
            .and_then(|v| v.as_str())
        {
            return Err(format!(
                "Gemini chặn yêu cầu quét ảnh ({}) — thử cắt lại vùng chỉ chứa danh sách talent.",
                block_reason
            ));
        }
        if let Some(finish_reason) = val
            .pointer("/candidates/0/finishReason")
            .and_then(|v| v.as_str())
            .filter(|r| !matches!(*r, "STOP" | "FINISH_REASON_UNSPECIFIED"))
        {
            return Err(format!(
                "Gemini không hoàn tất đọc ảnh ({}) — thử ảnh rõ hơn hoặc ít ảnh hơn mỗi lần quét.",
                finish_reason
            ));
        }
        return Err("Gemini không đọc được tên talent nào từ ảnh — thử ảnh nét hơn hoặc nhập text tay.".to_string());
    }
    Ok(collected)
}

pub fn spawn_gemini_ocr_thread(
    api_key: String,
    model: String,
    images_png: Vec<Vec<u8>>,
) -> Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = run_gemini_ocr(&api_key, &model, &images_png);
        let _ = tx.send(res);
    });
    rx
}

fn run_gemini_ocr(
    api_key: &str,
    model: &str,
    images_png: &[Vec<u8>],
) -> Result<Vec<String>, String> {
    validate_ocr_request(api_key, images_png)?;
    let key = api_key.trim();
    let effective_model = {
        let m = model.trim();
        if m.is_empty() {
            super::DEFAULT_GEMINI_MODEL
        } else {
            m
        }
    };

    let mut parts: Vec<serde_json::Value> = vec![serde_json::json!({
        "text": "Extract every Deepwoken talent name visible in these screenshot(s). \
                 Return ONLY the talent names, one per line, with no numbering, no headers, \
                 no categories, no markdown, and no duplicates."
    })];

    let b64 = base64::engine::general_purpose::STANDARD;
    for png in images_png {
        parts.push(serde_json::json!({
            "inlineData": {
                "mimeType": "image/png",
                "data": b64.encode(png)
            }
        }));
    }

    let body = serde_json::json!({
        "contents": [{ "parts": parts }],
        "generationConfig": { "temperature": 0.0 }
    });

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        effective_model
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(45))
        .build();

    let payload = serde_json::to_string(&body)
        .map_err(|e| format!("Không serialize được request Gemini: {}", e))?;

    let resp = agent
        .post(&url)
        .set("x-goog-api-key", key)
        .set("Content-Type", "application/json")
        .send_string(&payload)
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                let snippet = r.into_string().unwrap_or_default();
                format_gemini_http_error(code, &snippet, effective_model, key)
            }
            ureq::Error::Transport(t) => {
                let safe = redact_secret(&t.to_string(), key);
                if safe.to_ascii_lowercase().contains("timed out")
                    || safe.to_ascii_lowercase().contains("timeout")
                {
                    format!("Hết thời gian chờ phản hồi từ Gemini API (45s): {}", safe)
                } else {
                    format!("Lỗi kết nối Gemini API (kiểm tra mạng/firewall): {}", safe)
                }
            }
        })?;

    let text = resp
        .into_string()
        .map_err(|e| format!("Không đọc được phản hồi Gemini: {}", redact_secret(&e.to_string(), key)))?;
    let val: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("Không parse được phản hồi Gemini (JSON không hợp lệ): {}", redact_secret(&e.to_string(), key)))?;

    extract_gemini_talents_from_response(&val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_ocr_request_rejects_empty_key_and_images() {
        let img = vec![vec![1, 2, 3]];
        assert!(validate_ocr_request("   ", &img).is_err());
        assert!(validate_ocr_request("test-key", &[]).is_err());
        assert!(validate_ocr_request("test-key", &img).is_ok());
    }

    #[test]
    fn format_gemini_http_error_redacts_key_and_maps_status_codes() {
        let secret = "FAKE_SECRET_KEY_12345";
        let body = format!(r#"{{"error":{{"code":400,"message":"Invalid key {}"}}}}"#, secret);
        let msg400 = format_gemini_http_error(400, &body, "gemini-2.5-flash", secret);
        assert!(msg400.contains("HTTP 400"));
        assert!(msg400.contains("[REDACTED]"));
        assert!(!msg400.contains(secret));

        let msg401 = format_gemini_http_error(401, secret, "gemini-2.5-flash", secret);
        assert!(msg401.contains("401"));
        assert!(!msg401.contains(secret));

        let msg404 = format_gemini_http_error(404, "", "missing-model", secret);
        assert!(msg404.contains("missing-model"));
        assert!(msg404.contains("404"));

        let msg429 = format_gemini_http_error(429, "", "gemini-2.5-flash", secret);
        assert!(msg429.contains("429"));

        let msg503 = format_gemini_http_error(503, "", "gemini-2.5-flash", secret);
        assert!(msg503.contains("503"));
    }

    #[test]
    fn extract_gemini_talents_parses_artifacts_dedupes_and_reports_block_reason() {
        let ok_val = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "text": "1. Ghost [Advanced] | Exoskeleton (Rare)\n- [ ] ghost!\nReinforced Armor - Advanced"
                    }]
                }
            }]
        });
        let talents = extract_gemini_talents_from_response(&ok_val).expect("parsed talents");
        assert_eq!(talents, vec!["Ghost", "Exoskeleton", "Reinforced Armor"]);

        let blocked = serde_json::json!({
            "promptFeedback": { "blockReason": "SAFETY" },
            "candidates": []
        });
        let err = extract_gemini_talents_from_response(&blocked).unwrap_err();
        assert!(err.contains("SAFETY"));

        let truncated = serde_json::json!({
            "candidates": [{ "finishReason": "MAX_TOKENS", "content": { "parts": [] } }]
        });
        let err2 = extract_gemini_talents_from_response(&truncated).unwrap_err();
        assert!(err2.contains("MAX_TOKENS"));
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
