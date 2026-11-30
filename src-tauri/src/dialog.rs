//! 系统对话框：选择文件夹 / 程序、在文件管理器中定位文件、用默认浏览器打开网址。
//! 走官方插件（tauri-plugin-dialog / tauri-plugin-opener），各平台通用。

use std::path::Path;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

/// 以标签为 `owner` 的窗口为父窗口（模态）、从 `initial` 文件夹开始的对话框
fn builder(app: &AppHandle, owner: &str, title: &str, initial: Option<&Path>) -> FileDialogBuilder<tauri::Wry> {
    let mut dlg = app.dialog().file().set_title(title);
    if let Some(win) = app.get_webview_window(owner) {
        dlg = dlg.set_parent(&win);
    }
    if let Some(dir) = initial.filter(|d| d.is_dir()) {
        dlg = dlg.set_directory(dir);
    }
    dlg
}

fn picked(path: Option<FilePath>) -> Result<Option<String>, String> {
    path.map(|p| p.into_path().map(|p| p.display().to_string()))
        .transpose()
        .map_err(|e| t!("err.dialog.pick_folder", e = e))
}

/// 弹出"选择文件夹"对话框。用户取消时返回 `Ok(None)`。
/// 会阻塞当前线程直到对话框关闭，请在后台线程调用。
pub fn pick_folder(app: &AppHandle, owner: &str, title: &str, initial: Option<&Path>) -> Result<Option<String>, String> {
    picked(builder(app, owner, title, initial).blocking_pick_folder())
}

/// 弹出"选择程序"对话框，只列出当前系统的程序文件；`initial` 是初始所在的文件夹。用法同 [`pick_folder`]
pub fn pick_exe(app: &AppHandle, owner: &str, title: &str, initial: Option<&Path>) -> Result<Option<String>, String> {
    let mut dlg = builder(app, owner, title, initial);
    let exts = crate::platform::PROGRAM_EXTENSIONS;
    if !exts.is_empty() {
        dlg = dlg.add_filter(t!("dialog.exe_filter"), exts);
    }
    picked(dlg.blocking_pick_file())
}

/// 在文件管理器中打开文件所在文件夹并选中它；文件不存在时打开其所在文件夹
pub fn reveal(path: &Path) -> Result<(), String> {
    let done = if path.exists() {
        tauri_plugin_opener::reveal_item_in_dir(path)
    } else {
        let dir = path.parent().filter(|d| d.is_dir()).ok_or_else(|| t!("err.dialog.not_found"))?;
        tauri_plugin_opener::open_path(dir, None::<&str>)
    };
    done.map_err(|e| t!("err.dialog.explorer", e = e))
}

/// 用默认浏览器打开网址
pub fn open_url(url: &str) -> Result<(), String> {
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| t!("err.dialog.explorer", e = e))
}
