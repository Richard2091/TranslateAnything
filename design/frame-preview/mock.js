// 模拟 Tauri 后端，只在翻译框预览页使用：命令按固定值回答，事件由 __emit 手动推送
(() => {
  const params = new URLSearchParams(location.search);
  document.documentElement.style.backgroundImage = `url("${params.get("bg") || "/docs/images/settings-library.png"}")`;

  let clickThrough = true;
  const handlers = new Map(); // 回调编号 → 函数
  const listeners = new Map(); // 事件名 → 回调编号列表
  let cb = 0;
  const commands = {
    ui_i18n: async () => {
      const lang = params.get("lang") || "zh-CN";
      const load = async (l) => (await fetch(`/src/i18n/${l}.json`)).json();
      const en = await load("en");
      return { locale: lang, messages: { ...en, ...(lang === "en" ? {} : await load(lang)) }, locales: [] };
    },
    frame_get_click_through: () => clickThrough,
    frame_set_click_through: (a) => (clickThrough = a.clickThrough),
    frame_set_paused: () => null,
    frame_ready: () => null,
    frame_get_corner_radius: () => Number(params.get("radius") || 0),
    "plugin:window|inner_size": () => ({ width: innerWidth * devicePixelRatio, height: innerHeight * devicePixelRatio }),
    "plugin:window|scale_factor": () => devicePixelRatio,
  };

  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "frame-preview" }, currentWebview: { label: "frame-preview", windowLabel: "frame-preview" } },
    transformCallback: (fn) => {
      handlers.set(++cb, fn);
      return cb;
    },
    unregisterCallback: (id) => handlers.delete(id),
    invoke: async (cmd, args = {}) => {
      if (cmd === "plugin:event|listen") {
        const list = listeners.get(args.event) ?? [];
        list.push(args.handler);
        listeners.set(args.event, list);
        return args.handler;
      }
      if (cmd.startsWith("plugin:event|")) return null;
      const f = commands[cmd];
      if (!f) {
        if (!cmd.startsWith("plugin:")) console.warn("未模拟的命令", cmd, args);
        return null;
      }
      return f(args);
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };

  /** 向页面推送一个后端事件 */
  window.__emit = (event, payload) => {
    for (const id of listeners.get(event) ?? []) handlers.get(id)?.({ event, id, payload });
  };

  // ── 自动演示 ──
  const dpr = () => devicePixelRatio;
  const block = (x, y, w, h, text, extra = {}) => ({
    x: x * dpr(), y: y * dpr(), w: w * dpr(), h: h * dpr(), lines: 1, line_h: h * dpr(),
    font: 14 * dpr(), pitch: 0, pad_top: 0, weight: 400, align: "left",
    bg: "#ffffff", fg: "#1d2330", source: "", text, loading: false, ...extra,
  });
  const layout = (blocks, extra = {}) => ({ epoch: 0, base: [0, 0], total: [0, 0], blocks, pending: 0, recognizing: false, error: null, engine: "edge", ...extra });
  window.__demoBlocks = () => [
    block(40, 40, 160, 28, "搜索软件", { font: 15 * dpr() }),
    block(40, 96, 220, 22, "新建聊天"),
    block(40, 132, 220, 22, "搜索对话"),
    block(40, 168, 220, 22, "最近"),
    block(40, 204, 260, 22, "开始一个新项目"),
    block(40, 240, 220, 22, "上传文件", { bg: "#2f6bf5", fg: "#ffffff", weight: 600 }),
  ];
  window.__demo = async () => {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    await sleep(300);
    window.__emit("layout", layout([], { recognizing: true }));
    await sleep(1600);
    window.__emit("layout", layout(window.__demoBlocks()));
  };
})();
