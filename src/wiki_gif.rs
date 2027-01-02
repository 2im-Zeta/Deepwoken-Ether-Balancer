use crate::theme::ThemePalette;
use eframe::egui::{
    self, Align, Color32, ColorImage, Frame, Layout, Margin, Rect, RichText, Rounding, Sense,
    Stroke, TextureHandle, TextureOptions, Vec2,
};
use image::{imageops::FilterType, AnimationDecoder, DynamicImage};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::env;
use std::fs;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const MAX_GIF_WIDTH: u32 = 320;
const MAX_GIF_HEIGHT: u32 = 220;
const MAX_GIF_FRAMES: usize = 60;
const MAX_DOWNLOAD_BYTES: u64 = 16 * 1024 * 1024;
const MAX_MEM_GIFS: usize = 8;

struct DecodedFrame {
    size: [usize; 2],
    rgba: Vec<u8>,
    delay: Duration,
}

struct DecodedGif {
    frames: Vec<DecodedFrame>,
}

struct CachedGif {
    frames: Vec<DecodedFrame>,
    tex: Option<TextureHandle>,
    idx: usize,
    last_swap: Instant,
}

enum GifLoadState {
    Loading,
    Ready(CachedGif),
    Error(String),
}

struct FetchResult {
    url: String,
    result: Result<DecodedGif, String>,
}

pub struct WikiGifCache {
    entries: HashMap<String, GifLoadState>,
    order: VecDeque<String>,
    pending_rxs: Vec<Receiver<FetchResult>>,
}

impl Default for WikiGifCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            pending_rxs: Vec::new(),
        }
    }
}

pub fn gif_cache_dir() -> PathBuf {
    if let Ok(appdata) = env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("ZetaDeepwokenTool")
                .join("cache")
                .join("gifs");
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("cache").join("gifs");
        }
    }
    env::temp_dir().join("ZetaDeepwokenTool_gifs")
}

fn cache_filename_for_url(url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(20);
    for b in digest.iter().take(10) {
        hex.push_str(&format!("{:02x}", b));
    }
    format!("{}.gif", hex)
}

fn normalize_fandom_gif_url(url: &str) -> String {
    let u = url.trim();
    if u.contains("static.wikia.nocookie.net") && !u.contains("format=original") {
        if u.contains('?') {
            format!("{}&format=original", u)
        } else {
            format!("{}?format=original", u)
        }
    } else {
        u.to_string()
    }
}

fn cap_dims(src: DynamicImage, max_w: u32, max_h: u32) -> DynamicImage {
    let w = src.width();
    let h = src.height();
    if w <= max_w && h <= max_h {
        return src;
    }
    src.resize(max_w, max_h, FilterType::Triangle)
}

fn decode_gif_bytes(bytes: &[u8]) -> Result<DecodedGif, String> {
    if bytes.is_empty() {
        return Err("File GIF rỗng.".to_string());
    }
    if let Ok(dec) = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)) {
        let mut raw_frames = Vec::new();
        for f in dec.into_frames() {
            if let Ok(frame) = f {
                raw_frames.push(frame);
            } else {
                break;
            }
            if raw_frames.len() >= 360 {
                break;
            }
        }
        if !raw_frames.is_empty() {
            return Ok(subsample_frames(raw_frames));
        }
    }
    if let Ok(dec) = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)) {
        let mut raw_frames = Vec::new();
        for f in dec.into_frames() {
            if let Ok(frame) = f {
                raw_frames.push(frame);
            } else {
                break;
            }
            if raw_frames.len() >= 360 {
                break;
            }
        }
        if !raw_frames.is_empty() {
            return Ok(subsample_frames(raw_frames));
        }
    }
    let img = image::load_from_memory(bytes)
        .map_err(|_| "Không giải mã được định dạng ảnh GIF.".to_string())?;
    let resized = cap_dims(img, MAX_GIF_WIDTH, MAX_GIF_HEIGHT).to_rgba8();
    let size = [resized.width().max(1) as usize, resized.height().max(1) as usize];
    Ok(DecodedGif {
        frames: vec![DecodedFrame {
            size,
            rgba: resized.into_raw(),
            delay: Duration::from_millis(500),
        }],
    })
}

