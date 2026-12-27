use crate::theme::BgFit;
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use image::AnimationDecoder;
use std::env;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const VIDEO_W: usize = 960;
const VIDEO_H: usize = 540;
const VIDEO_FRAME_BYTES: usize = VIDEO_W * VIDEO_H * 4;
const MAX_GIF_FRAMES: usize = 120;
const MAX_STATIC_W: u32 = 1600;
const MAX_STATIC_H: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Gif,
    Video,
}

pub fn classify_media(path: &Path) -> Option<MediaKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" => Some(MediaKind::Image),
        "gif" => Some(MediaKind::Gif),
        "mp4" | "webm" | "mov" | "mkv" | "avi" => Some(MediaKind::Video),
        _ => None,
    }
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    // 1) Next to current exe
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("ffmpeg.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    // 2) AppData Local tool folder
    if let Ok(local) = env::var("LOCALAPPDATA") {
        let p = PathBuf::from(&local).join("DeepwokenEtherBalancer").join("ffmpeg.exe");
        if p.is_file() {
            return Some(p);
        }
        // 3) WinGet Gyan.FFmpeg package if installed
        let pkgs = PathBuf::from(&local).join("Microsoft").join("WinGet").join("Packages");
        if let Ok(entries) = std::fs::read_dir(pkgs) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if name.contains("ffmpeg") {
                    if let Some(found) = find_file_recursive(&e.path(), "ffmpeg.exe", 4) {
                        return Some(found);
                    }
                }
            }
        }
    }
    // 4) PATH
    if let Ok(path_var) = env::var("PATH") {
        for part in env::split_paths(&path_var) {
            let p = part.join("ffmpeg.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn find_file_recursive(dir: &Path, target: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case(target)).unwrap_or(false) {
            return Some(p);
        }
        if p.is_dir() {
            if let Some(f) = find_file_recursive(&p, target, depth - 1) {
                return Some(f);
            }
        }
    }
    None
}

struct GifFrame {
    image: ColorImage,
    delay: Duration,
}

struct VideoSession {
    stop_flag: Arc<AtomicBool>,
    child_kill: Option<Child>,
    rx: Receiver<ColorImage>,
    frame_interval: Duration,
    last_swap: Instant,
    texture: Option<TextureHandle>,
    path: PathBuf,
    fit: BgFit,
    fps: u32,
}

impl Drop for VideoSession {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(mut c) = self.child_kill.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

pub struct BackgroundPlayer {
    current_path: Option<PathBuf>,
    kind: Option<MediaKind>,
    static_tex: Option<TextureHandle>,
    gif_frames: Vec<GifFrame>,
    gif_tex: Option<TextureHandle>,
    gif_idx: usize,
    gif_last_swap: Instant,
    video: Option<VideoSession>,
    pub status_msg: Option<String>,
    pub ffmpeg_available: bool,
}

impl Default for BackgroundPlayer {
    fn default() -> Self {
        Self {
            current_path: None,
            kind: None,
            static_tex: None,
            gif_frames: Vec::new(),
            gif_tex: None,
            gif_idx: 0,
            gif_last_swap: Instant::now(),
            video: None,
            status_msg: None,
            ffmpeg_available: find_ffmpeg().is_some(),
        }
    }
}

impl BackgroundPlayer {
    pub fn has_active_media(&self) -> bool {
        self.static_tex.is_some() || !self.gif_frames.is_empty() || self.video.is_some()
    }

    pub fn active_kind(&self) -> Option<MediaKind> {
        self.kind
    }

    pub fn clear(&mut self) {
        self.video = None;
        self.static_tex = None;
        self.gif_frames.clear();
        self.gif_tex = None;
        self.gif_idx = 0;
        self.current_path = None;
        self.kind = None;
        self.status_msg = None;
    }

