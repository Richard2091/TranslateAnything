//! 在窗口画面里找到一条界面文字实际画在哪、什么颜色、多大字号。
//!
//! 无障碍接口给的是控件范围：按钮整块、带图标和快捷键的菜单项、连同方框的复选框、整行的列表项。
//! 译文色块只该盖住文字本身，否则会把图标、勾选状态一起盖掉。
//!
//! 做法：控件范围内取出现最多的颜色作底色，与底色差得多的像素算"墨"；去掉贯穿整行整列的边框线，
//! 按空白行把墨分成若干行带，每行带再按空白列分成若干段。在"以较大空隙为界的连续几段"里，
//! 找宽度最接近"这段文字按字号估出来的宽度"的那一组——图标、勾选框、右侧的快捷键、其他列自然被排除；
//! 自动换行的多行说明则整段一起比。找到后在色块范围内重新取底色和文字色，估出字号与字重。

use super::{IRect, Role};
use crate::layout::{self, Block};
use image::RgbaImage;

/// 排好的一块译文
#[derive(Debug, Clone)]
pub struct Placed {
    /// 坐标相对窗口外框左上角（物理像素）
    pub block: Block,
    /// 控件范围，鼠标悬停检测用
    pub elem: IRect,
    /// 译文放不下时可以左右扩展到的范围（不越过同一行里的图标、快捷键；
    /// 控件刚好包住单行文字时可以伸到控件外同样底色的空白里）
    pub room_x: f32,
    pub room_w: f32,
    /// 纵向能扩展到的范围：按钮、标签页比单行文字高出一截时，放不下的长译文可以占满控件高度换成两行
    pub room_y: f32,
    pub room_h: f32,
    /// 给大模型的提示：按钮一类的控件（短词按界面操作来译）
    pub role: Option<&'static str>,
}

type Rgb = [u8; 3];

/// 与底色的差（RGB 各通道差之和）超过它算墨
const INK: u32 = 60;
/// 宽度比对得分（|ln(实际宽 / 估计宽)| 加罚分）超过它就不认，约为宽度比 0.6～1.65。
/// 它也是名字与画出来的字不符时的保险：计算器的 "7" 键名叫"七"、显示区名叫"显示为 0"、
/// 图标按钮名叫"打开导航"，宽度对不上就不贴，保留原样
const MAX_SCORE: f32 = 0.5;
/// 估出的字号小于它（物理像素）多半是圆角、噪点，不是文字
const MIN_EM: f32 = 7.0;
/// 与底色的差不超过它算"同样的底"（译文伸到控件外的空白里时用）
const SAME: u32 = 30;
/// 单行译文最多伸到控件外多远（em）
const ROOM_EM: f32 = 12.0;

fn dist(a: Rgb, b: Rgb) -> u32 {
    (0..3).map(|i| (a[i] as i32 - b[i] as i32).unsigned_abs()).sum()
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn luma(c: Rgb) -> u32 {
    (c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114) / 1000
}

fn pixel(image: &RgbaImage, x: i32, y: i32) -> Rgb {
    let p = image.get_pixel(x as u32, y as u32).0;
    [p[0], p[1], p[2]]
}

/// 区域里出现最多的颜色（每通道取高 4 位分桶，再取该桶的平均色）
fn dominant(image: &RgbaImage, r: IRect) -> Rgb {
    let step = if r.area() > 40_000 { 2 } else { 1 };
    let bucket = |c: Rgb| ((c[0] as usize >> 4) << 8) | ((c[1] as usize >> 4) << 4) | (c[2] as usize >> 4);
    let mut hist = vec![0u32; 4096];
    for y in (r.y..r.bottom()).step_by(step) {
        for x in (r.x..r.right()).step_by(step) {
            hist[bucket(pixel(image, x, y))] += 1;
        }
    }
    let best = (0..4096).max_by_key(|&i| hist[i]).unwrap_or(0);
    let mut sum = [0u64; 3];
    let mut n = 0u64;
    for y in (r.y..r.bottom()).step_by(step) {
        for x in (r.x..r.right()).step_by(step) {
            let c = pixel(image, x, y);
            if bucket(c) == best {
                for i in 0..3 {
                    sum[i] += c[i] as u64;
                }
                n += 1;
            }
        }
    }
    if n == 0 {
        return [255, 255, 255];
    }
    [0, 1, 2].map(|i| (sum[i] / n) as u8)
}

/// 全角字符（汉字、假名、谚文、全角标点）：字宽约 1em
fn wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6)
}

/// 文字按常见界面字体估出的宽度（单位 em）
fn text_width_em(text: &str) -> f32 {
    text.chars()
        .map(|c| match c {
            ' ' => 0.27,
            'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 0.25,
            'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' => 0.36,
            'm' | 'w' => 0.8,
            'M' | 'W' => 0.88,
            'A'..='Z' => 0.62,
            '0'..='9' => 0.55,
            'a'..='z' => 0.52,
            c if wide(c) => 1.0,
            _ => 0.55,
        })
        .sum()
}

