//! OCR 的平台无关接口。各平台用系统自带的离线识别（Windows 为 `Windows.Media.Ocr`），实现在 `platform::ocr`。
//!
//! 调用会阻塞当前线程，请在 `spawn_blocking` 中使用。

/// - [`recognize`]`(image, lang_pref, target_lang)`：识别图像中的文字（含位置）。
///   `lang_pref` 为 `auto` 或空时自动挑选，否则是语言标签（如 `en-US`）；
///   `target_lang` 是翻译目标语言，自动模式下优先选一个与之不同的识别语言
/// - [`installed_languages`]：系统可用的识别语言，（语言标签，显示名）
pub use crate::platform::ocr::{installed_languages, recognize};

/// 一个识别出的单词，坐标为原图物理像素
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 一行文字
#[derive(Debug, Clone)]
pub struct Line {
    pub words: Vec<Word>,
}

#[derive(Debug, Clone)]
pub struct OcrOutput {
    pub lines: Vec<Line>,
    /// 识别语言是否为中日文（拼接单词时不加空格）
    pub cjk: bool,
}
