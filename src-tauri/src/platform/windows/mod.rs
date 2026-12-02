//! Windows 实现。各子模块的接口与 `platform::stub` 一一对应。

pub mod a11y;
pub mod appinfo;
pub mod autostart;
pub mod capture;
pub mod input;
pub mod launch;
pub mod ocr;
pub mod procs;
pub mod single_instance;
pub mod update;
mod wgc;

/// 系统界面语言标签，如 `zh-CN`
pub fn os_locale() -> Option<String> {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut buf = [0u16; 85];
    // SAFETY: 缓冲区长度足够放下 LOCALE_NAME_MAX_LENGTH（85）个字符
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut buf), 0) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

/// 关闭窗口显示/隐藏时系统自带的位移 + 淡入淡出动画（DWM）
pub fn disable_transitions(win: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::TRUE;
    use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
    if let Ok(hwnd) = win.hwnd() {
        let on = TRUE;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &on as *const _ as _,
                std::mem::size_of_val(&on) as u32,
            );
        }
    }
}

/// "选择程序"对话框里列出的文件扩展名
pub const PROGRAM_EXTENSIONS: &[&str] = &["exe"];
