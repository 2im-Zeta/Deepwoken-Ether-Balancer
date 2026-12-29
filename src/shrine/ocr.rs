use base64::Engine;
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const MAX_OCR_DIM: u32 = 1800;

fn encode_downscaled_png(img: image::DynamicImage) -> Result<Vec<u8>, String> {
    if img.width() == 0 || img.height() == 0 {
        return Err("Ảnh rỗng (kích thước 0×0).".to_string());
    }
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
    let img = image::open(path)
        .map_err(|e| format!("Không mở/giải mã được ảnh '{}': {}", path.display(), e))?;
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
    if img_data.width == 0 || img_data.height == 0 {
        return Err("Ảnh trong Clipboard rỗng (0×0).".to_string());
    }
    let rgba = RgbaImage::from_raw(
        img_data.width as u32,
        img_data.height as u32,
        img_data.bytes.into_owned(),
    )
    .ok_or_else(|| "Dữ liệu ảnh trong Clipboard không hợp lệ.".to_string())?;
    let bytes = encode_downscaled_png(image::DynamicImage::ImageRgba8(rgba))?;
    Ok((bytes, format!("Clipboard {}×{}", img_data.width, img_data.height)))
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
}
