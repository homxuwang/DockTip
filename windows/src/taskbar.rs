/// Walkable horizontal rail perched on top of the taskbar (in physical screen pixels, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskbarRail {
    /// Leftmost X coordinate (physical px) where the cat's center may walk.
    pub left: f32,
    /// Rightmost X coordinate (physical px) where the cat's center may walk.
    pub right: f32,
    /// Y coordinate (physical px) of the taskbar top edge (where the cat's paws rest).
    pub ground_y: f32,
    /// Monitor DPI scale factor (e.g. 1.0, 1.25, 1.5, 2.0).
    pub dpi_scale: f32,
    /// True if a fullscreen app/game is active and the pet should hide politely.
    pub fullscreen_hidden: bool,
}

impl TaskbarRail {
    pub fn default_1080p() -> Self {
        Self {
            left: 80.0,
            right: 1840.0,
            ground_y: 1032.0,
            dpi_scale: 1.0,
            fullscreen_hidden: false,
        }
    }

    pub fn from_rects(
        monitor_left: i32,
        monitor_right: i32,
        monitor_bottom: i32,
        work_bottom: i32,
        taskbar_top: Option<i32>,
        dpi_scale: f32,
        fullscreen_hidden: bool,
    ) -> Self {
        let scale = dpi_scale.max(0.5);
        let pad = 64.0 * scale;
        let left = monitor_left as f32 + pad;
        let right = (monitor_right as f32 - pad).max(left + 40.0);
        // Prefer the actual taskbar top edge if it sits at the bottom of the monitor;
        // fall back to the work area bottom (handles auto-hide taskbar gracefully).
        let ground_y = match taskbar_top {
            Some(t) if t > 0 && t < monitor_bottom && (monitor_bottom - t) <= (160.0 * scale) as i32 => {
                t as f32
            }
            _ => {
                if work_bottom > 0 && work_bottom <= monitor_bottom {
                    work_bottom as f32
                } else {
                    monitor_bottom as f32
                }
            }
        };
        Self {
            left,
            right,
            ground_y,
            dpi_scale: scale,
            fullscreen_hidden,
        }
    }

    pub fn clamp_x(&self, x: f32) -> f32 {
        x.max(self.left).min(self.right)
    }

    pub fn width(&self) -> f32 {
        (self.right - self.left).max(1.0)
    }
}

#[cfg(windows)]
pub fn detect_taskbar() -> TaskbarRail {
    use crate::win32;
    unsafe {
        let mut taskbar_top: Option<i32> = None;
        let tray_class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
        let tray = win32::FindWindowW(tray_class.as_ptr(), std::ptr::null());
        let mut tray_rect = win32::RECT::default();
        let monitor = if !tray.is_null() && win32::GetWindowRect(tray, &mut tray_rect) != 0 {
            if tray_rect.bottom > tray_rect.top && (tray_rect.right - tray_rect.left) > (tray_rect.bottom - tray_rect.top) {
                taskbar_top = Some(tray_rect.top);
            }
            win32::MonitorFromWindow(tray, win32::MONITOR_DEFAULTTOPRIMARY)
        } else {
            win32::MonitorFromPoint(win32::POINT { x: 0, y: 0 }, win32::MONITOR_DEFAULTTOPRIMARY)
        };

        let mut mi = win32::MONITORINFO {
            cb_size: std::mem::size_of::<win32::MONITORINFO>() as u32,
            ..Default::default()
        };
        if win32::GetMonitorInfoW(monitor, &mut mi) == 0 {
            return TaskbarRail::default_1080p();
        }

        let dpi_scale = win32::monitor_scale(monitor);
        let mut notif_state: i32 = 0;
        let fullscreen = win32::SHQueryUserNotificationState(&mut notif_state) == 0
            && (notif_state == 2 || notif_state == 3); // QUNS_BUSY or QUNS_RUNNING_D3D_FULL_SCREEN

        TaskbarRail::from_rects(
            mi.rc_monitor.left,
            mi.rc_monitor.right,
            mi.rc_monitor.bottom,
            mi.rc_work.bottom,
            taskbar_top,
            dpi_scale,
            fullscreen,
        )
    }
}
