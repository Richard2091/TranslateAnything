// 沉浸模式贴译文的覆盖层：与目标程序窗口重合，按后端推送的版面在原文位置贴上译文。
// 坐标都是物理像素、相对窗口外框左上角（见 immersive/a11y/mod.rs）
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { css, fitText, px, type Fit, type FitBlock } from "../frame/fit";

interface Block extends FitBlock {
  x: number;
  y: number;
  lines: number;
  align: "left" | "center";
  bg: string;
  fg: string;
  source: string;
  /** 译文放不下时可以左右扩展到的范围 */
  room_x: number;
  room_w: number;
}

interface Payload {
  visible: boolean;
  blocks: Block[];
}

const blocksEl = document.getElementById("blocks")!;
const fitCache = new Map<string, Fit>();

// ── 译文显现动效（与翻译框一致）：新出现或换了内容的块才淡入，重绘不重播 ──
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
const REVEAL_MS = 280;
const REVEAL_STAGGER = 30;
const REVEAL_MAX_STAGGER = 8;
let revealed = new Map<string, number>();

const keyOf = (b: Block) => `${Math.round(b.x / 8)}|${Math.round(b.y / 8)}|${b.text}`;

/**
 * 译文比原文长、放不下时：先在控件范围内把色块加宽（居中的向两边、左对齐的向右）——
 * 单行的加到刚好放下，多行的（功能区大按钮下的两行字）直接用满控件宽度；还放不下再交给 fitText 缩小字号
 */
function widen(el: HTMLElement, b: Block): Block {
  if (b.room_w <= b.w) return b;
  el.style.width = "max-content";
  el.style.fontSize = `${css(b.font)}px`;
  const natural = el.getBoundingClientRect().width * window.devicePixelRatio + 4;
  if (natural <= b.w) return b;
  const w = b.lines === 1 ? Math.min(natural, b.room_w) : b.room_w;
  const roomRight = b.room_x + b.room_w;
  const ideal = b.align === "center" ? b.x + b.w / 2 - w / 2 : b.x;
  const x = Math.max(b.room_x, Math.min(ideal, roomRight - w));
  return { ...b, x, w };
}

function render(p: Payload | null) {
  if (!p || !p.visible) {
    blocksEl.replaceChildren();
    revealed = new Map();
    return;
  }
  const now = performance.now();
  const next = new Map<string, number>();
  let fresh = 0;
  const frag = document.createDocumentFragment();
  const placed: [HTMLElement, Block][] = [];
  for (const b of p.blocks) {
    if (!b.text) continue;
    const el = document.createElement("div");
    el.className = "block";
    el.textContent = b.text;
    Object.assign(el.style, {
      background: b.bg,
      boxShadow: `0 0 1px ${b.bg}`,
      color: b.fg,
      fontWeight: String(b.weight),
      textAlign: b.align,
    });
    const key = keyOf(b);
    let start = revealed.get(key);
    if (start === undefined) start = now + Math.min(fresh++, REVEAL_MAX_STAGGER) * REVEAL_STAGGER;
    next.set(key, start);
    if (!reducedMotion && now < start + REVEAL_MS) {
      el.classList.add("reveal");
      el.style.animationDelay = `${start - now}ms`;
    }
    frag.appendChild(el);
    placed.push([el, b]);
  }
  revealed = next;
  blocksEl.replaceChildren(frag);
  // 先挂进页面才能量尺寸
  for (const [el, raw] of placed) {
    const b = widen(el, raw);
    Object.assign(el.style, { left: px(b.x), top: px(b.y), width: px(b.w), height: px(b.h) });
    fitText(el, b, fitCache);
  }
}

// 只收发给本窗口的：全局 listen 默认会收到发给所有覆盖层的版面
getCurrentWebviewWindow().listen<Payload>("paste", (e) => render(e.payload));
// 页面加载前后端可能已经推过版面：主动取一次
invoke<Payload | null>("paste_ready").then(render, console.error);
