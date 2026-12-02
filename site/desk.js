// 首屏的模拟桌面：在网页里直接体验悬浮窗模式和沉浸模式。
//
// 画面里的"外文"和译文都是事先写好的（i18n/<语言>.json 的 desk），网页里不做识别、不调翻译接口。
// 交互照真实软件还原：框选 → 识别框里的文字 → 译文按原位置盖上去；拖动、缩放后重新识别；
// 字幕变了实时刷新；数字、文件名、已经是目标语言的文字按过滤规则跳过；
// 沉浸模式把"笔记"软件的界面直接换成译文。翻译框的外观和工具条照搬软件里的 src/frame/。
//
// 画布按设计尺寸排版、整体缩放（见 style.css 的"模拟桌面"），这里的坐标都是设计尺寸下的像素。

const LAYOUTS = { wide: { w: 1120, h: 640 }, compact: { w: 480, h: 920 } };
/** 容器窄于这个宽度时换成竖排的画布 */
const COMPACT_BELOW = 700;
/** 选区小于这个尺寸不建翻译框 */
const MIN_W = 40;
const MIN_H = 24;
/** 新框、移动后的"识别"耗时；字幕变化等实时刷新的耗时 */
const RECOGNIZE_MS = 520;
const REFRESH_MS = 280;
/** 移动、缩放停下后再等这么久才显示译文（与软件的 SETTLE_MS 一致） */
const SETTLE_MS = 200;
/** 字幕换句的间隔 */
const SUB_EVERY = 3800;
const SUB_COUNT = 4;

const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
const coarse = matchMedia("(pointer: coarse)").matches;

// 工具条图标，与 frame.html 一致
const ICON = {
  move: '<svg viewBox="0 0 24 24" aria-hidden="true"><g class="fill"><circle cx="9" cy="6" r="1.5"/><circle cx="15" cy="6" r="1.5"/><circle cx="9" cy="12" r="1.5"/><circle cx="15" cy="12" r="1.5"/><circle cx="9" cy="18" r="1.5"/><circle cx="15" cy="18" r="1.5"/></g></svg>',
  mode: '<svg class="i-pointer" viewBox="0 0 24 24" aria-hidden="true"><path d="m5 3 14 9-6.5 1.1-3.1 6.4z"/></svg><svg class="i-hand" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 13V6a1.5 1.5 0 0 1 3 0v5-6a1.5 1.5 0 0 1 3 0v6-4a1.5 1.5 0 0 1 3 0v5-2a1.5 1.5 0 0 1 3 0v4.5a6.5 6.5 0 0 1-6.5 6.5h-1a6 6 0 0 1-5-2.7l-3.3-5a1.6 1.6 0 0 1 2.5-2L8 13z"/></svg>',
  orig: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/></svg>',
  pause: '<svg class="i-pause" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5v14M15 5v14"/></svg><svg class="i-play" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4.5v15l12-7.5z"/></svg>',
  close: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>',
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const easeInOut = (k) => (k < 0.5 ? 2 * k * k : 1 - (-2 * k + 2) ** 2 / 2);

function node(tag, cls, html) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (html) n.innerHTML = html;
  return n;
}

/** 两点围成的矩形 */
const span = (a, b) => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) });
const near = (a, b) => Math.abs(a.x - b.x) < 0.5 && Math.abs(a.y - b.y) < 0.5 && Math.abs(a.w - b.w) < 0.5 && Math.abs(a.h - b.h) < 0.5;

/** 颜色字符串的不透明度（解析不了的当作不透明） */
function alphaOf(color) {
  const m = color.match(/rgba?\(([^)]+)\)/);
  if (!m) return color === "transparent" ? 0 : 1;
  const parts = m[1].split(/[\s,/]+/).filter(Boolean);
  if (parts.length < 4) return 1;
  return parts[3].endsWith("%") ? parseFloat(parts[3]) / 100 : parseFloat(parts[3]);
}

/**
 * 初始化模拟桌面；页面上没有它时返回 null。
 * 返回的 setData(t, data) 用于载入或切换界面语言（会把桌面恢复到初始状态）。
 */