/// 一行文字的墨迹高度占字号的比例：看有没有升部（大写、b d h k l）和降部（g p q y）
fn line_ratio(text: &str) -> f32 {
    let (mut asc, mut desc) = (false, false);
    for c in text.chars() {
        match c {
            'g' | 'p' | 'q' | 'y' => desc = true,
            'j' | '(' | ')' | '[' | ']' | '{' | '}' | '|' => {
                asc = true;
                desc = true;
            }
            'A'..='Z' | '0'..='9' | 'b' | 'd' | 'f' | 'h' | 'i' | 'k' | 'l' | 't' | '!' | '?' | '&' | '%' | '#' | '@' | '/' | '\\' => {
                asc = true
            }
            c if c.is_alphabetic() && !c.is_ascii() => asc = true,
            _ => {}
        }
    }
    if text.chars().any(wide) {
        return if desc { 0.98 } else { 0.9 };
    }
    match (asc, desc) {
        (true, true) => 0.93,
        (true, false) => 0.73,
        (false, true) => 0.72,
        (false, false) => 0.52,
    }
}

/// 一段连续有墨的列（坐标相对控件范围）
#[derive(Debug, Clone, Copy)]
struct Run {
    x0: i32,
    x1: i32,
    top: i32,
    bot: i32,
}

/// 选中的文字：若干行，每行一个范围
#[derive(Debug, Clone)]
struct Pick {
    lines: Vec<Run>,
    /// 单行时左右能扩展到的范围（相对控件）
    room: (i32, i32),
    score: f32,
    /// 估出的字号（物理像素）
    em: f32,
}

fn union(runs: &[Run]) -> Run {
    runs.iter().skip(1).fold(runs[0], |u, r| Run { x0: u.x0.min(r.x0), x1: u.x1.max(r.x1), top: u.top.min(r.top), bot: u.bot.max(r.bot) })
}

/// 行首 / 行尾哪一段是勾选框、单选圆圈或图标。只看两头、只看会带这些东西的控件：
/// 字母连成的段（"up"、"N"）也可能近似正方形、比别的段高，不能在中间乱认
fn glyphs(runs: &[Run], role: Role) -> Vec<bool> {
    let n = runs.len();
    let mut out = vec![false; n];
    if n < 2 {
        return out;
    }
    let factor = match role {
        // 勾选框、单选圆圈在最左边，大小与文字相当
        Role::CheckBox | Role::RadioButton => 0.75,
        // 图标比文字高出一截（16px 图标配 9pt 字）
        Role::ListItem | Role::TreeItem | Role::MenuItem | Role::Button | Role::SplitButton | Role::TabItem | Role::Hyperlink => 1.15,
        _ => return out,
    };
    // 图标常由几块组成（剪刀的两片、虚线框的点）：一头紧挨着（空隙不超过 2 像素）的几段合起来看
    let cluster = |range: std::ops::Range<usize>, factor: f32| -> bool {
        if range.is_empty() || range.len() >= n {
            return false;
        }
        let u = union(&runs[range.clone()]);
        let (w, h) = ((u.x1 - u.x0) as f32, (u.bot - u.top) as f32);
        let rest = runs.iter().enumerate().filter(|(k, _)| !range.contains(k)).map(|(_, r)| (r.bot - r.top) as f32).fold(0.0, f32::max);
        h >= 8.0 && (0.5..=1.6).contains(&(w / h)) && h >= rest * factor
    };
    let gap = |k: usize| runs[k + 1].x0 - runs[k].x1;
    let lead = (0..n - 1).find(|&k| gap(k) > 2).map_or(n, |k| k + 1).min(12);
    if cluster(0..lead, factor) {
        out[..lead].fill(true);
    } else if factor < 1.0 {
        // 勾选框、单选圆圈前面还有别的墨：控件范围往左多包了一截，压到了前一个控件的字（ToDesk 的单选框）。
        // 再往后看一两段：明显比字高的方块就是圆圈，它和它前面的都不是本控件的文字
        let mut start = lead;
        for _ in 0..2 {
            if start >= n {
                break;
            }
            let end = (start..n - 1).find(|&k| gap(k) > 2).map_or(n, |k| k + 1);
            if cluster(start..end, 1.15) {
                out[..end].fill(true);
                break;
            }
            start = end;
        }
    }
    if factor > 1.0 {
        let tail = (0..n - 1).rev().find(|&k| gap(k) > 2).map_or(0, |k| k + 1).max(n.saturating_sub(12));
        if !out[tail] && cluster(tail..n, factor) {
            out[tail..].fill(true);
        }
    }
    out
}

/// 文字部分的上下范围：不算图标、勾选框，免得把字号估大
fn text_extent(runs: &[Run], glyph: &[bool]) -> (i32, i32) {
    let core: Vec<&Run> = runs.iter().zip(glyph).filter(|(_, g)| !**g).map(|(r, _)| r).collect();
    let top = core.iter().map(|r| r.top).min().unwrap_or(runs[0].top);
    let bot = core.iter().map(|r| r.bot).max().unwrap_or(runs[0].bot);
    (top, bot)
}

