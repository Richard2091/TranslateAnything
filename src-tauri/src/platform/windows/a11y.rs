//! Windows 的无障碍接口（贴译文通道）：
//! - 读取：原生 COM `IUIAutomation` + `CacheRequest`，一次取回整棵树的文字、类型、坐标（实测整窗 20–90 ms）。
//!   .NET 自带的托管客户端会漏元素、慢得多，不用。
//! - 跟随变化：`SetWinEventHook` 按进程订阅系统事件。实测（2026-12-02）Win32、WinForms、WPF、UWP
//!   切换标签页、改文字时都会发出结构 / 名称变化事件（UIA 程序的事件由系统转成 WinEvent），不用逐个登记 UIA 事件。
//! - 覆盖层：不抢焦点、不进 Alt+Tab，Z 序上紧贴在目标窗口之上。
//!
//! 坐标一律是物理像素（本程序按显示器感知 DPI）。

use crate::immersive::a11y::{Event, EventKind, IRect, Node, Role, WindowInfo};
use image::RgbaImage;
use std::cell::RefCell;
use std::sync::Arc;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Interface};

fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}

// ───────────────────────── 读取无障碍树 ─────────────────────────

thread_local! {
    /// 每个线程一份 UIA 客户端（COM 对象按线程初始化）
    static UIA: RefCell<Option<IUIAutomation>> = const { RefCell::new(None) };
}

fn uia() -> Result<IUIAutomation, String> {
    UIA.with(|cell| {
        if let Some(a) = cell.borrow().as_ref() {
            return Ok(a.clone());
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
            // 目标程序卡住时别把我们也拖住（默认要等很久）
            if let Ok(a2) = a.cast::<IUIAutomation2>() {
                let _ = a2.SetConnectionTimeout(2000);
                let _ = a2.SetTransactionTimeout(3000);
            }
            *cell.borrow_mut() = Some(a.clone());
            Ok(a)
        }
    })
}

#[allow(non_upper_case_globals)]
fn role_of(id: UIA_CONTROLTYPE_ID) -> Role {
    match id {
        UIA_TextControlTypeId => Role::Text,
        UIA_ButtonControlTypeId => Role::Button,
        UIA_MenuItemControlTypeId => Role::MenuItem,
        UIA_TabItemControlTypeId => Role::TabItem,
        UIA_CheckBoxControlTypeId => Role::CheckBox,
        UIA_RadioButtonControlTypeId => Role::RadioButton,
        UIA_ListItemControlTypeId => Role::ListItem,
        UIA_TreeItemControlTypeId => Role::TreeItem,
        UIA_HeaderItemControlTypeId => Role::HeaderItem,
        UIA_HyperlinkControlTypeId => Role::Hyperlink,
        UIA_SplitButtonControlTypeId => Role::SplitButton,
        UIA_StatusBarControlTypeId => Role::StatusBar,
        UIA_ToolTipControlTypeId => Role::ToolTip,
        UIA_EditControlTypeId => Role::Edit,
        UIA_DocumentControlTypeId => Role::Document,
        UIA_ComboBoxControlTypeId => Role::ComboBox,
        UIA_DataItemControlTypeId => Role::DataItem,
        UIA_ScrollBarControlTypeId => Role::ScrollBar,
        UIA_TitleBarControlTypeId => Role::TitleBar,
        _ => Role::Other,
    }
}

/// 树太大时（成千上万行的表格等）只取前面这些
const MAX_NODES: usize = 20_000;

/// 一次取回窗口的整棵无障碍树（控件视图）
pub fn snapshot(window: isize) -> Result<Vec<Node>, String> {
    let uia = uia()?;
    let err = |e: windows::core::Error| e.to_string();
    unsafe {
        let el = uia.ElementFromHandle(hwnd(window)).map_err(err)?;
        let cr = uia.CreateCacheRequest().map_err(err)?;
        for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId] {
            cr.AddProperty(p).map_err(err)?;
        }
        cr.SetTreeScope(TreeScope_Subtree).map_err(err)?;
        cr.SetTreeFilter(&uia.ControlViewCondition().map_err(err)?).map_err(err)?;
        cr.SetAutomationElementMode(AutomationElementMode_None).map_err(err)?;
        let root = el.BuildUpdatedCache(&cr).map_err(err)?;
        let mut out = Vec::new();
        walk(&root, None, 0, &mut out);
        Ok(out)
    }
}