fn subsample_frames(raw: Vec<image::Frame>) -> DecodedGif {
    let total = raw.len();
    let keep = total.min(MAX_GIF_FRAMES).max(1);
    let mut frames = Vec::with_capacity(keep);
    if total <= MAX_GIF_FRAMES {
        for f in raw {
            let (numer, denom) = f.delay().numer_denom_ms();
            let ms = if denom == 0 { 80 } else { (numer / denom).clamp(25, 1000) };
            let resized = cap_dims(
                DynamicImage::ImageRgba8(f.into_buffer()),
                MAX_GIF_WIDTH,
                MAX_GIF_HEIGHT,
            )
            .to_rgba8();
            let size = [resized.width().max(1) as usize, resized.height().max(1) as usize];
            frames.push(DecodedFrame {
                size,
                rgba: resized.into_raw(),
                delay: Duration::from_millis(ms as u64),
            });
        }
    } else {
        // Compute total original duration so even stride keeps playback speed natural.
        let total_ms: u64 = raw
            .iter()
            .map(|f| {
                let (numer, denom) = f.delay().numer_denom_ms();
                if denom == 0 {
                    80u64
                } else {
                    (numer / denom).clamp(25, 1000) as u64
                }
            })
            .sum();
        let avg_delay_ms = (total_ms / keep as u64).clamp(30, 500);
        let mut raw_vec: Vec<Option<image::Frame>> = raw.into_iter().map(Some).collect();
        for i in 0..keep {
            let src_idx = (i * total) / keep;
            if let Some(f) = raw_vec.get_mut(src_idx).and_then(|o| o.take()) {
                let resized = cap_dims(
                    DynamicImage::ImageRgba8(f.into_buffer()),
                    MAX_GIF_WIDTH,
                    MAX_GIF_HEIGHT,
                )
                .to_rgba8();
                let size = [resized.width().max(1) as usize, resized.height().max(1) as usize];
                frames.push(DecodedFrame {
                    size,
                    rgba: resized.into_raw(),
                    delay: Duration::from_millis(avg_delay_ms),
                });
            }
        }
    }
    DecodedGif { frames }
}

fn load_or_fetch_gif(raw_url: &str) -> Result<DecodedGif, String> {
    let url = normalize_fandom_gif_url(raw_url);
    let cache_dir = gif_cache_dir();
    let cache_path = cache_dir.join(cache_filename_for_url(&url));

    if cache_path.is_file() {
        if let Ok(bytes) = fs::read(&cache_path) {
            if let Ok(decoded) = decode_gif_bytes(&bytes) {
                return Ok(decoded);
            }
        }
    }

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let resp = agent
        .get(&url)
        .set(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
        )
        .set("Referer", "https://deepwoken.fandom.com/")
        .set("Accept", "image/gif,image/webp,*/*")
        .call()
        .map_err(|_| "Không tải được GIF".to_string())?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_DOWNLOAD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Không tải được GIF".to_string())?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_DOWNLOAD_BYTES {
        return Err("Không tải được GIF".to_string());
    }

    let decoded = decode_gif_bytes(&bytes)?;

    if fs::create_dir_all(&cache_dir).is_ok() {
        let tmp = cache_path.with_extension("gif.tmp");
        if fs::write(&tmp, &bytes).and_then(|_| fs::rename(&tmp, &cache_path)).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
    Ok(decoded)
}

impl WikiGifCache {
    pub fn is_cached_on_disk(&self, raw_url: &str) -> bool {
        let url = normalize_fandom_gif_url(raw_url);
        gif_cache_dir().join(cache_filename_for_url(&url)).is_file()
    }

