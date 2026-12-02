//! 沉浸模式的贴译文通道：通过系统无障碍接口（Windows 上是 UI Automation）读出原生程序界面上的文字和位置，
//! 在原位置贴一层译文。不注入、不改目标程序；普通文字控件只读，所以译文是"贴"上去的。
//!
//! 每个应用一个守护任务（[`supervise`]）：
//! - 找出该程序的进程和它的可见窗口，每个窗口配一个透明、鼠标穿透、不抢焦点的覆盖层（`paste.html`），
//!   在 Z 序上紧贴目标窗口之上：别的窗口盖住目标时，也一并盖住译文。
//! - 订阅系统事件（窗口移动、显隐、界面文字和结构变化），只在有变化时重新读取，连续的事件合并成一轮；
//!   空闲时不轮询无障碍树。有些程序换页时不发事件（如 Sciter 界面），所以用户点击、按键之后
//!   还会截图和上次读取时的画面比一比（[`diff`]），换了内容就重读。
//! - 读到的元素先由 [`pick`] 挑出界面文字，再由 [`ink`] 在窗口画面里找到文字实际所在的位置、字号和颜色，
//!   交给统一的过滤、术语表、译文库、引擎链翻译。
//!
//! 坐标一律是物理像素；覆盖层与目标窗口的外框（含系统留的透明缩放边）重合，版面坐标相对外框左上角。

mod diff;
mod ink;
mod pick;

use super::{ImmersiveState, PageInfo, SharedStatus, State, notify};
use crate::config::{self, ImmersiveTarget, PortableWebview};
use crate::layout::Block;
use crate::platform::a11y as sys;
use crate::translate;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::{broadcast, mpsc, watch};

/// 贴译文通道是否开放。效果还不理想，暂不对用户开放（2026-12-02 用户决定，代码保留在主分支）：
/// 发布版不启用、设置界面不出现；开发版（debug 构建）或设了环境变量 `TA_EXPERIMENTAL_A11Y=1` 时才启用
pub fn available() -> bool {
    cfg!(debug_assertions) || std::env::var("TA_EXPERIMENTAL_A11Y").is_ok_and(|v| v == "1")
}

// ───────────────────────── 平台层交换的数据 ─────────────────────────

/// 矩形（物理像素）
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct IRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl IRect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    /// 与另一矩形的交集；不相交时宽或高为 0
    pub fn intersect(&self, o: &IRect) -> IRect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        IRect { x, y, w: (self.right().min(o.right()) - x).max(0), h: (self.bottom().min(o.bottom()) - y).max(0) }
    }
    pub fn area(&self) -> i64 {
        self.w.max(0) as i64 * self.h.max(0) as i64
    }
    pub fn offset(&self, dx: i32, dy: i32) -> IRect {
        IRect { x: self.x + dx, y: self.y + dy, ..*self }
    }
}

/// 元素类型（各平台的控件类型折算成这几种）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Text,
    Button,
    MenuItem,
    TabItem,
    CheckBox,
    RadioButton,
    ListItem,
    TreeItem,
    HeaderItem,
    Hyperlink,
    SplitButton,
    StatusBar,
    ToolTip,
    /// 输入框、文档、下拉框：里面是用户数据，整棵子树都不碰
    Edit,
    Document,
    ComboBox,
    /// 表格的数据行
    DataItem,
    ScrollBar,
    TitleBar,
    Other,
}

/// 无障碍树里的一个元素。平台层按深度优先顺序给出，父元素总在子元素之前
#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub role: Role,
    /// 屏幕坐标
    pub rect: IRect,
    /// 被滚出可见区域、折叠等
    pub offscreen: bool,
    /// 父元素在列表里的下标（根为 None）
    pub parent: Option<usize>,
}

/// 目标程序的一个顶层窗口
#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    pub handle: isize,
    /// 窗口外框（屏幕坐标），与 `print_window` 截图的范围一致
    pub rect: IRect,
    pub title: String,
    /// 能看到：可见、没最小化、没被系统藏起来（如在别的虚拟桌面）
    pub shown: bool,
    /// 置顶窗口（弹出菜单也是），覆盖层要跟着置顶
    pub topmost: bool,
    /// 弹出菜单之类的临时窗口（不列进状态里的窗口列表）
    pub popup: bool,
    /// 窗口所在显示器的缩放比（1.0 = 96 DPI）
    pub scale: f32,
}

/// 系统事件的种类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// 窗口里的文字、结构、状态变了
    Content,
    /// 窗口本身移动或改变大小
    Geometry,
    /// 用户开始 / 结束拖动或缩放窗口
    MoveStart,
    MoveEnd,
    /// 窗口出现、消失、最小化、还原，弹出菜单等：要重新列窗口
    Windows,
    /// 前台窗口变了：覆盖层的 Z 序可能要调整
    Foreground,
}

#[derive(Debug, Clone, Copy)]
pub struct Event {
    /// 事件所在的顶层窗口；0 表示不确定
    pub window: isize,
    pub kind: EventKind,
}

// ───────────────────────── 覆盖层 ─────────────────────────

/// 推给覆盖层页面的版面
#[derive(Debug, Clone, Serialize, PartialEq)]
struct PastePayload {
    visible: bool,
    blocks: Vec<PasteBlock>,
}

#[derive(Debug, Clone, Serialize)]
struct PasteBlock {
    #[serde(flatten)]
    block: Block,
    text: String,
    /// 译文放不下时可以向左右、上下扩展到的范围（物理像素，相对窗口外框）
    room_x: f32,
    room_w: f32,
    room_y: f32,
    room_h: f32,
}

