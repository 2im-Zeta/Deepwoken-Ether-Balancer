#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerKind {
    BestPreShrine,
    Best,
    InBuild,
}

#[derive(Debug, Clone)]
pub struct OverlayMarker {
    pub label: String,
    pub badge: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub kind: MarkerKind,
}

#[cfg(windows)]
mod imp {
    use super::{MarkerKind, OverlayMarker};
    use crate::shrine::ocr::MonitorInfo;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
        GdiFlush, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA,
        AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS,
        DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS,
        DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_BOLD, FW_SEMIBOLD,
        HBITMAP, HDC, HFONT, HGDIOBJ, ANTIALIASED_QUALITY, OUT_DEFAULT_PRECIS, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, PostMessageW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, TranslateMessage, UnregisterClassW, UpdateLayeredWindow,
        CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HMENU, HWND_TOPMOST, MSG, SWP_NOACTIVATE,
        SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_DESTROY, WM_HOTKEY,
        WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    const HOTKEY_ID: i32 = 1;
    const VK_E: u32 = 0x45;
    const WM_APP_REFRESH: u32 = WM_APP + 1;
    const WM_APP_HIDE: u32 = WM_APP + 2;
    const WM_APP_QUIT: u32 = WM_APP + 3;
    const INIT_TIMEOUT_MS: u64 = 2000;

    const COLOR_PILL_BG: (u8, u8, u8) = (0x17, 0x1C, 0x1A);
    const COLOR_TEXT_LIGHT: (u8, u8, u8) = (0xEC, 0xE8, 0xD9);
    const COLOR_BEST_PRE: (u8, u8, u8) = (0xC4, 0x48, 0x3C);
    const COLOR_BEST: (u8, u8, u8) = (0x3E, 0x9E, 0x63);
    const COLOR_IN_BUILD: (u8, u8, u8) = (0x4F, 0x8A, 0x72);
    const PILL_ALPHA: u8 = 245;

    struct SharedData {
        monitor: Option<MonitorInfo>,
        markers: Vec<OverlayMarker>,
    }

    struct OverlayInner {
        data: Mutex<SharedData>,
        hotkey_error: Mutex<Option<String>>,
        visible: AtomicBool,
        marker_count: AtomicUsize,
        hwnd: AtomicIsize,
    }

    pub struct OverlayHandle {
        inner: Arc<OverlayInner>,
        worker: Mutex<Option<JoinHandle<()>>>,
    }

    struct PendingText {
        text: String,
        rect: RECT,
        is_status: bool,
        border_rgb: (u8, u8, u8),
        pill_x: i32,
        pill_y: i32,
        pill_w: i32,
        pill_h: i32,
    }

    fn marker_color(kind: MarkerKind) -> (u8, u8, u8) {
        match kind {
            MarkerKind::BestPreShrine => COLOR_BEST_PRE,
            MarkerKind::Best => COLOR_BEST,
            MarkerKind::InBuild => COLOR_IN_BUILD,
        }
    }

