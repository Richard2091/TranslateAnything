// 组装官网：site/ 的页面和截图 + Logo + 最新版本信息（release.json）+ 更新日志（changelog.json）→ 输出目录。
// 发布官网的工作流（.github/workflows/pages.yml）和本地预览都用它。
//
// 用法：node scripts/build-site.mjs [输出目录，默认 _site] [--serve 端口]
// 环境变量：GITHUB_TOKEN（可选，提高 GitHub 接口限额）；
//          RELEASE_JSON（可选，指向事先保存的 releases/latest 接口响应，离线预览用）。

import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, extname, join, normalize, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { compareVersions, markdownToHtml, readChangelog } from "./changelog.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const serveAt = args.includes("--serve") ? Number(args[args.indexOf("--serve") + 1]) : 0;
const out = resolve(root, args.find((a, i) => !a.startsWith("--") && args[i - 1] !== "--serve") ?? "_site");

/** 截图：site/images/<语言>/<主题>/settings-<页面>.webp，由 scripts/screenshots.mjs 生成 */
const SHOT_LANGS = ["zh-CN", "en"];
const SHOT_THEMES = ["light", "dark"];

// ───────── 下载通道：与软件内的更新通道同源 ─────────
// 仓库名和镜像列表直接从 update.rs 读，软件里改了这里自动跟上。
const updateRs = readFileSync(join(root, "src-tauri/src/update.rs"), "utf8");
const repo = updateRs.match(/pub const REPO: &str = "([^"]+)"/)?.[1];
const builtin = updateRs.match(/pub const BUILTIN_MIRRORS[^=]*=\s*&\[([^\]]*)\]/)?.[1].match(/https:\/\/[^"]+/g);
if (!repo || !builtin?.length) throw new Error("没能从 update.rs 读出 REPO / BUILTIN_MIRRORS");
// 网页专用的补充：内置的 cdn. / edgeone. 两个 .com 镜像会先跳转到 .org，
// 跳转那一步不带跨域头，浏览器读不了，所以网页直接用跳转后的地址。
// 浏览器里用不了的镜像（不带跨域头的）测速时会自然落选，不用特意去掉。
const WEB_MIRRORS = ["https://cdn.gh-proxy.org/", "https://edgeone.gh-proxy.org/"];
const mirrors = [...new Set([...builtin, ...WEB_MIRRORS])];

// ───────── 最新版本 ─────────
async function latestRelease() {
  if (process.env.RELEASE_JSON) return JSON.parse(readFileSync(process.env.RELEASE_JSON, "utf8"));
  const token = process.env.GITHUB_TOKEN || process.env.GH_TOKEN;
  const resp = await fetch(`https://api.github.com/repos/${repo}/releases/latest`, {
    headers: { Accept: "application/vnd.github+json", "User-Agent": "site-build", ...(token ? { Authorization: `Bearer ${token}` } : {}) },
  });
  if (!resp.ok) throw new Error(`取最新版本失败：HTTP ${resp.status}`);
  return resp.json();
}

const rel = await latestRelease();
const release = {
  repo,
  tag: rel.tag_name,
  version: rel.tag_name.replace(/^v/i, ""),
  published_at: rel.published_at,
  mirrors,
  // 校验值取 GitHub 自己算的 digest；没有校验值的安装包网页只会从官方地址下载
  assets: rel.assets
    .filter((a) => /\.(exe|msi|zip)$/i.test(a.name))
    .map((a) => ({ name: a.name, size: a.size, sha256: /^sha256:[0-9a-f]{64}$/i.test(a.digest ?? "") ? a.digest.slice(7).toLowerCase() : null })),
};
if (!release.assets.length) throw new Error(`${release.tag} 里没有安装包`);

// ───────── 更新日志：仓库的 CHANGELOG，只列已发布的版本（写好还没发布的先不出现） ─────────
const changelog = {
  versions: readChangelog(root)
    .filter((e) => compareVersions(e.version, release.version) <= 0)
    .map(({ version, date, notes }) => ({ version, date, html: Object.fromEntries(Object.entries(notes).map(([lang, md]) => [lang, markdownToHtml(md)])) })),
};

// ───────── 组装 ─────────
mkdirSync(out, { recursive: true });
cpSync(join(root, "site"), out, { recursive: true });
cpSync(join(root, "design/logo/icon.svg"), join(out, "icon.svg"));
// 页面用到的截图（index.html 里的 data-shot）每种语言、每种主题都要有
const shots = [...new Set([...readFileSync(join(root, "site/index.html"), "utf8").matchAll(/data-shot="([a-z]+)"/g)].map((m) => m[1]))];
const missing = SHOT_LANGS.flatMap((lang) => SHOT_THEMES.flatMap((theme) => shots.map((shot) => `site/images/${lang}/${theme}/settings-${shot}.webp`))).filter((p) => !existsSync(join(root, p)));
if (missing.length) throw new Error(`缺截图，先跑 scripts/screenshots.mjs：\n${missing.join("\n")}`);
writeFileSync(join(out, "release.json"), JSON.stringify(release, null, 2));
writeFileSync(join(out, "changelog.json"), JSON.stringify(changelog));
console.log(`官网已生成到 ${out}：${release.tag}，${release.assets.length} 个安装包，${mirrors.length} 个加速通道，更新日志 ${changelog.versions.length} 个版本`);

// ───────── 本地预览 ─────────
if (serveAt) {
  const TYPES = { ".html": "text/html; charset=utf-8", ".css": "text/css; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".json": "application/json; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png", ".webp": "image/webp" };
  createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
    const file = normalize(join(out, path.endsWith("/") ? `${path}index.html` : path));
    if (!file.startsWith(out + sep) || !existsSync(file)) {
      res.writeHead(404).end("404");
      return;
    }
    res.writeHead(200, { "Content-Type": TYPES[extname(file)] ?? "application/octet-stream", "Cache-Control": "no-store" });
    res.end(readFileSync(file));
  }).listen(serveAt, "127.0.0.1", () => console.log(`预览：http://localhost:${serveAt}/`));
}
