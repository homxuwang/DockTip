use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::config::AppConfig;
use crate::effects::{draw_effects, draw_yarn_ball, effects_active};
use crate::frame_cache::{CachedFrame, FrameCache, FrameKey};
use crate::pet_brain::PetBrain;
use crate::renderer::{Renderer, Surface};
use crate::rig::{Rig, CANVAS_H, CANVAS_W, ORIGIN_X, ORIGIN_Y};
use crate::sounds::{SoundBank, SoundKind};
use crate::startup;
use crate::style::{Style, BUILTINS};
use crate::taskbar::detect_taskbar;
use crate::toys::Plaything;
use crate::tray::{
    show_context_menu, TrayIcon, CMD_PATROL, CMD_PLAY_BASE, CMD_QUIT, CMD_SIZE_LARGE,
    CMD_SIZE_MEDIUM, CMD_SIZE_SMALL, CMD_SLEEP, CMD_STYLE_BASE, CMD_TOGGLE_AUTOSTART,
    CMD_TOGGLE_CACHE, CMD_TOGGLE_SOUNDS, CMD_TOSS_YARN,
};
use crate::win32::{
    self, wide, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HWND, HWND_TOPMOST, LPARAM, LRESULT,
    MSG, PM_REMOVE, POINT, SIZE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSENDCHANGING, SWP_NOSIZE, SW_HIDE, SW_SHOWNA, ULW_ALPHA, WM_LBUTTONDOWN, WM_RBUTTONUP,
    WM_TRAYICON, WNDCLASSEXW, WPARAM, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

static CLICKED_LEFT: AtomicBool = AtomicBool::new(false);
static REQUEST_MENU: AtomicBool = AtomicBool::new(false);
static TASKBAR_RECREATED: AtomicBool = AtomicBool::new(false);
static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let tb_msg = WM_TASKBAR_CREATED.load(Ordering::Relaxed);
    if tb_msg != 0 && msg == tb_msg {
        TASKBAR_RECREATED.store(true, Ordering::Relaxed);
        return 0;
    }
    match msg {
        WM_LBUTTONDOWN => {
            CLICKED_LEFT.store(true, Ordering::Relaxed);
            return 0;
        }
        WM_RBUTTONUP => {
            REQUEST_MENU.store(true, Ordering::Relaxed);
            return 0;
        }
        WM_TRAYICON => {
            let ev = (lp & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONDOWN {
                REQUEST_MENU.store(true, Ordering::Relaxed);
            }
            return 0;
        }
        _ => {}
    }
    win32::DefWindowProcW(hwnd, msg, wp, lp)
}

struct LayeredWindow {
    hwnd: HWND,
    surface: Option<Surface>,
    visible: bool,
}

impl LayeredWindow {
    fn new(class_name: &str, title: &str, clickable: bool) -> Result<Self, String> {
        unsafe {
            let inst = win32::GetModuleHandleW(ptr::null());
            let cls = wide(class_name);
            let wc = WNDCLASSEXW {
                cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfn_wnd_proc: Some(wnd_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: inst,
                h_icon: ptr::null_mut(),
                h_cursor: win32::LoadCursorW(ptr::null_mut(), 32512 as *const u16),
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: cls.as_ptr(),
                h_icon_sm: ptr::null_mut(),
            };
            win32::RegisterClassExW(&wc);

            let ex = WS_EX_LAYERED
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | if clickable { 0 } else { WS_EX_TRANSPARENT };
            let ttl = wide(title);
            let hwnd = win32::CreateWindowExW(
                ex,
                cls.as_ptr(),
                ttl.as_ptr(),
                WS_POPUP,
                0,
                0,
                8,
                8,
                ptr::null_mut(),
                ptr::null_mut(),
                inst,
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                return Err("CreateWindowExW failed".into());
            }
            Ok(Self {
                hwnd,
                surface: None,
                visible: false,
            })
        }
    }

    fn canvas(&mut self, w: i32, h: i32) -> Result<&mut Surface, String> {
        let same = self.surface.as_ref().map_or(false, |s| s.w == w && s.h == h);
        if !same {
            self.surface = Some(Surface::new(w, h)?);
        }
        Ok(self.surface.as_mut().unwrap())
    }

    fn present_rect(&mut self, x: i32, y: i32, src_x: i32, src_y: i32, cw: i32, ch: i32, alpha: f32) {
        let Some(s) = self.surface.as_ref() else { return };
        let at = POINT { x, y };
        let src = POINT { x: src_x, y: src_y };
        let sz = SIZE { cx: cw, cy: ch };
        let blend = BLENDFUNCTION {
            blend_op: AC_SRC_OVER,
            blend_flags: 0,
            source_constant_alpha: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            alpha_format: AC_SRC_ALPHA,
        };
        unsafe {
            win32::UpdateLayeredWindow(
                self.hwnd,
                ptr::null_mut(),
                &at,
                &sz,
                s.dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
        if !self.visible {
            unsafe { win32::ShowWindow(self.hwnd, SW_SHOWNA); }
            self.visible = true;
        }
    }

    /// Submit only the tight non-transparent bounding box of the surface to DWM
    /// and optionally return a compact copy for the low-CPU frame cache.
    fn present_tight(&mut self, x: i32, y: i32, alpha: f32, capture: bool) -> Option<CachedFrame> {
        let (x0, y0, cw, ch) = {
            let s = self.surface.as_mut()?;
            match s.pixel_buffer().alpha_bounds() {
                Some(b) => b,
                None => {
                    self.hide();
                    return None;
                }
            }
        };
        self.present_rect(x + x0, y + y0, x0, y0, cw, ch, alpha);
        if !capture {
            return None;
        }
        let s = self.surface.as_ref()?;
        let mut bgra = vec![0u8; (cw * ch * 4) as usize];
        let src_stride = (s.w * 4) as usize;
        let dst_stride = (cw * 4) as usize;
        unsafe {
            for row in 0..ch as usize {
                let src_off = (y0 as usize + row) * src_stride + (x0 as usize) * 4;
                ptr::copy_nonoverlapping(
                    s.bits.add(src_off),
                    bgra.as_mut_ptr().add(row * dst_stride),
                    dst_stride,
                );
            }
        }
        Some(CachedFrame { x0, y0, w: cw, h: ch, bgra })
    }

    /// Present a cached tight-cropped frame directly (skips D3D11 rendering completely).
    fn present_cached(&mut self, x: i32, y: i32, alpha: f32, cached: &CachedFrame) -> Result<(), String> {
        let s = self.canvas(cached.w, cached.h)?;
        unsafe {
            ptr::copy_nonoverlapping(cached.bgra.as_ptr(), s.bits, cached.bgra.len());
        }
        self.present_rect(x + cached.x0, y + cached.y0, 0, 0, cached.w, cached.h, alpha);
        Ok(())
    }

    fn hide(&mut self) {
        if self.visible {
            unsafe { win32::ShowWindow(self.hwnd, SW_HIDE); }
            self.visible = false;
        }
    }

    fn raise(&self) {
        unsafe {
            win32::SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING,
            );
        }
    }
}

impl Drop for LayeredWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                win32::DestroyWindow(self.hwnd);
            }
        }
    }
}

