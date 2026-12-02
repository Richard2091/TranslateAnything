// 官网页面逻辑：界面语言、明暗主题、最新版本信息、下载按钮，以及首屏的模拟桌面（desk.js）。
// 文案在 i18n/<语言>.json（以 zh-CN 为准，en 同步补齐）；版本信息在 release.json（发布官网时生成，见 scripts/build-site.mjs）。

import { createDesk } from "./desk.js";
import { download, githubUrl } from "./download.js";

const html = document.documentElement;
const $ = (id) => document.getElementById(id);

// ───────────────────────── 界面语言 ─────────────────────────

let lang = html.lang === "zh-CN" ? "zh-CN" : "en";
let msgs = {};
const t = (key, vars = {}) => (msgs[key] ?? key).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? "");

// 模拟桌面出了问题也不能影响下载
let desk = null;
try {
  desk = createDesk();
} catch (e) {
  console.error("模拟桌面初始化失败", e);
}

async function setLang(next) {
  const resp = await fetch(`i18n/${next}.json`);
  if (!resp.ok) throw new Error(`文案载入失败：${resp.status}`);
  msgs = await resp.json();
  lang = next;
  html.lang = next;
  document.title = t("meta.title");
  document.querySelector('meta[name="description"]').content = t("meta.desc");
  for (const el of document.querySelectorAll("[data-i18n]")) el.textContent = t(el.dataset.i18n);
  for (const el of document.querySelectorAll("[data-i18n-alt]")) el.alt = t(el.dataset.i18nAlt);
  for (const el of document.querySelectorAll("[data-i18n-label]")) el.setAttribute("aria-label", t(el.dataset.i18nLabel));
  showShots();
  labelTheme();
  renderRelease();
  renderState();
  try {
    desk?.setData(t, msgs.desk ?? {});
  } catch (e) {
    console.error("模拟桌面载入文案失败", e);
  }
}

// ───────────────────────── 明暗主题 ─────────────────────────
// 初始主题在 index.html 开头的脚本里定好（上次的选择 → 系统设置）；没手动选过时跟着系统变

const themeBtn = $("theme");
const dark = matchMedia("(prefers-color-scheme: dark)");

/** 截图按界面语言和主题各有一套（scripts/screenshots.mjs 生成） */
function showShots() {
  for (const img of document.querySelectorAll("img[data-shot]")) {
    const src = `images/${lang}/${html.dataset.theme}/settings-${img.dataset.shot}.webp`;
    if (img.getAttribute("src") !== src) img.src = src;
  }
}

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
  showShots();
}

themeBtn.addEventListener("click", () => {
  const next = html.dataset.theme === "dark" ? "light" : "dark";
  try {
    localStorage.setItem("theme", next);
  } catch {}
  setTheme(next);
});

dark.addEventListener("change", (e) => {
  let saved = null;
  try {
    saved = localStorage.getItem("theme");
  } catch {}
  if (!saved) setTheme(e.matches ? "dark" : "light");
});

$("lang").addEventListener("click", () => {
  const next = lang === "zh-CN" ? "en" : "zh-CN";
  try {
    localStorage.setItem("lang", next);
  } catch {}
  void setLang(next).catch(console.error);
});

// ───────────────────────── 版本与安装包 ─────────────────────────

/** release.json：{ repo, tag, version, mirrors: [前缀], assets: [{ name, size, sha256 }] } */
let release = null;
let myArch = "x64";

const ARCH_LABEL = { x64: "x64", arm64: "ARM64" };
const sizeText = (n) => `${(n / 1024 / 1024).toFixed(1)} MB`;

/** 按文件名认出安装包的种类和架构（命名规则见 release.yml） */
function classify(name) {
  const n = name.toLowerCase();
  const arch = n.includes("arm64") ? "arm64" : "x64";
  if (n.endsWith("-setup.exe")) return { kind: "setup", arch };
  if (n.endsWith("_portable.zip")) return { kind: "portable", arch };
  if (n.endsWith(".msi")) return { kind: "msi", arch };
  return null;
}

