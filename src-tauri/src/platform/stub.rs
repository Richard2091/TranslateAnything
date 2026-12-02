//! 还没适配的平台用的占位：接口与 `platform::windows` 一致，能力类一律返回"暂不支持"，查询类返回空。
//! 只为让别的平台先能编译、启动；某项能力适配后，该平台就不再引用这里对应的子模块。

// 平台逐项适配后，这里会有一部分不再被引用
#![allow(dead_code)]

fn unsupported() -> String {
    t!("err.platform.unsupported")
}

fn unsupported_io() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Unsupported, unsupported())
}

/// 系统界面语言：取环境变量。从图形界面启动的程序不一定有 `LANG`，适配时换成系统接口
pub fn os_locale() -> Option<String> {
    std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).ok().map(|v| v.split('.').next().unwrap_or("").replace('_', "-"))
}

pub fn disable_transitions(_win: &tauri::WebviewWindow) {}

/// "选择程序"对话框里列出的文件扩展名；空表示不筛选
pub const PROGRAM_EXTENSIONS: &[&str] = &[];

pub mod ocr {
    use crate::ocr::OcrOutput;
    use image::RgbaImage;

    pub fn recognize(_image: &RgbaImage, _lang_pref: &str, _target_lang: &str) -> Result<OcrOutput, String> {
        Err(t!("err.ocr.failed", e = super::unsupported()))
    }

    pub fn installed_languages() -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
}

pub mod capture {
    use crate::capture::{MonitorRect, Shot};
    use image::RgbaImage;
    use std::sync::Arc;

    /// 该点所在显示器的位置与尺寸：用 Tauri 自带的显示器接口，各平台通用
    pub fn monitor_at(app: &tauri::AppHandle, x: i32, y: i32) -> Result<MonitorRect, String> {
        let m = app
            .monitor_from_point(x as f64, y as f64)
            .map_err(|e| t!("err.capture.no_monitor", e = e))?
            .ok_or_else(|| t!("err.capture.no_monitor", e = format!("({x}, {y})")))?;
        let (pos, size) = (m.position(), m.size());
        Ok(MonitorRect { x: pos.x, y: pos.y, w: size.width, h: size.height })
    }

    pub struct Capturer;

    impl Capturer {
        pub fn new(_on_frame: Arc<dyn Fn() + Send + Sync>) -> Self {
            Self
        }

        pub fn grab(&mut self, _x: i32, _y: i32, _w: u32, _h: u32) -> Result<Shot, String> {
            Err(super::unsupported())
        }
    }

    pub fn capture_under(_x: i32, _y: i32, _w: u32, _h: u32) -> Result<(RgbaImage, i32, i32), String> {
        Err(super::unsupported())
    }

    pub fn cursor_state() -> Option<(i32, i32, bool)> {
        None
    }

    pub fn nav_key_down() -> bool {
        false
    }

    #[cfg(test)]
    pub fn capture_window(_handle: isize) -> Result<RgbaImage, String> {
        Err(super::unsupported())
    }

    #[cfg(test)]
    pub mod tests {
        pub fn dpi_aware() {}
    }
}

pub mod input {
    pub fn run() -> Result<(), String> {
        Err(super::unsupported())
    }
}

pub mod procs {
    use std::path::PathBuf;
    use std::time::Duration;

    pub fn port_owner(_port: u16) -> Option<u32> {
        None
    }

    pub fn exe_path(_pid: u32) -> Option<PathBuf> {
        None
    }

    pub fn command_line(_pid: u32) -> Option<String> {
        None
    }

    pub fn processes() -> Vec<(u32, u32, String)> {
        Vec::new()
    }

    pub fn age(_pid: u32) -> Option<Duration> {
        None
    }

    pub fn close_windows(_pids: &[u32]) {}

    pub fn terminate(_pids: &[u32]) {}
}

pub mod launch {
    use std::path::Path;

    pub fn spawn(_exe: &Path, _args: &str, _webview2_port: Option<u16>) -> std::io::Result<()> {
        Err(super::unsupported_io())
    }
}

pub mod appinfo {
    use std::path::Path;

    pub fn friendly_name(_exe: &Path) -> Option<String> {
        None
    }

    pub fn icon_rgba(_exe: &Path, _size: i32) -> Option<(u32, u32, Vec<u8>)> {
        None
    }
}

pub mod autostart {
    use crate::autostart::Status;
    use std::path::Path;

    pub fn status(_exe: &Path) -> std::io::Result<Status> {
        Err(super::unsupported_io())
    }

    pub fn set(_exe: &Path, _enabled: bool) -> std::io::Result<Status> {
        Err(super::unsupported_io())
    }
}

pub mod single_instance {
    /// 占位：不加锁，允许重复启动
    pub(crate) struct InstanceGuard;

    pub(crate) fn acquire() -> Result<Option<InstanceGuard>, String> {
        Ok(Some(InstanceGuard))
    }

    pub(crate) fn acquire_wait(_timeout_ms: u32) -> Result<Option<InstanceGuard>, String> {
        Ok(Some(InstanceGuard))
    }
}

pub mod update {
    use std::path::Path;

    pub fn extract_zip(_zip: &Path, _dir: &Path) -> std::io::Result<()> {
        Err(super::unsupported_io())
    }

    pub fn run_elevated(_path: &Path, _args: &[&str]) -> std::io::Result<()> {
        Err(super::unsupported_io())
    }
}

pub mod a11y {
    use crate::immersive::a11y::{Event, IRect, Node, WindowInfo};
    use image::RgbaImage;
    use std::sync::Arc;

    pub fn snapshot(_window: isize) -> Result<Vec<Node>, String> {
        Err(super::unsupported())
    }

    pub fn window_info(_window: isize) -> Option<WindowInfo> {
        None
    }

    pub fn windows_of(_pids: &[u32]) -> Result<(Vec<WindowInfo>, Vec<u32>), String> {
        Err(super::unsupported())
    }

    pub fn processes_with_windows() -> Vec<(u32, String)> {
        Vec::new()
    }

    pub fn print_window(_window: isize) -> Result<(RgbaImage, IRect), String> {
        Err(super::unsupported())
    }

    pub fn inaccessible(_pid: u32) -> bool {
        false
    }

    pub fn last_input() -> Option<u32> {
        None
    }

    pub fn foreground() -> isize {
        0
    }

    pub fn overlay_handle(_win: &tauri::WebviewWindow) -> Option<isize> {
        None
    }

    pub fn prepare_overlay(_overlay: isize) {}

    pub fn place_overlay(_overlay: isize, _target: &WindowInfo) {}

    pub fn hide_overlay(_overlay: isize) {}

    pub struct Watcher;

    impl Watcher {
        pub fn start(_pids: Vec<u32>, _sink: Arc<dyn Fn(Event) + Send + Sync>) -> Result<Self, String> {
            Err(super::unsupported())
        }
    }
}
