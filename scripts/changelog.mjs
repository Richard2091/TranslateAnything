// 更新日志：CHANGELOG.md（中文）与 CHANGELOG.en.md（英文）是更新说明的唯一来源。
// GitHub 发布页正文、更新清单 latest.json 里的 changelog（软件的更新弹窗用）、官网的更新日志页都由这里生成。
//
// 用法：
//   node scripts/changelog.mjs check <版本>                    两种语言都写了这一版，否则报错退出
//   node scripts/changelog.mjs body <版本>                     输出发布页正文（上中文、下英文，附下载说明）
//   node scripts/changelog.mjs manifest <版本> <latest.json>   把这一版及之前几版的说明写进清单的 changelog 字段
//
// 文件格式：每个版本一节，标题 `## v1.2.3 - 2026-01-01`（日期可省），从新到旧排列；
// 正文是普通 Markdown，不能单独写一行 `---`（发布页用它分隔中英文，旧版软件也按它拆分）。

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/** 各语言的更新日志文件，键与软件、官网的界面语言一致 */
export const FILES = { "zh-CN": "CHANGELOG.md", en: "CHANGELOG.en.md" };

/** 清单里带几版说明：跳过几个版本更新的人也能看到中间各版改了什么，清单又不会越来越大 */
const MANIFEST_VERSIONS = 10;

/** 发布页的标题和下载说明（安装包命名见 release.yml） */
const RELEASE_PAGE = {
  "zh-CN": {
    title: "随译 Translate Anything",
    downloads: "下载说明",
    items: [
      "Intel / AMD 电脑选择 `x64`，骁龙等 ARM 电脑选择 `arm64`。",
      "`.exe` 是常规安装程序，`x64` 另提供适合批量部署的 `.msi`。",
      "`_portable.zip` 解压即用，设置和译文库存放在程序旁的 `data` 文件夹。便携版需要 WebView2 Runtime，Windows 10/11 通常已具备。",
    ],
  },
  en: {
    title: "Translate Anything",
    downloads: "Downloads",
    items: [
      "Choose `x64` for Intel or AMD PCs and `arm64` for ARM-based Windows PCs such as Snapdragon devices.",
      "`.exe` is the regular installer. An `.msi` is also available for `x64` bulk deployment.",
      "To use the portable version, extract `_portable.zip` and run the app. Settings and translation memory stay in the `data` folder next to the program. The portable version requires WebView2 Runtime, which is usually already installed on Windows 10/11.",
    ],
  },
};

const VERSION_HEADING = /^##\s+v(\d+\.\d+\.\d+)(?:\s+-\s+(\d{4}-\d{2}-\d{2}))?\s*$/;

/** 比较版本号：a 比 b 新返回正数 */
export function compareVersions(a, b) {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < 3; i++) if (pa[i] !== pb[i]) return pa[i] - pb[i];
  return 0;
}

/** 解析一份更新日志 → [{ version, date, text }]，从新到旧 */
function parse(source, file) {
  const out = [];
  let cur = null;
  for (const line of source.replace(/<!--[\s\S]*?-->/g, "").split(/\r?\n/)) {
    if (/^##\s/.test(line)) {
      const m = VERSION_HEADING.exec(line.trim());
      if (!m) throw new Error(`${file}：版本标题应写成 "## v1.2.3 - 2026-01-01"：${line}`);
      out.push((cur = { version: m[1], date: m[2] ?? "", lines: [] }));
    } else if (cur) {
      if (/^\s*-{3,}\s*$/.test(line)) throw new Error(`${file} v${cur.version}：不能单独写一行 ---`);
      cur.lines.push(line);
    }
  }
  return out.map(({ version, date, lines }) => ({ version, date, text: lines.join("\n").trim() }));
}

/** 读两种语言的更新日志并核对 → [{ version, date, notes: { "zh-CN", en } }]，从新到旧 */
export function readChangelog(root = ROOT) {
  const byLang = Object.entries(FILES).map(([lang, file]) => [lang, file, parse(readFileSync(join(root, file), "utf8"), file)]);
  const [[, baseFile, base]] = byLang;
  for (const [, file, entries] of byLang) {
    const a = base.map((e) => e.version).join(", ");
    const b = entries.map((e) => e.version).join(", ");
    if (a !== b) throw new Error(`${baseFile} 与 ${file} 的版本对不上：\n  ${a}\n  ${b}`);
    for (const e of entries) if (!e.text) throw new Error(`${file} v${e.version} 没有内容`);
  }
  for (let i = 1; i < base.length; i++) {
    if (compareVersions(base[i - 1].version, base[i].version) <= 0) throw new Error(`${baseFile}：版本要从新到旧排列且不重复（v${base[i - 1].version} 在 v${base[i].version} 前面）`);
  }
  return base.map((e, i) => ({
    version: e.version,
    date: byLang.map(([, , entries]) => entries[i].date).find(Boolean) ?? "",
    notes: Object.fromEntries(byLang.map(([lang, , entries]) => [lang, entries[i].text])),
  }));
}

