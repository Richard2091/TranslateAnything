# 随译 Translate Anything（原名 translate-filter）

中文名**随译**，英文软件名 **Translate Anything**（中间空格，用于 `productName`、安装包与窗口外显示），GitHub 仓库 `Richard2091/TranslateAnything`（2026-11-18 用户定名，由 `Translate-Anything` 改名而来，旧地址 GitHub 自动重定向）。包名 `translate-anything`（npm/Cargo 要求小写，不改），Tauri identifier `com.richard.translateanything`（定了别再改，它决定系统里的数据目录）。本地目录名仍是小写 `translate-anything`。

定位：屏幕上的文字随处可译——软件界面走沉浸模式原地改写，图片/视频等任意画面走悬浮窗模式；后续规划音频同声传译、语音转字幕。

悬浮窗模式最初的形态：全局快捷键触发 → 全屏框选一个区域 → 自动对区域内容截屏 + OCR + 翻译，并以浮窗形式把译文覆盖/显示在该区域上；浮窗可随时拖动和缩放，位置或尺寸变化后自动重新识别翻译。交互参考 PixPin 截图软件，但不做任何图像标注/编辑功能。

## 当前状态（2026-11-16）

- **M1 已提交；M2 沉浸式实时翻译开发中**：翻译框原位覆盖译文、实时刷新、跟随滚动、鼠标穿透（`live.rs` / `layout.rs` / `motion.rs`）。动手前先读 `docs/` 下三份文档。
- 本机下载 crates / 访问境外接口走 Clash：`HTTP(S)_PROXY=http://127.0.0.1:7897`（环境变量里原有的 51828 不可用）。
- 技术选型、交互细节均已在文档中定稿，不要推翻重来；有疑问先问用户。
- 开发环境：Node 22 + pnpm、Rust 1.100（stable-msvc）、VS Build Tools、英文与简中 OCR 语言包均已就绪；环境变量代理会导致 HTTPS 失败——详见 `docs/03-开发环境.md` 第 0 步。
- **沉浸模式与管理界面**（2026-11-18）：译文本地库 `store.rs`、术语表 `translate/glossary.json`、Electron/Chromium 通道 `immersive/`（运行器管理、身份校验、热更新）、托盘 `tray.rs`、设置窗口 `settings.rs` + `src/settings/`（概览仪表盘、悬浮窗、沉浸模式、翻译引擎与大模型、译文库、术语表、常规）。
- **Windows 自启动**：设置 → 常规可开启登录后托盘启动（默认关，便携模式不可用）。沉浸模式的按应用自动重启先请求正常退出，超时交给用户手动处理。
- **2026-11-19**：悬浮窗固定区域不漂移（逐块判断钉住，见技术方案"固定区域不漂移"）；设置 → 常规新增"版本与更新"（`update.rs`，读 GitHub Releases）；大模型引擎改为批量请求，修 DeepSeek 等接口逐条请求过慢、思考内容、鉴权提示。
- **2026-11-28**：统一翻译过滤 `filter.rs`（用户规则 → 代码/结构化文本 → 语种识别，带原因诊断）；引擎并发限流、在途去重、429 退避 `translate/limiter.rs`；大模型带轻量上下文 + 结构化输出；译文库短词按应用隔离、长句全局复用，悬浮窗识别所属程序；设置页新增过滤规则页、译文库按软件筛选/清空。
- **2026-11-30 平台隔离**：系统 API 全部收进 `src-tauri/src/platform/`（`windows/` 为实现，`macos/`、`linux/` 目前指向占位 `stub.rs`），`windows` crate 只在 Windows 编译；上层模块不直接调系统 API、不写平台判断。适配某平台的一项能力 = 在该平台目录加同名子模块并从其 `mod.rs` 的占位清单里去掉。`dialog.rs` 已换 `tauri-plugin-dialog` / `tauri-plugin-opener`。`.github/workflows/ci.yml` 在 macOS / Ubuntu 上跑 `cargo test` 守住隔离。`xcap` 只在 Windows 编译（它在 Ubuntu 22.04 上编不过），其他平台查显示器用 Tauri 接口。Windows、Linux（WSL 与 CI）、macOS（CI）均已验证编译和单元测试；macOS / Linux 的系统能力还是占位，未在真机上运行过。
- **官网**（2026-11-30）：`site/`（静态页，中英双语，文案在 `site/i18n/`），由 `.github/workflows/pages.yml` 发布到 GitHub Pages（`richard2091.github.io/TranslateAnything`）；`scripts/build-site.mjs` 负责组装并生成 `release.json` 和更新日志页用的 `changelog.json`（本地预览加 `--serve 端口`）；各页共用的语言与主题切换在 `site/shell.js`。下载通道取自 `update.rs` 的镜像列表：网页里同时测速、选最快的下载并按 SHA-256 校验，全部失败改走 GitHub。官网支持明暗主题切换（默认跟随系统），软件在设置 → 常规 → 外观切换（`config.theme`，2026-12-02 加）；软件的设置窗口和翻译框与官网同一套视觉（设置窗口见 `settings.css` 末尾"与官网一致的视觉"，翻译框的译文淡入、移动/缩放时隐藏译文且停下 0.2 秒后再显示、拖动模式的液态玻璃与官网演示的 `.ta-*` 样式保持一致，改一边要同步另一边；翻译框可用 `design/frame-preview/` 在浏览器里预览）；首屏是可以动手的模拟桌面 `site/desk.js`（框选翻译、沉浸模式、实时刷新、过滤跳过都照软件还原，画面里的外文和译文写在 `site/i18n/*.json` 的 `desk`）。截图用 `scripts/screenshots.mjs` 从设置界面预览（模拟数据）生成：README 用浅色 PNG（中文 `docs/images/`、英文 `docs/images/en/`），官网用明暗两套 WebP（`site/images/<语言>/<主题>/`），界面改动后重跑。
- **UIA 贴译文**（2026-12-02）：**暂不开放**（2026-12-02 用户决定：效果还不理想，代码留在主分支）——`immersive::a11y::available()` 在发布版里关掉它和相关界面，开发版或 `TA_EXPERIMENTAL_A11Y=1` 时可用；改进前别写进 README、更新日志或官网。沉浸模式第二个通道 `channel: "a11y"`，原生程序（Win32 / MFC / WinForms / WPF / UWP 等）读 UIA 文字、在画面里核对位置后用透明覆盖层（`paste.html`）贴译文；`immersive/a11y/`（`pick.rs` 挑文字、`ink.rs` 定位）+ `platform/windows/a11y.rs`。运行器等的应用标识改为 `ImmersiveTarget::key()`。真机诊断：`TA_A11Y_EXE=程序名 cargo test 真机贴译文定位 -- --ignored --nocapture` 出标注图。详见技术方案"通道四"。
- **发布**（2026-11-18）：`.github/workflows/release.yml`，推 `v*` 标签自动打 Windows x64 / ARM64 并建草稿 Release（正文取自 CHANGELOG，没写这一版会直接失败），另附便携版 zip（程序旁有 `portable` 文件即便携模式，数据放 `<程序目录>\data`，见 `config::portable_dir`）。macOS / Linux 未适配，方案见技术方案“多平台打包与发布”。项目内署名统一用 `Richard` / `Richard2091`，不写真实姓名。
- 自测设置窗口：`cargo build --features tauri/custom-protocol`（嵌入 dist，不依赖 1420 端口的开发服务器），以 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<端口>` 和 `--settings` 参数启动，就能通过 CDP 截图和调用命令；`--frame=x,y,w,h`（物理像素）直接在该处打开翻译框。自测实例建议在 exe 旁放 `portable` 文件，免得写进自己的译文库。

## 已定决策（用户拍板，勿改）

1. 技术栈：**Tauri 2 + Rust**（前端任选轻量方案，见技术方案文档）。
2. 翻译链路：**默认 OCR + 翻译 API**；OCR 用 Windows 原生 `Windows.Media.Ocr`（离线、免依赖）。
3. 翻译 API：抽象成 **Provider 接口，必须可配置**。**默认用传统翻译引擎、不走大模型**（2026-11-16 用户改定）：默认 `edge`（免 key 的 Edge 翻译接口，失败回退 Bing 网页版），可选 Google 免费接口、微软/DeepL/Google 官方 API、自建 DeepLX、OpenAI 兼容大模型。配置支持同时存多个引擎 + 主用引擎 + 回退顺序，为后续设置界面让用户自行配置预留（引擎清单见 `translate::CATALOG` / `engine_catalog` 命令）。不使用网上流传的 API key 或逆向得到的签名私钥。**不做引擎列表混排**（2026-11-28 用户决定，取代 11-18 的混排规划）：机器翻译与 AI 翻译分两页设置，各有一条调用顺序（`fallback` / `ai_chain`），二选一使用；界面上"大模型"统称"AI 翻译"（代码标识不改）。
4. 视觉直译模式（VLM 直接看图翻译）作为**扩展点预留**，不在第一版实现。**本机 OCR 始终保留**（2026-11-18 用户确认）：视觉是引擎列表中单项的属性，VLM 一次完成纠错 + 翻译；视觉直译是悬浮窗的一种"识别方式"，不进引擎列表。
5. **悬浮窗 + 沉浸两种模式并存**（2026-11-17 用户确认）：沉浸模式不改软件本体、在目标应用内部原地改写文字，按通道逐个接入，首个适配 reclaude 客户端（Electron，走 CDP）；接管不了的照样用悬浮窗。翻译过的文字存本地译文库，命中直接查库不再请求引擎。沉浸模式必须**可管理**（按应用开关、状态、身份校验、译文库与术语表管理），见技术方案"沉浸模式"一节。
6. **"是否翻译"用本地分层规则判断**（2026-11-18 用户确认）：不接规则引擎、不接外部决策模型（如 Jev）；统一到 `filter.rs`，判断带原因、可配置、可纠正。**分工（2026-11-28 用户确认）**：过滤规则只管"翻不翻"（强制翻译、正则、内置规则）；术语表管"词怎么翻"（指定译法 / 保留原文，全局 + 按软件，整条命中直接用、句中出现提示给 AI），原"不翻译词表"已并入术语表；译文库管整句。**大模型（LLM/VLM）只是可选引擎**，语义判断走提示词 + 结构化输出，结果写回译文库。详见技术方案"翻译过滤""AI 翻译"两节。
7. **语言包模式（"汉化"）作为第三种模式**（2026-11-18 用户确认写入方案，规划中）：直接翻译目标软件自带的语言文件（替换 / 补全 / 新增），要改资源文件，所以按应用由用户主动开启、可一键还原，不取代沉浸模式；开了完整性校验或带签名的不改（reclaude 客户端即属此类）。详见技术方案"语言包模式"一节。
8. **离线翻译作为可选引擎**（2026-11-18 用户确认，规划中）：Windows 用 Bergamot（Firefox 本地翻译同款）+ Mozilla 公开模型，macOS 用系统 Translation 框架；Google / 微软的离线包不对外开放，不用。先做原型实测速度、质量、体积再接入。详见技术方案"离线翻译"一节。
9. **浏览器扩展暂时搁置**（2026-11-28 用户决定：同类产品已经很多；2026-11-18 定的"全面超越沉浸式翻译"规划保留在技术方案里备查）。日常浏览器仍不走 CDP。沉浸模式后续通道已逐个框架实测（`docs/04-客户端框架实测.md`），**顺序按实测定稿（2026-11-28 用户拍板）**：UIA 贴译文 → .NET 启动钩子（WinForms / WPF）→ Win32 外部改写 → Qt hook → XAML 诊断接口（UWP / WinUI 3）；WPS 这类自绘、改名版 Qt 的软件走语言包。
10. **多平台测试环境**（2026-11-28）：本机有黑苹果系统和引导，作 macOS 测试机；WSL 的 Ubuntu 22.04 已装好 Linux 编译依赖。"平台隔离"（技术方案"多平台打包与发布 → 做法"第 1 步）已于 2026-11-30 完成，接下来按第 2 步起适配 macOS。

## 文档索引

- `docs/01-需求说明.md` — 功能需求、交互流程、验收标准
- `docs/02-技术方案.md` — 架构、模块划分、关键 crate、窗口方案、数据流
- `docs/03-开发环境.md` — 工具链安装与验证步骤
- `docs/04-客户端框架实测.md` — 各客户端框架（WinForms / WPF / UWP / WinUI 3 / Win32 / MFC / Qt / WPS / Flutter）读取与原地改写的实测结论（2026-11-28），原型代码在本机 `lab/`（不入库）
- `recovered-chats/` — 本项目最初两次对话的存档（历史参考，内容已被上述文档吸收）

## 约定

- 注释、文档一律用简体中文。
- **界面多语言**（2026-11-18 用户确认）：面向用户的文案不写死在代码里，统一放 `src/i18n/<语言>.json`（前端与 Rust 共用同一份），以 `zh-CN` 为准，`en` 必须同步补齐；界面语言默认跟随系统，回退顺序 设置 → 系统语言 → 同语种 → `en`。软件名按界面语言显示：中文为「随译」，其他为「Translate Anything」；安装包在安装时按系统语言决定快捷方式名。首次启动的目标语言也取系统语言。
- **界面文案简洁**（2026-11-18 用户要求）：说明文字一两句短句讲清即可，不复述按钮/提示里已有的信息，不写实现细节；英文同样从简。
- **对外文案双语**（2026-11-18 用户要求）：GitHub Release 说明一律**上中文、下英文**（中间用 `---` 分隔）；**更新说明只写在 `CHANGELOG.md` / `CHANGELOG.en.md`**（2026-12-02 用户确认，每版一节，打标签前与版本号一起提交），发布页正文、软件更新弹窗（清单 `latest.json`）、官网更新日志页都由 `scripts/changelog.mjs` 从它生成，改说明也只改这两个文件推到 main（`notes.yml` 自动同步），不在 GitHub 网页上改；README 分 `README.md`（中文）和 `README.en.md`（英文）两个文件，顶部互链，改一份必须同步另一份。
- **体积与占用适度从小**（2026-11-18 用户要求）：随译是常驻后台的软件，安装包体积、运行时内存 / CPU 占用、长期使用积累的存储（译文库、缓存、日志）都应在合理范围内尽量小——不引入大而全的依赖、空闲时不空转、缓存和日志要有上限或清理机制。但不为“小”而采用各种极致压缩手段（如牺牲可读性、可维护性或功能的取巧做法）。
- 配置文件放用户目录（`~/.translate-anything/config.json`，旧目录 `~/.translate-filter` 启动时自动迁移，见 `config::data_dir`），不进仓库；仓库里放 `config.example.json`。
- API key 等敏感信息永远不写进代码和文档。
