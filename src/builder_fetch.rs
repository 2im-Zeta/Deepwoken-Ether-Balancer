use std::io::Read;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const MAX_JSON_BYTES: usize = 2 * 1024 * 1024;

pub fn extract_build_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    // Handle full deepwoken.co URLs (e.g. https://deepwoken.co/builder?id=u8pI1nZh)
    if let Some(q_idx) = s.find('?') {
        let query = s[q_idx + 1..].split('#').next().unwrap_or("");
        for pair in query.split('&') {
            if let Some(val) = pair.strip_prefix("id=") {
                let id = val.trim();
                if is_valid_id(id) {
                    return Some(id.to_string());
                }
            }
        }
        return None;
    }

    // Handle /builds/<id> path style if ever pasted
    if s.contains("deepwoken.co") && s.contains("/builds/") {
        if let Some(last) = s.split('#').next().and_then(|u| u.rsplit('/').next()) {
            if is_valid_id(last) {
                return Some(last.to_string());
            }
        }
        return None;
    }

    if s.contains('/') || s.contains('.') {
        return None;
    }

    // Bare ID
    if is_valid_id(s) {
        Some(s.to_string())
    } else {
        None
    }
}

fn is_valid_id(id: &str) -> bool {
    (4..=32).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn fetch_build_json(build_id: &str) -> Result<String, String> {
    let id = extract_build_id(build_id)
        .ok_or_else(|| "Link hoặc ID build không hợp lệ (vd: https://deepwoken.co/builder?id=u8pI1nZh)".to_string())?;

    let url = format!("https://deepwoken.co/api/proxy/builds/{}", id);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .user_agent(&format!("DeepwokenEtherBalancer/{}", env!("CARGO_PKG_VERSION")))
        .build();

    let resp = agent
        .get(&url)
        .set("Referer", "https://deepwoken.co/builder")
        .set("Origin", "https://deepwoken.co")
        .set("Accept", "application/json")
        .call();

    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            return Err(format!("Không tìm thấy build \"{}\" (hoặc build đang để chế độ riêng tư).", id));
        }
        Err(ureq::Error::Status(code, _)) => {
            return Err(format!("deepwoken.co trả về lỗi HTTP {}.", code));
        }
        Err(e) => {
            return Err(format!("Không kết nối được deepwoken.co: {}", e));
        }
    };

    let mut reader = resp.into_reader().take(MAX_JSON_BYTES as u64);
    let mut buf = String::new();
    reader
        .read_to_string(&mut buf)
        .map_err(|e| format!("Lỗi đọc dữ liệu build: {}", e))?;

    if !buf.trim_start().starts_with('{') {
        return Err("Phản hồi từ deepwoken.co không phải JSON hợp lệ.".to_string());
    }
    Ok(buf)
}

pub fn spawn_fetch_build_thread(raw_input: String) -> Receiver<Result<String, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(fetch_build_json(&raw_input));
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_deepwoken_build_ids() {
        assert_eq!(
            extract_build_id("https://deepwoken.co/builder?id=u8pI1nZh").as_deref(),
            Some("u8pI1nZh")
        );
        assert_eq!(
            extract_build_id("https://deepwoken.co/builder?foo=1&id=WDEvGNLe#stats").as_deref(),
            Some("WDEvGNLe")
        );
        assert_eq!(extract_build_id("  u8pI1nZh  ").as_deref(), Some("u8pI1nZh"));
        assert_eq!(extract_build_id("https://deepwoken.co/builder"), None);
        assert_eq!(extract_build_id(""), None);
    }
}
