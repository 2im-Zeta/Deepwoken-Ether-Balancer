use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_SLUG: &str = "maihoanganh024-ship-it/Deepwoken-Ether-Balancer";
pub const EXPECTED_ASSET_NAME: &str = "DeepwokenEtherBalancer.exe";

const MAX_EXE_BYTES: u64 = 100 * 1024 * 1024;
const MIN_EXE_BYTES: u64 = 100 * 1024;

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub notes: String,
    pub download_url: String,
    pub asset_name: String,
    pub expected_sha256: Option<String>,
    pub sha256_file_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateEvent {
    UpToDate(String),
    Available(ReleaseInfo),
    CheckError(String),
    Progress(u64, Option<u64>),
    ReadyToRestart(String),
    InstallError(String),
}

#[derive(Debug, Clone)]
pub enum UpdateUiState {
    Idle,
    Checking,
    UpToDate(String),
    Available(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        done: u64,
        total: Option<u64>,
    },
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

pub fn cleanup_old_exe() {
    let Ok(cur) = env::current_exe() else {
        return;
    };
    let old = old_exe_path(&cur);
    if old.exists() {
        let _ = fs::remove_file(&old);
    }
    let staged = new_exe_path(&cur);
    if staged.exists() {
        let _ = fs::remove_file(&staged);
    }
}

fn old_exe_path(cur: &Path) -> PathBuf {
    let stem = cur
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("DeepwokenEtherBalancer");
    cur.with_file_name(format!("{}.old.exe", stem))
}

fn new_exe_path(cur: &Path) -> PathBuf {
    let stem = cur
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("DeepwokenEtherBalancer");
    cur.with_file_name(format!("{}.new.exe", stem))
}

pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let cleaned = tag.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => false,
    }
}

fn normalize_sha256(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .strip_prefix("sha256:")
        .or_else(|| raw.trim().strip_prefix("SHA256:"))
        .unwrap_or(raw.trim());
    let first_token = trimmed.split_whitespace().next()?;
    if first_token.len() == 64 && first_token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(first_token.to_ascii_lowercase())
    } else {
        None
    }
}

fn make_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("DeepwokenEtherBalancer/{}", APP_VERSION))
        .build()
}

pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", REPO_SLUG);
    let agent = make_agent();
    let resp = agent
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Không thể kết nối GitHub: {}", e))?;

    let body = resp
        .into_string()
        .map_err(|e| format!("Lỗi đọc phản hồi GitHub: {}", e))?;

    let rel: GhRelease =
        serde_json::from_str(&body).map_err(|e| format!("Dữ liệu release không hợp lệ: {}", e))?;

    if rel.draft || rel.prerelease {
        return Ok(None);
    }

    if !is_newer_version(APP_VERSION, &rel.tag_name) {
        return Ok(None);
    }

    let exe_asset = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(EXPECTED_ASSET_NAME))
        .or_else(|| {
            rel.assets.iter().find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.ends_with(".exe") && lower.contains("deepwokenetherbalancer")
            })
        })
        .ok_or_else(|| "Bản release mới chưa đính kèm file DeepwokenEtherBalancer.exe".to_string())?;

    let sha_from_digest = exe_asset.digest.as_deref().and_then(normalize_sha256);
    let sha_asset = rel.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == format!("{}.sha256", exe_asset.name.to_ascii_lowercase())
            || lower == format!("{}.sha256", EXPECTED_ASSET_NAME.to_ascii_lowercase())
    });

    Ok(Some(ReleaseInfo {
        version: rel.tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag_name: rel.tag_name,
        html_url: rel.html_url,
        notes: rel.body.unwrap_or_default(),
        download_url: exe_asset.browser_download_url.clone(),
        asset_name: exe_asset.name.clone(),
        expected_sha256: sha_from_digest,
        sha256_file_url: sha_asset.map(|a| a.browser_download_url.clone()),
    }))
}

pub fn spawn_check_thread() -> Receiver<UpdateEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ev = match check_latest_release() {
            Ok(Some(info)) => UpdateEvent::Available(info),
            Ok(None) => UpdateEvent::UpToDate(APP_VERSION.to_string()),
            Err(e) => UpdateEvent::CheckError(e),
        };
        let _ = tx.send(ev);
    });
    rx
}

pub fn spawn_install_thread(info: ReleaseInfo) -> Receiver<UpdateEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = download_and_swap(&info, |done, total| {
            let _ = tx.send(UpdateEvent::Progress(done, total));
        });
        match res {
            Ok(ver) => {
                let _ = tx.send(UpdateEvent::ReadyToRestart(ver));
            }
            Err(e) => {
                let _ = tx.send(UpdateEvent::InstallError(e));
            }
        }
    });
    rx
}