impl PartialEq for PasteBlock {
    fn eq(&self, o: &Self) -> bool {
        self.text == o.text
            && self.block.source == o.block.source
            && (self.block.x, self.block.y, self.block.w, self.block.h) == (o.block.x, o.block.y, o.block.w, o.block.h)
            && (self.block.bg == o.block.bg && self.block.fg == o.block.fg)
            && (self.room_x, self.room_w, self.room_y, self.room_h) == (o.room_x, o.room_w, o.room_y, o.room_h)
    }
}

/// 各覆盖层最近一次的版面：页面加载完成后用 `paste_ready` 取，避免错过加载前发出的事件
#[derive(Default)]
pub struct PasteState {
    last: Mutex<HashMap<String, serde_json::Value>>,
    seq: AtomicU32,
    /// 空闲的覆盖层（各应用共用，最多 `SPARE` 个）：弹出菜单出现时不用现建
    pool: Mutex<Vec<Overlay>>,
    /// 正在运行的贴译文守护任务数；都停了就把空闲的覆盖层也撤掉
    runners: std::sync::atomic::AtomicUsize,
}

/// 取一个空闲的覆盖层
fn pool_take(app: &AppHandle) -> Option<Overlay> {
    let state = app.state::<PasteState>();
    let mut pool = state.pool.lock().unwrap();
    while let Some(o) = pool.pop() {
        if o.alive(app) {
            return Some(o);
        }
    }
    None
}

/// 收回一个覆盖层：空闲的够了就销毁
fn pool_put(app: &AppHandle, o: Overlay) {
    let state = app.state::<PasteState>();
    let mut pool = state.pool.lock().unwrap();
    if pool.len() < SPARE && o.alive(app) {
        pool.push(o);
    } else {
        drop(pool);
        o.destroy(app);
    }
}

/// 覆盖层页面加载完成：取回最近一次的版面
#[tauri::command]
pub fn paste_ready(window: tauri::WebviewWindow, state: tauri::State<'_, PasteState>) -> Option<serde_json::Value> {
    state.last.lock().unwrap().get(window.label()).cloned()
}

struct Overlay {
    label: String,
    handle: isize,
}

impl Overlay {
    fn create(app: &AppHandle) -> Result<Overlay, String> {
        let n = app.state::<PasteState>().seq.fetch_add(1, Ordering::Relaxed) + 1;
        let label = format!("paste-{n}");
        let win = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("paste.html".into()))
            .portable_data()
            .title(t!("app.name"))
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(false)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .resizable(false)
            .visible(false)
            .build()
            .map_err(|e| e.to_string())?;
        crate::commands::disable_transitions(&win);
        let _ = win.set_ignore_cursor_events(true);
        let Some(handle) = sys::overlay_handle(&win) else {
            let _ = win.destroy();
            return Err(t!("err.platform.unsupported"));
        };
        sys::prepare_overlay(handle);
        Ok(Overlay { label, handle })
    }

    fn send(&self, app: &AppHandle, payload: &PastePayload) {
        let value = serde_json::to_value(payload).unwrap_or_default();
        app.state::<PasteState>().last.lock().unwrap().insert(self.label.clone(), value.clone());
        let _ = app.emit_to(self.label.as_str(), "paste", value);
    }

    fn alive(&self, app: &AppHandle) -> bool {
        app.get_webview_window(&self.label).is_some()
    }

    fn destroy(self, app: &AppHandle) {
        app.state::<PasteState>().last.lock().unwrap().remove(&self.label);
        if let Some(w) = app.get_webview_window(&self.label) {
            let _ = w.destroy();
        }
    }
}

// ───────────────────────── 守护任务 ─────────────────────────

/// 多久检查一次进程和窗口列表（事件之外的兜底）
const RESCAN: Duration = Duration::from_secs(2);
/// 界面变化后等这么久再读，连续变化时合并
const CONTENT_DELAY: Duration = Duration::from_millis(90);
/// 持续变化时最多推迟这么久就读一次
const CONTENT_MAX_DELAY: Duration = Duration::from_millis(300);
/// 新窗口出现后等它画完（弹出菜单有淡入动画）
const NEW_WINDOW_DELAY: Duration = Duration::from_millis(120);
/// 窗口改变大小后等这么久再读
const RESIZE_SETTLE: Duration = Duration::from_millis(150);
/// 窗口列表变化后合并这么久再重列
const RESCAN_DELAY: Duration = Duration::from_millis(40);
/// 鼠标与输入检测：悬停时按钮底色会变，译文色块要跟着重新取色；点击、按键后界面可能换了内容
const HOVER_TICK: Duration = Duration::from_millis(120);
const HOVER_DELAY: Duration = Duration::from_millis(90);
/// 点击、按键后等这么久核对画面，再过一阵复查一次（点了之后才异步加载出来的内容）
const INPUT_SETTLE: Duration = Duration::from_millis(200);
const INPUT_FOLLOWUP: Duration = Duration::from_millis(1000);
/// 读取失败后的重试：间隔逐次加长，最多几次
const RETRY_READ: Duration = Duration::from_millis(400);
const MAX_RETRIES: u32 = 4;
/// 每批最多翻译的条数、翻译失败后多久重试、内存缓存上限、备用覆盖层个数
const BATCH_MAX: usize = 200;
const RETRY_AFTER: Duration = Duration::from_secs(3);
const CACHE_LIMIT: usize = 6000;
const SPARE: usize = 1;

