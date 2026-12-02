//! Linux 实现。还没适配的能力先指向占位（`stub`）；适配一项，就在本目录加同名子模块并从下面的清单里去掉。
//!
//! 顺序与各项用什么系统接口见 docs/02-技术方案.md"多平台打包与发布"：先 `procs` / `launch`（沉浸模式），
//! 再 `capture` / `ocr` / `input`（悬浮窗，先只做 X11）。

pub use super::stub::{
    PROGRAM_EXTENSIONS, a11y, appinfo, autostart, capture, disable_transitions, input, launch, ocr, os_locale, procs,
    single_instance, update,
};
