//! 全局滚轮监听（只读）：只接收鼠标滚轮事件，不拦截、不修改任何输入。各平台的监听实现在 `platform::input`。
//!
//! 用途：滚轮一动就立刻唤醒对应翻译框的跟踪循环（不必等空闲时的低频截屏），
//! 并把滚动量告诉前端做预测平移。键盘翻页键不走这里，由悬停循环顺带轮询，避免监听全局键盘。

use std::sync::OnceLock;
use tokio::sync::broadcast;

/// 一次滚轮事件
#[derive(Clone, Copy, Debug)]
pub struct Wheel {
    /// 事件发生时的光标位置（物理像素，虚拟桌面坐标）
    pub x: i32,
    pub y: i32,
    /// 滚轮增量：一格 = ±120；竖直滚轮向上为正
    pub delta: i32,
    pub horizontal: bool,
}

static TX: OnceLock<broadcast::Sender<Wheel>> = OnceLock::new();

fn sender() -> &'static broadcast::Sender<Wheel> {
    TX.get_or_init(|| broadcast::channel(256).0)
}

pub fn subscribe() -> broadcast::Receiver<Wheel> {
    sender().subscribe()
}

/// 平台监听收到滚轮事件后调用，分发给所有订阅者
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn emit(wheel: Wheel) {
    let _ = sender().send(wheel);
}

/// 在独立线程里启动监听（只需调用一次）
pub fn start() {
    std::thread::Builder::new()
        .name("wheel-listener".into())
        .spawn(|| {
            // 正常情况下一直阻塞在消息循环里，返回即启动失败
            if let Err(e) = crate::platform::input::run() {
                eprintln!("滚轮监听启动失败（译文仍会跟随滚动，只是起步稍慢）：{e}");
            }
        })
        .ok();
}