fn walk(el: &IUIAutomationElement, parent: Option<usize>, depth: u32, out: &mut Vec<Node>) {
    if out.len() >= MAX_NODES || depth > 64 {
        return;
    }
    unsafe {
        let r = el.CachedBoundingRectangle().unwrap_or_default();
        let node = Node {
            name: el.CachedName().map(|b| b.to_string()).unwrap_or_default(),
            role: el.CachedControlType().map(role_of).unwrap_or(Role::Other),
            rect: IRect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top },
            offscreen: el.CachedIsOffscreen().is_ok_and(|b| b.as_bool()),
            parent,
        };
        let me = out.len();
        out.push(node);
        let Ok(children) = el.GetCachedChildren() else { return };
        for i in 0..children.Length().unwrap_or(0) {
            if let Ok(c) = children.GetElement(i) {
                walk(&c, Some(me), depth + 1, out);
            }
        }
    }
}

// ───────────────────────── 窗口 ─────────────────────────

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn title_of(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().to_string()
}

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

fn ex_style(h: HWND) -> WINDOW_EX_STYLE {
    WINDOW_EX_STYLE(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32)
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4) }.is_ok() && v != 0
}

/// 不算内容窗口的系统类名：任务栏、桌面、输入法、提示框、阴影
fn ignored_class(class: &str) -> bool {
    matches!(
        class,
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "tooltips_class32" | "SysShadow" | "IME" | "MSCTFIME UI"
            | "Default IME" | "ForegroundStaging" | "Windows.UI.Core.CoreWindow" | "EdgeUiInputTopWndClass"
    ) || class.contains("Shadow")
}

fn info_of(h: HWND, class: &str) -> Option<WindowInfo> {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        let rect = IRect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top };
        let ex = ex_style(h);
        Some(WindowInfo {
            handle: h.0 as isize,
            rect,
            title: title_of(h),
            shown: IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !cloaked(h),
            topmost: ex.contains(WS_EX_TOPMOST),
            popup: class == "#32768" || ex.contains(WS_EX_TOOLWINDOW) && GetWindowTextLengthW(h) == 0,
            scale: match windows::Win32::UI::HiDpi::GetDpiForWindow(h) {
                0 => 1.0,
                dpi => dpi as f32 / 96.0,
            },
        })
    }
}

/// 单个窗口的当前情况；窗口已经没了时返回 None
pub fn window_info(window: isize) -> Option<WindowInfo> {
    let h = hwnd(window);
    if !unsafe { IsWindow(Some(h)) }.as_bool() {
        return None;
    }
    info_of(h, &class_of(h))
}

/// UWP 应用的顶层窗口属于 ApplicationFrameHost，内容（CoreWindow）才属于应用进程
fn uwp_content_pid(frame: HWND) -> Option<u32> {
    let core = unsafe { FindWindowExW(Some(frame), None, windows::core::w!("Windows.UI.Core.CoreWindow"), None) }.ok()?;
    Some(pid_of(core))
}

/// 这些进程的顶层窗口（按 Z 序自顶向下），以及还要一起订阅事件的进程（UWP 窗口框架的宿主）
pub fn windows_of(pids: &[u32]) -> Result<(Vec<WindowInfo>, Vec<u32>), String> {
    struct S<'a> {
        pids: &'a [u32],
        own: u32,
        out: Vec<WindowInfo>,
        hosts: Vec<u32>,
    }
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        let s = unsafe { &mut *(lp.0 as *mut S) };
        if !unsafe { IsWindowVisible(h) }.as_bool() {
            return true.into();
        }
        let pid = pid_of(h);
        if pid == s.own {
            return true.into();
        }
        let class = class_of(h);
        let mine = s.pids.contains(&pid);
        let uwp = !mine && class == "ApplicationFrameWindow" && uwp_content_pid(h).is_some_and(|p| s.pids.contains(&p));
        if !(mine || uwp) || ignored_class(&class) || ex_style(h).contains(WS_EX_TRANSPARENT) {
            return true.into();
        }
        if let Some(info) = info_of(h, &class) {
            if info.rect.w >= 24 && info.rect.h >= 16 {
                if uwp && !s.hosts.contains(&pid) {
                    s.hosts.push(pid);
                }
                s.out.push(info);
            }
        }
        true.into()
    }
    let mut s = S { pids, own: std::process::id(), out: Vec::new(), hosts: Vec::new() };
    unsafe { EnumWindows(Some(each), LPARAM(&mut s as *mut S as isize)) }.map_err(|e| e.to_string())?;
    Ok((s.out, s.hosts))
}

