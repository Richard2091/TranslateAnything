//! 当前用户的登录自启动。状态直接从系统读取，各平台的读写实现在 `platform::autostart`。

use serde::Serialize;
use std::io;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
// 还没适配自启动的平台用不到全部状态
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Status {
    Disabled,
    Enabled,
    /// 被系统的启动项管理停用
    Blocked,
    /// 已有启动项，但指向别的路径或参数
    Stale,
    Portable,
}

/// 便携标记存在时禁止操作启动项，即使数据目录已因只读而回退。
fn installed_exe() -> io::Result<Option<PathBuf>> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or(io::ErrorKind::InvalidData)?;
    Ok((!crate::config::has_portable_marker(dir)?).then_some(exe))
}

/// 查询当前程序的自启动状态。
pub fn status() -> io::Result<Status> {
    let Some(exe) = installed_exe()? else {
        return Ok(Status::Portable);
    };
    crate::platform::autostart::status(&exe)
}

/// 修改当前用户的自启动状态。
pub fn set(enabled: bool) -> io::Result<Status> {
    let Some(exe) = installed_exe()? else {
        return Ok(Status::Portable);
    };
    crate::platform::autostart::set(&exe, enabled)
}