/// 要做的读取，后者包含前者。只核对和重新取色时，画面跟上次读树时比换了内容，也会升级成重读
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Need {
    None,
    /// 只截图核对画面有没有换内容
    Check,
    /// 重新截图取色（悬停底色变了），沿用读到的文字
    Repaint,
    /// 连同无障碍树一起重读
    Full,
}

struct Win {
    info: WindowInfo,
    overlay: Option<Overlay>,
    /// 最近一次读到的界面文字（重新取色时沿用）
    cands: Option<Arc<Vec<pick::Cand>>>,
    /// 最近一次排好的版面（坐标相对 `origin` 的左上角）
    placed: Vec<ink::Placed>,
    /// 排版时窗口的外框；尺寸与当前不同时版面作废
    origin: IRect,
    /// 上次读无障碍树时的画面指纹，以及当时鼠标悬停的控件（比较画面时不算它的悬停底色）
    base: Option<Arc<diff::Print>>,
    base_hover: Option<IRect>,
    /// 点击、按键后的复查时刻
    followup: Option<Instant>,
    need: Need,
    due: Option<Instant>,
    /// 这一轮第一次收到变化的时刻（合并事件时用来封顶）
    first: Option<Instant>,
    busy: bool,
    moving: bool,
    /// 鼠标当前停在哪个元素上
    hover: Option<usize>,
    /// 连续读取失败的次数
    failures: u32,
    /// 上次采用的版面里大部分文字都在画面上找到了；以及之后连续"读到的文字大半对不上画面"的次数
    fit: bool,
    misfits: u32,
    sent: Option<PastePayload>,
}

impl Win {
    fn new(info: WindowInfo) -> Self {
        Self {
            info,
            overlay: None,
            cands: None,
            placed: Vec::new(),
            origin: IRect::default(),
            base: None,
            base_hover: None,
            followup: None,
            need: Need::Full,
            due: Some(Instant::now()),
            first: None,
            busy: false,
            moving: false,
            hover: None,
            failures: 0,
            fit: false,
            misfits: 0,
            sent: None,
        }
    }

    /// 安排一次读取：连续的事件往后推，但从这一轮第一次变化算起最多推迟 `CONTENT_MAX_DELAY`
    fn schedule(&mut self, need: Need, delay: Duration) {
        let now = Instant::now();
        self.need = self.need.max(need);
        let first = *self.first.get_or_insert(now);
        self.due = Some((now + delay).min(first + CONTENT_MAX_DELAY.max(delay)));
    }

    /// 版面还对得上当前窗口（尺寸没变）
    fn layout_valid(&self) -> bool {
        self.origin.w == self.info.rect.w && self.origin.h == self.info.rect.h && !self.placed.is_empty()
    }

    /// 屏幕坐标 (x, y) 落在哪个已排好的元素上
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if !self.info.rect.contains(x, y) || !self.layout_valid() {
            return None;
        }
        let (rx, ry) = (x - self.info.rect.x, y - self.info.rect.y);
        self.placed.iter().position(|p| p.elem.contains(rx, ry))
    }

    /// 交给读取任务的：沿用的文字、比较画面用的基准，以及比较时不算的悬停范围
    fn prev(&self) -> Prev {
        let hover = self.hover.and_then(|i| self.placed.get(i)).map(|p| p.elem);
        Prev {
            cands: self.cands.clone(),
            base: self.base.clone(),
            blocks: self
                .placed
                .iter()
                .map(|p| IRect { x: p.block.x as i32, y: p.block.y as i32, w: p.block.w.ceil() as i32, h: p.block.h.ceil() as i32 })
                .collect(),
            ignore: hover.into_iter().chain(self.base_hover).collect(),
        }
    }
}

/// 上次读取留下的：沿用的文字、当时的画面指纹、原来贴译文的位置，以及比较画面时不算的范围
#[derive(Default)]
struct Prev {
    cands: Option<Arc<Vec<pick::Cand>>>,
    base: Option<Arc<diff::Print>>,
    blocks: Vec<IRect>,
    ignore: Vec<IRect>,
}

/// 翻译相关的共享状态
#[derive(Default)]
struct Shared {
    /// 原文 → 译文；None 表示保留原文（过滤、术语表或引擎原样返回）
    cache: HashMap<String, Option<String>>,
    in_flight: bool,
    failed_at: Option<Instant>,
}

/// 一次读取的版面：界面文字、排好的块、当时的窗口外框；重读了无障碍树时还有当时的画面指纹
struct Layout {
    cands: Arc<Vec<pick::Cand>>,
    placed: Vec<ink::Placed>,
    origin: IRect,
    print: Option<Arc<diff::Print>>,
}

/// 读到的文字大部分都在画面上找到了位置
fn fits(l: &Layout) -> bool {
    l.placed.len() * 2 >= l.cands.len()
}

/// 一次读取的结果；`Ok(None)` 表示只核对、画面没换内容，版面照旧
struct Analysis {
    handle: isize,
    result: Result<Option<Layout>, String>,
}

