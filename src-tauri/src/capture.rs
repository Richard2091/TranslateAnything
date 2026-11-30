//! 屏幕截取的平台无关接口。所有坐标均为物理像素、虚拟桌面坐标系（左上为原点）。
//!
//! 显示器信息、截"翻译框下面"的画面、光标与翻页键状态都由各平台实现（`platform::capture`）；
//! 截到的必须是原始内容，不能把翻译框自己的译文截进去。

use image::RgbaImage;
use std::time::Instant;

/// - [`monitor_at`]`(app, x, y)`：该点所在显示器的位置与尺寸
/// - [`Capturer`]：翻译框的持续截取器，`new(on_frame)` 创建，`grab(x, y, w, h)` 取一帧（[`Shot`]）；
///   `on_frame` 在画面有新帧时调用，用来立即唤醒跟踪循环
/// - [`cursor_state`]：当前光标位置（物理像素）与鼠标左键是否按下
/// - [`nav_key_down`]：是否按着翻页类按键（PgUp/PgDn/方向上下/空格/Home/End），只查询当前状态、不记录输入
pub use crate::platform::capture::{Capturer, cursor_state, monitor_at, nav_key_down};

/// 截一次某区域内"本程序窗口之下"的画面（目前只有测试在用）
#[cfg(test)]
pub use crate::platform::capture::capture_under;

/// 测试用：让指定窗口把自己画出来（参数为平台的窗口句柄）
#[cfg(test)]
pub use crate::platform::capture::capture_window;

/// 显示器的位置与尺寸
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}


/// 截取区域下的窗口信息（按 Z 序自顶向下，坐标相对本次截图左上角）
#[derive(Debug, Clone)]
pub struct WindowLayer {
    pub rect: (i32, i32, i32, i32),
    pub app_id: String,
    pub app_name: String,
    pub title: String,
}

/// 一次截取的结果
pub struct Shot {
    pub image: RgbaImage,
    /// 图像左上角相对请求区域的偏移
    pub ox: i32,
    pub oy: i32,
    /// 画面对应的时刻（逐窗口自绘时为开始绘制时，按窗口持续截取时为系统合成该帧时）
    pub at: Instant,
    /// 框下涉及的窗口列表（用于悬浮窗按应用隔离与过滤）
    pub windows: Vec<WindowLayer>,
    /// 是否来自低延迟的按窗口持续截取（Windows 上是 WGC）
    #[cfg_attr(not(test), allow(dead_code))]
    pub wgc: bool,
}

#[cfg(test)]
pub mod tests {
    /// 让测试进程按显示器感知 DPI，与正式程序一致（不需要的平台为空操作）
    pub use crate::platform::capture::tests::dpi_aware;
}
