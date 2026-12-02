// 模拟 Tauri 后端的数据与命令，只在界面预览页使用
(() => {
  const now = Math.floor(Date.now() / 1000);
  // 界面语言：地址加 ?lang=en 预览英文界面，缺的键按后端规则回退到英文
  const lang = new URLSearchParams(location.search).get("lang") || "zh-CN";
  const zh = lang.startsWith("zh");
  let msgs;
  const messages = () =>
    (msgs ??= (async () => {
      const load = async (l) => (await fetch(`/src/i18n/${l}.json`)).json();
      const en = await load("en");
      return { ...en, ...(lang === "en" ? {} : await load(lang)) };
    })());
  // 贴译文通道暂不开放：地址加 ?a11y 才显示它的界面和示例数据
  const a11y = new URLSearchParams(location.search).has("a11y");
  // 检查更新：默认已是最新；地址加 ?update=1 模拟有一个新版本，?update=2 模拟跨两个版本（预览更新弹窗用）
  const demoUpdate = () => {
    const n = Number(new URLSearchParams(location.search).get("update")) || 0;
    const notes = [
      { version: "0.3.2", date: "2026-12-10", text: { "zh-CN": "### 新增\n\n- **更新日志**：设置里的「更新日志」改为打开官网的更新日志页。\n\n### 修复\n\n- 修复了 `latest.json` 里缺少更新说明的问题。", en: "### New\n\n- **Changelog**: the Changelog link in Settings now opens the changelog page on the website.\n\n### Fixes\n\n- Release notes are now included in `latest.json`." } },
      { version: "0.3.1", date: "2026-12-02", text: { "zh-CN": "### 新外观\n\n- **设置窗口换新外观**，与新官网同一套视觉。", en: "### A fresh look\n\n- **Redesigned settings window**, matching the new website." } },
    ].slice(0, n);
    const latest = n ? "0.3.2" : "0.3.0";
    return { current: "0.3.0", latest, newer: n > 0, url: "", published_at: n ? "2026-12-10T08:00:00Z" : "", notes, asset_name: n ? `Translate.Anything_${latest}_x64-setup.exe` : null, asset_size: n ? 9123456 : 0, via: "github.com" };
  };
  const ai = (name, type, base_url, model) => ({ name, type, base_url, api_key: "sk-demo", region: "", model, proxy: null, concurrency: 4 });
  const config = {
    hotkey: "Alt+T",
    frame_click_through: true,
    frame_corner_radius: 0,
    target_lang: "zh-CN",
    persist_cache: true,
    mode: "ocr",
    ocr_lang: "auto",
    engine: "edge",
    fallback: ["google_free", "bing"],
    ai_chain: ["ai_deepseek", "ai_claude"],
    engines: {
      edge: { base_url: "", api_key: "", region: "", model: "", proxy: null },
      ai_deepseek: ai("DeepSeek", "openai", "https://api.deepseek.com", "deepseek-chat"),
      ai_claude: ai("Claude", "anthropic", "", "claude-sonnet-5-5"),
    },
    proxy: "system",
    builtin_glossary: true,
    glossary: { New: "新建", Settings: "设置", Projects: "项目", Claude: "Claude" },
    glossary_apps: { "claude.exe": { Artifacts: "作品", Skills: "技能" } },
    filter: { keep_patterns: ["^v\\d+(\\.\\d+)*$"], force_translate: ["Step \\d+"], apps: {} },
    update: { auto_check: true, skip_version: "", channel: "auto" },
    immersive: {
      enabled: true,
      hotkey: "Alt+Shift+T",
      targets: [
        { name: "Claude", enabled: true, exe: "C:\\Users\\Demo\\AppData\\Local\\AnthropicClaude\\claude.exe", args: "", port: 39222, url_prefixes: ["https://claude.ai/"], skip_selectors: [".chat-message"], auto_relaunch: true },
        { name: "Visual Studio Code", enabled: true, exe: "C:\\Program Files\\Microsoft VS Code\\Code.exe", args: "", port: 39223, url_prefixes: [], skip_selectors: [], auto_relaunch: false },
        { name: "Notion", enabled: false, exe: "", args: "", port: 39224, url_prefixes: [], skip_selectors: [], auto_relaunch: false },
        ...(a11y ? [{ name: "Paint.NET", channel: "a11y", enabled: true, exe: "C:\\Program Files\\paint.net\\PaintDotNet.exe", args: "", port: 0, url_prefixes: [], skip_selectors: [], auto_relaunch: true }] : []),
      ],
    },
  };
  const statuses = [
    { key: "cdp:39222", channel: "cdp", port: 39222, name: "Claude", enabled: true, state: "attached", message: "", pages: [{ id: "1", url: "https://claude.ai/new", title: "Claude" }, { id: "2", url: "https://claude.ai/code", title: "Claude Code" }], show: true, translated: 1284, engine_batches: 37 },
    { key: "cdp:39223", channel: "cdp", port: 39223, name: "Visual Studio Code", enabled: true, state: "no_port", message: zh ? "程序正在运行，但没有带调试端口启动。点「以沉浸模式重启」即可。" : "The app is running without a debugging port. Click “Restart in immersive mode”.", pages: [], show: false, translated: 0, engine_batches: 0 },
    { key: "cdp:39224", channel: "cdp", port: 39224, name: "Notion", enabled: false, state: "disabled", message: "", pages: [], show: false, translated: 0, engine_batches: 0 },
    ...(a11y ? [{ key: "a11y:c:\\program files\\paint.net\\paintdotnet.exe", channel: "a11y", port: 0, name: "Paint.NET", enabled: true, state: "attached", message: "", pages: [{ id: "1", url: "", title: "Untitled - Paint.NET" }], show: true, translated: 214, engine_batches: 6 }] : []),
  ];
  const words = [["New chat", "新聊天", "claude.exe", "Claude", false], ["Search conversations", "搜索对话", "claude.exe", "Claude", false], ["Recents", "最近", "claude.exe", "Claude", false], ["Start a new project", "开始一个新项目", "", "", false], ["Upload files", "上传文件", "claude.exe", "Claude", false], ["Claude Sonnet 4", "Claude Sonnet 4", "claude.exe", "Claude", true], ["Copy link", "复制链接", "", "", false], ["Rename", "重命名", "claude.exe", "Claude", false], ["Delete conversation", "删除对话", "claude.exe", "Claude", false], ["Model", "模型", "claude.exe", "Claude", false], ["Extended thinking", "扩展思考", "claude.exe", "Claude", false], ["Add to project", "添加到项目", "", "", false]];
  // 按应用隔离的短词归属所在软件；共享长句列出用过它的软件
  const shared = [{ id: "claude.exe", name: "Claude" }, { id: "code.exe", name: "Visual Studio Code" }];
  const rows = words.map(([s, t, scope, app_name, keep], i) => ({ lang: "zh-CN", scope, app_name, apps: scope ? [{ id: scope, name: app_name }] : shared, source: s, target: t, engine: i % 4 === 0 ? "手工" : "edge", manual: i % 4 === 0, keep, hits: 120 - i * 9, used_at: now - i * 4000 }));
  const filterEvents = [
    { text: "Claude Sonnet 4", decision: "keep", reason: "model_version", app_id: "claude.exe", app_name: "Claude", mode: "immersive", at: now - 30 },
    { text: "Step 1", decision: "translate", reason: "force_translate", app_id: "claude.exe", app_name: "Claude", mode: "immersive", at: now - 45 },
    { text: "npm run build", decision: "keep", reason: "code_or_structured", app_id: "code.exe", app_name: "Visual Studio Code", mode: "overlay", at: now - 90 },
  ];
  const builtin = { Cancel: "取消", Close: "关闭", Copy: "复制", Edit: "编辑", Help: "帮助", OK: "确定", Paste: "粘贴", Save: "保存", Undo: "撤销" };
  // 引擎清单：结构与后端 translate::CATALOG 一致，名称和说明取界面文案（engine.<id>.name / note）
  const AI_FIELDS = ["base_url", "api_key", "model", "concurrency", "proxy"];
  const engines = [
    ["edge", false, false, ["proxy"], ""],
    ["bing", false, false, ["proxy"], ""],
    ["google_free", false, false, ["base_url", "proxy"], "https://translate.googleapis.com"],
    ["microsoft", true, true, ["api_key", "region", "base_url", "proxy"], "https://api.cognitive.microsofttranslator.com"],
    ["deepl", true, true, ["api_key", "base_url", "proxy"], "https://api.deepl.com"],
    ["deeplx", false, false, ["base_url", "api_key", "proxy"], "http://127.0.0.1:1188/translate"],
    ["google", true, true, ["api_key", "base_url", "proxy"], "https://translation.googleapis.com"],
    ["openai", true, true, AI_FIELDS, ""],
    ["anthropic", true, true, AI_FIELDS, "https://api.anthropic.com"],
    ["gemini", true, true, AI_FIELDS, "https://generativelanguage.googleapis.com"],
  ];
  const catalog = async () => {
    const m = await messages();
    return engines.map(([id, needs_key, official, fields, default_base_url]) => ({ id, name: m[`engine.${id}.name`] || id, needs_key, official, fields, default_base_url, note: m[`engine.${id}.note`] || "" }));
  };
  let autostartEnabled = false;
  const handlers = {
    autostart_status: () => autostartEnabled ? "enabled" : "disabled",
    autostart_set: ({ enabled }) => {
      autostartEnabled = enabled;
      return enabled ? "enabled" : "disabled";
    },
    ui_i18n: async () => ({ locale: lang, messages: await messages(), locales: [["zh-CN", "简体中文"], ["en", "English"]] }),
    app_version: () => ({ version: "0.3.0", arch: "x64", portable: false, repo: "Richard2091/TranslateAnything", mirrors: ["https://gh-proxy.com/", "https://ghfast.top/"] }),
    update_state: () => null,
    update_check: async () => { await new Promise((r) => setTimeout(r, 600)); return demoUpdate(); },
    update_install: () => null, update_open_page: () => null, open_link: () => null,
    settings_take_goto: () => null,
    // 程序图标 / 网站图标：预览里没有，界面会退回通用图标
    app_icon: () => new ArrayBuffer(0),
    provider_site_icon: () => null, site_icon_prune: () => null,
    llm_models: () => ["deepseek-chat", "deepseek-reasoner"],
    engine_test_chain: () => [],
    pick_exe: () => null,
    settings_get: () => ({ paste_channel: a11y, config: JSON.parse(JSON.stringify(config)), config_path: "C:\\Users\\Demo\\.translate-anything\\config.json", db_path: "C:\\Users\\Demo\\.translate-anything\\translations.db", config_size: 1843, db_size: 2457600, db_custom: false, builtin_glossary: builtin }),
    engine_catalog: catalog,
    store_stats: () => ({ total: 8421, manual: 37, hits: 152390 }),
    engine_test: async (a) => { await new Promise((r) => setTimeout(r, 600)); if (a.id === "openai") throw "网络错误：连接超时"; return { engine: a.id, source: "Hello! Screen text, translated anywhere.", text: "你好！屏幕上的文字，随处可译。", ms: 238 }; },
    overlay_start: () => null,
    ocr_languages: () => [{ tag: "en-US", name: zh ? "英语(美国)" : "English (United States)" }, { tag: "zh-Hans-CN", name: zh ? "中文(简体，中国)" : "Chinese (Simplified, China)" }],
    frames_count: () => 2,
    frames_close_all: () => 2,
    store_pick_and_relocate: () => null,
    store_reset_location: () => "",
    reveal_file: () => null,
    settings_save: (a) => { Object.assign(config, JSON.parse(JSON.stringify(a.config))); },
    immersive_status: () => statuses,
    immersive_detect: () => [
      { name: "Slack", exe: "C:\\Users\\Demo\\AppData\\Local\\slack\\slack.exe", kind: "electron", port: null, configured: false },
      { name: "Claude", exe: "C:\\...\\claude.exe", kind: "electron", port: 39222, configured: true },
      ...(a11y ? [{ name: "Notepad++", exe: "C:\\Program Files\\Notepad++\\notepad++.exe", kind: "native", port: null, configured: false }] : []),
    ],
    immersive_detect_kind: () => null,
    store_apps: () => [
      { id: "claude.exe", name: "Claude", count: rows.filter((x) => x.scope === "claude.exe").length },
      { id: "", name: "", count: rows.filter((x) => x.scope === "").length },
    ],
    store_query: (a) => {
      const k = (a.keyword || "").toLowerCase();
      const r = rows.filter((x) => (a.app === null || a.app === undefined || x.scope === a.app) && (a.manual == null || x.manual === a.manual) && (a.keep == null || x.keep === a.keep) && (!k || x.source.toLowerCase().includes(k) || x.target.includes(k)));
      return { total: r.length, rows: r };
    },
    store_set: () => null, store_delete: () => null, store_clear: () => 0,
    filter_events: (a) => filterEvents.filter((e) => (!a.appId || e.app_id === a.appId) && (!a.onlyKept || e.decision === "keep")),
    filter_override: () => null,
    engine_cooldowns: () => [],
    immersive_set_show: () => null, immersive_set_enabled: () => null, immersive_launch: () => "已发送",
  };
  let cb = 0;
  window.__TAURI_INTERNALS__ = {
    // 设置窗口自绘标题栏，要用到当前窗口；窗口操作在预览里不生效
    metadata: { currentWindow: { label: "settings" }, currentWebview: { label: "settings", windowLabel: "settings" } },
    transformCallback: () => ++cb,
    unregisterCallback: () => {},
    invoke: async (cmd, args) => {
      if (cmd.startsWith("plugin:event|")) return cb;
      if (cmd.startsWith("plugin:")) return null;
      const f = handlers[cmd];
      if (!f) { console.warn("未模拟的命令", cmd, args); return null; }
      return f(args || {});
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
})();