/// 读取一个窗口：无障碍树（可沿用上次的）+ 截图 → 版面。会调系统接口，放在阻塞线程里跑。
/// 文字的位置按相对窗口外框存，窗口移动后重新取色时仍可沿用。
/// 只核对、只取色时先截图跟上次读树时的画面比，换了内容（程序换页却没发事件）就升级成重读
fn analyze(handle: isize, need: Need, prev: Prev) -> Result<Option<Layout>, String> {
    let mut need = need;
    let mut shot = None;
    if need < Need::Full {
        match (&prev.cands, &prev.base) {
            (Some(_), Some(base)) => {
                let (image, origin) = sys::print_window(handle)?;
                let print = diff::Print::of(&image);
                if diff::content_changed(base, &print, &prev.blocks, &prev.ignore) {
                    // 换了内容：重读树，截图也在读完树之后重截，两边对得上
                    need = Need::Full;
                } else if need == Need::Check {
                    return Ok(None);
                } else {
                    shot = Some((image, origin));
                }
            }
            _ => need = Need::Full,
        }
    }
    let t = Instant::now();
    let cands = match prev.cands {
        Some(c) if need == Need::Repaint => c,
        _ => {
            let info = sys::window_info(handle).ok_or_else(|| t!("err.a11y.window_gone"))?;
            let nodes = sys::snapshot(handle)?;
            Arc::new(pick::candidates(&nodes, info.rect, info.scale))
        }
    };
    let tree = t.elapsed();
    let t = Instant::now();
    let (image, origin) = match shot {
        Some(s) => s,
        None => sys::print_window(handle)?,
    };
    let print = (need == Need::Full).then(|| Arc::new(diff::Print::of(&image)));
    let shot = t.elapsed();
    let t = Instant::now();
    let placed: Vec<ink::Placed> = cands.iter().filter_map(|c| ink::place(&image, c.rect, c.role, &c.text)).collect();
    tlog!(
        "贴译文 {}×{}：{} {} · 截图 {} · 定位 {}（{} 条 → {} 块）",
        origin.w,
        origin.h,
        if need == Need::Repaint { "沿用文字" } else { "读取文字" },
        crate::timing::secs(tree),
        crate::timing::secs(shot),
        crate::timing::secs(t.elapsed()),
        cands.len(),
        placed.len()
    );
    Ok(Some(Layout { cands, placed, origin, print }))
}