    pub fn request(&mut self, raw_url: &str) {
        let key = raw_url.trim().to_string();
        if key.is_empty() {
            return;
        }
        if matches!(
            self.entries.get(&key),
            Some(GifLoadState::Loading) | Some(GifLoadState::Ready(_))
        ) {
            return;
        }
        self.entries.insert(key.clone(), GifLoadState::Loading);
        self.touch_order(&key);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = load_or_fetch_gif(&key);
            let _ = tx.send(FetchResult { url: key, result });
        });
        self.pending_rxs.push(rx);
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if self.pending_rxs.is_empty() {
            return;
        }
        let rxs = std::mem::take(&mut self.pending_rxs);
        let mut still_pending = Vec::with_capacity(rxs.len());
        for rx in rxs {
            match rx.try_recv() {
                Ok(msg) => {
                    match msg.result {
                        Ok(decoded) if !decoded.frames.is_empty() => {
                            let cached = CachedGif {
                                frames: decoded.frames,
                                tex: None,
                                idx: 0,
                                last_swap: Instant::now(),
                            };
                            self.entries
                                .insert(msg.url.clone(), GifLoadState::Ready(cached));
                            self.touch_order(&msg.url);
                            self.evict_old();
                        }
                        Ok(_) => {
                            self.entries.insert(
                                msg.url,
                                GifLoadState::Error("Không tải được GIF".to_string()),
                            );
                        }
                        Err(e) => {
                            self.entries.insert(msg.url, GifLoadState::Error(e));
                        }
                    }
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Empty) => still_pending.push(rx),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
        self.pending_rxs = still_pending;
        if !self.pending_rxs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn touch_order(&mut self, key: &str) {
        self.order.retain(|k| k != key);
        self.order.push_back(key.to_string());
    }

    fn evict_old(&mut self) {
        while self.entries.len() > MAX_MEM_GIFS {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if matches!(self.entries.get(&oldest), Some(GifLoadState::Loading)) {
                self.order.push_back(oldest);
                break;
            }
            self.entries.remove(&oldest);
        }
    }

    /// Draws one GIF slot (`Original` or `Modified`) and only animates while visible.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_slot(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        url_opt: Option<&str>,
        label: &str,
        slot_w: f32,
        slot_h: f32,
        auto_load: bool,
        tp: &ThemePalette,
    ) {
        let Some(url) = url_opt.map(str::trim).filter(|s| !s.is_empty()) else {
            render_placeholder_box(ui, label, slot_w, slot_h, "Chưa có GIF", false, false, tp);
            return;
        };

        if auto_load && !self.entries.contains_key(url) {
            self.request(url);
        }

        // Fast-path: load from disk cache automatically without network if already cached.
        if !self.entries.contains_key(url) && self.is_cached_on_disk(url) {
            self.request(url);
        }

        enum Action {
            None,
            Request,
        }
        let mut action = Action::None;

        match self.entries.get_mut(url) {
            None => {
                Frame::none()
                    .fill(tp.bg_input)
                    .stroke(Stroke::new(1.0_f32, tp.border_inner))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::same(4.0))
                    .show(ui, |ui| {
                        ui.set_width((slot_w - 8.0).max(80.0));
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(label)
                                    .size(9.2)
                                    .color(tp.text_muted),
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new((slot_w - 12.0).max(60.0), (slot_h - 20.0).max(46.0)),
                                Layout::top_down(Align::Center),
                                |ui| {
                                    ui.add_space(((slot_h - 46.0) * 0.5).max(4.0));
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Tải GIF").size(10.0).color(tp.text_main),
                                            )
                                            .fill(tp.bg_card)
                                            .stroke(Stroke::new(1.0_f32, tp.border_outer))
                                            .rounding(Rounding::same(tp.rounding))
                                            .min_size(Vec2::new(68.0, 24.0)),
                                        )
                                        .clicked()
                                    {
                                        action = Action::Request;
                                    }
                                },
                            );
                        });
                    });
            }
            Some(GifLoadState::Loading) => {
                render_placeholder_box(ui, label, slot_w, slot_h, "Đang tải...", true, false, tp);
            }
            Some(GifLoadState::Error(msg)) => {
                let err_txt = msg.clone();
                Frame::none()
                    .fill(tp.bg_neg)
                    .stroke(Stroke::new(1.0_f32, tp.accent_neg.linear_multiply(0.55)))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::same(4.0))
                    .show(ui, |ui| {
                        ui.set_width((slot_w - 8.0).max(80.0));
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(label).size(9.2).color(tp.accent_neg));
                            ui.add_space(6.0);
                            ui.label(RichText::new(err_txt).size(9.5).color(tp.accent_neg));
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Thử lại").size(9.5).color(tp.text_main),
                                    )
                                    .fill(tp.bg_card)
                                    .stroke(Stroke::new(1.0_f32, tp.border_outer))
                                    .rounding(Rounding::same(tp.rounding)),
                                )
                                .clicked()
                            {
                                action = Action::Request;
                            }
                        });
                    });
            }
            Some(GifLoadState::Ready(cached)) => {
                let now = Instant::now();
                let cur_delay = cached
                    .frames
                    .get(cached.idx)
                    .map(|f| f.delay)
                    .unwrap_or(Duration::from_millis(80));
                if cached.frames.len() > 1 && now.duration_since(cached.last_swap) >= cur_delay {
                    cached.idx = (cached.idx + 1) % cached.frames.len();
                    cached.last_swap = now;
                    let f = &cached.frames[cached.idx];
                    let ci = ColorImage::from_rgba_unmultiplied(f.size, &f.rgba);
                    if let Some(ref mut tex) = cached.tex {
                        tex.set(ci, TextureOptions::LINEAR);
                    }
                }
                if cached.tex.is_none() {
                    if let Some(f) = cached.frames.get(cached.idx) {
                        let ci = ColorImage::from_rgba_unmultiplied(f.size, &f.rgba);
                        cached.tex = Some(ctx.load_texture(
                            format!("wiki_gif_{}", cache_filename_for_url(url)),
                            ci,
                            TextureOptions::LINEAR,
                        ));
                    }
                }
                if cached.frames.len() > 1 {
                    let elapsed = now.duration_since(cached.last_swap);
                    let wait = cur_delay.saturating_sub(elapsed).max(Duration::from_millis(20));
                    ctx.request_repaint_after(wait);
                }

                Frame::none()
                    .fill(tp.header_bg)
                    .stroke(Stroke::new(1.0_f32, tp.border_outer))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::same(3.0))
                    .show(ui, |ui| {
                        ui.set_width((slot_w - 6.0).max(80.0));
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(label)
                                    .size(9.0)
                                    .color(tp.header_text_muted),
                            );
                            let box_w = (slot_w - 10.0).max(60.0);
                            let box_h = (slot_h - 22.0).max(46.0);
                            let (img_rect, _) =
                                ui.allocate_exact_size(Vec2::new(box_w, box_h), Sense::hover());
                            if let Some(ref tex) = cached.tex {
                                let ts = tex.size_vec2();
                                let scale = (box_w / ts.x.max(1.0)).min(box_h / ts.y.max(1.0));
                                let fit = Vec2::new(
                                    (ts.x * scale).max(1.0),
                                    (ts.y * scale).max(1.0),
                                );
                                let dst = egui::Rect::from_center_size(img_rect.center(), fit);
                                ui.painter().image(
                                    tex.id(),
                                    dst,
                                    Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::Pos2::new(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            }
                        });
                    });
            }
        }

        if matches!(action, Action::Request) {
            self.request(url);
        }
    }
}

