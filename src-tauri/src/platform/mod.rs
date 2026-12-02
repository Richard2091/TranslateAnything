//! 平台层：所有直接调用系统 API 的代码都收在这里。
//!
//! 上层模块（`ocr` `capture` `input` `autostart` `immersive::procs` 等）只放平台无关的类型和逻辑，
//! 需要系统能力时调用本模块；本模块以外不允许出现 `windows::` 之类的系统 API，也不写平台判断。
//!
//! 每个平台一个子目录，对外的接口完全一致：
//!
//! | 接口 | 用途 |
//! |---|---|
//! | `ocr::{recognize, installed_languages}` | 系统自带的离线文字识别 |
//! | `capture::{monitor_at, Capturer, capture_under, cursor_state, nav_key_down}` | 显示器信息、截翻译框下面的画面、光标与翻页键状态 |
//! | `input::run` | 全局滚轮监听（只读），事件交给 `crate::input::emit` |
//! | `procs::{port_owner, exe_path, command_line, processes, age, close_windows, terminate}` | 进程与端口查询 |
//! | `a11y::{snapshot, windows_of, window_info, print_window, Watcher, last_input, foreground, place_overlay, …}` | 无障碍接口：读界面文字、跟随变化（含"刚有过输入"与前台窗口）、贴译文的覆盖层 |
//! | `launch::spawn` | 带参数启动目标应用并与本程序脱离 |
//! | `appinfo::{friendly_name, icon_rgba}` | 程序的显示名与图标 |
//! | `autostart::{status, set}` | 登录自启动 |
//! | `single_instance::{acquire, acquire_wait}` | 单实例锁 |
//! | `update::{extract_zip, run_elevated}` | 自动更新里依赖系统的步骤 |
//! | `os_locale` | 系统界面语言 |
//! | `disable_transitions` | 关掉窗口显隐动画 |
//! | `PROGRAM_EXTENSIONS` | "选择程序"对话框列出的扩展名 |
//!
//! 约定：坐标一律是物理像素、虚拟桌面坐标、左上为原点，系统用别的坐标系时在平台层内换算好。
//!
//! macOS / Linux 还没适配的能力指向 `stub`（返回"暂不支持"）。适配某一项时：在该平台目录下加同名子模块，
//! 并把它从 `mod.rs` 的占位清单里去掉，上层代码不用动。顺序见 docs/02-技术方案.md"多平台打包与发布"。

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use self::macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;

#[cfg(not(windows))]
mod stub;
