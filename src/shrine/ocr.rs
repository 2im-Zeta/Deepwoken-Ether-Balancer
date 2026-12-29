use base64::Engine;
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const MAX_OCR_DIM: u32 = 1800;

fn encode_downscaled_png(img: image::DynamicImage) -> Result<Vec<u8>, String> {
    let scaled = if img.width() > MAX_OCR_DIM || img.height() > MAX_OCR_DIM {
        img.resize(MAX_OCR_DIM, MAX_OCR_DIM, FilterType::Triangle)
    } else {
        img
    };
    let mut buf = Cursor::new(Vec::new());
    scaled
        .write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| format!("Không mã hóa được ảnh PNG: {}", e))?;
    Ok(buf.into_inner())
}

pub fn load_image_file_png(path: &Path) -> Result<(Vec<u8>, String), String> {
    let img = image::open(path).map_err(|e| format!("Không mở được ảnh {}: {}", path.display(), e))?;
    let label = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("screenshot.png")
        .to_string();
    let bytes = encode_downscaled_png(img)?;
    Ok((bytes, label))
}

pub fn read_clipboard_image_png() -> Result<(Vec<u8>, String), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Không mở được Clipboard: {}", e))?;
    let img_data = clipboard
        .get_image()
        .map_err(|_| "Clipboard hiện không có ảnh — hãy chụp Win+Shift+S rồi bấm Ctrl+V.".to_string())?;
    let rgba = RgbaImage::from_raw(
        img_data.width as u32,
        img_data.height as u32,
        img_data.bytes.into_owned(),
    )
    .ok_or_else(|| "Dữ liệu ảnh trong Clipboard không hợp lệ.".to_string())?;
    let bytes = encode_downscaled_png(image::DynamicImage::ImageRgba8(rgba))?;
    Ok((bytes, format!("Clipboard {}×{}", img_data.width, img_data.height)))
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
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Chưa nhập Gemini API Key (mở mục Cài đặt Gemini trong tab Shrine).".to_string());
    }
    if images_png.is_empty() {
        return Err("Chưa có ảnh nào để quét — dán ảnh Ctrl+V hoặc chọn file ảnh trước.".to_string());
    }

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
        model.trim()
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
                let short: String = snippet.chars().take(180).collect();
                format!("Gemini API trả lỗi HTTP {}: {}", code, short)
            }
            ureq::Error::Transport(t) => format!("Lỗi kết nối Gemini API: {}", t),
        })?;

    let text = resp
        .into_string()
        .map_err(|e| format!("Không đọc được phản hồi Gemini: {}", e))?;
    let val: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("Không parse được phản hồi Gemini: {}", e))?;

    let mut collected = Vec::new();
    if let Some(cands) = val.get("candidates").and_then(|v| v.as_array()) {
        for c in cands {
            if let Some(ps) = c.pointer("/content/parts").and_then(|v| v.as_array()) {
                for p in ps {
                    if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                        collected.extend(super::comparator::parse_talent_lines(t));
                    }
                }
            }
        }
    }
    if collected.is_empty() {
        return Err("Gemini không đọc được tên talent nào từ ảnh — thử ảnh nét hơn hoặc nhập text tay.".to_string());
    }
    Ok(collected)
}
