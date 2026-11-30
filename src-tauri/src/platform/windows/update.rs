//! 自动更新里依赖 Windows 的两步：解压便携版 zip、以管理员身份启动安装程序。

use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;

/// 把 zip 解压到 `dir`。用系统自带的 tar（Windows 10 1803 起自带，支持 zip），不为此引入压缩库
pub fn extract_zip(zip: &Path, dir: &Path) -> io::Result<()> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let tar = std::env::var_os("SystemRoot")
        .map(|r| std::path::PathBuf::from(r).join("System32").join("tar.exe"))
        .unwrap_or_else(|| "tar.exe".into());
    let out = std::process::Command::new(tar)
        .arg("-xf")
        .arg(zip)
        .arg("-C")
        .arg(dir)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

/// 以管理员身份启动程序（由系统弹出授权提示）
pub fn run_elevated(path: &Path, args: &[&str]) -> io::Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    let file = HSTRING::from(path.as_os_str());
    let params = HSTRING::from(args.join(" "));
    // 返回值大于 32 表示成功
    let r = unsafe { ShellExecuteW(None, w!("runas"), &file, &params, None, SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