    pub fn load(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        fit: BgFit,
        fps: u32,
        paused: bool,
    ) -> Result<(), String> {
        self.clear();
        if !path.is_file() {
            let msg = format!("Không tìm thấy file nền: {}", path.display());
            self.status_msg = Some(msg.clone());
            return Err(msg);
        }
        let kind = classify_media(path)
            .ok_or_else(|| "Định dạng không hỗ trợ (hỗ trợ PNG, JPG, WEBP, BMP, GIF, MP4, WEBM, MOV, MKV, AVI).".to_string())?;

        match kind {
            MediaKind::Image => {
                let dyn_img = image::open(path).map_err(|e| format!("Không đọc được ảnh: {}", e))?;
                let resized = cap_image(dyn_img, MAX_STATIC_W, MAX_STATIC_H);
                let rgba = resized.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let ci = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.static_tex = Some(ctx.load_texture("bg_static", ci, TextureOptions::LINEAR));
                self.kind = Some(MediaKind::Image);
                self.current_path = Some(path.to_path_buf());
                self.status_msg = Some("Đang dùng ảnh nền tĩnh.".to_string());
                Ok(())
            }
            MediaKind::Gif => {
                let file = File::open(path).map_err(|e| format!("Không mở được GIF: {}", e))?;
                let decoder = image::codecs::gif::GifDecoder::new(BufReader::new(file))
                    .map_err(|e| format!("GIF không hợp lệ: {}", e))?;
                let raw_frames: Vec<image::Frame> = decoder
                    .into_frames()
                    .take(MAX_GIF_FRAMES)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("Lỗi giải mã khung hình GIF: {}", e))?;
                if raw_frames.is_empty() {
                    return Err("GIF không có khung hình nào.".to_string());
                }
                let mut frames = Vec::with_capacity(raw_frames.len());
                for f in raw_frames {
                    let (numer, denom) = f.delay().numer_denom_ms();
                    let ms = if denom == 0 { 80 } else { (numer / denom).max(20) };
                    let buf = f.into_buffer();
                    let dyn_img = image::DynamicImage::ImageRgba8(buf);
                    let resized = cap_image(dyn_img, 1280, 720).to_rgba8();
                    let size = [resized.width() as usize, resized.height() as usize];
                    let ci = ColorImage::from_rgba_unmultiplied(size, resized.as_raw());
                    frames.push(GifFrame {
                        image: ci,
                        delay: Duration::from_millis(ms as u64),
                    });
                }
                self.gif_tex = Some(ctx.load_texture(
                    "bg_gif",
                    frames[0].image.clone(),
                    TextureOptions::LINEAR,
                ));
                let cnt = frames.len();
                self.gif_frames = frames;
                self.gif_idx = 0;
                self.gif_last_swap = Instant::now();
                self.kind = Some(MediaKind::Gif);
                self.current_path = Some(path.to_path_buf());
                self.status_msg = Some(format!(
                    "GIF đang phát ({} frames{}).",
                    cnt,
                    if cnt >= MAX_GIF_FRAMES { ", đã giới hạn 120 frames" } else { "" }
                ));
                Ok(())
            }
            MediaKind::Video => {
                self.ffmpeg_available = find_ffmpeg().is_some();
                self.current_path = Some(path.to_path_buf());
                self.kind = Some(MediaKind::Video);
                if paused {
                    self.status_msg = Some("Video đang tạm dừng.".to_string());
                    return Ok(());
                }
                self.start_video_session(path, fit, fps)?;
                self.status_msg = Some(format!("Video đang phát qua ffmpeg ({} FPS).", fps.clamp(8, 30)));
                Ok(())
            }
        }
    }