/// 去掉一条线上的虚线（键盘焦点框）：一格墨一格空、连续 12 像素以上
fn clear_dotted(ink: &mut [bool], idx: &[usize]) {
    let n = idx.len();
    let mut s = 0;
    while s < n {
        if !ink[idx[s]] {
            s += 1;
            continue;
        }
        let mut e = s;
        while e + 2 < n && ink[idx[e + 2]] && !ink[idx[e + 1]] {
            e += 2;
        }
        if e - s + 1 >= 12 {
            for k in (s..=e).step_by(2) {
                ink[idx[k]] = false;
            }
        }
        s = e + 1;
    }
}

/// 由墨迹高度估字号：抗锯齿让上下各多出约一像素浅色边，先扣掉
fn em_of(ink_h: f32, text: &str) -> f32 {
    ((ink_h - 1.5).max(1.0) / line_ratio(text)).max(1.0)
}

/// 矩形外沿一圈上出现最多的颜色（色块比墨迹外扩了几像素，外沿基本都是底色；选中行的高亮底色也能取到）
fn ring_color(image: &RgbaImage, r: IRect) -> Rgb {
    let bucket = |c: Rgb| ((c[0] as usize >> 4) << 8) | ((c[1] as usize >> 4) << 4) | (c[2] as usize >> 4);
    let mut ring: Vec<Rgb> = Vec::new();
    for x in r.x..r.right() {
        ring.push(pixel(image, x, r.y));
        ring.push(pixel(image, x, r.bottom() - 1));
    }
    for y in r.y..r.bottom() {
        ring.push(pixel(image, r.x, y));
        ring.push(pixel(image, r.right() - 1, y));
    }
    let mut hist: std::collections::HashMap<usize, (u32, [u64; 3])> = std::collections::HashMap::new();
    for c in ring {
        let e = hist.entry(bucket(c)).or_insert((0, [0; 3]));
        e.0 += 1;
        for i in 0..3 {
            e.1[i] += c[i] as u64;
        }
    }
    let Some((n, sum)) = hist.into_values().max_by_key(|(n, _)| *n) else { return [255, 255, 255] };
    [0, 1, 2].map(|i| (sum[i] / n as u64) as u8)
}

fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// 在控件范围 `elem`（相对 `image` 左上角）里找出文字 `text` 画在哪，排成一块译文
pub fn place(image: &RgbaImage, elem: IRect, role: Role, text: &str) -> Option<Placed> {
    let full = IRect { x: 0, y: 0, w: image.width() as i32, h: image.height() as i32 };
    let r = elem.intersect(&full);
    if r.w < 4 || r.h < 4 {
        return None;
    }
    let bg = dominant(image, r);
    let (w, h) = (r.w as usize, r.h as usize);
    let mut ink = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            ink[y * w + x] = dist(pixel(image, r.x + x as i32, r.y + y as i32), bg) > INK;
        }
    }
    // 贯穿整行 / 整列的线：按钮边框、分隔线、链接下划线；贴着边的放宽到 70%（圆角边框两头短一截）
    let line = |count: usize, len: usize, edge: bool| count * 100 >= len * if edge { 70 } else { 85 };
    if w >= 8 {
        for y in 0..h {
            if line(ink[y * w..(y + 1) * w].iter().filter(|&&b| b).count(), w, y < 3 || y + 3 >= h) {
                ink[y * w..(y + 1) * w].fill(false);
            }
        }
    }
    if h >= 8 {
        for x in 0..w {
            if line((0..h).filter(|&y| ink[y * w + x]).count(), h, x < 3 || x + 3 >= w) {
                for y in 0..h {
                    ink[y * w + x] = false;
                }
            }
        }
    }
    for y in 0..h {
        clear_dotted(&mut ink, &(y * w..(y + 1) * w).collect::<Vec<_>>());
    }
    for x in 0..w {
        clear_dotted(&mut ink, &(0..h).map(|y| y * w + x).collect::<Vec<_>>());
    }

    let bands = bands(&ink, w, h);
    if bands.is_empty() {
        return None;
    }
    let pick = choose(&ink, w, &bands, text, role)?;

    // ── 排版参数 ──
    let u = union(&pick.lines);
    let hb = median(pick.lines.iter().map(|l| (l.bot - l.top) as f32).collect());
    let em = pick.em.clamp(6.0, 200.0);
    let pad = (em * 0.12).clamp(1.0, 3.0);
    let lines = pick.lines.len() as u32;
    let (x0, x1) = ((u.x0 as f32 - pad).max(0.0), (u.x1 as f32 + pad).min(w as f32));
    let (y0, y1) = if lines == 1 {
        // 单行：色块至少 1.25em 高，译文的升部、降部才不会被裁掉（不越出控件）
        let c = (u.top + u.bot) as f32 / 2.0;
        let half = ((u.bot - u.top) as f32 / 2.0 + pad).max(em * 0.625);
        ((c - half).max(0.0), (c + half).min(h as f32))
    } else {
        ((u.top as f32 - pad).max(0.0), (u.bot as f32 + pad).min(h as f32))
    };
    let pitch = if lines > 1 {
        median(pick.lines.windows(2).map(|p| (p[1].top - p[0].top) as f32).collect())
    } else {
        0.0
    };
    let pad_top = if lines > 1 {
        let first = &pick.lines[0];
        ((first.top + first.bot) as f32 / 2.0 - y0 - pitch / 2.0).max(0.0)
    } else {
        0.0
    };

    // 色块范围内重新取底色（选中行的高亮底色等）和文字色（笔画核心）
    let cover = IRect { x: r.x + x0 as i32, y: r.y + y0 as i32, w: (x1 - x0).ceil() as i32, h: (y1 - y0).ceil() as i32 }.intersect(&full);
    let bg = ring_color(image, cover);
    let core = IRect { x: r.x + u.x0, y: r.y + u.top, w: u.x1 - u.x0, h: u.bot - u.top };
    let fg = text_color(image, core, bg);
    let stroke = layout::stroke_width(
        image,
        &layout::Rect { x: core.x as f32, y: core.y as f32, w: core.w as f32, h: core.h as f32 },
        bg,
        fg,
    );
    let weight = layout::weight_from_stroke(stroke, em, luma(fg) > luma(bg));

    // 对齐：单行文字两侧留白相当（按钮、标签页）为居中；多行看各行中心是否对齐
    let align = if lines == 1 {
        // 两侧都要有像样的留白（文字标签的范围往往刚好包住文字，两侧都只差一两像素，不算居中）
        let (ml, mr) = ((u.x0 - pick.room.0) as f32, (pick.room.1 - u.x1) as f32);
        // 复选框、列表项这类文字总是左对齐，只是控件刚好包住文字时两侧留白相等
        let least = match role {
            Role::Button | Role::SplitButton | Role::TabItem | Role::MenuItem | Role::HeaderItem => (em * 0.35).max(3.0),
            Role::Text => em,
            _ => f32::INFINITY,
        };
        if ml >= least && mr >= least && (ml - mr).abs() <= (ml.max(mr) * 0.25).max(3.0) { "center" } else { "left" }
    } else {
        let spread = |v: Vec<i32>| v.iter().max().unwrap_or(&0) - v.iter().min().unwrap_or(&0);
        let lefts = spread(pick.lines.iter().map(|l| l.x0).collect());
        let centers = spread(pick.lines.iter().map(|l| (l.x0 + l.x1) / 2).collect());
        if lefts as f32 > em && (centers as f32) < em * 0.5 { "center" } else { "left" }
    };

    // 扩展范围（图像坐标）。控件范围刚好包住文字时（ToDesk 等界面的文字标签就是这样），
    // 单行译文更长可以伸到控件外与底色相同、没有别的墨的空白里，不必挤成两行被截掉
    let (mut room0, mut room1) = (r.x + pick.room.0, r.x + pick.room.1);
    if lines == 1 {
        let rows = (cover.y, cover.bottom());
        let limit = (em * ROOM_EM) as i32;
        let gap = (em * 0.4).max(3.0) as i32;
        // 只有文字顶到控件边上（控件范围就是文字范围）才往外伸；按钮这类四周留白、带边框的不伸出边框。
        // 墨迹贴着边时，外面紧挨着的几列多半是最后一个字被切掉的笔画
        let near = (em * 0.6) as i32;
        let lead = |touch: bool| if touch { (em * 0.4).max(2.0) as i32 } else { 0 };
        if pick.room.1 >= w as i32 && u.x1 + near >= w as i32 {
            room1 += free_run(image, rows, room1, 1, bg, limit, gap, lead(u.x1 + 2 >= w as i32));
        }
        if align == "center" && pick.room.0 <= 0 && u.x0 <= near {
            room0 -= free_run(image, rows, room0 - 1, -1, bg, limit, gap, lead(u.x0 <= 1));
        }
    }

    // 纵向：只给按钮、标签页（整块都是按钮面），列表项等可能还有别的行内容；留出边框
    let tall = lines == 1
        && matches!(role, Role::Button | Role::SplitButton | Role::TabItem)
        && h as f32 >= (y1 - y0) * 1.6;
    let (ry0, ry1) = if tall {
        let inset = (em * 0.2).max(2.0);
        (inset.min(y0), (h as f32 - inset).max(y1))
    } else {
        (y0, y1)
    };

    let (ox, oy) = (r.x as f32, r.y as f32);
    Some(Placed {
        block: Block {
            source: text.to_string(),
            marker: None,
            x: ox + x0,
            y: oy + y0,
            w: x1 - x0,
            h: y1 - y0,
            lines,
            line_h: hb,
            font: em,
            pitch,
            pad_top,
            weight,
            align,
            bg: hex(bg),
            fg: hex(fg),
            heading: false,
        },
        elem: r,
        room_x: room0 as f32,
        room_w: (room1 - room0) as f32,
        room_y: oy + ry0,
        room_h: ry1 - ry0,
        role: matches!(
            role,
            Role::Button | Role::SplitButton | Role::MenuItem | Role::TabItem | Role::CheckBox | Role::RadioButton | Role::Hyperlink
        )
        .then_some("btn"),
    })
}

