use std::ptr;

use crate::effects::PixelBuffer;
use crate::style::{Style, BUILTINS};
use crate::toys::Plaything;
use crate::win32::{
    self, wide, HICON, HWND, ICONINFO, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, NIF_ICON,
    NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, POINT, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, WM_TRAYICON,
};

pub const CMD_PATROL: i32 = 101;
pub const CMD_SLEEP: i32 = 102;
pub const CMD_TOSS_YARN: i32 = 103;
pub const CMD_PLAY_BASE: i32 = 120; // + Plaything index (0..3)
pub const CMD_STYLE_BASE: i32 = 200; // + BUILTINS index
pub const CMD_SIZE_SMALL: i32 = 301;
pub const CMD_SIZE_MEDIUM: i32 = 302;
pub const CMD_SIZE_LARGE: i32 = 303;
pub const CMD_TOGGLE_SOUNDS: i32 = 401;
pub const CMD_TOGGLE_CACHE: i32 = 402;
pub const CMD_TOGGLE_AUTOSTART: i32 = 403;
pub const CMD_QUIT: i32 = 999;

pub struct TrayIcon {
    hwnd: HWND,
    icon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, style: &Style) -> Self {
        let icon = create_cat_icon(style);
        let mut tray = Self {
            hwnd,
            icon,
            added: false,
        };
        tray.update_shell_icon(false);
        tray
    }

    pub fn set_style(&mut self, style: &Style) {
        let new_icon = create_cat_icon(style);
        if !new_icon.is_null() {
            unsafe {
                if !self.icon.is_null() {
                    win32::DestroyIcon(self.icon);
                }
            }
            self.icon = new_icon;
            self.update_shell_icon(true);
        }
    }

    /// Re-register the tray icon after Windows Explorer restarts (WM_TASKBARCREATED).
    pub fn reattach(&mut self) {
        self.added = false;
        self.update_shell_icon(false);
    }

    fn update_shell_icon(&mut self, modify: bool) {
        let mut nid = NOTIFYICONDATAW {
            cb_size: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hwnd: self.hwnd,
            u_id: 1,
            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            u_callback_message: WM_TRAYICON,
            h_icon: self.icon,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
        };
        let tip = wide("DockTip — 任务栏小猫");
        let n = tip.len().min(nid.sz_tip.len());
        nid.sz_tip[..n].copy_from_slice(&tip[..n]);
        unsafe {
            let msg = if modify && self.added { NIM_MODIFY } else { NIM_ADD };
            if win32::Shell_NotifyIconW(msg, &mut nid) != 0 {
                self.added = true;
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let mut nid = NOTIFYICONDATAW {
                    cb_size: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hwnd: self.hwnd,
                    u_id: 1,
                    u_flags: 0,
                    u_callback_message: 0,
                    h_icon: ptr::null_mut(),
                    sz_tip: [0; 128],
                    dw_state: 0,
                    dw_state_mask: 0,
                    sz_info: [0; 256],
                    u_timeout_or_version: 0,
                    sz_info_title: [0; 64],
                    dw_info_flags: 0,
                };
                win32::Shell_NotifyIconW(NIM_DELETE, &mut nid);
            }
            if !self.icon.is_null() {
                win32::DestroyIcon(self.icon);
            }
        }
    }
}