fn fetch_expected_sha256(agent: &ureq::Agent, info: &ReleaseInfo) -> Result<String, String> {
    if let Some(ref d) = info.expected_sha256 {
        return Ok(d.clone());
    }
    let Some(ref sha_url) = info.sha256_file_url else {
        return Err("Release thiếu mã SHA256 (không thể xác thực file tải về).".to_string());
    };
    let text = agent
        .get(sha_url)
        .call()
        .map_err(|e| format!("Không thể tải file .sha256: {}", e))?
        .into_string()
        .map_err(|e| format!("Lỗi đọc file .sha256: {}", e))?;
    normalize_sha256(&text).ok_or_else(|| "File .sha256 không đúng định dạng.".to_string())
}

fn download_and_swap<F>(info: &ReleaseInfo, mut on_progress: F) -> Result<String, String>
where
    F: FnMut(u64, Option<u64>),
{
    let cur_exe = env::current_exe().map_err(|e| format!("Không xác định được đường dẫn .exe: {}", e))?;
    let staged = new_exe_path(&cur_exe);
    let old_exe = old_exe_path(&cur_exe);

    let agent = make_agent();
    let expected_sha = fetch_expected_sha256(&agent, info)?;

    let resp = agent
        .get(&info.download_url)
        .call()
        .map_err(|e| format!("Lỗi tải bản cập nhật: {}", e))?;

    let total_len: Option<u64> = resp
        .header("Content-Length")
        .and_then(|s| s.trim().parse().ok());

    if let Some(t) = total_len {
        if t > MAX_EXE_BYTES {
            return Err("Kích thước file tải vượt quá giới hạn an toàn.".to_string());
        }
    }

    let mut reader = resp.into_reader();
    let mut file =
        File::create(&staged).map_err(|e| format!("Không thể tạo file tạm (thiếu quyền ghi thư mục?): {}", e))?;

    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut done: u64 = 0;
    let mut first_bytes = [0u8; 2];
    let mut first_filled = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Lỗi đọc dữ liệu tải về: {}", e))?;
        if n == 0 {
            break;
        }
        if first_filled < 2 {
            let take = (2 - first_filled).min(n);
            first_bytes[first_filled..first_filled + take].copy_from_slice(&buf[..take]);
            first_filled += take;
        }
        done += n as u64;
        if done > MAX_EXE_BYTES {
            drop(file);
            let _ = fs::remove_file(&staged);
            return Err("File tải vượt quá giới hạn 100 MB.".to_string());
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])
            .map_err(|e| format!("Lỗi ghi file tạm: {}", e))?;
        on_progress(done, total_len);
    }
    file.flush().map_err(|e| format!("Lỗi lưu file tạm: {}", e))?;
    drop(file);

    if done < MIN_EXE_BYTES || first_bytes != *b"MZ" {
        let _ = fs::remove_file(&staged);
        return Err("File tải về không phải file .exe hợp lệ!".to_string());
    }

    let actual_sha = format!("{:x}", hasher.finalize());
    if actual_sha != expected_sha {
        let _ = fs::remove_file(&staged);
        return Err(format!(
            "Sai mã SHA256 (tải về bị hỏng hoặc không khớp).\nCần: {}\nThực tế: {}",
            &expected_sha[..12],
            &actual_sha[..12]
        ));
    }

    // Safe Windows self-replacement via rename
    if old_exe.exists() {
        let _ = fs::remove_file(&old_exe);
    }
    fs::rename(&cur_exe, &old_exe).map_err(|e| {
        let _ = fs::remove_file(&staged);
        format!("Không thể đổi tên bản cũ: {}", e)
    })?;
    if let Err(e) = fs::rename(&staged, &cur_exe) {
        let _ = fs::rename(&old_exe, &cur_exe);
        let _ = fs::remove_file(&staged);
        return Err(format!("Không thể áp dụng bản mới (đã hoàn tác bản cũ): {}", e));
    }

    Command::new(&cur_exe)
        .spawn()
        .map_err(|e| format!("Đã cập nhật xong nhưng không tự mở lại được ({}). Hãy mở lại thủ công.", e))?;

    Ok(info.version.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("2.0.0", "v2.0.1"));
        assert!(is_newer_version("2.0.0", "v2.1.0"));
        assert!(is_newer_version("2.0.0", "3.0.0"));
        assert!(!is_newer_version("2.0.0", "v2.0.0"));
        assert!(!is_newer_version("2.1.0", "v2.0.9"));
        assert!(!is_newer_version("2.0.0", "invalid"));
    }

    #[test]
    fn sha256_normalization_accepts_github_and_file_formats() {
        let h = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(normalize_sha256(&format!("sha256:{}", h)).as_deref(), Some(h));
        assert_eq!(
            normalize_sha256(&format!("{}  DeepwokenEtherBalancer.exe\n", h.to_ascii_uppercase())).as_deref(),
            Some(h)
        );
        assert_eq!(normalize_sha256("not-a-hash"), None);
    }

    #[test]
    fn companion_paths_stay_in_same_dir() {
        let p = Path::new(r"C:\Apps\DeepwokenEtherBalancer.exe");
        assert_eq!(old_exe_path(p), PathBuf::from(r"C:\Apps\DeepwokenEtherBalancer.old.exe"));
        assert_eq!(new_exe_path(p), PathBuf::from(r"C:\Apps\DeepwokenEtherBalancer.new.exe"));
    }
}