/// 从第 `x` 列起朝 `dir`（1 向右、-1 向左）数，有多少列在 `rows` 这几行里都是底色 `bg`。
/// 开头最多 `lead` 列有墨也算进去：控件范围常常刚好切在最后一个字的笔画上，那是文字自己的边。
/// 数到 `limit` 为止；碰到别的墨或窗口边时少算 `gap` 列，译文不贴着别的东西
#[allow(clippy::too_many_arguments)]
fn free_run(image: &RgbaImage, rows: (i32, i32), x: i32, dir: i32, bg: Rgb, limit: i32, gap: i32, lead: i32) -> i32 {
    let (y0, y1) = (rows.0.max(0), rows.1.min(image.height() as i32));
    if y0 >= y1 {
        return 0;
    }
    let blocked = |cx: i32| cx < 0 || cx >= image.width() as i32 || (y0..y1).any(|y| dist(pixel(image, cx, y), bg) > SAME);
    let mut tail = 0;
    while tail < lead && blocked(x + tail * dir) {
        tail += 1;
    }
    let mut n = 0;
    let mut cx = x + tail * dir;
    while n < limit {
        if blocked(cx) {
            return tail + (n - gap).max(0);
        }
        n += 1;
        cx += dir;
    }
    tail + n
}

/// 有墨的行带 [top, bot)；很矮、紧贴着别的带的（i 的点、重音符号）并进去
fn bands(ink: &[bool], w: usize, h: usize) -> Vec<(i32, i32)> {
    let has = |y: usize| ink[y * w..(y + 1) * w].iter().any(|&b| b);
    let mut out: Vec<(i32, i32)> = Vec::new();
    let mut y = 0;
    while y < h {
        if has(y) {
            let s = y;
            while y < h && has(y) {
                y += 1;
            }
            out.push((s as i32, y as i32));
        } else {
            y += 1;
        }
    }
    if out.len() < 2 {
        return out;
    }
    let typical = median(out.iter().map(|b| (b.1 - b.0) as f32).collect());
    let small = |b: &(i32, i32)| ((b.1 - b.0) as f32) <= (typical * 0.35).max(2.0);
    let near = (typical * 0.3).max(2.0) as i32;
    let mut i = 0;
    while i < out.len() && out.len() > 1 {
        if small(&out[i]) {
            let prev_gap = (i > 0).then(|| out[i].0 - out[i - 1].1);
            let next_gap = (i + 1 < out.len()).then(|| out[i + 1].0 - out[i].1);
            let target = match (prev_gap, next_gap) {
                (Some(p), Some(n)) if p <= near || n <= near => Some(if n <= p { i + 1 } else { i - 1 }),
                (Some(p), None) if p <= near => Some(i - 1),
                (None, Some(n)) if n <= near => Some(i + 1),
                _ => None,
            };
            if let Some(t) = target {
                let (a, b) = (out[i], out[t]);
                out[t] = (a.0.min(b.0), a.1.max(b.1));
                out.remove(i);
                continue;
            }
        }
        i += 1;
    }
    out
}

/// 一个行带里的各段（相邻两段之间至少隔一列空白）
fn runs(ink: &[bool], w: usize, band: (i32, i32)) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let col = |x: usize| -> Option<(i32, i32)> {
        let mut top = None;
        let mut bot = 0;
        for y in band.0..band.1 {
            if ink[y as usize * w + x] {
                top.get_or_insert(y);
                bot = y + 1;
            }
        }
        top.map(|t| (t, bot))
    };
    let mut cur: Option<Run> = None;
    for x in 0..w {
        match (col(x), cur.as_mut()) {
            (Some((t, b)), Some(r)) => {
                r.x1 = x as i32 + 1;
                r.top = r.top.min(t);
                r.bot = r.bot.max(b);
            }
            (Some((t, b)), None) => cur = Some(Run { x0: x as i32, x1: x as i32 + 1, top: t, bot: b }),
            (None, Some(_)) => out.extend(cur.take()),
            (None, None) => {}
        }
    }
    out.extend(cur);
    out
}

/// 宽度比对得分：实际宽度与按字号估出的宽度之比，取对数的绝对值
fn width_score(width: f32, ink_h: f32, text: &str) -> f32 {
    let em = em_of(ink_h, text);
    let expect = (text_width_em(text) * em).max(1.0);
    (width.max(1.0) / expect).ln().abs()
}