function entryOf(log, version) {
  const entry = log.find((e) => e.version === version);
  if (!entry) throw new Error(`更新日志里没有 v${version}：先在 ${Object.values(FILES).join("、")} 里写好这一版的说明`);
  return entry;
}

/** 发布页正文：上中文、下英文，中间单独一行 `---`；各自附上下载说明 */
export function releaseBody(log, version) {
  const entry = entryOf(log, version);
  return `${Object.entries(RELEASE_PAGE)
    .map(([lang, p]) => [`## ${p.title} v${version}`, entry.notes[lang], `### ${p.downloads}`, p.items.map((s) => `- ${s}`).join("\n")].join("\n\n"))
    .join("\n\n---\n\n")}\n`;
}

/** 清单的 changelog 字段：这一版及之前最近几版，从新到旧 */
export function manifestChangelog(log, version) {
  entryOf(log, version);
  return log.filter((e) => compareVersions(e.version, version) <= 0).slice(0, MANIFEST_VERSIONS);
}

// ───────── Markdown → HTML（官网用） ─────────
// 只认更新日志里用到的写法：小标题、列表、段落、**粗体**、`代码`、[链接](地址) 和裸网址

const esc = (s) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

function inline(s) {
  return s
    .split(/(`[^`]+`|\*\*.+?\*\*|\[[^\]]+\]\([^)\s]+\)|https?:\/\/[^\s<>()（），。]+)/)
    .map((part, i) => {
      if (i % 2 === 0) return esc(part);
      if (part.startsWith("`")) return `<code>${esc(part.slice(1, -1))}</code>`;
      if (part.startsWith("**")) return `<strong>${inline(part.slice(2, -2))}</strong>`;
      const link = /^\[([^\]]+)\]\(([^)\s]+)\)$/.exec(part);
      // 裸网址末尾的标点不算网址
      const [, url, tail] = link ? [, link[2], ""] : /^(.*?)([.,;:!?]*)$/.exec(part);
      const text = link ? link[1] : url;
      return /^https?:\/\//.test(url) ? `<a href="${esc(url)}" rel="noopener">${esc(text)}</a>${esc(tail)}` : esc(part);
    })
    .join("");
}

export function markdownToHtml(md) {
  const out = [];
  let list = false;
  const close = () => {
    if (list) out.push("</ul>");
    list = false;
  };
  for (const raw of md.split(/\r?\n/)) {
    const line = raw.trim();
    const head = /^(#{3,6})\s+(.*)$/.exec(line);
    const item = /^[-*]\s+(.*)$/.exec(line);
    if (!line) close();
    else if (head) {
      close();
      out.push(`<h${head[1].length}>${inline(head[2])}</h${head[1].length}>`);
    } else if (item) {
      if (!list) out.push("<ul>");
      list = true;
      out.push(`<li>${inline(item[1])}</li>`);
    } else if (list && /^\s{2,}/.test(raw)) {
      // 列表项的续行
      out[out.length - 1] = out[out.length - 1].replace(/<\/li>$/, ` ${inline(line)}</li>`);
    } else {
      close();
      out.push(`<p>${inline(line)}</p>`);
    }
  }
  close();
  return out.join("\n");
}

// ───────── 命令行 ─────────

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const [cmd, version, file] = process.argv.slice(2);
  const ver = version?.replace(/^v/i, "");
  try {
    const log = readChangelog();
    if (cmd === "check" && ver) entryOf(log, ver);
    else if (cmd === "body" && ver) process.stdout.write(releaseBody(log, ver));
    else if (cmd === "manifest" && ver && file) {
      const manifest = JSON.parse(readFileSync(file, "utf8"));
      manifest.changelog = manifestChangelog(log, ver);
      writeFileSync(file, `${JSON.stringify(manifest, null, 2)}\n`);
    } else {
      console.error("用法：node scripts/changelog.mjs check|body <版本> | manifest <版本> <latest.json>");
      process.exit(2);
    }
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