/// 一个应用的守护任务：直到停用、删除或退出
pub async fn supervise(
    app: AppHandle,
    t: ImmersiveTarget,
    mut show: watch::Receiver<bool>,
    mut stop: watch::Receiver<bool>,
    status: SharedStatus,
) {
    let exe = PathBuf::from(t.exe.trim());
    let app_id = super::session::target_app_id(&t);
    let mut showing = *show.borrow();
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<Event>();
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Analysis>();
    let translated = Arc::new(tokio::sync::Notify::new());
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut patch_rx = app.state::<ImmersiveState>().patch.subscribe();
    let mut watcher: Option<(Vec<u32>, sys::Watcher)> = None;
    let mut wins: HashMap<isize, Win> = HashMap::new();
    app.state::<PasteState>().runners.fetch_add(1, Ordering::SeqCst);
    let mut rescan_at: Option<Instant> = Some(Instant::now());
    let mut last_rescan = Instant::now() - RESCAN;
    let mut cursor: Option<(i32, i32)> = None;
    let mut button_down = false;
    let mut last_input = sys::last_input();
    let mut hover_tick = tokio::time::interval(HOVER_TICK);
    hover_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut announced = false;
    let mut translation_task: Option<tauri::async_runtime::JoinHandle<()>> = None;
    // 覆盖层坏了（平台不支持等）时不再反复创建
    let mut overlay_error: Option<String> = None;

    loop {
        let now = Instant::now();
        let next_due = wins
            .values()
            .filter(|w| !w.busy && w.need != Need::None && w.info.shown && !w.moving)
            .filter_map(|w| w.due)
            .chain(wins.values().filter_map(|w| w.followup))
            .chain(rescan_at)
            .chain(std::iter::once(last_rescan + RESCAN))
            .min()
            .unwrap_or(now + RESCAN);
        // 有窗口在显示就要看鼠标和输入：没有译文的页面点进别的页面后也得发现
        let watching = showing && wins.values().any(|w| w.info.shown);
        let mut push = false;
        tokio::select! {
            biased;
            _ = stop.changed() => break,
            r = show.changed() => {
                if r.is_err() {
                    break; // 运行器已被释放：与收到停止信号同样处理
                }
                showing = *show.borrow_and_update();
                push = true;
            }
            ev = ev_rx.recv() => {
                let Some(ev) = ev else { continue };
                for ev in std::iter::once(ev).chain(std::iter::from_fn(|| ev_rx.try_recv().ok())) {
                    push |= on_event(&mut wins, ev, &mut rescan_at);
                }
            }
            done = done_rx.recv() => {
                let Some(done) = done else { continue };
                if let Some(w) = wins.get_mut(&done.handle) {
                    w.busy = false;
                    match done.result {
                        Ok(None) => {}
                        // 重读了树，可上次大部分文字都能在画面上找到、这次大半找不到：画面换了而无障碍树
                        // 还是旧的（Sciter 等界面的树比画面慢一拍）。这批不贴，过一会儿再读
                        Ok(Some(l)) if l.print.is_some() && w.fit && !fits(&l) && w.misfits < MAX_RETRIES => {
                            w.misfits += 1;
                            w.cands = None;
                            w.placed.clear();
                            w.base = None;
                            w.schedule(Need::Full, RETRY_READ);
                        }
                        Ok(Some(l)) => {
                            if l.print.is_some() {
                                w.fit = fits(&l);
                                w.misfits = 0;
                            }
                            w.cands = Some(l.cands);
                            w.placed = l.placed;
                            w.origin = l.origin;
                            w.failures = 0;
                            // 版面换了：悬停的元素按新版面重算
                            w.hover = cursor.and_then(|(x, y)| w.hit(x, y));
                            if let Some(print) = l.print {
                                w.base = Some(print);
                                w.base_hover = w.hover.and_then(|i| w.placed.get(i)).map(|p| p.elem);
                            }
                        }
                        Err(e) => {
                            // WPF 等第一次被读取时才建无障碍对象，头一次可能失败：稍后重试几次
                            w.failures += 1;
                            if w.failures <= MAX_RETRIES {
                                w.schedule(Need::Full, RETRY_READ * w.failures);
                            } else {
                                eprintln!("贴译文：读取窗口「{}」失败：{e}", w.info.title);
                            }
                            rescan_at = Some(Instant::now() + RESCAN_DELAY);
                        }
                    }
                    push = true;
                }
            }
            _ = translated.notified() => push = true,
            msg = patch_rx.recv() => {
                match msg {
                    // 术语表、译文库改了：清掉本地缓存重新查（译文库已更新，基本都能直接命中）
                    Ok(p) if p.app.is_empty() || p.app == app_id => shared.lock().unwrap().cache.clear(),
                    Err(broadcast::error::RecvError::Lagged(_)) => shared.lock().unwrap().cache.clear(),
                    Err(broadcast::error::RecvError::Closed) => break,
                    Ok(_) => {}
                }
                push = true;
            }
            _ = tokio::time::sleep_until(next_due.into()) => {}
            _ = hover_tick.tick(), if watching => {
                let state = crate::capture::cursor_state();
                let mut moved = false;
                if let Some((x, y, _)) = state
                    && cursor != Some((x, y))
                {
                    moved = true;
                    cursor = Some((x, y));
                    on_hover(&mut wins, x, y);
                }
                // 点击（左键松开）、按键、滚轮之后核对画面。光标在动时的输入多半只是移动，不算
                let down = state.is_some_and(|s| s.2);
                let released = button_down && !down;
                button_down = down;
                let input = sys::last_input();
                let typed = input != last_input && !moved;
                last_input = input;
                if released || typed {
                    on_input(&mut wins, cursor, sys::foreground());
                }
            }
        }

        // 进程和窗口列表
        let now = Instant::now();
        if rescan_at.is_some_and(|at| at <= now) || last_rescan + RESCAN <= now {
            rescan_at = None;
            last_rescan = now;
            let exe = exe.clone();
            let found = tauri::async_runtime::spawn_blocking(move || find_windows(&exe)).await.unwrap_or(Found::Error(String::new()));
            apply_found(&app, &t, found, &mut wins, &mut watcher, &ev_tx, &status, &mut announced);
            // 顺带校正覆盖层的位置和 Z 序，并把状态变化通知出去
            push = true;
        }

        // 到期的读取
        let now = Instant::now();
        for w in wins.values_mut() {
            if w.followup.is_some_and(|f| f <= now) {
                w.followup = None;
                w.schedule(Need::Check, Duration::ZERO);
            }
            if w.busy || w.need == Need::None || !w.info.shown || w.moving || w.due.is_some_and(|d| d > now) {
                continue;
            }
            let (handle, need, prev) = (w.info.handle, w.need, w.prev());
            w.busy = true;
            w.need = Need::None;
            w.due = None;
            w.first = None;
            let done_tx = done_tx.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let result = analyze(handle, need, prev);
                let _ = done_tx.send(Analysis { handle, result });
            });
        }

        // 新出现的文字：批量翻译（同一时间只有一个请求在途）
        request_translations(&t, &app_id, &wins, &shared, &translated, &status, &mut translation_task);

        if push {
            push_all(&app, &mut wins, showing, &shared, &mut overlay_error);
            update_pages(&status, &wins);
            notify(&app);
        }
    }

    // 停用：撤掉所有覆盖层
    if let Some(task) = translation_task {
        task.abort();
    }
    drop(watcher);
    for (_, w) in wins.drain() {
        if let Some(o) = w.overlay {
            o.destroy(&app);
        }
    }
    let state = app.state::<PasteState>();
    if state.runners.fetch_sub(1, Ordering::SeqCst) == 1 {
        let spare: Vec<Overlay> = state.pool.lock().unwrap().drain(..).collect();
        for o in spare {
            o.destroy(&app);
        }
    }
    status.lock().unwrap().pages.clear();
    notify(&app);
    if announced {
        println!("沉浸模式：已撤下「{}」的译文", t.name);
    }
}