/// Run the live Windows taskbar cat overlay + system tray loop.
pub fn run_overlay() -> Result<(), String> {
    unsafe {
        win32::timeBeginPeriod(1);
        let msg_name = wide("TaskbarCreated");
        WM_TASKBAR_CREATED.store(win32::RegisterWindowMessageW(msg_name.as_ptr()), Ordering::Relaxed);
    }

    let mut cfg = AppConfig::load_default();
    cfg.autostart = startup::is_enabled();

    let mut cat_win = LayeredWindow::new("DockTipCatWindow", "DockTip Cat", true)?;
    let mut yarn_win = LayeredWindow::new("DockTipYarnWindow", "DockTip Yarn", false)?;
    let mut renderer = Renderer::new()?;

    let mut rail = detect_taskbar();
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(42);
    let mut brain = PetBrain::new(&rail, seed);
    brain.size_scale = cfg.size_scale;

    let mut style_idx: usize = BUILTINS
        .iter()
        .position(|s| s.id == cfg.style_id)
        .unwrap_or(0);
    let mut sounds = SoundBank::new(cfg.sounds);
    let mut cache = FrameCache::new(cfg.frame_cache, Some(FrameCache::default_disk_dir()));
    let mut tray = TrayIcon::new(cat_win.hwnd, Style::by_index(style_idx));

    let mut last_tick = Instant::now();
    let mut slow_accum = 0.0f32;
    let mut fade = 1.0f32;

    loop {
        unsafe {
            let mut msg = MSG::default();
            while win32::PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                win32::TranslateMessage(&msg);
                win32::DispatchMessageW(&msg);
            }
        }

        if TASKBAR_RECREATED.swap(false, Ordering::Relaxed) {
            tray.reattach();
            rail = detect_taskbar();
        }

        if CLICKED_LEFT.swap(false, Ordering::Relaxed) {
            brain.on_click();
        }

        if REQUEST_MENU.swap(false, Ordering::Relaxed) {
            let cmd = show_context_menu(
                cat_win.hwnd,
                style_idx,
                brain.yarn.active,
                brain.size_scale,
                sounds.enabled,
                cache.enabled,
                cfg.autostart,
            );
            let mut dirty_cfg = false;
            match cmd {
                CMD_PATROL => brain.command_patrol(&rail),
                CMD_SLEEP => brain.command_sleep(),
                CMD_TOSS_YARN => brain.command_toss_yarn(&rail),
                CMD_SIZE_SMALL => {
                    brain.size_scale = 0.48;
                    cfg.size_scale = 0.48;
                    dirty_cfg = true;
                }
                CMD_SIZE_MEDIUM => {
                    brain.size_scale = 0.62;
                    cfg.size_scale = 0.62;
                    dirty_cfg = true;
                }
                CMD_SIZE_LARGE => {
                    brain.size_scale = 0.78;
                    cfg.size_scale = 0.78;
                    dirty_cfg = true;
                }
                CMD_TOGGLE_SOUNDS => {
                    sounds.enabled = !sounds.enabled;
                    cfg.sounds = sounds.enabled;
                    dirty_cfg = true;
                    if sounds.enabled {
                        sounds.play(SoundKind::Meow);
                    }
                }
                CMD_TOGGLE_CACHE => {
                    cache.enabled = !cache.enabled;
                    cfg.frame_cache = cache.enabled;
                    if !cache.enabled {
                        cache.clear_memory();
                    }
                    dirty_cfg = true;
                }
                CMD_TOGGLE_AUTOSTART => {
                    let want = !cfg.autostart;
                    if startup::set_enabled(want) {
                        cfg.autostart = want;
                        dirty_cfg = true;
                    }
                }
                CMD_QUIT => break,
                c if (CMD_PLAY_BASE..CMD_PLAY_BASE + Plaything::ALL.len() as i32).contains(&c) => {
                    let toy = Plaything::ALL[(c - CMD_PLAY_BASE) as usize];
                    brain.command_play(Some(toy));
                }
                c if (CMD_STYLE_BASE..CMD_STYLE_BASE + BUILTINS.len() as i32).contains(&c) => {
                    style_idx = (c - CMD_STYLE_BASE) as usize;
                    let s = Style::by_index(style_idx);
                    cfg.style_id = s.id.to_string();
                    tray.set_style(s);
                    dirty_cfg = true;
                }
                _ => {}
            }
            if dirty_cfg {
                cfg.save_default();
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().clamp(0.001, 0.05);
        last_tick = now;
        slow_accum += dt;

        if slow_accum >= 0.35 {
            slow_accum = 0.0;
            rail = detect_taskbar();
            if !rail.fullscreen_hidden {
                cat_win.raise();
                if brain.yarn.active {
                    yarn_win.raise();
                }
            }
        }

        let cursor = unsafe {
            let mut pt = POINT::default();
            if win32::GetCursorPos(&mut pt) != 0 {
                Some((pt.x as f32, pt.y as f32))
            } else {
                None
            }
        };

        brain.step(dt, &rail, cursor);
        if let Some(cue) = brain.take_sound_cue() {
            sounds.play(cue);
        }

        let target_fade = if rail.fullscreen_hidden { 0.0 } else { 1.0 };
        fade += (target_fade - fade) * (1.0 - (-10.0 * dt).exp());

        let style = Style::by_index(style_idx);
        let z = brain.effective_scale(&rail);
        let x0 = brain.x - ORIGIN_X * z;
        let y0 = rail.ground_y + ORIGIN_Y * z;
        let left = x0.floor() as i32;
        let bottom = y0.ceil() as i32;
        let w = (CANVAS_W * z).ceil() as i32 + 1;
        let h = (CANVAS_H * z).ceil() as i32 + 1;

        if fade > 0.01 {
            let cache_key = FrameKey::from_animator(style_idx, &brain.anim, z);
            if let Some(cached) = cache_key.and_then(|k| cache.get(k)) {
                cat_win.present_cached(left, bottom - h, fade, cached)?;
            } else {
                let frame = Rig::build(
                    brain.anim.pose,
                    style,
                    brain.anim.heading,
                    brain.anim.eyes(),
                    brain.anim.time,
                    1.0,
                );
                let ox = (left as f32 - x0) / z;
                let oy = (y0 - bottom as f32) / z;
                let surface = cat_win.canvas(w, h)?;
                renderer.draw(&frame, surface, z, ox, oy)?;
                if effects_active(&brain.anim) {
                    let mut pb = surface.pixel_buffer();
                    draw_effects(&mut pb, &brain.anim, &frame, style, z, ox, oy);
                }
                if let Some(captured) = cat_win.present_tight(left, bottom - h, fade, cache.enabled && cache_key.is_some()) {
                    if let Some(k) = cache_key {
                        cache.put(k, captured);
                    }
                }
            }
        } else {
            cat_win.hide();
            renderer.release_targets();
            cache.clear_memory();
        }

        if brain.yarn.active && fade > 0.01 {
            let yn = (64.0 * rail.dpi_scale).ceil() as i32;
            let ysurf = yarn_win.canvas(yn, yn)?;
            ysurf.clear();
            {
                let mut pb = ysurf.pixel_buffer();
                draw_yarn_ball(&mut pb, brain.yarn.spin, style.accent, rail.dpi_scale);
            }
            let yx = (brain.yarn.x - yn as f32 * 0.5).round() as i32;
            let yy = (rail.ground_y - brain.yarn.y_above - yn as f32 * 0.78).round() as i32;
            yarn_win.present_tight(yx, yy, fade, false);
        } else {
            yarn_win.hide();
        }

        if brain.is_quiet() || fade < 0.01 {
            std::thread::sleep(Duration::from_millis(55));
        } else {
            unsafe {
                if win32::DwmFlush() != 0 {
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
        }
    }

    cfg.save_default();
    unsafe {
        win32::timeEndPeriod(1);
    }
    Ok(())
}