/// 在各行带里挑出文字所在的位置
fn choose(ink: &[bool], w: usize, bands: &[(i32, i32)], text: &str, role: Role) -> Option<Pick> {
    let mut best: Option<Pick> = None;
    let mut consider = |p: Pick| {
        if best.as_ref().is_none_or(|b| p.score < b.score) {
            best = Some(p);
        }
    };
    let has_double_space = text.contains("  ");
    let mut band_runs: Vec<Vec<Run>> = Vec::new();

    // 单行：以较大空隙为界的连续几段
    for &band in bands {
        let rs = runs(ink, w, band);
        if rs.is_empty() {
            band_runs.push(rs);
            continue;
        }
        let n = rs.len();
        let gaps: Vec<i32> = rs.windows(2).map(|p| p[1].x0 - p[0].x1).collect();
        let glyph = glyphs(&rs, role);
        // 文字间正常的空隙（词距约 0.3em）不能当分界；分界要么是半个字以上的空白，要么挨着图标、勾选框
        let text_h = rs.iter().zip(&glyph).filter(|(_, g)| !**g).map(|(r, _)| r.bot - r.top).max().unwrap_or(0);
        let sep = ((text_h as f32 / 0.9 * 0.5).round() as i32).max(3);
        #[cfg(test)]
        if std::env::var("TA_INK_DEBUG").is_ok_and(|d| d == text) {
            println!("    行带 {band:?} 段 {:?} 空隙 {gaps:?} 图标 {glyph:?} 分界 {sep}", rs.iter().map(|r| (r.x0, r.x1, r.bot - r.top)).collect::<Vec<_>>());
        }
        let starts: Vec<usize> = (0..n).filter(|&i| !glyph[i] && (i == 0 || gaps[i - 1] >= sep || glyph[i - 1])).collect();
        let ends: Vec<usize> = (0..n).filter(|&j| !glyph[j] && (j + 1 == n || gaps[j] >= sep || glyph[j + 1])).collect();
        // 字号是整行的属性：按整行（不算图标）的墨迹高度估，不能按各个候选自己估——
        // 否则不带降部的半截文字会被估成小一号的字，宽度反而"对得上"
        let (top, bot) = text_extent(&rs, &glyph);
        let ink_h = (bot - top) as f32;
        let em = em_of(ink_h, text);
        for (si, &i) in starts.iter().enumerate() {
            for &j in ends.iter().filter(|&&j| j >= i) {
                let u = union(&rs[i..=j]);
                let mut score = width_score((u.x1 - u.x0) as f32, ink_h, text);
                // 中间夹着大段空白（另一列、快捷键）的组合不像一段文字
                let inner_gap = gaps[i..j].iter().copied().max().unwrap_or(0) as f32;
                if inner_gap > em * 1.1 && !has_double_space {
                    score += 0.7;
                }
                // 起点越靠后越可疑（同分时选前面的）
                score += si as f32 * 0.01;
                #[cfg(test)]
                if std::env::var("TA_INK_DEBUG").is_ok_and(|d| d == text) {
                    println!("    候选 段{i}..={j} x {}..{} 字号 {em:.1} 分 {score:.3}", u.x0, u.x1);
                }
                let room_l = if i > 0 { rs[i - 1].x1 + 2 } else { 0 };
                let room_r = if j + 1 < rs.len() { rs[j + 1].x0 - 2 } else { w as i32 };
                consider(Pick { lines: vec![u], room: (room_l.min(u.x0), room_r.max(u.x1)), score, em });
            }
        }
        band_runs.push(rs);
    }

    // 多行：自动换行的说明文字，连续几行一起比
    if bands.len() >= 2 && matches!(role, Role::Text | Role::Hyperlink | Role::ToolTip | Role::StatusBar | Role::ListItem | Role::Button) {
        for a in 0..bands.len() {
            for b in a + 1..bands.len() {
                let lines: Vec<Run> = band_runs[a..=b].iter().filter(|rs| !rs.is_empty()).map(|rs| union(rs)).collect();
                if lines.len() != b - a + 1 {
                    continue;
                }
                let hs: Vec<f32> = lines.iter().map(|l| (l.bot - l.top) as f32).collect();
                let typical = median(hs.clone());
                // 各行高度相近、行距不超过一行高
                let even = hs.iter().all(|&x| x > typical * 0.6 && x < typical * 1.6)
                    && lines.windows(2).all(|p| (p[1].top - p[0].bot) as f32 <= typical * 1.2);
                if !even {
                    continue;
                }
                let total: f32 = lines.iter().map(|l| (l.x1 - l.x0) as f32).sum();
                let score = width_score(total, typical, text);
                consider(Pick { lines, room: (0, w as i32), score, em: em_of(typical, text) });
            }
        }
    }

    best.filter(|b| b.score <= MAX_SCORE && b.em >= MIN_EM)
}