export function createDesk() {
  const wrap = document.getElementById("desk-wrap");
  if (!wrap) return null;
  const $ = (id) => document.getElementById(id);
  const desk = $("desk");
  const layer = $("desk-layer");
  const selLayer = $("desk-select-layer");
  const hintEl = selLayer.querySelector(".ta-hint");
  const rectEl = selLayer.querySelector(".ta-rect");
  const sizeEl = selLayer.querySelector(".ta-size");
  const ghost = $("desk-ghost");
  const statusEl = $("desk-status");
  const btnSelect = $("desk-select");
  const swImmersive = $("desk-immersive");
  const btnReset = $("desk-reset");
  const taken = $("desk-taken");
  const subEl = $("desk-sub");
  const btnPlay = $("desk-play");
  const video = desk.querySelector(".w-video");
  const board = $("desk-board");

  let t = (k) => k;
  let data = { lang: {}, src: {}, dst: {} };
  const S = {
    layout: "wide",
    scale: 1,
    frames: [],
    z: 1,
    immersive: false,
    selecting: false,
    playing: true,
    sub: 0,
    subTimer: 0,
    visible: false,
    user: false, // 访客动过手：不再自动演示
    auto: null, // 正在进行的自动演示
    autoQueued: false,
    hoverTimer: 0,
  };

  // ───────── 文字 ─────────

  const groupOf = (k) => k.split(".")[0];

  /** 让元素显示原文（src）或译文（dst） */
  function show(el, which) {
    const k = el.dataset.k;
    el.textContent = (which === "dst" ? data.dst[k] : data.src[k]) ?? "";
    el.lang = which === "dst" ? data.lang.dst || "" : data.lang[groupOf(k)] || "";
    el.dataset.shown = which;
  }

  const ready = () => t(coarse ? "desk.readyTouch" : "desk.ready");

  function say(text) {
    statusEl.textContent = text;
  }

  // ───────── 坐标 ─────────

  const deskBox = () => desk.getBoundingClientRect();

  function toDesk(x, y, d = deskBox()) {
    return { x: (x - d.left) / S.scale, y: (y - d.top) / S.scale };
  }

  function boxOf(r, d) {
    return { x: (r.left - d.left) / S.scale, y: (r.top - d.top) / S.scale, w: r.width / S.scale, h: r.height / S.scale };
  }

  /** 文字本身占的区域（不含内边距），相当于识别出来的文字框 */
  function textRect(el, d = deskBox()) {
    const range = document.createRange();
    range.selectNodeContents(el);
    const r = range.getBoundingClientRect();
    return boxOf(r.width ? r : el.getBoundingClientRect(), d);
  }

  /** 限制在画布内：移动时保持大小，缩放时按各条边分别收住 */
  function clampMove(r) {
    const L = LAYOUTS[S.layout];
    const w = Math.min(r.w, L.w);
    const h = Math.min(r.h, L.h);
    return { x: Math.max(0, Math.min(r.x, L.w - w)), y: Math.max(0, Math.min(r.y, L.h - h)), w, h };
  }

  function clampEdges(left, top, right, bottom) {
    const L = LAYOUTS[S.layout];
    const l = Math.max(0, left);
    const tp = Math.max(0, top);
    const r = Math.min(L.w, right);
    const b = Math.min(L.h, bottom);
    return { x: l, y: tp, w: Math.max(0, r - l), h: Math.max(0, b - tp) };
  }

  // ───────── 识别：找出框里的文字 ─────────

  /** 译文块的底色：元素自己或最近的不透明祖先的背景色（data-bg 可以指定） */
  function bgOf(el) {
    for (let n = el; n && n !== desk; n = n.parentElement) {
      if (n.dataset.bg) return n.dataset.bg;
      const c = getComputedStyle(n).backgroundColor;
      if (alphaOf(c) >= 0.9) return c;
    }
    return getComputedStyle(desk).getPropertyValue("--win-bg").trim() || "#fff";
  }

  /** 框里的文字：上下框住大半、左右至少框住四成的算进来（框住一部分的整句照译）；跳过的按原因计数 */
  function scan(fr) {
    const d = deskBox();
    const items = [];
    const skipped = {};
    const seen = []; // 框里所有文字（含跳过的）的位置
    for (const el of desk.querySelectorAll("[data-k], [data-skip]")) {
      if (!el.getClientRects().length) continue; // 没显示出来（窄屏隐藏的侧栏）
      const r = textRect(el, d);
      if (r.w < 1 || r.h < 1) continue;
      const ix = Math.min(r.x + r.w, fr.x + fr.w) - Math.max(r.x, fr.x);
      const iy = Math.min(r.y + r.h, fr.y + fr.h) - Math.max(r.y, fr.y);
      if (iy < r.h * 0.75 || ix < r.w * 0.4) continue;
      seen.push(r);
      const why = el.dataset.skip || (el.dataset.shown === "dst" ? "lang" : "");
      if (why) {
        skipped[why] = (skipped[why] || 0) + 1;
        continue;
      }
      items.push({ el, r, text: el.textContent, right: 0 });
    }
    // 每段译文最多往右延伸到同一行右边下一段文字之前
    for (const it of items) {
      let right = fr.x + fr.w;
      for (const o of seen) {
        const sameRow = Math.min(o.y + o.h, it.r.y + it.r.h) - Math.max(o.y, it.r.y) > Math.min(o.h, it.r.h) * 0.5;
        if (o !== it.r && sameRow && o.x >= it.r.x + it.r.w - 1) right = Math.min(right, o.x - 6);
      }
      it.right = right - fr.x;
    }
    return { items, skipped };
  }

  function report(count, skipped) {
    const reasons = Object.entries(skipped);
    const total = reasons.reduce((s, [, n]) => s + n, 0);
    if (!count && !total) return say(t("desk.none"));
    let text = count ? t("desk.done", { n: count }) : t("desk.keepAll");
    if (total) text += t("desk.skipped", { n: total, why: reasons.map(([k]) => t(`desk.why.${k}`)).join(t("desk.sep")) });
    say(text);
  }

  // ───────── 翻译框 ─────────

  /** 译文块：盖住原文，字号、粗细、颜色、对齐照原文；放不下时缩小字号 */
  function makeBlock(f, it, delay) {
    const { el, r } = it;
    const cs = getComputedStyle(el);
    const size = parseFloat(cs.fontSize);
    const lineHeight = parseFloat(cs.lineHeight) || size * 1.3;
    const pad = 2;
    const multi = r.h > lineHeight * 1.5;
    const b = node("div", multi ? "ta-blk multi" : "ta-blk");
    const bg = bgOf(el);
    const align = cs.textAlign === "center" ? "center" : cs.textAlign === "right" || cs.textAlign === "end" ? "flex-end" : "flex-start";
    // 只框住一部分的文字：译文收进框里，不被框边裁掉
    const left = Math.max(0, r.x - f.rect.x - pad);
    const top = Math.max(0, r.y - f.rect.y - pad);
    const width = Math.min(r.x - f.rect.x + r.w + pad, f.rect.w) - left;
    const height = Math.min(r.y - f.rect.y + r.h + pad, f.rect.h) - top;
    Object.assign(b.style, {
      left: `${left}px`,
      top: `${top}px`,
      width: `${width}px`,
      height: `${height}px`,
      padding: `${pad}px`,
      background: bg,
      color: cs.color,
      fontSize: `${size}px`,
      fontWeight: cs.fontWeight,
      lineHeight: multi ? `${lineHeight}px` : "1.25",
      justifyContent: align,
      textAlign: cs.textAlign,
      boxShadow: `0 0 9px 3px ${bg}`,
      animationDelay: `${delay}ms`,
    });
    b.lang = data.lang.dst || "";
    b.textContent = data.dst[el.dataset.k] ?? "";
    return { b, size, left, width, center: align === "center", room: Math.max(left + width, it.right) };
  }

  /** 放不下时：单行的先往右延伸（居中的往两边），最多到同一行下一段文字或框边；还放不下再缩小字号 */
  function fit({ b, size, left, width, center, room }) {
    if (!b.classList.contains("multi") && b.scrollWidth > b.clientWidth + 1) {
      const want = b.scrollWidth + 2;
      const l = center ? Math.max(0, left - (want - width) / 2) : left;
      const w = Math.min(want, (center ? f_w(b) : room) - l);
      if (w > width) {
        b.style.left = `${l}px`;
        b.style.width = `${w}px`;
      }
    }
    let s = size;
    while ((b.scrollWidth > b.clientWidth + 1 || b.scrollHeight > b.clientHeight + 1) && s > size * 0.62) {
      s -= 0.5;
      b.style.fontSize = `${s}px`;
    }
  }

  /** 译文块所在翻译框的宽度 */
  function f_w(b) {
    return b.closest(".ta-frame")?.offsetWidth ?? Infinity;
  }

  /**
   * 识别并翻译框里的文字。
   * quiet：只重画变了的块（字幕换句、沉浸模式切换），不报结果。
   */
  function recognize(f, { ms = RECOGNIZE_MS, report: tell = false, quiet = false } = {}) {
    const gen = ++f.gen;
    clearTimeout(f.timer);
    const { items, skipped } = scan(f.rect);
    const keep = new Set();
    if (quiet) {
      for (const it of items) {
        const old = f.map.get(it.el);
        if (old && old.text === it.text && near(old.r, it.r)) keep.add(it.el);
      }
    }
    for (const [el, v] of f.map) {
      if (keep.has(el)) continue;
      v.b.remove();
      f.map.delete(el);
    }
    f.blocks.querySelectorAll(".ta-dot").forEach((d) => d.remove());
    const todo = items.filter((it) => !keep.has(it.el));
    if (!todo.length) {
      if (tell) report(items.length, skipped);
      return;
    }
    // 等待中：原文上画小圈，和软件一样
    for (const it of todo) {
      const dot = node("i", "ta-dot");
      Object.assign(dot.style, { left: `${Math.max(2, it.r.x - f.rect.x)}px`, top: `${it.r.y - f.rect.y + it.r.h / 2 - 6}px`, color: getComputedStyle(it.el).color });
      f.blocks.append(dot);
    }
    f.timer = setTimeout(() => {
      if (gen !== f.gen) return;
      f.blocks.querySelectorAll(".ta-dot").forEach((d) => d.remove());
      todo.forEach((it, i) => {
        const blk = makeBlock(f, it, reduced ? 0 : i * 30);
        const { b } = blk;
        f.blocks.append(b);
        fit(blk);
        f.map.set(it.el, { b, text: it.text, r: it.r });
      });
      if (tell) report(items.length, skipped);
    }, reduced ? 0 : ms);
  }

  function place(f) {
    Object.assign(f.root.style, { left: `${f.rect.x}px`, top: `${f.rect.y}px`, width: `${f.rect.w}px`, height: `${f.rect.h}px` });
  }

  function raise(f) {
    f.root.style.zIndex = String(++S.z);
  }

  /** 工具条按钮的文字和高亮跟着状态走 */
  function label(f) {
    const set = (b, key, on) => {
      b.setAttribute("aria-label", t(key));
      b.title = t(key);
      b.classList.toggle("on", !!on);
    };
    f.tools.setAttribute("aria-label", t("frame.toolbar"));
    set(f.btn.move, "frame.move");
    set(f.btn.mode, f.through ? "frame.toDrag" : "frame.toThrough", f.through);
    set(f.btn.orig, f.orig ? "frame.showTranslation" : "frame.showOriginal", f.orig);
    set(f.btn.pause, f.paused ? "frame.resume" : "frame.pause", f.paused);
    set(f.btn.close, "frame.close");
  }

  function makeFrame(rect, { tell = true } = {}) {
    const root = node("div", "ta-frame born fresh");
    const vis = node("div", "ta-vis");
    const blocks = node("div", "ta-blocks");
    vis.append(node("i", "ta-lens"), blocks, node("i", "ta-border"));
    const tools = node("div", "ta-tools");
    tools.setAttribute("role", "group");
    const btn = {};
    for (const act of ["move", "mode", "orig", "pause", "close"]) {
      const b = node("button", "", ICON[act]);
      b.type = "button";
      b.dataset.act = act;
      tools.append(b);
      btn[act] = b;
    }
    root.append(vis, tools);
    // 新建的框默认鼠标穿透（与软件的默认设置一致）
    const f = { root, vis, blocks, tools, btn, rect: clampMove(rect), through: true, orig: false, paused: false, gen: 0, timer: 0, settle: 0, map: new Map() };
    for (const dir of ["n", "s", "w", "e", "nw", "ne", "sw", "se"]) {
      const edge = node("i", "ta-edge");
      edge.dataset.dir = dir;
      edge.addEventListener("pointerdown", (e) => drag(f, e, dir));
      root.append(edge);
    }
    btn.move.addEventListener("pointerdown", (e) => drag(f, e, "move"));
    vis.addEventListener("pointerdown", (e) => {
      if (!f.through) drag(f, e, "move");
    });
    btn.mode.addEventListener("click", () => {
      f.through = !f.through;
      root.classList.toggle("drag", !f.through);
      label(f);
      say(t(f.through ? "desk.through" : "desk.dragMode"));
    });
    btn.orig.addEventListener("click", () => {
      f.orig = !f.orig;
      root.classList.toggle("orig", f.orig);
      label(f);
    });
    btn.pause.addEventListener("click", () => {
      f.paused = !f.paused;
      root.classList.toggle("paused", f.paused);
      label(f);
      say(t(f.paused ? "desk.paused" : "desk.resumed"));
      if (!f.paused) recognize(f, { ms: REFRESH_MS, quiet: true });
    });
    btn.close.addEventListener("click", () => closeFrame(f));
    root.addEventListener("pointerdown", () => raise(f), true);
    label(f);
    place(f);
    layer.append(root);
    S.frames.push(f);
    raise(f);
    setTimeout(() => root.classList.remove("born"), 700);
    setTimeout(() => root.classList.remove("fresh"), 3200);
    recognize(f, { report: tell });
    return f;
  }

  function closeFrame(f) {
    clearTimeout(f.timer);
    clearTimeout(f.settle);
    f.gen++;
    f.root.remove();
    S.frames = S.frames.filter((x) => x !== f);
    if (!S.frames.length) say(ready());
  }

  function clearFrames() {
    for (const f of [...S.frames]) closeFrame(f);
  }

  /** 拖动移动（dir = "move"）或拖边缩放；松手后重新识别 */
  function drag(f, e, dir) {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    userActed();
    raise(f);
    const target = e.currentTarget;
    target.setPointerCapture?.(e.pointerId);
    const p0 = toDesk(e.clientX, e.clientY);
    const r0 = { ...f.rect };
    let moved = false;
    const move = (ev) => {
      const p = toDesk(ev.clientX, ev.clientY);
      const dx = p.x - p0.x;
      const dy = p.y - p0.y;
      if (!moved) {
        if (Math.hypot(dx, dy) < 3) return;
        moved = true;
        f.gen++;
        clearTimeout(f.timer);
        clearTimeout(f.settle);
        f.root.classList.add("moving");
      }
      if (dir === "move") {
        f.rect = clampMove({ x: r0.x + dx, y: r0.y + dy, w: r0.w, h: r0.h });
      } else {
        let [l, tp, r, b] = [r0.x, r0.y, r0.x + r0.w, r0.y + r0.h];
        if (dir.includes("w")) l = Math.min(l + dx, r - MIN_W);
        if (dir.includes("e")) r = Math.max(r + dx, l + MIN_W);
        if (dir.includes("n")) tp = Math.min(tp + dy, b - MIN_H);
        if (dir.includes("s")) b = Math.max(b + dy, tp + MIN_H);
        f.rect = clampEdges(l, tp, r, b);
      }
      place(f);
    };
    const up = () => {
      target.removeEventListener("pointermove", move);
      target.removeEventListener("pointerup", up);
      target.removeEventListener("pointercancel", up);
      if (!moved) return;
      // 停下片刻再显示、识别，和软件一样
      f.settle = setTimeout(() => {
        f.root.classList.remove("moving");
        recognize(f, { ms: RECOGNIZE_MS * 0.6, report: true });
      }, SETTLE_MS);
    };
    target.addEventListener("pointermove", move);
    target.addEventListener("pointerup", up);
    target.addEventListener("pointercancel", up);
  }

  /** 画面里的文字变了（字幕换句、沉浸模式切换）：没暂停的框实时刷新 */
  function refreshFrames() {
    for (const f of S.frames) if (!f.paused) recognize(f, { ms: REFRESH_MS, quiet: true });
  }

  // 鼠标在框里时显示工具条。穿透模式下框本身不接收鼠标，所以在桌面上按坐标判断
  function hoverAt(e) {
    const p = toDesk(e.clientX, e.clientY);
    for (const f of S.frames) {
      const r = f.rect;
      f.root.classList.toggle("hover", p.x >= r.x - 2 && p.x <= r.x + r.w + 2 && p.y >= r.y - 2 && p.y <= r.y + r.h + 2);
    }
  }

  desk.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "touch") hoverAt(e);
  });
  desk.addEventListener("pointerleave", () => S.frames.forEach((f) => f.root.classList.remove("hover")));
  desk.addEventListener(
    "pointerdown",
    (e) => {
      userActed();
      // 触屏没有悬停：点一下框，工具条显示几秒
      if (e.pointerType === "touch") {
        hoverAt(e);
        clearTimeout(S.hoverTimer);
        S.hoverTimer = setTimeout(() => S.frames.forEach((f) => f.root.classList.remove("hover")), 3500);
      }
    },
    true,
  );

  // ───────── 框选 ─────────

  function drawRect(r) {
    rectEl.hidden = false;
    Object.assign(rectEl.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px` });
    rectEl.classList.toggle("low", r.y < 28);
    sizeEl.textContent = `${Math.round(r.w)} × ${Math.round(r.h)}`;
  }

  function startSelect(auto = false) {
    if (!auto) userActed();
    if (S.selecting) {
      // 再按一次取消
      cancelSelect();
      say(ready());
      return;
    }
    S.selecting = true;
    selLayer.hidden = false;
    rectEl.hidden = true;
    btnSelect.classList.add("on");
    if (!auto) say(t(coarse ? "desk.hintTouch" : "desk.hint"));
  }

  function cancelSelect() {
    S.selecting = false;
    selLayer.hidden = true;
    rectEl.hidden = true;
    btnSelect.classList.remove("on");
  }

  selLayer.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    userActed();
    selLayer.setPointerCapture?.(e.pointerId);
    const p0 = toDesk(e.clientX, e.clientY);
    const area = (ev) => {
      const p = toDesk(ev.clientX, ev.clientY);
      const r = span(p0, p);
      return clampEdges(r.x, r.y, r.x + r.w, r.y + r.h);
    };
    const move = (ev) => drawRect(area(ev));
    const up = (ev) => {
      selLayer.removeEventListener("pointermove", move);
      selLayer.removeEventListener("pointerup", up);
      selLayer.removeEventListener("pointercancel", up);
      const r = area(ev);
      if (ev.type === "pointercancel" || r.w < MIN_W || r.h < MIN_H) {
        rectEl.hidden = true;
        return;
      }
      cancelSelect();
      makeFrame(r);
    };
    selLayer.addEventListener("pointermove", move);
    selLayer.addEventListener("pointerup", up);
    selLayer.addEventListener("pointercancel", up);
  });

  // 右键取消框选，和软件一样
  selLayer.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    cancelSelect();
    say(ready());
  });

  /** 默认框选的区域：黑板菜单（自动演示、框选时按回车用） */
  function boardRect() {
    const r = boxOf(board.getBoundingClientRect(), deskBox());
    return clampEdges(r.x - 6, r.y - 6, r.x + r.w + 6, r.y + r.h + 6);
  }

  // ───────── 沉浸模式 ─────────

  function setImmersive(on, { silent = false } = {}) {
    if (!silent) userActed();
    S.immersive = on;
    swImmersive.setAttribute("aria-checked", String(on));
    taken.hidden = !on;
    [...desk.querySelectorAll(".notes [data-k]")].forEach((el, i) => {
      show(el, on ? "dst" : "src");
      if (reduced || silent) return;
      el.classList.remove("swap");
      void el.offsetWidth;
      el.style.animationDelay = `${i * 30}ms`;
      el.classList.add("swap");
      el.addEventListener("animationend", () => el.classList.remove("swap"), { once: true });
    });
    refreshFrames();
    if (!silent) say(on ? t("desk.imOn", { app: data.src["app.name"] ?? "" }) : t("desk.imOff"));
  }

  // ───────── 视频与字幕 ─────────

  function setSub(i) {
    S.sub = (i + SUB_COUNT) % SUB_COUNT;
    subEl.dataset.k = `video.s${S.sub + 1}`;
    show(subEl, "src");
    refreshFrames();
  }

  function setPlaying(on) {
    S.playing = on;
    video.classList.toggle("paused", !on);
    btnPlay.setAttribute("aria-label", t(on ? "desk.pauseVideo" : "desk.play"));
    clearInterval(S.subTimer);
    // 看不见时不换字幕，免得后台空转
    if (on) S.subTimer = setInterval(() => S.visible && !document.hidden && setSub(S.sub + 1), SUB_EVERY);
  }

  btnPlay.addEventListener("click", () => {
    userActed();
    setPlaying(!S.playing);
  });

  for (const b of desk.querySelectorAll(".n-check")) {
    b.addEventListener("click", () => {
      const li = b.closest("li");
      const done = !li.classList.contains("done");
      li.classList.toggle("done", done);
      b.setAttribute("aria-pressed", String(done));
    });
  }

  // ───────── 自动演示：第一次看到桌面时，自己框选一次黑板菜单 ─────────

  function userActed() {
    S.user = true;
    if (S.auto) stopAuto();
  }

  function stopAuto() {
    if (!S.auto) return;
    S.auto.stop = true;
    S.auto = null;
    ghost.classList.remove("on");
    if (S.selecting) cancelSelect();
  }

  function ghostAt(p) {
    // 指针的尖在图标左上角往里一点
    ghost.style.transform = `translate(${p.x - 5}px, ${p.y - 3}px)`;
  }

  /** 按 rAF 播一段动画；中途被打断返回 false */
  function tween(job, ms, fn) {
    return new Promise((resolve) => {
      const t0 = performance.now();
      const step = (now) => {
        if (job.stop) return resolve(false);
        const k = Math.min(1, (now - t0) / ms);
        fn(easeInOut(k));
        if (k < 1) requestAnimationFrame(step);
        else resolve(true);
      };
      requestAnimationFrame(step);
    });
  }

  async function autoplay() {
    if (S.user || S.auto) return;
    const job = (S.auto = { stop: false });
    const r = boardRect();
    if (reduced) {
      S.auto = null;
      makeFrame(r);
      return;
    }
    const a = { x: r.x, y: r.y };
    const b = { x: r.x + r.w, y: r.y + r.h };
    const from = { x: r.x - 120, y: r.y + r.h + 50 };
    const lerp = (p, q, k) => ({ x: p.x + (q.x - p.x) * k, y: p.y + (q.y - p.y) * k });
    ghostAt(from);
    ghost.classList.add("on");
    if (!(await tween(job, 700, (k) => ghostAt(lerp(from, a, k))))) return;
    startSelect(true);
    say(t(coarse ? "desk.hintTouch" : "desk.hint"));
    await sleep(250);
    if (job.stop) return;
    if (!(await tween(job, 950, (k) => {
      const p = lerp(a, b, k);
      ghostAt(p);
      drawRect(span(a, p));
    }))) return;
    cancelSelect();
    makeFrame(r);
    await sleep(700);
    ghost.classList.remove("on");
    await sleep(3600);
    if (job.stop) return;
    S.auto = null;
    say(ready());
  }

  // ───────── 布局、可见性、快捷键 ─────────

  function layout() {
    const w = wrap.clientWidth;
    if (!w) return;
    const name = w < COMPACT_BELOW ? "compact" : "wide";
    if (name !== S.layout) {
      // 换了画布，原来的框位置对不上了
      S.layout = name;
      desk.dataset.layout = name;
      stopAuto();
      clearFrames();
      if (S.selecting) cancelSelect();
    }
    const L = LAYOUTS[name];
    S.scale = w / L.w;
    desk.style.setProperty("--s", String(S.scale));
    wrap.style.aspectRatio = `${L.w} / ${L.h}`;
  }

  new ResizeObserver(layout).observe(wrap);
  layout();

  new IntersectionObserver(
    ([en]) => {
      S.visible = en.isIntersecting;
      desk.classList.toggle("idle", !S.visible);
      if (en.intersectionRatio >= 0.45 && !S.user && !S.autoQueued) {
        S.autoQueued = true;
        // 刚打开页面时等首屏的开场动效播完再开始
        setTimeout(autoplay, Math.max(700, 2800 - performance.now()));
      }
    },
    { threshold: [0, 0.45] },
  ).observe(wrap);

  // 电脑上开着随译时，Alt+T / Alt+Shift+T 是它的全局快捷键：系统吞掉 T 的按下，
  // 网页只收到 T 的松开。据此提示用户点按钮
  let tDown = false;
  let altAt = -1e9;
  addEventListener("keyup", (e) => {
    if (e.code !== "KeyT") return;
    const missed = !tDown;
    tDown = false;
    if (missed && (e.altKey || performance.now() - altAt < 1500) && !e.ctrlKey && !e.metaKey && S.visible) {
      say(t("desk.hotkeyBusy"));
    }
  });

  addEventListener("keydown", (e) => {
    if (e.key === "Alt") altAt = performance.now();
    if (e.code === "KeyT") tDown = true;
    if (e.altKey && !e.ctrlKey && !e.metaKey && e.code === "KeyT" && S.visible) {
      e.preventDefault();
      if (e.shiftKey) setImmersive(!S.immersive);
      else startSelect();
      return;
    }
    if (!S.selecting) return;
    if (e.key === "Escape") {
      cancelSelect();
      say(ready());
    } else if (e.key === "Enter") {
      // 只用键盘时，按回车框选黑板菜单
      e.preventDefault();
      cancelSelect();
      makeFrame(boardRect());
    }
  });

  btnSelect.addEventListener("click", () => startSelect());
  swImmersive.addEventListener("click", () => setImmersive(!S.immersive));
  btnReset.addEventListener("click", () => {
    userActed();
    reset();
    say(ready());
  });

  // 换主题后译文块的底色、字色跟着原文变；等颜色过渡完再取色
  new MutationObserver(() => {
    setTimeout(() => {
      for (const f of S.frames) {
        for (const [el, v] of f.map) {
          const bg = bgOf(el);
          Object.assign(v.b.style, { background: bg, boxShadow: `0 0 9px 3px ${bg}`, color: getComputedStyle(el).color });
        }
      }
    }, 420);
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });

  function reset() {
    stopAuto();
    clearFrames();
    if (S.selecting) cancelSelect();
    setImmersive(false, { silent: true });
    desk.querySelectorAll(".n-tasks li").forEach((li, i) => {
      li.classList.toggle("done", i === 0);
      li.querySelector(".n-check").setAttribute("aria-pressed", String(i === 0));
    });
    for (const el of desk.querySelectorAll("[data-k]")) if (el !== subEl) show(el, "src");
    setSub(0);
    setPlaying(true);
  }

  return {
    /** 载入或切换界面语言：画面里的外文、译文和提示都换掉，桌面回到初始状态 */
    setData(nextT, nextData) {
      t = nextT;
      data = { lang: {}, src: {}, dst: {}, ...nextData };
      hintEl.textContent = t(coarse ? "desk.hintTouch" : "desk.hint");
      for (const b of desk.querySelectorAll(".n-check")) b.setAttribute("aria-label", t("desk.check"));
      reset();
      if (!S.auto) say(ready());
    },
  };
}