    fn start_video_session(&mut self, path: &Path, fit: BgFit, fps: u32) -> Result<(), String> {
        let ffmpeg = find_ffmpeg().ok_or_else(|| {
            let msg = "Chưa có ffmpeg.exe để phát video. Hãy cài: winget install Gyan.FFmpeg.Essentials (hoặc chọn file GIF/PNG/JPG chạy thẳng không cần cài thêm).".to_string();
            self.status_msg = Some(msg.clone());
            msg
        })?;

        let fps_clamped = fps.clamp(8, 30);
        let vf = match fit {
            BgFit::Cover => format!(
                "scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},fps={}",
                VIDEO_W, VIDEO_H, VIDEO_W, VIDEO_H, fps_clamped
            ),
            BgFit::Contain => format!(
                "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2,fps={}",
                VIDEO_W, VIDEO_H, VIDEO_W, VIDEO_H, fps_clamped
            ),
        };

        let mut cmd = Command::new(&ffmpeg);
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-stream_loop",
            "-1",
            "-i",
        ])
        .arg(path)
        .args(["-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Không chạy được ffmpeg.exe: {}", e))?;

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Không mở được stdout của ffmpeg.".to_string())?;

        let (tx, rx) = mpsc::sync_channel::<ColorImage>(2);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);

        thread::spawn(move || {
            let mut buf = vec![0u8; VIDEO_FRAME_BYTES];
            while !stop_clone.load(Ordering::Relaxed) {
                if stdout.read_exact(&mut buf).is_err() {
                    break;
                }
                let ci = ColorImage::from_rgba_unmultiplied([VIDEO_W, VIDEO_H], &buf);
                if tx.send(ci).is_err() {
                    break;
                }
            }
        });

        self.video = Some(VideoSession {
            stop_flag,
            child_kill: Some(child),
            rx,
            frame_interval: Duration::from_secs_f64(1.0 / fps_clamped as f64),
            last_swap: Instant::now(),
            texture: None,
            path: path.to_path_buf(),
            fit,
            fps: fps_clamped,
        });
        Ok(())
    }

    pub fn sync_video_settings(&mut self, paused: bool, fit: BgFit, fps: u32) {
        if self.kind != Some(MediaKind::Video) {
            return;
        }
        let Some(path) = self.current_path.clone() else {
            return;
        };
        if paused {
            if self.video.is_some() {
                self.video = None;
                self.status_msg = Some("Video đang tạm dừng (0% CPU).".to_string());
            }
            return;
        }
        let needs_restart = match &self.video {
            None => true,
            Some(v) => v.path != path || v.fit != fit || v.fps != fps.clamp(8, 30),
        };
        if needs_restart {
            self.video = None;
            let _ = self.start_video_session(&path, fit, fps);
        }
    }

    pub fn update_and_paint(&mut self, ctx: &egui::Context, paused: bool, fit: BgFit, dim: f32) {
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("bg_media_layer"),
        ));

        let mut painted_tex: Option<(egui::TextureId, Vec2)> = None;

        if let Some(ref tex) = self.static_tex {
            painted_tex = Some((tex.id(), tex.size_vec2()));
        } else if !self.gif_frames.is_empty() {
            if !paused && self.gif_frames.len() > 1 {
                let delay = self.gif_frames[self.gif_idx].delay;
                let elapsed = self.gif_last_swap.elapsed();
                if elapsed >= delay {
                    self.gif_idx = (self.gif_idx + 1) % self.gif_frames.len();
                    self.gif_last_swap = Instant::now();
                    if let Some(ref mut tex) = self.gif_tex {
                        tex.set(self.gif_frames[self.gif_idx].image.clone(), TextureOptions::LINEAR);
                    }
                    ctx.request_repaint_after(self.gif_frames[self.gif_idx].delay);
                } else {
                    ctx.request_repaint_after(delay - elapsed);
                }
            }
            if let Some(ref tex) = self.gif_tex {
                painted_tex = Some((tex.id(), tex.size_vec2()));
            }
        } else if let Some(ref mut vs) = self.video {
            if !paused {
                let elapsed = vs.last_swap.elapsed();
                if elapsed >= vs.frame_interval || vs.texture.is_none() {
                    if let Ok(frame) = vs.rx.try_recv() {
                        if let Some(ref mut tex) = vs.texture {
                            tex.set(frame, TextureOptions::LINEAR);
                        } else {
                            vs.texture = Some(ctx.load_texture("bg_video", frame, TextureOptions::LINEAR));
                        }
                        vs.last_swap = Instant::now();
                    }
                }
                ctx.request_repaint_after(vs.frame_interval.min(Duration::from_millis(80)));
            }
            if let Some(ref tex) = vs.texture {
                painted_tex = Some((tex.id(), tex.size_vec2()));
            }
        }

        if let Some((tex_id, img_size)) = painted_tex {
            let (draw_rect, uv) = compute_fit_rect_uv(screen, img_size, fit);
            painter.image(tex_id, draw_rect, uv, Color32::WHITE);
            let alpha = (dim.clamp(0.0, 0.90) * 255.0).round() as u8;
            if alpha > 0 {
                painter.rect_filled(screen, egui::Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, alpha));
            }
        }
    }
}

fn cap_image(img: image::DynamicImage, max_w: u32, max_h: u32) -> image::DynamicImage {
    if img.width() <= max_w && img.height() <= max_h {
        img
    } else {
        img.resize(max_w, max_h, image::imageops::FilterType::Triangle)
    }
}

fn compute_fit_rect_uv(screen: Rect, img: Vec2, fit: BgFit) -> (Rect, Rect) {
    if img.x <= 0.0 || img.y <= 0.0 || screen.width() <= 0.0 || screen.height() <= 0.0 {
        return (screen, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));
    }
    let scr_ar = screen.width() / screen.height();
    let img_ar = img.x / img.y;
    match fit {
        BgFit::Cover => {
            if img_ar > scr_ar {
                let frac = scr_ar / img_ar;
                let u0 = (1.0 - frac) * 0.5;
                (screen, Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u0 + frac, 1.0)))
            } else {
                let frac = img_ar / scr_ar;
                let v0 = (1.0 - frac) * 0.5;
                (screen, Rect::from_min_max(Pos2::new(0.0, v0), Pos2::new(1.0, v0 + frac)))
            }
        }
        BgFit::Contain => {
            let (w, h) = if img_ar > scr_ar {
                (screen.width(), screen.width() / img_ar)
            } else {
                (screen.height() * img_ar, screen.height())
            };
            let rect = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            (rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)))
        }
    }
}
