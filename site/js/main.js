// JraEmu site interactions: bilingual toggle, reveal, counters and the two
// capture galleries (games and system applications). Curated from
// docs/Game-Compatibility.md.

(function () {
  "use strict";

  // docs/ is deployed beside the site at the repository root, so relative
  // links work on GitHub Pages and in local previews.
  var DOCS = "docs/";
  var HERO = "images/zwjs_gameplay.png";

  function imageUrl(path) {
    return DOCS + path;
  }

  // Each entry matches one verified capture under docs/images/.
  var GAMES = [
    { zh: "CS（关卡内）", en: "CS (in-level)", img: "images/cs_level.png", status: "gameplay",
      dzh: "第 40 帧按左软键，第 220 帧按确认键。第 400 帧可见角色、敌人和生命值。",
      den: "Press the left soft key at frame 40 and OK at frame 220. Frame 400 shows the player, an enemy and a health bar." },
    { zh: "斗地主", en: "Dou Dizhu", img: "images/ddz_240320.png", status: "menu",
      dzh: "脚本软键（40:lsk）后进入插画主菜单，渲染 362 种颜色。",
      den: "Illustrated main menu after a scripted soft key (40:lsk), with 362 colors." },
    { zh: "植物大战僵尸（主菜单）", en: "Plants vs. Zombies (menu)", img: "images/zwjs_240320.png", status: "menu",
      dzh: "脚本确认键（40:ok）后进入插画主菜单。",
      den: "Illustrated main menu after a scripted OK press (40:ok)." },
    { zh: "植物大战僵尸（关卡内）", en: "Plants vs. Zombies (in-level)", img: "images/zwjs_gameplay.png", status: "gameplay",
      dzh: "900 帧内从主菜单进入关卡，渲染战场、卡片栏与游戏结束提示。",
      den: "Reaches an in-level scene within 900 frames, rendering the lane, card bar and a game-over prompt." },
    { zh: "捕鱼吃小鱼", en: "Fishing Master", img: "images/fish_240320.png", status: "menu",
      dzh: "启动后直接呈现中文主菜单与 173 种颜色。",
      den: "Boots straight to a Chinese main menu with 173 colors." },
    { zh: "捕鱼吃小鱼（模块更新）", en: "Fishing Master (module update)", img: "images/fish_update.png", status: "dialog",
      dzh: "选择“开始游戏”后弹出模块更新提示；需要尚未实现的联网服务。",
      den: "Choosing Start Game opens a module-update dialog that needs the unimplemented network service." },
    { zh: "极品飞车：Speed Addict", en: "Speed Addict Underground", img: "images/race_240320.png", status: "title",
      dzh: "第 100 帧按右软键后显示标题画面。继续按确认键可进入比赛，左软键可暂停。",
      den: "Right soft key at frame 100 reaches the title. Further OK presses start a race and the left soft key pauses it." }
  ];

  var SYSTEM = [
    { zh: "声色 E 书库", en: "ShengSe E-Book Library", img: "images/abook.png", status: "system",
      dzh: "启动即呈现 3×3 书架菜单；60 帧内两次刷新，RGB565 CRC32 3b5a64f1 可复现。",
      den: "Presents a 3×3 bookshelf menu at boot; two updates in 60 frames with reproducible RGB565 CRC32 3b5a64f1." },
    { zh: "是否打开音乐？", en: "Open music prompt (bsfb)", img: "images/bsfb_240320.png", status: "prompt",
      dzh: "启动提示框，渲染 4 种颜色。",
      den: "Startup prompt rendered with 4 colors." },
    { zh: "打开音乐？", en: "Open music prompt (cs)", img: "images/cs_240320.png", status: "prompt",
      dzh: "启动提示框，渲染 2 种颜色。",
      den: "Startup prompt rendered with 2 colors." }
  ];

  var STATUS = {
    "menu": { zh: "主菜单", en: "Main menu", cls: "boots" },
    "gameplay": { zh: "关卡内", en: "In-level", cls: "playable" },
    "dialog": { zh: "对话框", en: "Dialog", cls: "title" },
    "title": { zh: "标题画面", en: "Title", cls: "title" },
    "system": { zh: "系统应用", en: "System app", cls: "" },
    "prompt": { zh: "提示框", en: "Prompt", cls: "" }
  };

  var I18N = {
    "meta.title": {
      zh: "JraEmu — MTK apple/JRA 功能机应用模拟器",
      en: "JraEmu — MTK apple/JRA feature-phone emulator"
    },
    "meta.desc": {
      zh: "用 Rust 编写的 MTK apple/JRA 功能机应用模拟器：解析 .jra 包、纯 Rust ARM/Thumb 解释器与平台服务桥，提供确定性无头截图、桌面前端、libretro 核心与 EmulatorJS 构建管线。",
      en: "A Rust emulator for the MTK apple/JRA feature-phone application platform: .jra package parsing, a pure-Rust ARM/Thumb interpreter and service bridge, deterministic headless captures, desktop frontend, libretro core and EmulatorJS build pipeline."
    },
    "nav.about": { zh: "平台简介", en: "About" },
    "nav.features": { zh: "核心特性", en: "Features" },
    "nav.gallery": { zh: "画面画廊", en: "Gallery" },
    "nav.arch": { zh: "技术架构", en: "Architecture" },
    "nav.quickstart": { zh: "快速开始", en: "Quick Start" },
    "nav.play": { zh: "在线试玩", en: "Play Online" },
    "hero.title": {
      zh: "让 MTK 功能机里的<br><span class=\"accent\">JRA 应用重新点亮</span>",
      en: "Bring JRA apps on<br><span class=\"accent\">MTK feature phones back</span>"
    },
    "hero.lead": {
      zh: "JraEmu 用 Rust 解开 <code>.jra</code> 包、<code>.aif</code> 清单、<code>apple_data</code> 加密入口与 <code>app.eda</code> 模块，在纯 Rust ARMv5/Thumb 解释器里执行真实客机代码，并桥接 <code>IShell</code>、<code>IFile</code>、<code>IDisplay</code> 等平台服务。",
      en: "JraEmu decodes <code>.jra</code> packages, <code>.aif</code> manifests, encrypted <code>apple_data</code> entries and <code>app.eda</code> modules, runs the real guest code in a pure-Rust ARMv5/Thumb interpreter, and bridges platform services such as <code>IShell</code>, <code>IFile</code> and <code>IDisplay</code>."
    },
    "hero.play": { zh: "▶ 在线试玩（实验性）", en: "▶ Play Online (experimental)" },
    "hero.download": { zh: "下载 Release", en: "Download Release" },
    "hero.source": { zh: "查看源码 ↗", en: "View Source ↗" },
    "hero.panel": { zh: "捕获帧 · 240×320 RGB565", en: "CAPTURE · 240×320 RGB565" },
    "about.title": { zh: "什么是 apple / JRA？", en: "What is apple / JRA?" },
    "about.sub": {
      zh: "2010–2012 年 MTK 功能机上的原生应用平台",
      en: "A native application platform on 2010–2012 MediaTek feature phones"
    },
    "about.p1": {
      zh: "apple/JRA 是联发科功能机上的一套应用运行时：应用以 <strong>.jra</strong> ZIP 包分发，安装到机身 <code>c:\\apple\\</code> 目录，包内包含 <code>.aif</code> 清单、<code>.sig</code> 签名元数据、加密的 ARM/Thumb 原生入口，以及常见的二阶段 <code>app.eda</code> 模块。资源以 PNG、<code>AEDL</code> 容器、<code>ansic.bin</code> 点阵字体和 <code>apg/</code> 分块保存。它不是 Java ME：项目按实测格式解析容器，并用纯 Rust 解释执行真实客机代码。",
      en: "apple/JRA is an application runtime on MediaTek feature phones: apps ship as <strong>.jra</strong> ZIP packages installed under <code>c:\\apple\\</code>, containing an <code>.aif</code> manifest, <code>.sig</code> signature metadata, an encrypted ARM/Thumb native entry and often a second-stage <code>app.eda</code> module. Resources are PNG images, <code>AEDL</code> containers, <code>ansic.bin</code> bitmap fonts and <code>apg/</code> chunks. It is not Java ME: containers follow observed layouts, and the emulator executes real guest code in pure Rust."
    },
    "about.node1": { zh: ".jra 包", en: ".jra package" },
    "about.node1sub": { zh: "ZIP · .aif · .sig", en: "ZIP · .aif · .sig" },
    "about.node2": { zh: "原生模块", en: "Native modules" },
    "about.node2sub": { zh: "apple_data · app.eda", en: "apple_data · app.eda" },
    "about.emuSub": { zh: "Rust 解释器 + 服务桥", en: "Rust interpreter + service bridge" },
    "stats.manifests": { zh: "已解析清单", en: "Manifests Parsed" },
    "stats.manifestsSub": { zh: "逐包格式回归 · 51 packed / 12 embedded", en: "Format regression · 51 packed / 12 embedded" },
    "stats.edas": { zh: "已解码 app.eda", en: "app.eda Modules Decoded" },
    "stats.edasSub": { zh: "XOR 解码与模块解析验证", en: "XOR decode and module parsing verified" },
    "stats.captures": { zh: "已验证画面", en: "Verified Captures" },
    "stats.capturesSub": { zh: "docs/images 确定性截图", en: "Deterministic captures under docs/images" },
    "stats.frontends": { zh: "运行前端", en: "Frontends" },
    "stats.frontendsSub": { zh: "桌面 · RetroArch · 浏览器", en: "Desktop · RetroArch · Browser" },
    "play.badge": { zh: "无需安装 · 浏览器本地加载", en: "No install · loaded locally in your browser" },
    "play.title": { zh: "在线试玩 .jra 应用", en: "Play .jra Apps Online" },
    "play.desc": {
      zh: "选择本机的 .jra 文件，由 EmulatorJS 与 JraEmu 的 WebAssembly 构建在浏览器中加载。文件通过 blob URL 读取，不会上传。当前浏览器核心仍处于接入阶段，完整运行请使用桌面版或无头工具。",
      en: "Pick a .jra file from your device and let EmulatorJS with the JraEmu WebAssembly build load it in the browser. The file is read through a blob URL and never uploaded. Browser support is still being wired; use the desktop frontend or headless tools for full runs today."
    },
    "play.button": { zh: "▶ 打开播放器", en: "▶ Open Player" },
    "features.title": { zh: "核心特性", en: "Core Features" },
    "features.sub": {
      zh: "解包、解密、执行真实 ARM/Thumb 代码，并用脚本按键复现画面",
      en: "Unpack, decrypt and execute real ARM/Thumb code with scripted-input captures"
    },
    "features.loader": { zh: "容器与加密解码", en: "Container and Entry Decoding" },
    "features.loaderDesc": {
      zh: "读取 .jra ZIP、apple/ 目录与 .aif TLV 清单；校验 .sig 应用 ID，解密 apple_data 入口，XOR 解码 app.eda 并完成 ARM 重定位。",
      en: "Reads .jra ZIPs, apple/ directories and .aif TLV manifests; matches .sig application IDs, decrypts apple_data entries, XOR-decodes app.eda and relocates ARM images."
    },
    "features.cpu": { zh: "纯 Rust ARMv5 / Thumb 解释器", en: "Pure-Rust ARMv5 / Thumb Interpreter" },
    "features.cpuDesc": {
      zh: "用户态 ARM 与经典 Thumb 指令、条件标志、块传输、interworking 分支；未实现编码返回带 PC 与操作码的类型化停机。",
      en: "User-mode ARM and classic Thumb instructions, condition flags, block transfers and interworking branches; unknown encodings return typed halts with PC and opcode."
    },
    "features.hle": { zh: "平台服务桥", en: "Platform Service Bridge" },
    "features.hleDesc": {
      zh: "IShell / IFile / IDisplay / IBitmap / INetMgr / ITapi / IGraphics / IMedia / IThread 服务表、helper 与 OS 包装、30 Hz 定时器回调。",
      en: "IShell, IFile, IDisplay, IBitmap, INetMgr, ITapi, IGraphics, IMedia and IThread service tables, helper and OS wrappers, and 30 Hz timer callbacks."
    },
    "features.display": { zh: "RGB565 显示与资源", en: "RGB565 Display and Resources" },
    "features.displayDesc": {
      zh: "PNG 资源解码为客机位图、裁剪、二值透明、拷贝/矩形/直线绘制与 UCS-2 文本（unifont 替代字形），240×320 主面板与 240×400 / 176×220 变体。",
      en: "PNG resources decode into guest bitmaps with clipping, binary transparency, copy/rect/line drawing and UCS-2 text via substitute unifont glyphs on 240×320 panels plus 240×400 and 176×220 variants."
    },
    "features.input": { zh: "按键输入与事件", en: "Keypad Input and Events" },
    "features.inputDesc": {
      zh: "功能机键盘状态模型，通过 SXMOBI 键盘事件投送按键，队列化分发 IShell_SendEvent，并由定时器恢复 IThread 协程。",
      en: "Feature-phone keypad state model, key delivery through SXMOBI keyboard events, queued IShell_SendEvent dispatch and timer-resumed IThread coroutines."
    },
    "features.frontends": { zh: "多前端共用核心", en: "One Core, Multiple Frontends" },
    "features.frontendsDesc": {
      zh: "平台无关的 jraemu-core 驱动桌面窗口、无头工具（jra_headless 脚本按键与 PNG 捕获）以及 libretro / EmulatorJS 构建。",
      en: "The platform-independent jraemu-core drives the desktop window, headless tools (scripted keys and PNG captures in jra_headless) and the libretro / EmulatorJS builds."
    },
    "gallery.title": { zh: "画面画廊", en: "Capture Gallery" },
    "gallery.sub": {
      zh: "精选自已验证的确定性无头捕获 · 240×320 RGB565",
      en: "Selected verified deterministic headless captures · 240×320 RGB565"
    },
    "gallery.games": { zh: "游戏画面", en: "Games" },
    "gallery.gamesNote": {
      zh: "按脚本按键推进至菜单、标题或关卡画面 · 6 张精选捕获",
      en: "Scripted key schedules reaching menus, title screens or in-level scenes · 6 selected captures"
    },
    "gallery.system": { zh: "系统与提示界面", en: "System and Prompt Screens" },
    "gallery.systemNote": {
      zh: "内置应用与启动提示框 · 3 张精选捕获",
      en: "Built-in applications and startup prompts · 3 selected captures"
    },
    "gallery.more": {
      zh: "完整兼容性表、复现命令与已知限制见 Game Compatibility 文档 ↗",
      en: "See the Game Compatibility document for the full table, reproduction commands and known limits ↗"
    },
    "arch.title": { zh: "技术架构", en: "Architecture" },
    "arch.sub": {
      zh: "平台无关核心；前端只负责窗口、输入投送与打包交付",
      en: "Platform-independent core; frontends handle windows, input delivery and packaging"
    },
    "arch.frontends": { zh: "前端", en: "Frontends" },
    "arch.standalone": { zh: "桌面窗口 · minifb · 无头捕获", en: "Desktop window · minifb · headless capture" },
    "arch.libretro": { zh: "RetroArch · cdylib / staticlib", en: "RetroArch · cdylib / staticlib" },
    "arch.browser": { zh: "浏览器 · WebAssembly", en: "Browser · WebAssembly" },
    "arch.core": { zh: "核心引擎", en: "Core engine" },
    "arch.platforms": { zh: "目标平台", en: "Platforms" },
    "qs.title": { zh: "快速开始", en: "Quick Start" },
    "qs.sub": {
      zh: "几行命令即可检查包体并捕获客机画面",
      en: "A few commands to inspect a package and capture a guest frame"
    },
    "qs.desktop": { zh: "桌面与无头运行", en: "Desktop and headless" },
    "qs.d1": {
      zh: "从 Releases 下载对应平台二进制，或本地 cargo build --workspace",
      en: "Download a platform binary from Releases, or run cargo build --workspace locally"
    },
    "qs.r1": { zh: "构建 libretro 核心并放入 cores/，info 文件放入 info/", en: "Build the libretro core into cores/ and put the info file in info/" },
    "qs.r3": {
      zh: "核心启动原生运行时并转发 RetroPad / 键盘与虚拟键盘指针输入，即时存档仍在完善",
      en: "The core boots the native runtime and forwards RetroPad / keyboard input plus virtual-keypad pointer input; live save states are still in progress"
    },
    "qs.build": { zh: "从源码构建", en: "Build from Source" },
    "qs.note": {
      zh: "说明：当前版本 0.1.0 的 libretro 核心可启动原生运行时、呈现游戏画面，并转发 RetroPad、键盘与虚拟键盘指针输入；浏览器构建仍为实验性，即时存档尚未实现。模拟器不随仓库分发任何游戏文件，请使用自己合法持有的 .jra 包。",
      en: "Note: the 0.1.0 libretro core boots the native runtime, presents guest frames and forwards RetroPad, keyboard and virtual-keypad pointer input; the browser build remains experimental, and live save states are not implemented yet. No game files are distributed with this repository — use .jra packages you legally own."
    },
    "footer.desc": { zh: "用 Rust 编写的 MTK apple/JRA 功能机应用模拟器", en: "A Rust emulator for MTK apple/JRA feature-phone applications" },
    "footer.project": { zh: "项目", en: "Project" },
    "footer.community": { zh: "社区", en: "Community" },
    "footer.docs": { zh: "文档", en: "Docs" },
    "footer.contrib": { zh: "贡献指南", en: "Contributing" },
    "footer.standalone": { zh: "独立模拟器", en: "Standalone Emulator" },
    "footer.retro": { zh: "RetroArch 核心", en: "RetroArch Core" },
    "footer.gamelist": { zh: "游戏兼容性", en: "Game Compatibility" },
    "footer.copy": { zh: "BSD 3-Clause © 2026 Aloys. Built with Rust.", en: "BSD 3-Clause © 2026 Aloys. Built with Rust." }
  };

  var languageKey = "jraemu-site-lang";
  var currentLang;
  try {
    currentLang = localStorage.getItem(languageKey) || (navigator.language.toLowerCase().indexOf("zh") === 0 ? "zh" : "en");
  } catch (error) {
    currentLang = "zh";
  }

  function text(entry, lang) {
    return entry && entry[lang] ? entry[lang] : "";
  }

  function applyLang(lang) {
    currentLang = lang;
    document.documentElement.lang = lang === "zh" ? "zh-CN" : "en";
    var toggle = document.getElementById("lang-toggle");
    if (toggle) {
      toggle.textContent = lang === "zh" ? "EN" : "中文";
      toggle.setAttribute("aria-label", lang === "zh" ? "Switch to English" : "切换到中文");
    }
    document.querySelectorAll("[data-i18n]").forEach(function (node) {
      var value = text(I18N[node.getAttribute("data-i18n")], lang);
      if (value) node.innerHTML = value;
    });
    if (I18N["meta.title"]) document.title = text(I18N["meta.title"], lang);
    var description = document.querySelector('meta[name="description"]');
    if (description && I18N["meta.desc"]) description.setAttribute("content", text(I18N["meta.desc"], lang));
    var hero = document.getElementById("hero-shot");
    if (hero) hero.alt = lang === "zh" ? "JraEmu 运行植物大战僵尸的画面" : "JraEmu running Plants vs. Zombies";
    buildGallery();
    try {
      localStorage.setItem(languageKey, lang);
    } catch (error) {
      // Language persistence is optional in restricted browsing contexts.
    }
  }

  function setupLangToggle() {
    var toggle = document.getElementById("lang-toggle");
    if (toggle) {
      toggle.addEventListener("click", function () {
        applyLang(currentLang === "zh" ? "en" : "zh");
      });
    }
  }

  function setupReveal() {
    var elements = document.querySelectorAll(".section-title, .section-sub, .feature-card, .qs-card, .stat, .arch-box, .flow-node, .play-cta");
    if (!("IntersectionObserver" in window)) return;
    elements.forEach(function (element) { element.classList.add("reveal"); });
    var observer = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          entry.target.classList.add("visible");
          observer.unobserve(entry.target);
        }
      });
    }, { threshold: 0.1 });
    elements.forEach(function (element) { observer.observe(element); });
  }

  function setupCounters() {
    var nodes = document.querySelectorAll(".stat-num");
    function count(node) {
      var target = parseInt(node.getAttribute("data-count"), 10);
      var start = performance.now();
      var duration = 900;
      function tick(now) {
        var progress = Math.min((now - start) / duration, 1);
        var eased = 1 - Math.pow(1 - progress, 3);
        node.textContent = Math.round(target * eased);
        if (progress < 1) requestAnimationFrame(tick);
      }
      requestAnimationFrame(tick);
    }
    if (!("IntersectionObserver" in window)) {
      nodes.forEach(count);
      return;
    }
    var observer = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          observer.unobserve(entry.target);
          count(entry.target);
        }
      });
    }, { threshold: 0.5 });
    nodes.forEach(function (node) { observer.observe(node); });
  }

  function cardsPerView() {
    if (window.innerWidth > 1040) return 4;
    if (window.innerWidth > 640) return 2;
    return 1;
  }

  function buildCarousel(games) {
    var wrapper = document.createElement("div");
    wrapper.className = "carousel-wrapper";

    var prev = document.createElement("button");
    prev.type = "button";
    prev.className = "carousel-btn carousel-prev";
    prev.setAttribute("aria-label", currentLang === "zh" ? "上一页" : "Previous");
    prev.innerHTML = "&#8249;";

    var viewport = document.createElement("div");
    viewport.className = "carousel-viewport";
    var track = document.createElement("div");
    track.className = "carousel-track";

    games.forEach(function (game) {
      var figure = document.createElement("figure");
      figure.className = "gallery-item";

      var shot = document.createElement("div");
      shot.className = "shot";
      var img = document.createElement("img");
      img.loading = "lazy";
      img.src = imageUrl(game.img);
      img.alt = text({ zh: game.zh, en: game.en }, currentLang);
      shot.appendChild(img);

      var caption = document.createElement("figcaption");
      var name = document.createElement("strong");
      name.className = "name";
      name.textContent = text({ zh: game.zh, en: game.en }, currentLang);
      var pkg = document.createElement("span");
      pkg.className = "pkg";
      pkg.textContent = game.img.split("/").pop().replace(/\.png$/, "");
      var desc = document.createElement("span");
      desc.className = "desc";
      desc.textContent = currentLang === "zh" ? game.dzh : game.den;
      var status = STATUS[game.status] || { cls: "" };
      var pill = document.createElement("span");
      pill.className = "pill" + (status.cls ? " " + status.cls : "");
      pill.textContent = text(status, currentLang) || game.status;

      caption.appendChild(name);
      caption.appendChild(pkg);
      caption.appendChild(desc);
      caption.appendChild(pill);
      figure.appendChild(shot);
      figure.appendChild(caption);
      track.appendChild(figure);
    });

    viewport.appendChild(track);

    var next = document.createElement("button");
    next.type = "button";
    next.className = "carousel-btn carousel-next";
    next.setAttribute("aria-label", currentLang === "zh" ? "下一页" : "Next");
    next.innerHTML = "&#8250;";

    var dots = document.createElement("div");
    dots.className = "carousel-dots";

    wrapper.appendChild(prev);
    wrapper.appendChild(viewport);
    wrapper.appendChild(next);
    wrapper.appendChild(dots);
    initCarousel(wrapper);
    return wrapper;
  }

  function initCarousel(wrapper) {
    var viewport = wrapper.querySelector(".carousel-viewport");
    var track = wrapper.querySelector(".carousel-track");
    var prev = wrapper.querySelector(".carousel-prev");
    var next = wrapper.querySelector(".carousel-next");
    var dots = wrapper.querySelector(".carousel-dots");
    var page = 0;

    function totalPages() {
      return Math.max(1, Math.ceil(track.children.length / cardsPerView()));
    }

    function goTo(target) {
      page = Math.max(0, Math.min(target, totalPages() - 1));
      var card = track.querySelector(".gallery-item");
      var gap = parseFloat(window.getComputedStyle(track).columnGap) || 0;
      var pageWidth = card ? cardsPerView() * (card.offsetWidth + gap) : viewport.clientWidth;
      var maxOffset = Math.max(0, track.scrollWidth - viewport.clientWidth);
      track.style.transform = "translateX(-" + Math.min(page * pageWidth, maxOffset) + "px)";
      dots.querySelectorAll(".carousel-dot").forEach(function (dot, index) {
        dot.classList.toggle("active", index === page);
      });
    }

    function renderDots() {
      dots.innerHTML = "";
      for (var index = 0; index < totalPages(); index++) {
        var dot = document.createElement("span");
        dot.className = "carousel-dot";
        (function (target) {
          dot.addEventListener("click", function () { goTo(target); });
        })(index);
        dots.appendChild(dot);
      }
      goTo(page);
    }

    prev.addEventListener("click", function () { goTo(page - 1); });
    next.addEventListener("click", function () { goTo(page + 1); });

    var startX = 0;
    viewport.addEventListener("touchstart", function (event) {
      startX = event.touches[0].clientX;
    }, { passive: true });
    viewport.addEventListener("touchend", function (event) {
      var diff = startX - event.changedTouches[0].clientX;
      if (Math.abs(diff) > 50) goTo(page + (diff > 0 ? 1 : -1));
    }, { passive: true });

    wrapper.refresh = renderDots;
    renderDots();
  }

  function buildGallery() {
    var root = document.getElementById("gallery-grid");
    if (!root) return;
    var groups = [
      { key: "gallery.games", note: "gallery.gamesNote", games: GAMES },
      { key: "gallery.system", note: "gallery.systemNote", games: SYSTEM }
    ];
    root.innerHTML = "";
    groups.forEach(function (group) {
      var section = document.createElement("div");
      section.className = "gallery-group";

      var title = document.createElement("h3");
      title.className = "gallery-group-title";
      title.textContent = text(I18N[group.key], currentLang);
      var tag = document.createElement("span");
      tag.className = "tag";
      tag.textContent = group.games.length + " FRAMES";
      title.appendChild(tag);

      var note = document.createElement("p");
      note.className = "gallery-group-note";
      note.textContent = text(I18N[group.note], currentLang);

      section.appendChild(title);
      section.appendChild(note);
      section.appendChild(buildCarousel(group.games));
      root.appendChild(section);
    });
  }

  function setupBurger() {
    var burger = document.querySelector(".nav-burger");
    var links = document.querySelector(".nav-links");
    if (!burger || !links) return;
    burger.addEventListener("click", function () { links.classList.toggle("open"); });
    links.querySelectorAll("a").forEach(function (link) {
      link.addEventListener("click", function () { links.classList.remove("open"); });
    });
  }

  var hero = document.getElementById("hero-shot");
  if (hero) hero.src = imageUrl(HERO);

  applyLang(currentLang);
  setupLangToggle();
  setupReveal();
  setupCounters();
  setupBurger();

  var resizeTimer = null;
  window.addEventListener("resize", function () {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(function () {
      document.querySelectorAll(".carousel-wrapper").forEach(function (wrapper) {
        if (wrapper.refresh) wrapper.refresh();
      });
    }, 150);
  });
})();
