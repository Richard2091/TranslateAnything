//! 从无障碍树里挑出要翻译的界面文字。
//!
//! 实测（docs/04-客户端框架实测.md）要过滤的噪声：
//! - 输入框、文档、下拉框里是用户数据，整棵子树都不碰；表格数据行同理；
//! - 滚动条、标题栏按钮等系统元素；
//! - 容器控件（WinForms 的面板等）的名字会继承相邻标签的文字：只收文字类控件，容器一律不要；
//! - WPF 按钮里还嵌着一层同样文字的 Text：同名的祖先让给最里层，位置更准；
//! - 句子里的超链接（"阅读 文档 了解更多"）：外层整句已经要翻，里面的片段不再单独贴。

use super::{IRect, Node, Role};

/// 一条要翻译的界面文字
#[derive(Debug, Clone, PartialEq)]
pub struct Cand {
    pub text: String,
    pub role: Role,
    /// 元素范围（物理像素，相对窗口外框左上角）
    pub rect: IRect,
}

/// 名字就是界面上显示的文字、可以直接贴译文的控件
fn texty(role: Role) -> bool {
    matches!(
        role,
        Role::Text
            | Role::Button
            | Role::MenuItem
            | Role::TabItem
            | Role::CheckBox
            | Role::RadioButton
            | Role::ListItem
            | Role::TreeItem
            | Role::HeaderItem
            | Role::Hyperlink
            | Role::SplitButton
            | Role::StatusBar
            | Role::ToolTip
    )
}

/// 整棵子树都不碰的元素
fn blocks_subtree(role: Role) -> bool {
    matches!(role, Role::Edit | Role::Document | Role::ComboBox | Role::DataItem | Role::ScrollBar | Role::TitleBar)
}

/// 图标按钮的最大边长（96 DPI 下的像素；工具栏图标按钮一般 22～28）
const ICON_BUTTON: f32 = 34.0;

/// 太长的名字多半是程序把整段内容塞进了无障碍名（日志、帮助文档），贴上去也没法排版
const MAX_CHARS: usize = 600;

