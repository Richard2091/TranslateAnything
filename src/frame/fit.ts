// 译文块的排版：翻译框和沉浸模式的贴译文覆盖层共用
/** 后端给的块（物理像素） */
export interface FitBlock {
  text: string;
  w: number;
  h: number;
  /** 原文字号（em，物理像素） */
  font: number;
  /** 原文行距（物理像素），单行块为 0 */
  pitch: number;
  /** 多行块首行上留白（物理像素） */
  pad_top: number;
  weight: number;
  marker?: unknown;
}

/** 一个块最终采用的排版参数（CSS 像素） */
export interface Fit {
  size: number;
  lineHeight: number;
  padTop: number;
}

/** 最小字号（CSS 像素） */
export const MIN_FONT = 9;
/** 放不下时收紧到的行距倍数 */
const TIGHT_LINE = 1.2;

export function css(v: number) {
  return v / window.devicePixelRatio;
}

export function px(v: number) {
  return `${css(v)}px`;
}

export function overflows(el: HTMLElement) {
  return el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1;
}

function applyFit(el: HTMLElement, f: Fit) {
  el.style.fontSize = `${f.size}px`;
  el.style.lineHeight = `${f.lineHeight}px`;
  el.style.paddingTop = `${f.padTop}px`;
}

/**
 * 译文与原文同字号、同行距：单行块让文字在块内垂直居中，多行块首行对齐原文首行。
 * 放不下时先把行距收紧，再逐步缩小字号。`cache` 缓存排版结果：滚动时同一段反复重绘，不必每次都量一遍
 */
export function fitText(el: HTMLElement, b: FitBlock, cache: Map<string, Fit>) {
  const key = JSON.stringify([b.text, b.w, b.h, b.font, b.pitch, b.pad_top, b.weight, b.marker, window.devicePixelRatio]);
  const cached = cache.get(key);
  if (cached) {
    applyFit(el, cached);
    return;
  }
  let size = Math.max(MIN_FONT, css(b.font));
  const f: Fit = {
    size,
    lineHeight: b.pitch > 0 ? css(b.pitch) : css(b.h),
    padTop: b.pitch > 0 ? css(b.pad_top) : 0,
  };
  applyFit(el, f);
  if (overflows(el)) {
    f.padTop = 0;
    f.lineHeight = Math.min(f.lineHeight, size * TIGHT_LINE);
    applyFit(el, f);
    while (size > MIN_FONT && overflows(el)) {
      size = Math.max(MIN_FONT, size * 0.94);
      f.size = size;
      f.lineHeight = size * TIGHT_LINE;
      applyFit(el, f);
    }
  }
  if (cache.size > 2000) cache.clear();
  cache.set(key, { ...f });
}
