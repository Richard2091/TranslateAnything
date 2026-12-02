// 更新日志页：按界面语言列出各版本的说明。
// changelog.json：{ versions: [{ version, date, html: { "zh-CN", en } }] }，从新到旧，只含已发布的版本；
// 由 scripts/build-site.mjs 从仓库的 CHANGELOG.md / CHANGELOG.en.md 生成，HTML 已在生成时转义。

import { $, html, initShell, lang, setLang, t } from "./shell.js";

let log = null;

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter(Boolean));
  return node;
}

/** 日期按本地时区解析，免得差一天 */
const fmtDate = (d) => new Date(`${d}T00:00:00`).toLocaleDateString(lang, { year: "numeric", month: "long", day: "numeric" });

function render() {
  const versions = log?.versions ?? [];
  $("log-none").hidden = !!versions.length || !log;
  $("log").replaceChildren(
    ...versions.map((v, i) => {
      const body = el("div", { className: "release-body" });
      body.innerHTML = v.html[lang] ?? v.html.en ?? "";
      return el(
        "article",
        { className: "card release", id: `v${v.version}` },
        el(
          "header",
          { className: "release-head" },
          el("h2", { textContent: `v${v.version}` }),
          i === 0 && el("span", { className: "tag", textContent: t("changelog.latest") }),
          v.date && el("time", { dateTime: v.date, textContent: fmtDate(v.date) }),
        ),
        body,
      );
    }),
  );
}

initShell({ title: "changelog.meta.title", desc: "changelog.meta.desc", onLang: render });

try {
  const resp = await fetch("changelog.json", { cache: "no-cache" });
  log = resp.ok ? await resp.json() : { versions: [] };
} catch (e) {
  console.warn("更新日志载入失败", e);
  log = { versions: [] };
}
await setLang(lang).catch(console.error);
html.classList.remove("i18n-pending");
// 内容是后填进来的：带着 #v1.2.3 打开时，填好后再跳过去
if (location.hash) document.getElementById(decodeURIComponent(location.hash.slice(1)))?.scrollIntoView({ behavior: "instant" });