    fn default_badge(kind: MarkerKind) -> &'static str {
        match kind {
            MarkerKind::BestPreShrine => "PRE-SHRINE TAKE",
            MarkerKind::Best => "TAKE",
            MarkerKind::InBuild => "BUILD",
        }
    }

    #[inline]
    fn put_premul_pixel(buf: &mut [u8], stride: usize, w: i32, h: i32, x: i32, y: i32, rgb: (u8, u8, u8), a: u8) {
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let idx = (y as usize) * stride + (x as usize) * 4;
        if idx + 3 >= buf.len() {
            return;
        }
        let af = a as u32;
        buf[idx] = ((rgb.2 as u32 * af + 127) / 255) as u8;
        buf[idx + 1] = ((rgb.1 as u32 * af + 127) / 255) as u8;
        buf[idx + 2] = ((rgb.0 as u32 * af + 127) / 255) as u8;
        buf[idx + 3] = a;
    }

    #[inline]
    fn put_raw_opaque_rgb(buf: &mut [u8], stride: usize, w: i32, h: i32, x: i32, y: i32, rgb: (u8, u8, u8)) {
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let idx = (y as usize) * stride + (x as usize) * 4;
        if idx + 3 >= buf.len() {
            return;
        }
        buf[idx] = rgb.2;
        buf[idx + 1] = rgb.1;
        buf[idx + 2] = rgb.0;
        buf[idx + 3] = 255;
    }

    fn fill_rect_raw(buf: &mut [u8], stride: usize, cw: i32, ch: i32, x: i32, y: i32, w: i32, h: i32, rgb: (u8, u8, u8)) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(cw);
        let y1 = (y + h).min(ch);
        for py in y0..y1 {
            for px in x0..x1 {
                put_raw_opaque_rgb(buf, stride, cw, ch, px, py, rgb);
            }
        }
    }

    fn premultiply_rect(buf: &mut [u8], stride: usize, cw: i32, ch: i32, x: i32, y: i32, w: i32, h: i32, alpha: u8) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(cw);
        let y1 = (y + h).min(ch);
        let af = alpha as u32;
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = (py as usize) * stride + (px as usize) * 4;
                if idx + 3 >= buf.len() {
                    continue;
                }
                buf[idx] = ((buf[idx] as u32 * af + 127) / 255) as u8;
                buf[idx + 1] = ((buf[idx + 1] as u32 * af + 127) / 255) as u8;
                buf[idx + 2] = ((buf[idx + 2] as u32 * af + 127) / 255) as u8;
                buf[idx + 3] = alpha;
            }
        }
    }

    fn draw_rect_border(
        buf: &mut [u8],
        stride: usize,
        cw: i32,
        ch: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        thickness: i32,
        rgb: (u8, u8, u8),
        alpha: u8,
    ) {
        if w <= 0 || h <= 0 || thickness <= 0 {
            return;
        }
        for t in 0..thickness {
            let left = x + t;
            let right = x + w - 1 - t;
            let top = y + t;
            let bottom = y + h - 1 - t;
            if left > right || top > bottom {
                break;
            }
            for px in left..=right {
                put_premul_pixel(buf, stride, cw, ch, px, top, rgb, alpha);
                put_premul_pixel(buf, stride, cw, ch, px, bottom, rgb, alpha);
            }
            for py in top..=bottom {
                put_premul_pixel(buf, stride, cw, ch, left, py, rgb, alpha);
                put_premul_pixel(buf, stride, cw, ch, right, py, rgb, alpha);
            }
        }
    }

    fn colorref_rgb(rgb: (u8, u8, u8)) -> COLORREF {
        COLORREF((rgb.0 as u32) | ((rgb.1 as u32) << 8) | ((rgb.2 as u32) << 16))
    }

    fn measure_text_size(hdc: HDC, text: &str, font: HFONT) -> (i32, i32) {
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT::default();
        // SAFETY: Valid HDC, font handle, and mutable RECT buffer for DT_CALCRECT measurement.
        unsafe {
            let old = SelectObject(hdc, HGDIOBJ(font.0));
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut rc,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            let _ = SelectObject(hdc, old);
        }
        ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1))
    }

    fn create_ui_font(height: i32, bold: bool) -> HFONT {
        let weight = if bold { FW_BOLD.0 as i32 } else { FW_SEMIBOLD.0 as i32 };
        // SAFETY: CreateFontW returns a font handle (possibly null on failure) owned by caller.
        unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                ANTIALIASED_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 as u32) | (FF_SWISS.0 as u32),
                w!("Segoe UI"),
            )
        }
    }

    struct ScopedGdiRender {
        screen_dc: HDC,
        mem_dc: HDC,
        dib: HBITMAP,
        old_bmp: HGDIOBJ,
        badge_font: HFONT,
        status_font: HFONT,
    }

    impl Drop for ScopedGdiRender {
        fn drop(&mut self) {
            unsafe {
                if !self.mem_dc.is_invalid() && !self.old_bmp.is_invalid() {
                    let _ = SelectObject(self.mem_dc, self.old_bmp);
                }
                if !self.badge_font.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self.badge_font.0));
                }
                if !self.status_font.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self.status_font.0));
                }
                if !self.dib.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self.dib.0));
                }
                if !self.mem_dc.is_invalid() {
                    let _ = DeleteDC(self.mem_dc);
                }
                if !self.screen_dc.is_invalid() {
                    let _ = ReleaseDC(HWND::default(), self.screen_dc);
                }
            }
        }
    }

    fn render_overlay(hwnd: HWND, monitor: &MonitorInfo, markers: &[OverlayMarker]) {
        let Ok(cw) = i32::try_from(monitor.width) else {
            return;
        };
        let Ok(ch) = i32::try_from(monitor.height) else {
            return;
        };
        if cw <= 0 || ch <= 0 {
            return;
        }
        let Some(byte_len) = (cw as usize)
            .checked_mul(ch as usize)
            .and_then(|n| n.checked_mul(4))
        else {
            return;
        };
        let stride = (cw as usize) * 4;

        // SAFETY: All GDI objects are owned by ScopedGdiRender and released on scope exit.
        unsafe {
            let screen_dc = GetDC(HWND::default());
            if screen_dc.is_invalid() {
                return;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_invalid() {
                let _ = ReleaseDC(HWND::default(), screen_dc);
                return;
            }

            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cw,
                biHeight: -ch, // Top-down premultiplied ARGB DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };

            let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0) {
                Ok(h) => h,
                Err(_) => {
                    let _ = DeleteDC(mem_dc);
                    let _ = ReleaseDC(HWND::default(), screen_dc);
                    return;
                }
            };
            if bits_ptr.is_null() {
                let _ = DeleteObject(HGDIOBJ(dib.0));
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(HWND::default(), screen_dc);
                return;
            }

            let old_bmp = SelectObject(mem_dc, HGDIOBJ(dib.0));
            let badge_font = create_ui_font(-13, true);
            let status_font = create_ui_font(-14, true);
            let _guard = ScopedGdiRender {
                screen_dc,
                mem_dc,
                dib,
                old_bmp,
                badge_font,
                status_font,
            };

            let pixels = std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), byte_len);
            pixels.fill(0);

            let mut pending_texts: Vec<PendingText> = Vec::with_capacity(markers.len() + 1);

            // Compact top-left status pill
            let status_text = format!("Zeta Overlay · {} khop · Ctrl+E an/hien", markers.len());
            let (sw, sh) = measure_text_size(mem_dc, &status_text, status_font);
            let sp_x = 16;
            let sp_y = 16;
            let sp_w = (sw + 24).min((cw - 32).max(40));
            let sp_h = sh + 12;
            fill_rect_raw(pixels, stride, cw, ch, sp_x, sp_y, sp_w, sp_h, COLOR_PILL_BG);
            pending_texts.push(PendingText {
                text: status_text,
                rect: RECT {
                    left: sp_x + 12,
                    top: sp_y,
                    right: sp_x + sp_w - 12,
                    bottom: sp_y + sp_h,
                },
                is_status: true,
                border_rgb: COLOR_BEST,
                pill_x: sp_x,
                pill_y: sp_y,
                pill_w: sp_w,
                pill_h: sp_h,
            });

            // Talent frames + dark opaque-backed badges
            for m in markers {
                let rgb = marker_color(m.kind);
                let pad_x = 5;
                let pad_y = 3;
                let fx = (m.x - pad_x).clamp(1, (cw - 2).max(1));
                let fy = (m.y - pad_y).clamp(1, (ch - 2).max(1));
                let fw = (m.w + pad_x * 2).max(12).min((cw - fx - 1).max(1));
                let fh = (m.h + pad_y * 2).max(12).min((ch - fy - 1).max(1));

                draw_rect_border(pixels, stride, cw, ch, fx - 1, fy - 1, fw + 2, fh + 2, 1, COLOR_PILL_BG, 235);
                draw_rect_border(pixels, stride, cw, ch, fx, fy, fw, fh, 3, rgb, 255);

                let badge_text = if m.badge.trim().is_empty() {
                    default_badge(m.kind).to_string()
                } else {
                    m.badge.trim().to_string()
                };
                let (bw_txt, bh_txt) = measure_text_size(mem_dc, &badge_text, badge_font);
                let pw = (bw_txt + 16).min((cw - 8).max(24));
                let ph = bh_txt + 6;
                let px = fx.clamp(2, (cw - pw - 2).max(2));
                let py = if fy >= ph + 3 {
                    fy - ph - 2
                } else {
                    (fy + fh + 2).min((ch - ph - 2).max(2))
                };

                fill_rect_raw(pixels, stride, cw, ch, px, py, pw, ph, COLOR_PILL_BG);
                pending_texts.push(PendingText {
                    text: badge_text,
                    rect: RECT {
                        left: px + 8,
                        top: py,
                        right: px + pw - 8,
                        bottom: py + ph,
                    },
                    is_status: false,
                    border_rgb: rgb,
                    pill_x: px,
                    pill_y: py,
                    pill_w: pw,
                    pill_h: ph,
                });
            }

            // Draw crisp text onto dark `#171C1A` backgrounds (GDI clears alpha on touched pixels).
            let _ = SetBkMode(mem_dc, TRANSPARENT);
            let _ = SetTextColor(mem_dc, colorref_rgb(COLOR_TEXT_LIGHT));
            for pt in &pending_texts {
                let font = if pt.is_status { status_font } else { badge_font };
                let old_f = SelectObject(mem_dc, HGDIOBJ(font.0));
                let mut wide: Vec<u16> = pt.text.encode_utf16().collect();
                let mut rc = pt.rect;
                let align = if pt.is_status { DT_LEFT } else { DT_CENTER };
                let _ = DrawTextW(
                    mem_dc,
                    &mut wide,
                    &mut rc,
                    align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
                let _ = SelectObject(mem_dc, old_f);
            }
            let _ = GdiFlush();

            // Restore premultiplied alpha=245 on every pill/badge pixel so text is never invisible.
            for pt in &pending_texts {
                premultiply_rect(
                    pixels, stride, cw, ch, pt.pill_x, pt.pill_y, pt.pill_w, pt.pill_h, PILL_ALPHA,
                );
                draw_rect_border(
                    pixels,
                    stride,
                    cw,
                    ch,
                    pt.pill_x,
                    pt.pill_y,
                    pt.pill_w,
                    pt.pill_h,
                    1,
                    pt.border_rgb,
                    255,
                );
            }

            let pt_src = POINT { x: 0, y: 0 };
            let pt_dst = POINT {
                x: monitor.x,
                y: monitor.y,
            };
            let size = SIZE { cx: cw, cy: ch };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&size),
                mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                monitor.x,
                monitor.y,
                cw,
                ch,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }

    fn refresh_window_from_inner(hwnd: HWND, inner: &OverlayInner) {
        if !inner.visible.load(Ordering::Acquire) {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            return;
        }
        let snapshot = inner
            .data
            .lock()
            .ok()
            .and_then(|g| g.monitor.clone().map(|m| (m, g.markers.clone())));
        if let Some((monitor, markers)) = snapshot {
            render_overlay(hwnd, &monitor, &markers);
        } else {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let user_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const OverlayInner;
        match msg {
            WM_HOTKEY if wparam.0 == HOTKEY_ID as usize => {
                if !user_ptr.is_null() {
                    let inner = &*user_ptr;
                    let cur = inner.visible.load(Ordering::Acquire);
                    if cur {
                        inner.visible.store(false, Ordering::Release);
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        let has_monitor = inner
                            .data
                            .lock()
                            .ok()
                            .is_some_and(|g| g.monitor.is_some());
                        if has_monitor {
                            inner.visible.store(true, Ordering::Release);
                            refresh_window_from_inner(hwnd, inner);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_APP_REFRESH => {
                if !user_ptr.is_null() {
                    refresh_window_from_inner(hwnd, &*user_ptr);
                }
                LRESULT(0)
            }
            WM_APP_HIDE => {
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_APP_QUIT => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = UnregisterHotKey(hwnd, HOTKEY_ID);
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                if !user_ptr.is_null() {
                    (*user_ptr).hwnd.store(0, Ordering::Release);
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn run_overlay_thread(inner: Arc<OverlayInner>, ready_tx: mpsc::SyncSender<()>) {
        let class_name = w!("ZetaDeepwokenOverlayWnd");
        // SAFETY: Dedicated OS thread owns the Win32 window class, HWND, hotkey, and message loop.
        unsafe {
            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let hwnd = match CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                class_name,
                w!("Zeta Overlay"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                HWND::default(),
                HMENU::default(),
                hinstance,
                None,
            ) {
                Ok(h) => h,
                Err(e) => {
                    if let Ok(mut slot) = inner.hotkey_error.lock() {
                        *slot = Some(format!("Không tạo được cửa sổ overlay: {}", e));
                    }
                    let _ = ready_tx.send(());
                    let _ = UnregisterClassW(class_name, hinstance);
                    return;
                }
            };

            let inner_ptr: *const OverlayInner = Arc::as_ptr(&inner);
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, inner_ptr as isize);
            inner.hwnd.store(hwnd.0 as isize, Ordering::Release);

            if let Err(e) = RegisterHotKey(hwnd, HOTKEY_ID, MOD_CONTROL | MOD_NOREPEAT, VK_E) {
                if let Ok(mut slot) = inner.hotkey_error.lock() {
                    *slot = Some(format!(
                        "Không đăng ký được phím tắt Ctrl+E (có thể đang bị ứng dụng khác dùng): {}",
                        e
                    ));
                }
            }

            let _ = ready_tx.send(());

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            inner.hwnd.store(0, Ordering::Release);
            let _ = UnregisterClassW(class_name, hinstance);
        }
    }

    impl OverlayHandle {
        pub fn start() -> Self {
            let inner = Arc::new(OverlayInner {
                data: Mutex::new(SharedData {
                    monitor: None,
                    markers: Vec::new(),
                }),
                hotkey_error: Mutex::new(None),
                visible: AtomicBool::new(false),
                marker_count: AtomicUsize::new(0),
                hwnd: AtomicIsize::new(0),
            });
            let (ready_tx, ready_rx) = mpsc::sync_channel(1);
            let thread_inner = Arc::clone(&inner);
            let worker = thread::spawn(move || run_overlay_thread(thread_inner, ready_tx));
            let _ = ready_rx.recv_timeout(Duration::from_millis(INIT_TIMEOUT_MS));
            Self {
                inner,
                worker: Mutex::new(Some(worker)),
            }
        }

        fn post_msg(&self, msg: u32) {
            let raw = self.inner.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                let hwnd = HWND(raw as *mut core::ffi::c_void);
                // SAFETY: hwnd is stored while the overlay window is live on its message-loop thread.
                unsafe {
                    let _ = PostMessageW(hwnd, msg, WPARAM(0), LPARAM(0));
                }
            }
        }

        pub fn show_markers(&self, monitor: MonitorInfo, markers: Vec<OverlayMarker>) {
            let count = markers.len();
            if let Ok(mut g) = self.inner.data.lock() {
                g.monitor = Some(monitor);
                g.markers = markers;
            }
            self.inner.marker_count.store(count, Ordering::Release);
            self.inner.visible.store(true, Ordering::Release);
            self.post_msg(WM_APP_REFRESH);
        }

        pub fn hide(&self) {
            self.inner.visible.store(false, Ordering::Release);
            self.post_msg(WM_APP_HIDE);
        }

        pub fn toggle_visible(&self) {
            if self.inner.visible.load(Ordering::Acquire) {
                self.hide();
            } else {
                let has_monitor = self
                    .inner
                    .data
                    .lock()
                    .ok()
                    .is_some_and(|g| g.monitor.is_some());
                if has_monitor {
                    self.inner.visible.store(true, Ordering::Release);
                    self.post_msg(WM_APP_REFRESH);
                }
            }
        }

        pub fn clear(&self) {
            if let Ok(mut g) = self.inner.data.lock() {
                g.markers.clear();
            }
            self.inner.marker_count.store(0, Ordering::Release);
            self.inner.visible.store(false, Ordering::Release);
            self.post_msg(WM_APP_HIDE);
        }

        pub fn is_visible(&self) -> bool {
            self.inner.visible.load(Ordering::Acquire)
        }

        #[allow(dead_code)]
        pub fn marker_count(&self) -> usize {
            self.inner.marker_count.load(Ordering::Acquire)
        }

        pub fn hotkey_status(&self) -> Option<String> {
            self.inner.hotkey_error.lock().ok().and_then(|g| g.clone())
        }
    }

    impl Drop for OverlayHandle {
        fn drop(&mut self) {
            self.post_msg(WM_APP_QUIT);
            if let Ok(mut slot) = self.worker.lock() {
                if let Some(handle) = slot.take() {
                    let _ = handle.join();
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::OverlayMarker;
    use crate::shrine::ocr::MonitorInfo;

    pub struct OverlayHandle;

    impl OverlayHandle {
        pub fn start() -> Self {
            Self
        }

        pub fn show_markers(&self, _monitor: MonitorInfo, _markers: Vec<OverlayMarker>) {}

        pub fn hide(&self) {}

        pub fn toggle_visible(&self) {}

        pub fn clear(&self) {}

        pub fn is_visible(&self) -> bool {
            false
        }

        #[allow(dead_code)]
        pub fn marker_count(&self) -> usize {
            0
        }

        pub fn hotkey_status(&self) -> Option<String> {
            Some("Overlay toàn màn hình hiện chỉ hỗ trợ Windows.".to_string())
        }
    }
}

pub use imp::OverlayHandle;