fn render_placeholder_box(
    ui: &mut egui::Ui,
    label: &str,
    slot_w: f32,
    slot_h: f32,
    msg: &str,
    show_spinner: bool,
    is_err: bool,
    tp: &ThemePalette,
) {
    let fg = if is_err { tp.accent_neg } else { tp.text_dim };
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::same(4.0))
        .show(ui, |ui| {
            ui.set_width((slot_w - 8.0).max(80.0));
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(label).size(9.2).color(tp.text_muted));
                ui.allocate_ui_with_layout(
                    Vec2::new((slot_w - 12.0).max(60.0), (slot_h - 20.0).max(46.0)),
                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            if show_spinner {
                                ui.spinner();
                            }
                            ui.label(RichText::new(msg).size(9.5).color(fg));
                        });
                    },
                );
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_filename_and_url_normalization_work() {
        let u = "https://static.wikia.nocookie.net/project-deepwoken/images/a/ab/Test.gif/revision/latest?cb=123";
        let norm = normalize_fandom_gif_url(u);
        assert!(norm.ends_with("&format=original"));
        assert_eq!(normalize_fandom_gif_url(&norm), norm);
        let f1 = cache_filename_for_url(&norm);
        let f2 = cache_filename_for_url(&norm);
        assert_eq!(f1, f2);
        assert!(f1.ends_with(".gif"));
        assert_eq!(f1.len(), 24);
    }

    #[test]
    fn decode_gif_bytes_handles_invalid_and_static_png() {
        assert!(decode_gif_bytes(&[]).is_err());
        assert!(decode_gif_bytes(b"not a gif at all").is_err());

        let img = image::RgbaImage::from_pixel(400, 200, image::Rgba([20, 40, 60, 255]));
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("encode png");
        let dec = decode_gif_bytes(&buf.into_inner()).expect("decode png fallback");
        assert_eq!(dec.frames.len(), 1);
        assert_eq!(dec.frames[0].size, [320, 160]);
    }

    #[test]
    #[ignore]
    fn live_ureq_fetch_and_decode_ice_carve_gifs() {
        let urls = [
            "https://static.wikia.nocookie.net/project-deepwoken/images/d/d0/Ice_carve.gif/revision/latest?cb=20240515144427&format=original",
            "https://static.wikia.nocookie.net/project-deepwoken/images/c/c7/Ice_Carve_Spring_Spark.gif/revision/latest?cb=20240711233234&format=original",
        ];
        for u in urls {
            let dec = load_or_fetch_gif(u).expect("live ureq fetch and decode");
            assert!(!dec.frames.is_empty());
            assert!(dec.frames.len() <= MAX_GIF_FRAMES);
            assert!(dec.frames[0].size[0] <= MAX_GIF_WIDTH as usize);
            assert!(dec.frames[0].size[1] <= MAX_GIF_HEIGHT as usize);
        }
    }
}