/// 处理一个系统事件；返回是否需要重新推送版面
fn on_event(wins: &mut HashMap<isize, Win>, ev: Event, rescan_at: &mut Option<Instant>) -> bool {
    let soon = |at: &mut Option<Instant>, d: Duration| {
        let t = Instant::now() + d;
        *at = Some(at.map_or(t, |a| a.min(t)));
    };
    match ev.kind {
        EventKind::Windows => {
            soon(rescan_at, RESCAN_DELAY);
            false
        }
        EventKind::Foreground => {
            // 目标窗口被激活时会盖到覆盖层上面：推送时重新贴到它正上方；也可能出现了新窗口。
            // 它在后台时内容可能变了而没发事件：核对一下画面
            soon(rescan_at, RESCAN_DELAY);
            if let Some(w) = wins.get_mut(&ev.window) {
                w.schedule(Need::Check, CONTENT_DELAY);
            }
            true
        }
        EventKind::MoveStart => {
            if let Some(w) = wins.get_mut(&ev.window) {
                w.moving = true;
                return true;
            }
            false
        }
        EventKind::MoveEnd | EventKind::Geometry => {
            let Some(w) = wins.get_mut(&ev.window) else { return false };
            if ev.kind == EventKind::MoveEnd {
                w.moving = false;
            }
            if let Some(info) = sys::window_info(ev.window) {
                let resized = info.rect.w != w.info.rect.w || info.rect.h != w.info.rect.h;
                let changed = info != w.info;
                w.info = info;
                if resized {
                    w.schedule(Need::Full, RESIZE_SETTLE);
                }
                if changed || ev.kind == EventKind::MoveEnd {
                    return true;
                }
            } else {
                soon(rescan_at, RESCAN_DELAY);
            }
            false
        }
        EventKind::Content => {
            if let Some(w) = wins.get_mut(&ev.window) {
                w.schedule(Need::Full, CONTENT_DELAY);
            }
            false
        }
    }
}

/// 鼠标移到另一个元素上：按钮等的悬停底色会变，过一会儿重新截图取色
fn on_hover(wins: &mut HashMap<isize, Win>, x: i32, y: i32) {
    for w in wins.values_mut() {
        if !w.info.shown || !w.layout_valid() {
            continue;
        }
        let hit = w.hit(x, y);
        if hit != w.hover {
            w.hover = hit;
            w.schedule(Need::Repaint, HOVER_DELAY);
            // 边移动边点击时分不出点击：鼠标停下一阵后再核对一次画面
            w.followup = Some(Instant::now() + INPUT_FOLLOWUP);
        }
    }
}

/// 用户点击、按键、滚动之后：界面可能换了内容而程序不发事件（换页），过一会儿核对画面，
/// 再过一阵复查一次（点了之后才异步加载出来的内容）。只管光标所在或前台的窗口
fn on_input(wins: &mut HashMap<isize, Win>, cursor: Option<(i32, i32)>, foreground: isize) {
    let now = Instant::now();
    for w in wins.values_mut() {
        let under = cursor.is_some_and(|(x, y)| w.info.rect.contains(x, y));
        if w.info.shown && (under || w.info.handle == foreground) {
            w.schedule(Need::Check, INPUT_SETTLE);
            w.followup = Some(now + INPUT_FOLLOWUP);
        }
    }
}

/// 按程序路径找到的进程与窗口
enum Found {
    NotRunning,
    /// 进程以更高权限运行，读不到
    Elevated,
    Windows { pids: Vec<u32>, windows: Vec<WindowInfo> },
    Error(String),
}

fn find_windows(exe: &std::path::Path) -> Found {
    let pids = super::procs::pids_of(exe);
    if pids.is_empty() {
        return Found::NotRunning;
    }
    if pids.iter().all(|&p| sys::inaccessible(p)) {
        return Found::Elevated;
    }
    match sys::windows_of(&pids) {
        Ok((windows, extra)) => {
            let mut all = pids;
            all.extend(extra);
            all.sort_unstable();
            all.dedup();
            Found::Windows { pids: all, windows }
        }
        Err(e) => Found::Error(e),
    }
}

/// 按最新的进程、窗口列表更新状态；返回是否需要重新推送
#[allow(clippy::too_many_arguments)]
fn apply_found(
    app: &AppHandle,
    t: &ImmersiveTarget,
    found: Found,
    wins: &mut HashMap<isize, Win>,

    watcher: &mut Option<(Vec<u32>, sys::Watcher)>,
    ev_tx: &mpsc::UnboundedSender<Event>,
    status: &SharedStatus,
    announced: &mut bool,
) -> bool {
    let (state, message, list) = match found {
        Found::NotRunning => (State::NotRunning, t!("status.not_running"), None),
        Found::Elevated => (State::Unavailable, t!("status.a11y_elevated"), None),
        Found::Error(e) => (State::Unavailable, t!("status.a11y_failed", e = e), None),
        Found::Windows { pids, windows } => {
            // 进程变了（重启、新开了子进程）：重新订阅事件
            if watcher.as_ref().is_none_or(|(p, _)| *p != pids) {
                *watcher = None;
                let tx = ev_tx.clone();
                match sys::Watcher::start(pids.clone(), Arc::new(move |e| {
                    let _ = tx.send(e);
                })) {
                    Ok(w) => *watcher = Some((pids, w)),
                    Err(e) => eprintln!("贴译文：订阅「{}」的界面事件失败：{e}", t.name),
                }
            }
            let n = windows.iter().filter(|w| w.shown && !w.popup).count();
            let msg = if n == 0 { t!("status.a11y_no_window") } else { t!("status.a11y_attached", n = n) };
            (State::Attached, msg, Some(windows))
        }
    };
    {
        let mut s = status.lock().unwrap();
        s.state = state;
        s.message = message;
    }
    let mut push = false;
    match list {
        None => {
            *watcher = None;
            for (_, w) in wins.drain() {
                release(app, w);
                push = true;
            }
            if *announced {
                *announced = false;
                println!("沉浸模式：「{}」已退出", t.name);
            }
        }
        Some(list) => {
            if !*announced {
                *announced = true;
                println!("沉浸模式：开始给「{}」贴译文", t.name);
            }
            let alive: HashSet<isize> = list.iter().map(|w| w.handle).collect();
            let gone: Vec<isize> = wins.keys().filter(|h| !alive.contains(h)).copied().collect();
            for h in gone {
                if let Some(w) = wins.remove(&h) {
                    release(app, w);
                    push = true;
                }
            }
            for info in list {
                match wins.get_mut(&info.handle) {
                    Some(w) => {
                        if w.info != info {
                            let resized = info.rect.w != w.info.rect.w || info.rect.h != w.info.rect.h;
                            let reshown = info.shown && !w.info.shown;
                            w.info = info;
                            w.sent = None;
                            if resized || reshown {
                                w.schedule(Need::Full, if reshown { NEW_WINDOW_DELAY } else { RESIZE_SETTLE });
                            }
                            push = true;
                        }
                    }
                    None => {
                        let mut w = Win::new(info);
                        w.due = None;
                        w.schedule(Need::Full, NEW_WINDOW_DELAY);
                        wins.insert(w.info.handle, w);
                        push = true;
                    }
                }
            }
        }
    }
    push
}

