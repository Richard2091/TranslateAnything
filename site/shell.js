// 各页面共用的外壳：界面语言（载入文案、替换 data-i18n、切换按钮）与明暗主题（切换按钮、跟随系统）。
// 初始语言和主题在各页面 <head> 里的脚本先定好（免得闪一下），这里接着处理之后的切换。

export const html = document.documentElement;
export const $ = (id) => document.getElementById(id);

export let lang = html.lang === "zh-CN" ? "zh-CN" : "en";
let msgs = {};
export const messages = () => msgs;
export const t = (key, vars = {}) => (msgs[key] ?? key).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? "");

let opts = { title: "meta.title", desc: "meta.desc", onLang() {}, onTheme() {} };

/** 载入某种语言的文案并替换页面上的文字，之后交给页面自己的 onLang 处理 */
export async function setLang(next) {
  const resp = await fetch(`i18n/${next}.json`);
  if (!resp.ok) throw new Error(`文案载入失败：${resp.status}`);
  msgs = await resp.json();
  lang = next;
  html.lang = next;
  document.title = t(opts.title);
  document.querySelector('meta[name="description"]').content = t(opts.desc);
  for (const el of document.querySelectorAll("[data-i18n]")) el.textContent = t(el.dataset.i18n);
  for (const el of document.querySelectorAll("[data-i18n-alt]")) el.alt = t(el.dataset.i18nAlt);
  for (const el of document.querySelectorAll("[data-i18n-label]")) el.setAttribute("aria-label", t(el.dataset.i18nLabel));
  labelTheme();
  opts.onLang();
}

const themeBtn = $("theme");

function labelTheme() {
  const key = html.dataset.theme === "dark" ? "theme.toLight" : "theme.toDark";
  themeBtn.setAttribute("aria-label", t(key));
  themeBtn.title = t(key);
}

function setTheme(theme) {
  if (theme === html.dataset.theme) return;
  // 切换时临时开启颜色过渡（style.css 的 html.theming），过渡完就去掉
  html.classList.add("theming");
  setTimeout(() => html.classList.remove("theming"), 400);
  html.dataset.theme = theme;
  document.querySelector('meta[name="theme-color"]').content = theme === "dark" ? "#05070c" : "#f5f7fb";
  labelTheme();
  opts.onTheme();
}

const saved = (key) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};
const save = (key, value) => {
  try {
    localStorage.setItem(key, value);
  } catch {}
};

/**
 * 接上主题和语言两个按钮。title / desc：页面标题和描述的文案键；
 * onLang：换语言后重画页面自己的内容；onTheme：换主题后（如换截图）
 */
export function initShell(options = {}) {
  opts = { ...opts, ...options };
  themeBtn.addEventListener("click", () => {
    const next = html.dataset.theme === "dark" ? "light" : "dark";
    save("theme", next);
    setTheme(next);
  });
  // 没手动选过主题时跟着系统变
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (e) => {
    if (!saved("theme")) setTheme(e.matches ? "dark" : "light");
  });
  $("lang").addEventListener("click", () => {
    const next = lang === "zh-CN" ? "en" : "zh-CN";
    save("lang", next);
    void setLang(next).catch(console.error);
  });
  // 文案万一载入不了，也别让页面一直藏着
  setTimeout(() => html.classList.remove("i18n-pending"), 2500);
}