/// `nodes` 是平台层按深度优先给出的整棵树，`win` 是窗口外框（屏幕坐标）
pub fn candidates(nodes: &[Node], win: IRect, scale: f32) -> Vec<Cand> {
    let n = nodes.len();
    let mut blocked = vec![false; n];
    let mut keep = vec![false; n];
    for (i, node) in nodes.iter().enumerate() {
        blocked[i] = blocks_subtree(node.role) || node.parent.is_some_and(|p| p < i && blocked[p]);
        if blocked[i] || node.offscreen || !texty(node.role) {
            continue;
        }
        // 单个字的名字多半是数字键、符号键、图标的说明（计算器的"七"画的是 7），不贴
        let text = node.name.trim();
        let len = text.chars().count();
        if !(2..=MAX_CHARS).contains(&len) || !text.chars().any(char::is_alphabetic) {
            continue;
        }
        let r = node.rect;
        if r.w < 4 || r.h < 4 {
            continue;
        }
        // 小的近似正方形按钮是图标按钮（加粗、上标、保存），名字是说明，画出来的不是字
        let square = (0.75..=1.3).contains(&(r.w as f32 / r.h as f32));
        if matches!(node.role, Role::Button | Role::SplitButton) && square && (r.w.max(r.h) as f32) <= ICON_BUTTON * scale {
            continue;
        }
        // 大半在窗口外的（滚出去了但没标记 offscreen）不要
        let vis = r.intersect(&win);
        if vis.area() * 2 < r.area() {
            continue;
        }
        keep[i] = true;
    }

    let ancestors = |mut i: usize| {
        std::iter::from_fn(move || {
            let p = nodes[i].parent.filter(|&p| p < i)?;
            i = p;
            Some(p)
        })
    };
    let same = |a: &str, b: &str| a.trim() == b.trim();

    // 同名的祖先让给最里层；句子里的片段让给外层整句；
    // 里面另有不相干文字的祖先，它的名字多半不是画出来的字（状态栏、行容器继承来的名字），不要
    let mut drop = vec![false; n];
    for i in (0..n).filter(|&i| keep[i]) {
        for a in ancestors(i).filter(|&a| keep[a]) {
            let (inner, outer) = (nodes[i].name.trim(), nodes[a].name.trim());
            if !same(inner, outer) && outer.contains(inner) {
                drop[i] = true;
            } else if same(inner, outer) || !matches!(nodes[a].role, Role::TreeItem | Role::MenuItem) {
                // 树节点、菜单项本来就层层嵌套，子项文字与父项无关是正常的
                drop[a] = true;
            }
        }
    }

    let mut out: Vec<Cand> = Vec::new();
    for i in (0..n).filter(|&i| keep[i] && !drop[i]) {
        let node = &nodes[i];
        let rect = node.rect.intersect(&win).offset(-win.x, -win.y);
        // 不相干的两个元素文字相同、位置几乎重合（同一段文字被暴露了两次）：只留一个
        let dup = out.iter().any(|c| {
            same(&c.text, &node.name) && {
                let inter = c.rect.intersect(&rect).area();
                inter * 10 >= c.rect.area().min(rect.area()) * 8
            }
        });
        if !dup {
            out.push(Cand { text: node.name.trim().to_string(), role: node.role, rect });
        }
    }
    out.sort_by_key(|c| (c.rect.y, c.rect.x));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, role: Role, rect: (i32, i32, i32, i32), parent: Option<usize>) -> Node {
        Node { name: name.into(), role, rect: IRect { x: rect.0, y: rect.1, w: rect.2, h: rect.3 }, offscreen: false, parent }
    }

    const WIN: IRect = IRect { x: 100, y: 100, w: 800, h: 600 };

    #[test]
    fn 只收文字控件并换成窗口坐标() {
        let nodes = vec![
            node("Demo", Role::Other, (100, 100, 800, 600), None),
            node("Choose how updates are installed", Role::Other, (110, 110, 300, 200), Some(0)), // 面板继承的名字
            node("Check for updates", Role::Button, (120, 150, 180, 28), Some(1)),
            node("Proxy server address", Role::Text, (120, 200, 160, 20), Some(1)),
        ];
        let c = candidates(&nodes, WIN, 1.0);
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Check for updates", "Proxy server address"]);
        assert_eq!(c[0].rect, IRect { x: 20, y: 50, w: 180, h: 28 });
    }

    #[test]
    fn 输入框和表格里的不碰() {
        let nodes = vec![
            node("Window", Role::Other, (100, 100, 800, 600), None),
            node("Search", Role::Edit, (110, 110, 200, 24), Some(0)),
            node("Recent files", Role::Text, (112, 112, 100, 20), Some(1)),
            node("Row 1", Role::DataItem, (110, 200, 500, 24), Some(0)),
            node("Pending", Role::Text, (300, 202, 60, 20), Some(3)),
            node("Status", Role::HeaderItem, (300, 170, 60, 24), Some(0)),
        ];
        let c = candidates(&nodes, WIN, 1.0);
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Status"]);
    }

    #[test]
    fn 同名嵌套留最里层_句中链接让给整句() {
        let nodes = vec![
            node("Window", Role::Other, (100, 100, 800, 600), None),
            node("OK", Role::Button, (120, 120, 80, 30), Some(0)),
            node("OK", Role::Text, (145, 128, 20, 14), Some(1)),
            node("Read the docs for more", Role::Text, (120, 200, 200, 20), Some(0)),
            node("docs", Role::Hyperlink, (180, 200, 30, 20), Some(3)),
        ];
        let c = candidates(&nodes, WIN, 1.0);
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].text.as_str(), c[0].role), ("OK", Role::Text));
        assert_eq!(c[1].text, "Read the docs for more");
    }

    #[test]
    fn 小图标按钮不要() {
        let nodes = vec![
            node("Window", Role::Other, (100, 100, 800, 600), None),
            node("上标", Role::Button, (120, 120, 24, 22), Some(0)),
            node("粘贴", Role::SplitButton, (150, 120, 42, 39), Some(0)), // 功能区大按钮下半截：带文字
            node("确定", Role::Button, (200, 120, 75, 23), Some(0)),
        ];
        let c = candidates(&nodes, WIN, 1.0);
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["粘贴", "确定"]);
        // 150% 缩放下图标按钮也跟着变大
        let big = vec![node("Window", Role::Other, (100, 100, 800, 600), None), node("上标", Role::Button, (120, 120, 36, 33), Some(0))];
        assert!(candidates(&big, WIN, 1.5).is_empty());
    }

    #[test]
    fn 名字是继承来的容器不要() {
        // WinForms 状态栏的名字继承了别处的文字，真正显示的是里面的标签
        let nodes = vec![
            node("Window", Role::Other, (100, 100, 800, 600), None),
            node("Experimental features may be unstable", Role::StatusBar, (108, 670, 784, 22), Some(0)),
            node("All changes saved", Role::Text, (109, 673, 112, 17), Some(1)),
        ];
        let c = candidates(&nodes, WIN, 1.0);
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["All changes saved"]);
    }

    #[test]
    fn 滚出窗口和没有字母的不要() {
        let mut hidden = node("Hidden item", Role::ListItem, (120, 300, 100, 20), Some(0));
        hidden.offscreen = true;
        let nodes = vec![
            node("Window", Role::Other, (100, 100, 800, 600), None),
            hidden,
            node("Far away", Role::ListItem, (120, 690, 100, 40), Some(0)),
            node("123 / 456", Role::Text, (120, 140, 100, 20), Some(0)),
            node("Visible", Role::ListItem, (120, 160, 100, 20), Some(0)),
        ];
        let c = candidates(&nodes, WIN, 1.0);
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Visible"]);
    }
}