/// Draw a crisp 32x32 cat-head badge icon in pure Rust for the Windows system tray.
fn create_cat_icon(style: &Style) -> HICON {
    const N: i32 = 32;
    let mut pixels = vec![0u8; (N * N * 4) as usize];
    {
        let mut buf = PixelBuffer {
            w: N,
            h: N,
            pixels: &mut pixels,
        };
        let fur = Style::rgb(style.fur);
        let eye = Style::rgb(style.eye);
        let outline = (250, 250, 247);
        // Ears
        buf.draw_segment(8.0, 14.0, 7.0, 5.0, 3.6, outline, 1.0);
        buf.draw_segment(24.0, 14.0, 25.0, 5.0, 3.6, outline, 1.0);
        buf.fill_circle(16.0, 18.0, 11.5, outline, 1.0);
        buf.draw_segment(8.5, 14.0, 7.5, 6.2, 2.4, fur, 1.0);
        buf.draw_segment(23.5, 14.0, 24.5, 6.2, 2.4, fur, 1.0);
        buf.fill_circle(16.0, 18.0, 10.0, fur, 1.0);
        // Eyes
        buf.fill_circle(12.2, 17.5, 2.1, eye, 1.0);
        buf.fill_circle(19.8, 17.5, 2.1, eye, 1.0);
        buf.fill_circle(12.2, 17.5, 1.1, (15, 15, 18), 1.0);
        buf.fill_circle(19.8, 17.5, 1.1, (15, 15, 18), 1.0);
    }

    unsafe {
        let mask_bytes = vec![0u8; (N * N / 8) as usize];
        let hbm_color = win32::CreateBitmap(N, N, 1, 32, pixels.as_ptr() as *const _);
        let hbm_mask = win32::CreateBitmap(N, N, 1, 1, mask_bytes.as_ptr() as *const _);
        let info = ICONINFO {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let hicon = win32::CreateIconIndirect(&info);
        win32::DeleteObject(hbm_color);
        win32::DeleteObject(hbm_mask);
        hicon
    }
}

/// Show the native Win32 context menu at the cursor and return the selected command ID (0 if cancelled).
pub fn show_context_menu(
    hwnd: HWND,
    current_style_idx: usize,
    yarn_active: bool,
    size_scale: f32,
    sounds_on: bool,
    cache_on: bool,
    autostart_on: bool,
) -> i32 {
    unsafe {
        let menu = win32::CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }

        let add = |m, flags, id, label: &str| {
            let w = wide(label);
            win32::AppendMenuW(m, flags, id, w.as_ptr());
        };

        add(menu, MF_STRING, CMD_PATROL as usize, "🐾 巡逻散步");
        add(menu, MF_STRING, CMD_SLEEP as usize, "💤 蜷缩睡觉");
        add(
            menu,
            MF_STRING,
            CMD_TOSS_YARN as usize,
            if yarn_active { "🧶 收起毛线球" } else { "🧶 抛毛线球玩耍" },
        );

        // Toys submenu
        let play_sub = win32::CreatePopupMenu();
        for (i, toy) in Plaything::ALL.iter().enumerate() {
            add(play_sub, MF_STRING, (CMD_PLAY_BASE + i as i32) as usize, toy.label());
        }
        add(menu, MF_POPUP, play_sub as usize, "🎾 原地逗猫玩具");

        win32::AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        // Coats submenu
        let style_sub = win32::CreatePopupMenu();
        for (i, s) in BUILTINS.iter().enumerate() {
            let flags = MF_STRING | if i == current_style_idx { MF_CHECKED } else { 0 };
            let label = format!("{} ({})", s.name, s.english_name);
            add(style_sub, flags, (CMD_STYLE_BASE + i as i32) as usize, &label);
        }
        add(menu, MF_POPUP, style_sub as usize, "🐱 切换猫咪毛色");

        // Size submenu
        let size_sub = win32::CreatePopupMenu();
        let ck = |v: f32| MF_STRING | if (size_scale - v).abs() < 0.05 { MF_CHECKED } else { 0 };
        add(size_sub, ck(0.48), CMD_SIZE_SMALL as usize, "小巧");
        add(size_sub, ck(0.62), CMD_SIZE_MEDIUM as usize, "标准（推荐）");
        add(size_sub, ck(0.78), CMD_SIZE_LARGE as usize, "大只");
        add(menu, MF_POPUP, size_sub as usize, "📏 体型大小");

        win32::AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let chk = |on: bool| MF_STRING | if on { MF_CHECKED } else { 0 };
        add(menu, chk(sounds_on), CMD_TOGGLE_SOUNDS as usize, "🔊 启用猫咪音效");
        add(menu, chk(cache_on), CMD_TOGGLE_CACHE as usize, "⚡ 低 CPU 帧缓存");
        add(menu, chk(autostart_on), CMD_TOGGLE_AUTOSTART as usize, "🚀 开机自动启动");

        win32::AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(menu, MF_STRING, CMD_QUIT as usize, "退出 DockTip");

        let mut pt = POINT::default();
        win32::GetCursorPos(&mut pt);
        win32::SetForegroundWindow(hwnd);
        let cmd = win32::TrackPopupMenuEx(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            hwnd,
            ptr::null(),
        );
        win32::DestroyMenu(menu);
        cmd
    }
}