/// 窗口没了：覆盖层收回备用
fn release(app: &AppHandle, w: Win) {
    let Some(o) = w.overlay else { return };
    sys::hide_overlay(o.handle);
    o.send(app, &PastePayload { visible: false, blocks: Vec::new() });
    pool_put(app, o);
}

/// 收集还没有译文的原文，批量请求翻译
#[allow(clippy::too_many_arguments)]
fn request_translations(
    t: &ImmersiveTarget,
    app_id: &str,
    wins: &HashMap<isize, Win>,
    shared: &Arc<Mutex<Shared>>,
    translated: &Arc<tokio::sync::Notify>,
    status: &SharedStatus,
    task: &mut Option<tauri::async_runtime::JoinHandle<()>>,
) {
    let mut s = shared.lock().unwrap();
    if s.in_flight || s.failed_at.is_some_and(|f| f.elapsed() < RETRY_AFTER) {
        return;
    }
    // 前台的窗口优先；标题给大模型做上下文
    let mut order: Vec<&Win> = wins.values().filter(|w| w.info.shown).collect();
    order.sort_by_key(|w| (w.info.popup, w.info.rect.y));
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let mut title = String::new();
    for w in &order {
        for p in &w.placed {
            if s.cache.contains_key(&p.block.source) || !seen.insert(p.block.source.clone()) {
                continue;
            }
            if title.is_empty() && !w.info.popup {
                title = w.info.title.clone();
            }
            items.push(translate::TranslateItem { text: p.block.source.clone(), role: p.role.map(String::from), group: None });
            if items.len() >= BATCH_MAX {
                break;
            }
        }
    }
    if items.is_empty() {
        return;
    }
    s.in_flight = true;
    if s.cache.len() > CACHE_LIMIT {
        s.cache.clear();
    }
    drop(s);
    let (shared, translated, status) = (shared.clone(), translated.clone(), status.clone());
    let ctx = translate::BatchContext { mode: translate::SourceMode::Dom, app_id: app_id.to_string(), app_name: t.name.clone(), title };
    *task = Some(tauri::async_runtime::spawn(async move {
        let cfg = config::load().unwrap_or_default();
        let count = items.len();
        let result = tokio::time::timeout(
            Duration::from_secs(90),
            translate::translate_items_with_fallback(&cfg, &items, &ctx, "贴译文"),
        )
        .await
        .unwrap_or_else(|_| Err(t!("err.engine.timeout")));
        let mut s = shared.lock().unwrap();
        s.in_flight = false;
        match result {
            Ok((out, engine)) => {
                s.failed_at = None;
                let applied = out.iter().filter(|r| !r.keep).count();
                for (it, r) in items.into_iter().zip(out) {
                    s.cache.insert(it.text, (!r.keep && !r.text.trim().is_empty()).then_some(r.text));
                }
                drop(s);
                let mut st = status.lock().unwrap();
                st.translated += applied as u64;
                if engine != translate::cache_engine() {
                    st.engine_batches += 1;
                    println!("贴译文：{count} 条由【{engine}】处理（贴上 {applied} 条）");
                }
            }
            Err(e) => {
                eprintln!("贴译文：翻译失败：{e}");
                s.failed_at = Some(Instant::now());
            }
        }
        translated.notify_one();
    }));
}

/// 按当前状态给每个窗口的覆盖层推送版面（内容没变的不重复推）
fn push_all(
    app: &AppHandle,
    wins: &mut HashMap<isize, Win>,

    showing: bool,
    shared: &Arc<Mutex<Shared>>,
    overlay_error: &mut Option<String>,
) {
    let cache = shared.lock().unwrap().cache.clone();
    for w in wins.values_mut() {
        let blocks: Vec<PasteBlock> = if showing && w.info.shown && !w.moving && w.layout_valid() {
            w.placed
                .iter()
                .filter_map(|p| {
                    let text = cache.get(&p.block.source)?.clone()?;
                    Some(PasteBlock { block: p.block.clone(), text, room_x: p.room_x, room_w: p.room_w, room_y: p.room_y, room_h: p.room_h })
                })
                .collect()
        } else {
            Vec::new()
        };
        let payload = PastePayload { visible: !blocks.is_empty(), blocks };
        if !payload.visible {
            if let Some(o) = &w.overlay {
                if w.sent.as_ref().is_none_or(|s| s.visible) {
                    sys::hide_overlay(o.handle);
                    o.send(app, &payload);
                    w.sent = Some(payload);
                }
            }
            continue;
        }
        // 需要显示：确保有覆盖层（优先用备用的）
        if w.overlay.as_ref().is_some_and(|o| !o.alive(app)) {
            w.overlay = None;
            w.sent = None;
        }
        if w.overlay.is_none() {
            w.overlay = pool_take(app);
        }
        if w.overlay.is_none() && overlay_error.is_none() {
            match Overlay::create(app) {
                Ok(o) => w.overlay = Some(o),
                Err(e) => {
                    eprintln!("贴译文：创建覆盖层失败：{e}");
                    *overlay_error = Some(e);
                }
            }
        }
        let Some(o) = &w.overlay else { continue };
        // 位置和 Z 序每次都校正：目标窗口被激活后会盖到覆盖层上面
        sys::place_overlay(o.handle, &w.info);
        if w.sent.as_ref() != Some(&payload) {
            o.send(app, &payload);
            w.sent = Some(payload);
        }
    }
    // 备一个空闲的覆盖层，弹出菜单出现时不用现建
    let empty = app.state::<PasteState>().pool.lock().unwrap().is_empty();
    if empty && overlay_error.is_none() && wins.values().any(|w| w.overlay.is_some()) {
        if let Ok(o) = Overlay::create(app) {
            pool_put(app, o);
        }
    }
}