/// 文字色：与底色差异接近最大的笔画核心像素的平均（抗锯齿的浅边会把颜色拉灰）
fn text_color(image: &RgbaImage, r: IRect, bg: Rgb) -> Rgb {
    let mut px: Vec<(u32, Rgb)> = Vec::new();
    let step = if r.area() > 40_000 { 2 } else { 1 };
    for y in (r.y..r.bottom()).step_by(step) {
        for x in (r.x..r.right()).step_by(step) {
            let c = pixel(image, x, y);
            px.push((dist(c, bg), c));
        }
    }
    px.sort_by(|a, b| b.0.cmp(&a.0));
    let peak = px.get(px.len() / 100).map_or(0, |p| p.0);
    if peak < 40 {
        return if luma(bg) > 128 { [0, 0, 0] } else { [255, 255, 255] };
    }
    // 各通道取中位数：ClearType 的彩色边会把平均值带偏（黑字变成暗红、暗蓝）
    let mut take: Vec<Rgb> = px.iter().take_while(|p| p.0 * 100 >= peak * 80).map(|p| p.1).collect();
    let mid = take.len() / 2;
    [0, 1, 2].map(|i| {
        take.sort_by_key(|c| c[i]);
        take[mid][i]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const DARK: Rgba<u8> = Rgba([30, 30, 30, 255]);

    fn canvas(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, WHITE)
    }

    fn fill(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, c: Rgba<u8>) {
        for yy in y..y + h {
            for xx in x..x + w {
                img.put_pixel(xx as u32, yy as u32, c);
            }
        }
    }

    /// 画一行"假文字"：`n` 个字母宽 `cw`、间隔 1 像素，单词之间空 `space` 像素；升部高 `h`
    fn fake_text(img: &mut RgbaImage, x: i32, y: i32, words: &[usize], cw: i32, h: i32, space: i32) -> i32 {
        let mut cx = x;
        for (k, &n) in words.iter().enumerate() {
            if k > 0 {
                cx += space;
            }
            for _ in 0..n {
                fill(img, cx, y, cw - 1, h, DARK);
                cx += cw;
            }
        }
        cx
    }

    #[test]
    fn 估计宽度与墨迹高度比例() {
        assert!((text_width_em("OK") - 1.24).abs() < 0.01);
        assert_eq!(line_ratio("mean"), 0.52);
        assert_eq!(line_ratio("Check"), 0.73);
        assert_eq!(line_ratio("Display"), 0.93);
        assert_eq!(line_ratio("设置"), 0.9);
    }

    #[test]
    fn 纯文字标签贴住墨迹() {
        // 12px 字号："Settings" 约 4.4em ≈ 53px，墨迹高 0.93em ≈ 11px
        let mut img = canvas(200, 40);
        let end = fake_text(&mut img, 20, 14, &[8], 7, 11, 4);
        let p = place(&img, IRect { x: 10, y: 10, w: 150, h: 20 }, Role::Text, "Settings").unwrap();
        assert!((p.block.x - 19.0).abs() <= 2.0, "{:?}", p.block);
        assert!((p.block.x + p.block.w - end as f32).abs() <= 3.0);
        assert_eq!(p.block.align, "left");
        assert_eq!(p.block.bg, "#ffffff");
        assert_eq!(p.block.fg, "#1e1e1e");
        assert!(p.block.font > 10.0 && p.block.font < 16.0, "{}", p.block.font);
    }

    #[test]
    fn 复选框的方框不盖() {
        // 方框 13×13，隔 5px 是文字 "Download in background"（约 10.4em）
        let mut img = canvas(300, 40);
        fill(&mut img, 10, 10, 13, 13, DARK);
        fill(&mut img, 12, 12, 9, 9, WHITE);
        let text_x = 28;
        let end = fake_text(&mut img, text_x, 12, &[8, 2, 10], 6, 9, 4);
        let p = place(&img, IRect { x: 8, y: 6, w: 260, h: 22 }, Role::CheckBox, "Download in background").unwrap();
        assert!(p.block.x >= 23.0, "色块不能盖住方框：{:?}", p.block);
        assert!((p.block.x + p.block.w - end as f32).abs() <= 3.0);
        assert!(p.room_x >= 23.0, "扩展范围也不能越过方框：{}", p.room_x);
    }

    #[test]
    fn 单选圆圈前压着别的字时圆圈也不盖() {
        // 控件范围往左多包了一截，压到前一个控件最后一个字的尾巴；隔 20px 是比字高的圆圈，再隔 12px 是文字
        let mut img = canvas(260, 40);
        fill(&mut img, 0, 12, 12, 14, DARK);
        fill(&mut img, 32, 8, 22, 22, DARK);
        fill(&mut img, 36, 12, 14, 14, WHITE);
        let end = fake_text(&mut img, 66, 12, &[7], 6, 11, 4);
        let p = place(&img, IRect { x: 0, y: 4, w: 200, h: 30 }, Role::RadioButton, "Custom place").unwrap();
        assert!(p.block.x >= 54.0, "色块不能盖住圆圈：{:?}", p.block);
        assert!((p.block.x + p.block.w - end as f32).abs() <= 3.0, "{:?}", p.block);
    }

    #[test]
    fn 几块拼成的图标不盖() {
        // 功能区"剪切"：剪刀图标由两片组成（隔 1 像素），比文字高；隔 7 像素是两个汉字
        let mut img = canvas(120, 30);
        fill(&mut img, 6, 4, 4, 15, DARK);
        fill(&mut img, 11, 4, 4, 15, DARK);
        fill(&mut img, 22, 6, 11, 11, DARK);
        fill(&mut img, 35, 6, 11, 11, DARK);
        let p = place(&img, IRect { x: 0, y: 0, w: 50, h: 22 }, Role::Button, "剪切").unwrap();
        assert!(p.block.x >= 16.0, "{:?}", p.block);
        assert!(p.room_x >= 16.0);
    }

    #[test]
    fn 菜单项不盖快捷键() {
        // "New" 在左，"Ctrl+N" 远在右侧
        let mut img = canvas(300, 30);
        fake_text(&mut img, 40, 9, &[3], 7, 10, 4);
        fake_text(&mut img, 200, 9, &[6], 7, 10, 4);
        let p = place(&img, IRect { x: 0, y: 2, w: 280, h: 24 }, Role::MenuItem, "New").unwrap();
        assert!(p.block.x >= 36.0 && p.block.x + p.block.w <= 66.0, "{:?}", p.block);
        assert!(p.room_x + p.room_w <= 200.0);
    }

    #[test]
    fn 按钮文字居中且去掉边框() {
        let mut img = canvas(200, 50);
        // 按钮边框
        fill(&mut img, 10, 10, 120, 1, DARK);
        fill(&mut img, 10, 39, 120, 1, DARK);
        fill(&mut img, 10, 10, 1, 30, DARK);
        fill(&mut img, 129, 10, 1, 30, DARK);
        // "Cancel" 约 3.1em，字号 14 → 44px，居中
        let start = 70 - 22;
        fake_text(&mut img, start, 20, &[6], 7, 10, 4);
        let p = place(&img, IRect { x: 10, y: 10, w: 120, h: 30 }, Role::Button, "Cancel").unwrap();
        assert_eq!(p.block.align, "center");
        assert!(p.block.x > 40.0 && p.block.x + p.block.w < 100.0, "{:?}", p.block);
        // 按钮的文字范围不伸出边框
        assert!(p.room_x >= 10.0 && p.room_x + p.room_w <= 130.0, "{} {}", p.room_x, p.room_w);
        // 按钮比一行字高一截：放不下时可以用满按钮高度（留出边框）
        assert!(p.room_y > 10.0 && p.room_y <= p.block.y, "{}", p.room_y);
        assert!(p.room_y + p.room_h < 40.0 && p.room_h > p.block.h, "{}", p.room_h);
    }

    #[test]
    fn 自动换行的说明整段贴() {
        let mut img = canvas(300, 80);
        // 三行，每行约 22 个字母宽 6px
        for (k, words) in [[5usize, 6, 7], [6, 5, 6], [4, 3, 0]].iter().enumerate() {
            let ws: Vec<usize> = words.iter().copied().filter(|&n| n > 0).collect();
            fake_text(&mut img, 10, 8 + k as i32 * 18, &ws, 6, 11, 4);
        }
        let text = "Experimental features may be unstable and could change without any notice";
        let p = place(&img, IRect { x: 5, y: 4, w: 280, h: 60 }, Role::Text, text).unwrap();
        assert_eq!(p.block.lines, 3, "{:?}", p.block);
        assert!((p.block.pitch - 18.0).abs() < 0.5);
    }

    #[test]
    fn 控件刚好包住文字时译文可伸到旁边的空白() {
        // 侧栏标签：控件范围刚好包住 "Settings"，右边是同样底色的空白，再往右有个红点
        let mut img = RgbaImage::from_pixel(300, 40, Rgba([240, 243, 248, 255]));
        // 像笔画的假字母：一竖加一小横，每个 7px 宽
        let letters = |img: &mut RgbaImage, x: i32, n: i32| {
            for i in 0..n {
                fill(img, x + i * 7, 14, 2, 11, DARK);
                fill(img, x + i * 7 + 2, 19, 3, 1, DARK);
            }
        };
        letters(&mut img, 20, 8);
        fill(&mut img, 150, 17, 6, 6, Rgba([230, 60, 60, 255]));
        let elem = IRect { x: 19, y: 10, w: 56, h: 20 };
        let p = place(&img, elem, Role::Text, "Settings").unwrap();
        assert_eq!(p.block.lines, 1);
        assert!(p.room_x <= 20.0, "{}", p.room_x);
        let right = p.room_x + p.room_w;
        assert!(right > 120.0, "应伸到控件外：{right}");
        assert!(right <= 150.0 - 3.0, "不能碰到红点：{right}");

        // 控件范围切在最后一个字母的笔画上：那是文字自己的边，照样能伸出去
        let cut = IRect { x: 19, y: 10, w: 52, h: 20 };
        let p = place(&img, cut, Role::Text, "Settings").unwrap();
        assert!(p.room_x + p.room_w > 120.0, "{}", p.room_x + p.room_w);

        // 右边紧挨着别的字：伸不出去
        letters(&mut img, 80, 3);
        let p = place(&img, elem, Role::Text, "Settings").unwrap();
        assert!(p.room_x + p.room_w <= 80.0, "{}", p.room_x + p.room_w);
    }

    #[test]
    fn 没有墨迹不贴() {
        let img = canvas(100, 40);
        assert!(place(&img, IRect { x: 0, y: 0, w: 100, h: 40 }, Role::Text, "Hidden").is_none());
    }

    #[test]
    fn 深色底浅色字() {
        let mut img = RgbaImage::from_pixel(160, 30, Rgba([32, 32, 36, 255]));
        fake_text(&mut img, 10, 9, &[4], 7, 11, 4);
        for y in 9..20 {
            for x in 10..40 {
                if img.get_pixel(x, y).0[0] == 30 {
                    img.put_pixel(x, y, Rgba([235, 235, 235, 255]));
                }
            }
        }
        let p = place(&img, IRect { x: 0, y: 0, w: 160, h: 30 }, Role::Text, "Help").unwrap();
        assert_eq!(p.block.bg, "#202024");
        assert_eq!(p.block.fg, "#ebebeb");
    }
}
