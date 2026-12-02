# Changelog

[简体中文](CHANGELOG.md)

<!--
每个版本一节，标题写 `## v版本号 - 发布日期`，新版本加在最上面；中英文两个文件同步改，打标签前提交。
说明见 CHANGELOG.md 开头。
-->

## v0.3.1 - 2026-12-02

### A fresh look

- **Redesigned settings window**, matching the new website: a deeper dark theme, soft glows and a faint grid in the background, a translucent sidebar, glassy cards and selection, glowing primary buttons and toggles, and pages that gently rise into view. Light and dark themes are both covered.
- **Gentler translations.** Translations now fade in block by block instead of wiping in from the left, the blue scan line during recognition is gone, and translation backgrounds fade out softly at the edges instead of ending in hard boxes.
- **Frames that keep up with you.** Translations are hidden while you move or resize a frame, and the ones for the new position appear 0.2 seconds after you stop, so old translations no longer trail behind.
- **Drag mode looks like glass.** In drag mode the frame turns into clear liquid glass, easy to tell apart from click-through mode. When animations are turned off in Windows, these frame animations are off too.

### Other

- **New website**: https://richard2091.github.io/TranslateAnything/ . Try area selection and immersive mode right in the page; downloads pick the fastest route and verify the file.
- Under the hood, system-specific code has been separated out to prepare for macOS and Linux. Nothing changes on Windows.

## v0.3.0 - 2026-11-28

### New

- **AI translation with multiple providers.** A new **AI translation** page lets you add model vendors such as OpenAI, Anthropic, Gemini, DeepSeek, Qwen and Zhipu, platforms such as OpenRouter and SiliconFlow, local models such as Ollama and LM Studio, or a custom endpoint. The add dialog is searchable, and providers show icons you can customize. Use either machine translation or AI translation; each runs its own list in order and moves to the next one on failure.
- **Translation filter.** Floating windows and immersive mode now share one set of rules for text that shouldn't be translated (force-translate and regex rules, code and structured text, language detection). A new **Filter rules** page lets rules apply to specific apps, and shows why text was skipped so you can fix it in one click.
- **Per-app glossary.** Set a translation for a term or keep it as is, globally or for one app. Whole-text matches are used directly, and AI translation follows the glossary inside sentences too. The old skip-terms list is now part of the glossary and is migrated automatically.
- **Translation memory per app.** Short phrases are kept per app, while long sentences are shared across apps. Filter or clear entries by app, source, or whether the original was kept. Entries from earlier versions are listed as **Uncategorized**.
- **One-click updates.** When a new version is found, a dialog shows the release notes; downloading, installing and relaunching all happen from that dialog, and the portable version updates in place. Pick an update channel, or let automatic mode use the fastest one. The update manifest is signature-checked and installers are verified by SHA-256. Applies from this version on.

### Improvements and fixes

- **More reliable requests.** Concurrency is limited per engine, identical text is requested only once, and rate limits (429) trigger automatic backoff.
- **AI translations that fit the UI better.** AI translation now includes a little context, such as the app name and window title.
- **Immersive mode shows each app's proper name and icon**, and floating windows detect which app the selected area belongs to.
- **Settings window** remembers its position and size and opens taller by default; the overview tests latency in the actual call order; toggles, dropdowns and expanding sections animate more smoothly.

## v0.2.3 - 2026-11-26

### New

- **Launch at startup.** In the installed version, go to **Settings → General** and turn on **Launch at startup**. Translate Anything will start in the system tray when you sign in to Windows. This option is off by default and is available only in the installed version.

### Improvements and fixes

- **Improved automatic relaunch for immersive mode.** When automatic relaunch is enabled for an app, Translate Anything asks it to close normally before reopening it in immersive mode. If the app takes too long to close, it stays running so you can restart it manually later.
- **Prevent duplicate launches.** Only one instance of Translate Anything runs per Windows session, preventing duplicate tray icons and hotkey registrations.

