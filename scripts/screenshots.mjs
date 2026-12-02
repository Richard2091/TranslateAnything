// 重新截取设置窗口各页面的截图（README 和官网共用），界面改动后跑一遍即可。
//
// 用法：先 `pnpm dev`（1420 端口），再 `node scripts/screenshots.mjs`；后面跟页面名（如 `general`）则只截这几页。
// 用的是 design/settings-preview 的模拟数据，不会截到本机的真实配置。
// 输出两套：
//   README 用：浅色界面的 PNG，docs/images/settings-<页面>.png（中文）、docs/images/en/…（英文）
//   官网用：明暗各一套 WebP（体积约为 PNG 的三分之一），site/images/<语言>/<light|dark>/settings-<页面>.webp，
//           只截官网页面用到的那几页（site/index.html 里的 data-shot）
// 依赖本机的 Edge 或 Chrome（无头模式 + 调试协议），不需要额外安装包；浏览器路径可用环境变量 BROWSER 指定。

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const BASE = process.env.PREVIEW_URL || "http://localhost:1420";
const PORT = 9333;
// 与设置窗口默认尺寸一致（settings.rs 的 inner_size），1.5 倍像素密度
const VIEW = { width: 1000, height: 760, deviceScaleFactor: 1.5, mobile: false };
const ALL_TABS = ["dashboard", "overlay", "immersive", "mt", "ai", "library", "glossary", "filter", "general"];
// 可只截指定页面：node scripts/screenshots.mjs general filter
const picked = process.argv.slice(2);
const unknown = picked.filter((tab) => !ALL_TABS.includes(tab));
if (unknown.length) throw new Error(`没有这些页面：${unknown.join(", ")}（可选 ${ALL_TABS.join(", ")}）`);
const TABS = picked.length ? picked : ALL_TABS;
const README_DIRS = { "zh-CN": "docs/images", en: "docs/images/en" };
const SITE_DIR = "site/images";
const WEBP_QUALITY = 90;
const siteTabs = new Set([...readFileSync(join(root, "site/index.html"), "utf8").matchAll(/data-shot="([a-z]+)"/g)].map((m) => m[1]));

const browser = [
  process.env.BROWSER,
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
].find((p) => p && existsSync(p));
if (!browser) throw new Error("没找到 Edge / Chrome，请用环境变量 BROWSER 指定浏览器路径");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const profile = mkdtempSync(join(tmpdir(), "ta-shots-"));
const proc = spawn(browser, ["--headless=new", `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, "--hide-scrollbars", "--no-first-run", "about:blank"], { stdio: "ignore" });

try {
  // 等调试端口就绪
  let wsUrl;
  for (let i = 0; i < 50 && !wsUrl; i++) {
    await sleep(200);
    wsUrl = await fetch(`http://127.0.0.1:${PORT}/json/version`).then((r) => r.json()).then((v) => v.webSocketDebuggerUrl).catch(() => undefined);
  }
  if (!wsUrl) throw new Error("浏览器调试端口没有就绪");
  const ws = new WebSocket(wsUrl);
  await new Promise((ok, fail) => { ws.onopen = ok; ws.onerror = fail; });
  let seq = 0;
  const waiting = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    const w = waiting.get(m.id);
    if (!w) return;
    waiting.delete(m.id);
    m.error ? w.fail(new Error(m.error.message)) : w.ok(m.result);
  };
  // 浏览器中途退出时别干等
  ws.onclose = () => { for (const w of waiting.values()) w.fail(new Error("浏览器连接断开")); };
  const send = (method, params = {}, sessionId) =>
    new Promise((ok, fail) => {
      const id = ++seq;
      waiting.set(id, { ok, fail });
      ws.send(JSON.stringify({ id, method, params, sessionId }));
    });

  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const page = (method, params) => send(method, params, sessionId);
  await page("Emulation.setDeviceMetricsOverride", VIEW);
  const evaluate = async (expression) => (await page("Runtime.evaluate", { expression, returnByValue: true })).result.value;
  const save = async (file, options) => {
    const { data } = await page("Page.captureScreenshot", options);
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), Buffer.from(data, "base64"));
    console.log(file);
  };

  for (const lang of Object.keys(README_DIRS)) {
    for (const theme of ["light", "dark"]) {
      // 设置窗口的深浅色跟随系统（prefers-color-scheme）
      await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
      for (const tab of TABS) {
        const forReadme = theme === "light";
        const forSite = siteTabs.has(tab);
        if (!forReadme && !forSite) continue;
        // 只换 # 不会重新加载，先回空白页
        await page("Page.navigate", { url: "about:blank" });
        await page("Page.navigate", { url: `${BASE}/design/settings-preview/index.html?lang=${lang}#${tab}` });
        let ready = false;
        for (let i = 0; i < 50 && !ready; i++) {
          await sleep(200);
          ready = await evaluate(`!!document.querySelector('#nav button[data-tab="${tab}"]')`).catch(() => false);
        }
        if (!ready) throw new Error(`页面没有加载出来：${lang} ${tab}（先运行 pnpm dev？）`);
        // 预览页 300ms 后才切到目标页面，再留出渲染和动画的时间
        await sleep(1500);
        if (forReadme) await save(`${README_DIRS[lang]}/settings-${tab}.png`, { format: "png" });
        if (forSite) await save(`${SITE_DIR}/${lang}/${theme}/settings-${tab}.webp`, { format: "webp", quality: WEBP_QUALITY });
      }
    }
  }
  await send("Browser.close").catch(() => {});
} finally {
  proc.kill();
  await sleep(500);
  // 浏览器偶尔还没完全退出、文件被占用：删不掉临时目录不算失败
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
  } catch {}
}