/** 安装包按推荐程度排序：安装版在前，本机架构在前 */
function packages() {
  const order = { setup: 0, portable: 1, msi: 2 };
  return (release?.assets ?? [])
    .map((asset) => ({ asset, ...classify(asset.name) }))
    .filter((p) => p.kind)
    .sort((a, b) => order[a.kind] - order[b.kind] || (b.arch === myArch) - (a.arch === myArch));
}

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function renderRelease() {
  const list = packages();
  const best = list.find((p) => p.kind === "setup" && p.arch === myArch) ?? list[0];
  $("packages-none").hidden = !!best || !loaded;
  $("hero-meta").textContent = best ? t("hero.meta", { version: release.version, arch: ARCH_LABEL[best.arch], size: sizeText(best.asset.size) }) : "";
  if (best) $("fact-size").textContent = sizeText(best.asset.size);
  const hero = $("hero-dl");
  if (best) {
    hero.href = githubUrl(release, best.asset.name);
    hero.onclick = (e) => start(e, best.asset);
  }
  $("packages").replaceChildren(
    ...list.map((p) => {
      const note = msgs[`pkg.${p.kind}.note`];
      const button = el("a", { className: p === best ? "btn primary" : "btn", href: githubUrl(release, p.asset.name), rel: "noopener", textContent: t("pkg.get") });
      button.addEventListener("click", (e) => start(e, p.asset));
      return el(
        "div",
        { className: p === best ? "pkg best" : "pkg" },
        el(
          "div",
          { className: "pkg-info" },
          el("div", { className: "pkg-title" }, `${t(`pkg.${p.kind}`)} · ${ARCH_LABEL[p.arch]}`, ...(p === best ? [el("span", { className: "tag", textContent: t("pkg.recommended") })] : [])),
          el("div", { className: "pkg-sub", textContent: [t(`pkg.${p.arch}`), note, sizeText(p.asset.size)].filter(Boolean).join(" · ") }),
        ),
        button,
      );
    }),
  );
}

// ───────────────────────── 下载进度 ─────────────────────────

let job = null;
let state = null;

function renderState() {
  const card = $("dl");
  if (!state) {
    card.hidden = true;
    return;
  }
  card.hidden = false;
  card.classList.toggle("busy", state.phase === "probing" || state.phase === "verifying");
  card.classList.toggle("ok", state.phase === "done");
  $("dl-name").textContent = state.name;
  $("dl-alt").href = state.url;
  $("dl-alt").hidden = state.phase === "fallback" || state.phase === "done";
  $("dl-fill").style.width = `${state.phase === "done" ? 100 : (state.percent ?? 0)}%`;
  $("dl-text").textContent = t(`dl.${state.phase}`, state);
}

function start(event, asset) {
  // 按住修饰键点击（新标签页打开等）时照常走链接
  if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  job?.abort();
  const mine = (job = new AbortController());
  const base = { name: asset.name, url: githubUrl(release, asset.name) };
  void download(release, asset, {
    signal: mine.signal,
    onState: (s) => {
      if (mine.signal.aborted) return;
      state = { ...base, ...s };
      renderState();
    },
  }).catch((e) => {
    console.error(e);
    if (mine.signal.aborted) return;
    state = { ...base, phase: "fallback" };
    renderState();
    location.assign(base.url);
  });
}

$("dl-close").addEventListener("click", () => {
  job?.abort();
  job = null;
  state = null;
  renderState();
});

// ───────────────────────── 启动 ─────────────────────────

let loaded = false;

async function detect() {
  const ua = navigator.userAgentData;
  const windows = ua ? ua.platform === "Windows" : /Windows/i.test(navigator.userAgent);
  $("not-windows").hidden = windows;
  try {
    // 只有 Chromium 内核能问出处理器架构；问不出来按 x64
    if ((await ua?.getHighEntropyValues(["architecture"]))?.architecture === "arm") myArch = "arm64";
  } catch {}
}

async function loadRelease() {
  try {
    const resp = await fetch("release.json", { cache: "no-cache" });
    if (resp.ok) release = await resp.json();
  } catch (e) {
    console.warn("版本信息载入失败", e);
  }
  loaded = true;
}

// 文案万一载入不了，也别让页面一直藏着
setTimeout(() => html.classList.remove("i18n-pending"), 2500);
await Promise.all([detect(), loadRelease()]);
await setLang(lang).catch(console.error);
html.classList.remove("i18n-pending");
// 文案就绪，开始播开场动效（见 index.html 开头的脚本和 style.css 的"开场动效"）
html.classList.add("go");