## v0.2.2 - 2026-11-21

See what’s happening while your translation is on its way.

### New

- **Progress indicators for floating translation windows**: a “Recognizing…” message appears during OCR, followed by a spinner beside each text block awaiting translation. The original stays visible until its translation arrives.
- **Paragraph loading indicators in immersive mode**: text fragments within the same paragraph share one spinner. Cached and fast results appear without a flash.

### Improvements

- Indicators hide or clear when floating translation is paused, the original is shown, a request fails, or the window closes.
- Moving or resizing a floating window cancels translation tasks for the previous region, allowing the new region to proceed.
- Retrying a failed translation restores its loading state. Errors from a previous region no longer affect the new one.
- Indicators adapt to small translation windows and respect the system’s reduced-motion preference.

## v0.2.1 - 2026-11-20

This update improves translation positioning while scrolling, adds update checks and an installation shortcut, and improves request efficiency and compatibility for AI translation providers such as DeepSeek.

### New

- **Version and updates**: View the current version, CPU architecture, and portable status in **Settings → General**. Check for updates manually, enable or disable automatic checks, or skip a specific version.
- **Tray update notice**: Automatically check for the latest stable release after startup and once a day while running. A new entry appears in the tray menu when an update is available.
- **Download and install**: Installed editions can download an update with progress shown and launch the installer from Settings. Portable editions open the release page for manual download.

### Improvements and fixes

- **More stable translations in fixed areas**: Reduce translation drift when a selected region contains both scrolling text and fixed elements, such as headers or sidebars.
- **More accurate scroll tracking**: Improve scroll displacement detection to reduce small positioning offsets.
- **Batch AI translation**: OpenAI-compatible engines can translate multiple text segments in a single request, reducing request counts. If a batch response has an invalid format, the engine falls back to concurrent individual requests.
- **Better compatibility with DeepSeek and other providers**: Accept full endpoint URLs ending in `/chat/completions`, including when retrieving the model list.
- **Cleaner AI output and clearer errors**: Remove leading `<think>` reasoning content, show a clear message when a model returns reasoning without a translation, and provide troubleshooting guidance for API key and endpoint authentication failures.

## v0.2.0 - 2026-11-19

### Overlay translation

- Switch each overlay between **click-through** and **drag mode**, and set a default for new overlays. The selection outline and translation overlay share a corner radius setting that updates immediately.
- Translations track scrolling more smoothly. This release fixes flicker at the end of a selection and occasional missing borders at high display scaling. On Windows 11, eligible single-window selections use lower-latency capture.
- Translated text preserves headings, bullets, and indentation on wrapped list items.

### Immersive Mode

- Added support for some **WebView2 and CEF** apps. Electron compatibility has improved, and common code editors and terminal content are skipped automatically.
- Restart an app into Immersive Mode with one click. You can also configure individual apps to relaunch into Immersive Mode when you open them normally.

### Translation engines and settings

- Drag traditional translation engines to set their priority and enable or disable them individually. Engines must pass a test before they can be enabled. If one fails, the next enabled engine takes over.
- Settings now show default API endpoints, fetch and cache AI model lists, support global and per-engine proxies, and let you record shortcuts.
- Fixed cases where Edge/Bing returned mixed Chinese and English text unchanged.
- Added **Simplified Chinese and English** interfaces. The UI language and initial target language default to the system language.

## v0.1.0 - 2026-11-18

First release.

- **Floating translation**: press a shortcut, select any area of the screen, and its text is captured, recognized and translated, with the translation laid over the original. Move or resize the frame at any time and it translates again; it also refreshes when the content changes.
- **Immersive mode**: rewrites UI text in place inside Electron apps, without modifying the apps themselves.
- **Translation memory and glossary**: translated text is stored on your PC and reused next time; fix how common terms are translated.
- **Tray and settings window**: manage the overview, translation engines, immersive mode and more in Settings. The free Edge translator is used by default, and you can switch to other translation services or AI models.
