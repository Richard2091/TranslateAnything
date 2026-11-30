//! Windows 上启动目标应用：参数原样传递，并与本程序脱离。

use std::os::windows::process::CommandExt;
use std::path::Path;

/// 启动程序。`args` 是整段参数（原样交给目标程序，不再转义）；
/// `webview2_port` 有值时通过环境变量让它的 WebView2 浏览器进程开调试端口
pub fn spawn(exe: &Path, args: &str, webview2_port: Option<u16>) -> std::io::Result<()> {
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const WEBVIEW2_ARGS: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
    let mut cmd = std::process::Command::new(exe);
    if let Some(port) = webview2_port {
        // 保留用户自己设过的附加参数
        let old = std::env::var(WEBVIEW2_ARGS).unwrap_or_default();
        cmd.env(WEBVIEW2_ARGS, format!("{old} --remote-debugging-port={port}").trim());
    }
    cmd.raw_arg(args)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}