/// 状态里的窗口列表
fn update_pages(status: &SharedStatus, wins: &HashMap<isize, Win>) {
    let mut list: Vec<&Win> = wins.values().filter(|w| w.info.shown && !w.info.popup).collect();
    list.sort_by_key(|w| w.info.handle);
    let pages: Vec<PageInfo> = list
        .iter()
        .map(|w| PageInfo { id: w.info.handle.to_string(), url: String::new(), title: w.info.title.clone() })
        .collect();
    let mut s = status.lock().unwrap();
    if s.state == State::Attached {
        s.message = if pages.is_empty() { t!("status.a11y_no_window") } else { t!("status.a11y_attached", n = pages.len()) };
    }
    s.pages = pages;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真机：对某个程序的可见窗口跑一遍"读取 → 定位"，打印结果并存一张标注图（蓝框为控件范围，红框为色块）。
    /// TA_A11Y_EXE=notepad.exe TA_A11Y_OUT=目录 cargo test 真机贴译文定位 -- --ignored --nocapture
    #[test]
    #[ignore]
    fn 真机贴译文定位() {
        crate::capture::tests::dpi_aware();
        let name = std::env::var("TA_A11Y_EXE").unwrap_or_else(|_| "notepad.exe".into()).to_lowercase();
        let out = std::env::var("TA_A11Y_OUT").unwrap_or_else(|_| ".".into());
        let pids: Vec<u32> = crate::platform::procs::processes()
            .into_iter()
            .filter(|(_, _, n)| n.to_lowercase() == name)
            .map(|(p, _, _)| p)
            .collect();
        assert!(!pids.is_empty(), "{name} 没在运行");
        let (wins, hosts) = sys::windows_of(&pids).unwrap();
        println!("{} 个窗口，额外订阅进程 {hosts:?}", wins.len());
        for (k, w) in wins.iter().filter(|w| w.shown).enumerate() {
            let t = Instant::now();
            let Layout { cands, placed, origin, .. } = analyze(w.handle, Need::Full, Prev::default()).unwrap().unwrap();
            println!("== 「{}」{:?} 读取+定位 {:?}：{} 条文字 → {} 块", w.title, origin, t.elapsed(), cands.len(), placed.len());
            for c in cands.iter() {
                let p = placed.iter().find(|p| p.block.source == c.text && p.elem.contains(c.rect.x.max(0) + 1, c.rect.y.max(0) + 1));
                match p {
                    Some(p) => println!(
                        "  {:?} {:?} 「{}」→ [{:.0},{:.0} {:.0}×{:.0}] 可伸 [{:.0}..{:.0}] 字号 {:.1} 字重 {} {} 底 {} 字 {}",
                        c.role, c.rect, c.text, p.block.x, p.block.y, p.block.w, p.block.h, p.room_x, p.room_x + p.room_w, p.block.font, p.block.weight, p.block.align, p.block.bg, p.block.fg
                    ),
                    None => println!("  {:?} {:?} 「{}」→ 未定位", c.role, c.rect, c.text),
                }
            }
            let (mut img, _) = sys::print_window(w.handle).unwrap();
            let (iw, ih) = (img.width() as i32, img.height() as i32);
            let mut frame = |r: IRect, c: [u8; 4]| {
                for x in r.x..r.right() {
                    for y in [r.y, r.bottom() - 1] {
                        if x >= 0 && y >= 0 && x < iw && y < ih {
                            img.put_pixel(x as u32, y as u32, image::Rgba(c));
                        }
                    }
                }
                for y in r.y..r.bottom() {
                    for x in [r.x, r.right() - 1] {
                        if x >= 0 && y >= 0 && x < iw && y < ih {
                            img.put_pixel(x as u32, y as u32, image::Rgba(c));
                        }
                    }
                }
            };
            for c in cands.iter() {
                frame(c.rect, [40, 120, 255, 255]);
            }
            for p in &placed {
                let b = &p.block;
                frame(IRect { x: b.x as i32, y: b.y as i32, w: b.w.ceil() as i32, h: b.h.ceil() as i32 }, [255, 0, 0, 255]);
            }
            let path = format!("{out}/a11y-{}-{k}.png", name.trim_end_matches(".exe"));
            img.save(&path).unwrap();
            println!("  标注图：{path}");
        }
    }
}
