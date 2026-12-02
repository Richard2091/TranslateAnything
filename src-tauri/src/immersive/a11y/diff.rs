//! 画面变化检测：有些程序换页、换内容时不发任何系统事件（如 ToDesk 用的 Sciter 界面），
//! 只靠事件会一直贴着上一页的译文。用户点击、按键之后截一张图，和上次读取无障碍树时的画面比，
//! 变化碰到了原来的文字、或者变化面积不小，就重读一次。
//!
//! 截图按 `CELL`×`CELL` 的格子各算一个摘要，只比较摘要，一张整窗截图算一次约 1–2 ms。

use super::IRect;
use image::RgbaImage;

/// 格子边长（物理像素）
const CELL: u32 = 16;
/// 没碰到原来的文字时，变化的格子占到这么多（百分比）才算换了内容：输入框里打字、光标闪烁不算
const AREA_PERCENT: usize = 2;

/// 一张截图的指纹
pub struct Print {
    w: u32,
    h: u32,
    cols: u32,
    cells: Vec<u64>,
}

impl Print {
    pub fn of(image: &RgbaImage) -> Self {
        let (w, h) = image.dimensions();
        let cols = w.div_ceil(CELL);
        let rows = h.div_ceil(CELL);
        let mut cells = vec![0xcbf2_9ce4_8422_2325u64; (cols * rows) as usize];
        for (y, row) in image.rows().enumerate() {
            let base = (y as u32 / CELL * cols) as usize;
            for (x, p) in row.enumerate() {
                let c = &mut cells[base + (x as u32 / CELL) as usize];
                *c = (*c ^ u32::from_le_bytes(p.0) as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        Self { w, h, cols, cells }
    }

    fn cell_rect(&self, i: usize) -> IRect {
        let (cx, cy) = (i as u32 % self.cols, i as u32 / self.cols);
        IRect { x: (cx * CELL) as i32, y: (cy * CELL) as i32, w: CELL as i32, h: CELL as i32 }
    }
}

/// 画面跟 `base` 比是不是换了内容、该重读无障碍树：
/// 变化碰到了原来贴译文的文字（`blocks`），或者变化面积不小（出现了新内容）。
/// `ignore` 里的范围不算（鼠标所在控件的悬停底色）。窗口尺寸变了一律算
pub fn content_changed(base: &Print, now: &Print, blocks: &[IRect], ignore: &[IRect]) -> bool {
    if (base.w, base.h) != (now.w, now.h) {
        return true;
    }
    let mut changed = 0;
    for (i, (a, b)) in base.cells.iter().zip(&now.cells).enumerate() {
        if a == b {
            continue;
        }
        let r = base.cell_rect(i);
        if ignore.iter().any(|g| g.intersect(&r).area() > 0) {
            continue;
        }
        if blocks.iter().any(|b| b.intersect(&r).area() > 0) {
            return true;
        }
        changed += 1;
    }
    changed * 100 >= base.cells.len() * AREA_PERCENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn fill(img: &mut RgbaImage, r: IRect, c: [u8; 4]) {
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                img.put_pixel(x as u32, y as u32, Rgba(c));
            }
        }
    }

    const R: fn(i32, i32, i32, i32) -> IRect = |x, y, w, h| IRect { x, y, w, h };

    #[test]
    fn 换页和悬停() {
        let mut img = RgbaImage::from_pixel(400, 300, Rgba([255, 255, 255, 255]));
        let label = R(20, 20, 80, 20);
        fill(&mut img, label, [0, 0, 0, 255]);
        let base = Print::of(&img);
        let blocks = [label];
        assert!(!content_changed(&base, &Print::of(&img), &blocks, &[]), "没变");

        // 光标在输入框里闪：变化很小、没碰到文字
        let mut caret = img.clone();
        fill(&mut caret, R(300, 200, 1, 14), [0, 0, 0, 255]);
        assert!(!content_changed(&base, &Print::of(&caret), &blocks, &[]));

        // 悬停：鼠标所在控件变了底色，不算
        let mut hover = img.clone();
        fill(&mut hover, R(10, 15, 100, 30), [230, 235, 245, 255]);
        assert!(content_changed(&base, &Print::of(&hover), &blocks, &[]));
        assert!(!content_changed(&base, &Print::of(&hover), &blocks, &[R(10, 15, 100, 30)]));

        // 换页：原来的文字没了
        let mut page = img.clone();
        fill(&mut page, label, [255, 255, 255, 255]);
        assert!(content_changed(&base, &Print::of(&page), &blocks, &[]));

        // 空白处出现一大片新内容
        let mut more = img.clone();
        fill(&mut more, R(150, 100, 200, 120), [40, 40, 40, 255]);
        assert!(content_changed(&base, &Print::of(&more), &blocks, &[]));

        // 窗口尺寸变了
        assert!(content_changed(&base, &Print::of(&RgbaImage::new(401, 300)), &blocks, &[]));
    }
}