/// 有可见窗口的进程（识别"正在运行的程序"用）：进程 id → 主窗口标题。
/// UWP 应用算到内容进程上；工具窗口、无标题的小窗口不算
pub fn processes_with_windows() -> Vec<(u32, String)> {
    struct S {
        own: u32,
        out: Vec<(u32, String)>,
    }
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        let s = unsafe { &mut *(lp.0 as *mut S) };
        unsafe {
            if !IsWindowVisible(h).as_bool() || cloaked(h) || GetWindowTextLengthW(h) == 0 {
                return true.into();
            }
        }
        let class = class_of(h);
        let ex = ex_style(h);
        if ignored_class(&class) || ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_TRANSPARENT) {
            return true.into();
        }
        let mut r = RECT::default();
        if unsafe { GetWindowRect(h, &mut r) }.is_err() || r.right - r.left < 120 || r.bottom - r.top < 60 {
            return true.into();
        }
        let pid = if class == "ApplicationFrameWindow" { uwp_content_pid(h) } else { Some(pid_of(h)) };
        if let Some(pid) = pid.filter(|&p| p != s.own && p != 0) {
            if !s.out.iter().any(|(p, _)| *p == pid) {
                s.out.push((pid, title_of(h)));
            }
        }
        true.into()
    }
    let mut s = S { own: std::process::id(), out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut S as isize));
    }
    s.out
}

/// 让窗口把自己画出来（不受遮挡；截到的不含覆盖层），范围是窗口外框
pub fn print_window(window: isize) -> Result<(RgbaImage, IRect), String> {
    super::capture::print_window(window)
}

// ───────────────────────── 用户输入与前台窗口 ─────────────────────────

/// 最近一次键盘、鼠标输入的时刻（开机以来的毫秒数，会回绕），只用来判断"刚有过输入"，不记录输入内容
pub fn last_input() -> Option<u32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { GetLastInputInfo(&mut info).as_bool().then_some(info.dwTime) }
}

/// 当前前台窗口（顶层窗口句柄）
pub fn foreground() -> isize {
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() { 0 } else { GetAncestor(h, GA_ROOT).0 as isize }
    }
}

// ───────────────────────── 权限 ─────────────────────────

/// 该进程以更高权限运行、普通权限的本程序读不到它的界面（以管理员身份运行的程序）
pub fn inaccessible(pid: u32) -> bool {
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    fn elevated(process: HANDLE) -> Option<bool> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
            let mut e = TOKEN_ELEVATION::default();
            let mut len = 0;
            let ok = GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
            let _ = CloseHandle(token);
            ok.then_some(e.TokenIsElevated != 0)
        }
    }
    if elevated(unsafe { GetCurrentProcess() }) == Some(true) {
        return false;
    }
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        // 打不开令牌也说明权限比我们高
        let r = elevated(p).unwrap_or(true);
        let _ = CloseHandle(p);
        r
    }
}

// ───────────────────────── 覆盖层 ─────────────────────────

pub fn overlay_handle(win: &tauri::WebviewWindow) -> Option<isize> {
    win.hwnd().ok().map(|h| h.0 as isize)
}

/// 覆盖层不抢焦点、不出现在 Alt+Tab 里
pub fn prepare_overlay(overlay: isize) {
    let h = hwnd(overlay);
    unsafe {
        let ex = ex_style(h);
        let ex = (ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
        SetWindowLongW(h, GWL_EXSTYLE, ex.0 as i32);
    }
}

/// 把覆盖层贴到目标窗口上：同样位置大小、Z 序紧贴在它上面、置顶与否跟着它。
/// 已经在位时什么都不做；用异步方式调，不等覆盖层所在线程处理
pub fn place_overlay(overlay: isize, target: &WindowInfo) {
    let (ov, t) = (hwnd(overlay), hwnd(target.handle));
    let r = &target.rect;
    unsafe {
        let is_top = |h: HWND| ex_style(h).contains(WS_EX_TOPMOST);
        let prev = GetWindow(t, GW_HWNDPREV).ok();
        let mut cur = RECT::default();
        let _ = GetWindowRect(ov, &mut cur);
        let in_place = cur.left == r.x && cur.top == r.y && cur.right == r.right() && cur.bottom == r.bottom();
        let ordered = prev == Some(ov) && is_top(ov) == target.topmost;
        if in_place && ordered && IsWindowVisible(ov).as_bool() {
            return;
        }
        let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER;
        // 先对齐置顶状态，再插到目标正上方
        if is_top(ov) != target.topmost {
            let band = if target.topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(ov, Some(band), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
        let after = match prev {
            Some(p) if p == ov => None,
            // 目标是最上面的普通窗口（再往上都是置顶窗口）：放到普通窗口的最上面
            Some(p) if is_top(p) && !target.topmost => Some(HWND_TOP),
            Some(p) => Some(p),
            None => Some(if target.topmost { HWND_TOPMOST } else { HWND_TOP }),
        };
        let flags = if after.is_none() { flags | SWP_NOZORDER } else { flags };
        let _ = SetWindowPos(ov, after, r.x, r.y, r.w, r.h, flags);
    }
}

pub fn hide_overlay(overlay: isize) {
    unsafe {
        let _ = ShowWindowAsync(hwnd(overlay), SW_HIDE);
    }
}

// ───────────────────────── 事件 ─────────────────────────

type Sink = Arc<dyn Fn(Event) + Send + Sync>;

thread_local! {
    /// 事件线程上的接收者（WinEvent 回调没有用户参数，按线程存）
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// 订阅若干进程的界面事件；丢弃即停止
pub struct Watcher {
    thread: u32,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Watcher {
    pub fn start(pids: Vec<u32>, sink: Sink) -> Result<Self, String> {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        let (tx, rx) = std::sync::mpsc::channel();
        let join = std::thread::Builder::new()
            .name("a11y-events".into())
            .spawn(move || unsafe {
                SINK.with(|s| *s.borrow_mut() = Some(sink));
                let mut msg = MSG::default();
                // 先建好消息队列，退出消息才发得进来
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let hooks: Vec<HWINEVENTHOOK> = pids
                    .iter()
                    .map(|&pid| {
                        SetWinEventHook(EVENT_MIN, EVENT_MAX, None, Some(on_event), pid, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)
                    })
                    .filter(|h| !h.is_invalid())
                    .collect();
                let _ = tx.send(GetCurrentThreadId());
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                for h in hooks {
                    let _ = UnhookWinEvent(h);
                }
                SINK.with(|s| *s.borrow_mut() = None);
            })
            .map_err(|e| e.to_string())?;
        let thread = rx.recv().map_err(|e| e.to_string())?;
        Ok(Self { thread, join: Some(join) })
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, h: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    // 光标、插入符号的移动与界面内容无关
    if id_object == OBJID_CURSOR.0 || id_object == OBJID_CARET.0 {
        return;
    }
    let root = if h.0.is_null() { HWND::default() } else { unsafe { GetAncestor(h, GA_ROOT) } };
    let whole_window = !h.0.is_null() && root == h && id_object == OBJID_WINDOW.0 && id_child == CHILDID_SELF as i32;
    let kind = match event {
        EVENT_SYSTEM_FOREGROUND => EventKind::Foreground,
        EVENT_SYSTEM_MOVESIZESTART => EventKind::MoveStart,
        EVENT_SYSTEM_MOVESIZEEND => EventKind::MoveEnd,
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND | EVENT_SYSTEM_MENUPOPUPSTART | EVENT_SYSTEM_MENUPOPUPEND
        | EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED => EventKind::Windows,
        EVENT_OBJECT_CREATE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE if whole_window || h.0.is_null() => EventKind::Windows,
        EVENT_OBJECT_LOCATIONCHANGE if whole_window => EventKind::Geometry,
        EVENT_OBJECT_CREATE
        | EVENT_OBJECT_DESTROY
        | EVENT_OBJECT_SHOW
        | EVENT_OBJECT_HIDE
        | EVENT_OBJECT_REORDER
        | EVENT_OBJECT_NAMECHANGE
        | EVENT_OBJECT_VALUECHANGE
        | EVENT_OBJECT_STATECHANGE
        | EVENT_OBJECT_LOCATIONCHANGE
        | EVENT_OBJECT_SELECTION
        | EVENT_OBJECT_SELECTIONADD
        | EVENT_OBJECT_SELECTIONREMOVE
        | EVENT_OBJECT_SELECTIONWITHIN
        | EVENT_OBJECT_CONTENTSCROLLED
        | EVENT_OBJECT_LIVEREGIONCHANGED
        | EVENT_SYSTEM_SCROLLINGEND => EventKind::Content,
        _ => return,
    };
    let ev = Event { window: root.0 as isize, kind };
    SINK.with(|s| {
        if let Some(sink) = s.borrow().as_ref() {
            sink(ev);
        }
    });
}
