"use strict";

const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const appWindow = window.__TAURI__.window.getCurrentWindow();

const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};

const keyboardGroups = () => [
  {
    title: (chineseUI ? "Mandy 约会与邀约提示" : "Mandy Hangout & Bootycall Prompts"),
    items: [
      ["spend_time", (chineseUI ? "与 Mandy 共度时光（发起）" : "Spend Time With Mandy (Initiate)")],
      ["send_home", (chineseUI ? "送 Mandy 回家（离开）" : "Send Mandy Home (Dismiss)")],
      ["open_modal", (chineseUI ? "打开选项对话框" : "Open Choice Dialog")],
      ["quick_start", (chineseUI ? "快速开始 / 重播" : "Quick Start / Replay")],
      ["end_scene", (chineseUI ? "结束场景" : "End Scene")],
    ],
  },
  {
    title: (chineseUI ? "场景控制" : "Scene Controls"),
    items: [
      ["next_stage", (chineseUI ? "下一阶段" : "Next Stage")],
      ["prev_stage", (chineseUI ? "上一阶段" : "Previous Stage")],
      ["next_pack", (chineseUI ? "下一个动画包" : "Next Animation Pack")],
      ["prev_pack", (chineseUI ? "上一个动画包" : "Previous Animation Pack")],
      ["speed_up", (chineseUI ? "加速" : "Speed Up")],
      ["speed_down", (chineseUI ? "减速" : "Speed Down")],
      ["cycle_camera", (chineseUI ? "切换镜头" : "Cycle Camera")],
      ["cycle_outfit", (chineseUI ? "切换服装" : "Cycle Outfit")],
    ],
  },
  {
    title: (chineseUI ? "位置调整与勃起" : "Positioning & Erection"),
    items: [
      ["kb_move_mod", (chineseUI ? "按住以移动 / 抬起 / 旋转场景（WASD + 鼠标）" : "Hold to Move / Lift / Rotate Scene (WASD + Mouse)")],
      ["nudge_target", (chineseUI ? "切换移动目标" : "Cycle Move Target")],
      ["nudge_forward", (chineseUI ? "向前移动" : "Move Forward")],
      ["nudge_back", (chineseUI ? "向后移动" : "Move Back")],
      ["nudge_left", (chineseUI ? "向左移动" : "Move Left")],
      ["nudge_right", (chineseUI ? "向右移动" : "Move Right")],
      ["nudge_up", (chineseUI ? "向上移动" : "Move Up")],
      ["nudge_down", (chineseUI ? "向下移动" : "Move Down")],
      ["nudge_rot_left", (chineseUI ? "向左旋转" : "Rotate Left")],
      ["nudge_rot_right", (chineseUI ? "向右旋转" : "Rotate Right")],
      ["nudge_reset", (chineseUI ? "重置位置" : "Reset Position")],
      ["erect_up", (chineseUI ? "勃起角度上调" : "Erection Angle Up")],
      ["erect_down", (chineseUI ? "勃起角度下调" : "Erection Angle Down")],
    ],
  },
  {
    title: (chineseUI ? "环绕镜头（键盘）" : "Orbit Camera (Keyboard)"),
    items: [
      ["cam_yaw_left", (chineseUI ? "向左环绕" : "Orbit Left")],
      ["cam_yaw_right", (chineseUI ? "向右环绕" : "Orbit Right")],
      ["cam_pitch_up", (chineseUI ? "向上环绕" : "Orbit Up")],
      ["cam_pitch_down", (chineseUI ? "向下环绕" : "Orbit Down")],
      ["cam_zoom_in", (chineseUI ? "放大" : "Zoom In")],
      ["cam_zoom_out", (chineseUI ? "缩小" : "Zoom Out")],
    ],
  },
];

const controllerGroups = () => [
  {
    title: (chineseUI ? "Mandy 约会与邀约（手柄）" : "Mandy Hangout & Bootycall (Controller)"),
    items: [
      ["pad_spend_time", (chineseUI ? "与 Mandy 共度时光（发起）" : "Spend Time With Mandy (Initiate)")],
      ["pad_send_home", (chineseUI ? "送 Mandy 回家（离开）" : "Send Mandy Home (Dismiss)")],
      ["pad_open_modal", (chineseUI ? "打开选项对话框" : "Open Choice Dialog")],
      ["pad_quick_start", (chineseUI ? "快速开始 / 重播" : "Quick Start / Replay")],
      ["pad_end_scene", (chineseUI ? "结束场景" : "End Scene")],
    ],
  },
  {
    title: (chineseUI ? "场景控制（手柄）" : "Scene Controls (Controller)"),
    items: [
      ["pad_next_stage", (chineseUI ? "下一阶段" : "Next Stage")],
      ["pad_prev_stage", (chineseUI ? "上一阶段" : "Previous Stage")],
      ["pad_next_pack", (chineseUI ? "下一个动画包" : "Next Animation Pack")],
      ["pad_prev_pack", (chineseUI ? "上一个动画包" : "Previous Animation Pack")],
      ["pad_speed_up", (chineseUI ? "加速" : "Speed Up")],
      ["pad_speed_down", (chineseUI ? "减速" : "Speed Down")],
      ["pad_cycle_camera", (chineseUI ? "切换镜头" : "Cycle Camera")],
      ["pad_cycle_outfit", (chineseUI ? "切换服装" : "Cycle Outfit")],
    ],
  },
  {
    title: (chineseUI ? "位置调整与勃起（手柄）" : "Positioning & Erection (Controller)"),
    items: [
      ["pad_move_mod", (chineseUI ? "按住以移动 / 抬起 / 旋转场景" : "Hold to Move / Lift / Rotate Scene")],
      ["pad_reset_pos", (chineseUI ? "重置场景位置" : "Reset Scene Position")],
      ["pad_erect_up", (chineseUI ? "勃起角度上调" : "Erection Angle Up")],
      ["pad_erect_down", (chineseUI ? "勃起角度下调" : "Erection Angle Down")],
    ],
  },
];

const PAD_BTN_NAMES = {
  0: "A",
  1: "B",
  2: "X",
  3: "Y",
  4: "LB",
  5: "RB",
  6: "LT",
  7: "RT",
  8: "Back",
  9: "Start",
  10: "L3",
  11: "R3",
  12: "DpadUp",
  13: "DpadDown",
  14: "DpadLeft",
  15: "DpadRight",
};
// Preferred first-button ordering only when two buttons land on the exact same frame.
const PAD_MOD_PREF = new Set(["LB", "RB", "LT", "RT", "L3", "R3", "Back", "Start"]);

let kbDeviceTab = "keyboard";
let capturingKeyAction = null;
let kbCapMod = null;
let kbCapSuppressUntil = 0;
let capturingPadAction = null;
let padCapIgnore = new Set();
let padCapFirstBtn = null;
let padCapPrevDown = new Set();

function startKeyCapture(act) {
  capturingPadAction = null;
  padCapFirstBtn = null;
  if (capturingKeyAction === act) {
    capturingKeyAction = null;
    kbCapMod = null;
  } else {
    capturingKeyAction = act;
    kbCapMod = null;
  }
  render();
}

async function commitKeyBind(act, val) {
  capturingKeyAction = null;
  kbCapMod = null;
  kbCapSuppressUntil = performance.now() + 200;
  try {
    S = await call("set_visf_keybind", { action: act, value: val });
    toast((chineseUI ? `键鼠已绑定 ${act} → ${val}` : `KB+M bound ${act} → ${val}`), true);
  } catch { /* toast shown */ }
  render();
}

function domModName(e) {
  if (e.key === "Alt" || e.code === "AltLeft" || e.code === "AltRight") return "Alt";
  if (e.key === "Control" || e.code === "ControlLeft" || e.code === "ControlRight") return "Ctrl";
  if (e.key === "Shift" || e.code === "ShiftLeft" || e.code === "ShiftRight") return "Shift";
  return null;
}

function activeEventMod(e) {
  if (kbCapMod) return kbCapMod;
  if (e.altKey) return "Alt";
  if (e.ctrlKey) return "Ctrl";
  if (e.shiftKey) return "Shift";
  return null;
}

function domMouseButtonToVisf(btn) {
  if (btn === 0) return "LMB";
  if (btn === 1) return "MMB";
  if (btn === 2) return "RMB";
  if (btn === 3) return "Mouse4";
  if (btn === 4) return "Mouse5";
  return null;
}

function snapshotPadButtons() {
  const down = new Set();
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  for (const p of pads) {
    if (!p) continue;
    for (const idxStr of Object.keys(PAD_BTN_NAMES)) {
      const i = Number(idxStr);
      const b = p.buttons[i];
      if (b && (b.pressed || ((i === 6 || i === 7) && b.value > 0.45))) {
        down.add(i);
      }
    }
  }
  return down;
}

function startPadCapture(act) {
  capturingKeyAction = null;
  if (capturingPadAction === act) {
    capturingPadAction = null;
    padCapFirstBtn = null;
    render();
    return;
  }
  capturingPadAction = act;
  padCapFirstBtn = null;
  padCapIgnore = snapshotPadButtons();
  padCapPrevDown = new Set(padCapIgnore);
  render();
}

function domCodeToVisfKey(e) {
  const c = e.code || "";
  if (/^Key[A-Z]$/.test(c)) return c.slice(3);
  if (/^Digit[0-9]$/.test(c)) return c.slice(5);
  if (/^F([1-9]|1[0-2])$/.test(c)) return c;
  if (/^Numpad[0-9]$/.test(c)) return c;
  const map = {
    Backspace: "Backspace",
    Tab: "Tab",
    Enter: "Enter",
    NumpadEnter: "Enter",
    Space: "Space",
    Insert: "Insert",
    Delete: "Delete",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    ArrowLeft: "Left",
    ArrowUp: "Up",
    ArrowRight: "Right",
    ArrowDown: "Down",
    NumpadDivide: "NumpadDiv",
    NumpadMultiply: "NumpadMul",
    NumpadAdd: "NumpadAdd",
    NumpadSubtract: "NumpadSub",
    NumpadDecimal: "NumpadDec",
    BracketLeft: "LeftBracket",
    BracketRight: "RightBracket",
    Equal: "Plus",
    Minus: "Minus",
    Semicolon: "Semicolon",
    Quote: "Quote",
    Comma: "Comma",
    Period: "Period",
    Slash: "Slash",
    Backslash: "Backslash",
    Backquote: "Tilde",
  };
  return map[c] || null;
}

let S = null;                 // status from the backend
let tab = "mods";
const TABS = ["mods", "install", "settings"];
let busy = false;
const expandedDesc = new Set();

// Focus: every page has one or two zones; each zone is a list of items
// { el, act(), left(), right(), help, disabled }.
const nav = {
  mods: { zone: 0, idx: [0, 0] },
  install: { zone: 0, idx: [0] },
  settings: { zone: 0, idx: [0, 0] },
};
let zones = [[], []];

// ------------------------------------------------------------------ backend calls

async function call(cmd, args) {
  try {
    const r = await invoke(cmd, args || {});
    return r;
  } catch (e) {
    toast(String(e));
    throw e;
  }
}

async function refresh() {
  try { S = await invoke("get_status"); } catch (e) { toast(String(e)); return; }
  render();
}

// ------------------------------------------------------------------ helpers

function toast(text, info, sub) {
  const t = $("toast");
  $("toast-title").textContent = localizeMessage(text);
  $("toast-sub").textContent = sub ? localizeMessage(sub) : "";
  t.className = "toast " + (info ? "info" : "error");
  t.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { t.hidden = true; }, 5200);
}

function banner(title, sub, fail) {
  toast(title, !fail, sub);
}

function confirmBox(title, text, yes, no) {
  return new Promise((resolve) => {
    $("modal-title").textContent = title;
    $("modal-text").textContent = text;
    $("modal-yes").textContent = yes || (chineseUI ? "确定" : "OK");
    $("modal-no").textContent = no || (chineseUI ? "取消" : "Cancel");
    const modal = $("modal");
    modal.hidden = false;
    const done = (v) => {
      modal.hidden = true;
      $("modal-yes").onclick = $("modal-no").onclick = modal.onclick = null;
      confirmBox.open = null;
      resolve(v);
    };
    $("modal-yes").onclick = () => done(true);
    $("modal-no").onclick = () => done(false);
    modal.onclick = (e) => { if (e.target === modal) done(false); };
    confirmBox.open = done;
  });
}

function needsPesterPatch() {
  return !!(
    S &&
    S.root &&
    S.installed &&
    switchOn("intimacy.enabled", false) &&
    S.pester_patch &&
    S.pester_patch.state !== "patched"
  );
}

function goToVisfTab() {
  const mods = modsWithSwitches();
  const idx = mods.findIndex((m) => m.id === "intimacy");
  if (idx >= 0) {
    nav.mods.idx[0] = idx;
    nav.mods.zone = 1;
  }
  tab = "mods";
  render();
  const sec = document.getElementById("pester-patch-section");
  if (sec) sec.scrollIntoView({ behavior: "smooth", block: "center" });
}

function renderPesterWarning(noticeEl, onVisfCard) {
  const txt = el(
    "span",
    "notice-text clickable",
    (chineseUI ? "Pester 与 Fappages 界面美术补丁尚未应用 —— 打补丁之前，Pester 只会显示占位的卡片和图标。" : "Pester & Fappages UI Art Patch isn't applied yet — Pester will show placeholder cards & icons until patched.")
  );
  txt.title = (chineseUI ? "点击跳转到 VISF → Pester 与 Fappages 界面美术补丁" : "Click to jump to VISF → Pester & Fappages UI Art Patch");
  txt.onclick = goToVisfTab;
  const actions = el("div", "notice-actions");
  if (!onVisfCard) {
    const goBtn = el("button", null, (chineseUI ? "打开 VISF" : "Open VISF"));
    goBtn.disabled = busy;
    goBtn.onclick = goToVisfTab;
    actions.append(goBtn);
  }
  const applyBtn = el("button", "primary", busy ? (chineseUI ? "正在打补丁…" : "Patching…") : (chineseUI ? "立即应用" : "Apply Now"));
  applyBtn.disabled = busy || S.running || (S.pester_patch && S.pester_patch.state === "unknown");
  applyBtn.onclick = () => applyPesterPatch(true);
  actions.append(applyBtn);
  noticeEl.append(txt, actions);
  noticeEl.hidden = false;
}

function modsWithSwitches() {
  if (!S) return [];
  return chineseUI ? localizedMods(S.catalog) : S.catalog.mods;
}

function switchOn(key, defaultOn) {
  if (!S) return !!defaultOn;
  if (Object.prototype.hasOwnProperty.call(S.switches, key)) return !!S.switches[key];
  return !!defaultOn;
}

function labelOf(key) {
  for (const m of modsWithSwitches()) for (const s of m.switches) if (s.key === key) return s.label;
  return key;
}

function modValue(m) {
  if (m.id === "vicehook") {
    const state = S.vicehook;
    const labels = {
      vise: "VISE",
      bundled: chineseUI ? "已安装" : "Installed",
      external: chineseUI ? "独立安装" : "External",
      older: chineseUI ? "可更新" : "Update",
      disabled: chineseUI ? "已禁用" : "Disabled",
    };
    return { text: labels[state] || (chineseUI ? "未安装" : "Not installed"), on: !!labels[state] && state !== "disabled" };
  }
  if (m.always_on) return S.installed ? { text: (chineseUI ? "已包含" : "Included"), on: true } : { text: (chineseUI ? "未安装" : "Not installed"), on: false };
  const n = m.switches.filter((s) => switchOn(s.key, s.default_on)).length;
  if (n === 0) return { text: (chineseUI ? "关" : "Off"), on: false };
  if (n === m.switches.length) return { text: (chineseUI ? "开" : "On"), on: true };
  return { text: (chineseUI ? `已开启 ${n}/${m.switches.length}` : `${n} of ${m.switches.length} on`), on: true };
}

// ------------------------------------------------------------------ render

function render() {
  if (!S) return;
  document.querySelectorAll(".tabs button").forEach((b) => {
    const active = b.dataset.tab === tab;
    b.classList.toggle("active", active);
    b.setAttribute("aria-selected", active ? "true" : "false");
  });
  document.querySelectorAll(".page").forEach((p) => p.classList.toggle("active", p.id === "page-" + tab));
  renderChip();
  if (tab === "mods") renderMods();
  if (tab === "install") renderInstall();
  if (tab === "settings") renderSettings();
  renderPlay();
  applyFocus();
}

function renderChip() {
  const c = $("chip");
  c.replaceChildren();
  const makeDot = (cls) => el("span", "status-dot " + cls);
  if (!S.root) {
    c.append(makeDot("bad"), el("span", null, chineseUI ? "未选择启动器文件夹" : "Launcher folder not picked"));
    c.onclick = () => setTab("install");
    return;
  }
  const fam = S.launcher && S.launcher.family && S.launcher.family !== "Other" ? S.launcher.family + " · " : "";
  if (S.legacy_compiled_exe) {
    c.append(makeDot("warn"), el("span", null, fam + (chineseUI ? "需要原版 " : "Needs stock ")), el("b", null, "larp.exe"));
    c.onclick = () => setTab("install");
    return;
  }
  const modeTag = S.install_mode === "universal" ? (chineseUI ? "（通用版）" : " (Universal)") : "";
  if (S.installed && S.up_to_date) {
    c.append(makeDot("on"), el("span", null, fam + (chineseUI ? "模组支持 " : "Mod support ")), el("b", null, "v" + S.installed + modeTag));
    c.onclick = () => setTab("install");
    return;
  }
  if (S.installed) {
    c.append(makeDot("warn"), el("span", null, fam + (chineseUI ? "可更新 " : "Update ready ")), el("b", null, "v" + S.catalog.version));
    c.onclick = () => setTab("install");
    return;
  }
  c.append(makeDot("bad"), el("span", null, fam + (chineseUI ? "模组支持未安装" : "Mod support not installed")));
  c.onclick = () => setTab("install");
}

function renderPlay() {
  const p = $("btn-play");
  p.classList.toggle("running", !!S.running);
  const isVodkaGui = S.launcher && S.launcher.family === "VODKA" && S.start && S.start.toLowerCase() === "vodka-launcher.exe";
  const label = p.querySelector("span");
  if (label) {
    label.textContent = S.running
      ? (chineseUI ? "运行中" : "Running")
      : (isVodkaGui ? (chineseUI ? "打开 VODKA" : "Open VODKA") : (chineseUI ? "启动游戏" : "Play"));
  }
  p.disabled = !S.root || !S.start || S.running || busy;
}

function renderMods() {
  const notice = $("mods-notice");
  notice.replaceChildren();
  notice.hidden = true;
  const goInstall = (label) => { const b = el("button", null, label); b.onclick = () => setTab("install"); return b; };
  if (!S.root) {
    notice.append(el("span", null, (chineseUI ? "首先，请告诉管理器你的启动器在哪里。" : "First, show the manager where your launcher is.")), goInstall((chineseUI ? "去设置" : "Set up")));
    notice.hidden = false;
  } else if (S.legacy_compiled_exe) {
    const fixBtn = el("button", null, (chineseUI ? "安装原版 LARP" : "Install Stock LARP"));
    fixBtn.onclick = () => installStockLarp();
    notice.append(
      el("span", null, (chineseUI ? "你的 bin\\larp.exe 内置了旧版编译进去的模组，会阻止新的通用模组加载。请换成原版 larp.exe（会保留模组和存档）：" : "Your bin\\larp.exe has older compiled-in mods, which blocks new Universal mods. Swap in stock larp.exe (keeps mods & saves):")),
      fixBtn
    );
    notice.hidden = false;
  } else if (!S.installed) {
    notice.append(el("span", null, (chineseUI ? "模组支持尚未安装，因此这些开关在游戏内不会生效。" : "Mod support isn't installed yet, so these switches do nothing in game.")), goInstall((chineseUI ? "安装" : "Install")));
    notice.hidden = false;
  } else if (S.manager_update_available && S.catalog.manager) {
    const u = el("button", null, (chineseUI ? `将管理器更新到 v${S.catalog.manager.version}` : `Update Manager to v${S.catalog.manager.version}`));
    u.onclick = updateManager;
    notice.append(el("span", null, (chineseUI ? `6sex Mod Manager v${S.catalog.manager.version} 已发布。` : `6sex Mod Manager v${S.catalog.manager.version} is available.`)), u);
    notice.hidden = false;
  } else if (S.installed && !S.up_to_date && !S.running && (!S.launcher || S.launcher.ok)) {
    const u = el("button", null, (chineseUI ? `将模组更新到 v${S.catalog.version}` : `Update Mods to v${S.catalog.version}`));
    u.onclick = install;
    notice.append(
      el("span", null, (chineseUI ? `你已安装的模组文件已过期（缺少较新的模组/修复）。请更新到 v${S.catalog.version}：` : `Your installed mod files are outdated (missing newer mods/fixes). Update to v${S.catalog.version}:`)),
      u
    );
    notice.hidden = false;
  } else if (S.running) {
    notice.append(el("span", null, (chineseUI ? "游戏正在运行。请在暂停菜单 › 模组设置 中更改模组，或关闭游戏后在此更改。" : "The game is running. Change mods in the pause menu › Mod Settings, or close the game to change them here.")));
    notice.hidden = false;
  } else if (needsPesterPatch()) {
    const curMod = modsWithSwitches()[Math.min(nav.mods.idx[0], Math.max(0, modsWithSwitches().length - 1))];
    renderPesterWarning(notice, !!(curMod && curMod.id === "intimacy"));
  }

  const mods = modsWithSwitches();
  const n = nav.mods;
  n.idx[0] = Math.min(n.idx[0], mods.length - 1);
  const list = $("modlist");
  list.replaceChildren();
  zones = [[], []];
  mods.forEach((m, i) => {
    const v = modValue(m);
    const r = el("div", "sidebar-item" + (i === n.idx[0] ? " selected" : ""));
    r.append(el("span", "status-dot" + (v.on ? " on" : "")));
    const main = el("div", "item-main");
    const nameEl = el("span", "item-name", m.name);
    nameEl.title = m.name;
    main.append(nameEl, el("span", "item-meta", `v${m.version}${m.tag ? " · " + m.tag : ""}`));
    r.append(main);
    r.append(el("span", "item-state" + (v.on ? " on" : ""), v.text));
    r.onclick = () => { n.zone = 0; n.idx[0] = i; n.idx[1] = 0; render(); };
    list.append(r);
    zones[0].push({
      el: r,
      help: m.description,
      act: () => { if (m.switches.length || m.id === "vicehook") { n.zone = 1; n.idx[1] = 0; render(); } },
      right: () => { if (m.switches.length || m.id === "vicehook") { n.zone = 1; n.idx[1] = 0; render(); } },
      select: () => { n.idx[0] = i; n.idx[1] = 0; render(); },
    });
  });

  const m = mods[n.idx[0]];
  const d = $("moddetail");
  d.replaceChildren();
  if (!m) return;
  const viseBridge = m.id === "vicehook" && S.vicehook === "vise";
  const isHook = m.id === "vicehook";
  const mv = modValue(m);

  const header = el("div", "detail-header");
  const titleRow = el("div", "detail-title-row");
  titleRow.append(el("h1", "detail-title", m.name));
  titleRow.append(el("span", "badge", viseBridge ? "VISE" : `v${m.version}`));
  if (m.tag && !viseBridge) titleRow.append(el("span", "badge", m.tag));
  titleRow.append(el("span", "badge" + (mv.on ? " ok" : ""), mv.text));
  header.append(titleRow);

  if (m.description) {
    const descBlock = el("div", "desc-block");
    const isLong = m.description.length > 260;
    const isExpanded = expandedDesc.has(m.id);
    const descP = el("p", "desc" + (isLong && !isExpanded ? " clamped" : ""), m.description);
    descBlock.append(descP);
    if (isLong) {
      const moreBtn = el("button", "link", isExpanded
        ? (chineseUI ? "收起说明" : "Show less")
        : (chineseUI ? "展开完整说明" : "Read full description"));
      moreBtn.type = "button";
      moreBtn.onclick = () => {
        if (expandedDesc.has(m.id)) expandedDesc.delete(m.id);
        else expandedDesc.add(m.id);
        render();
      };
      descBlock.append(moreBtn);
    }
    header.append(descBlock);
  }
  d.append(header);

  if (m.always_on && !isHook) {
    const incCard = el("div", "card " + (S.installed ? "ok" : ""));
    const pad = el("div", "card-pad");
    pad.append(el("div", "card-status", S.installed
      ? (chineseUI ? "随模组支持一同提供。在游戏内按 ESC：你会在“设置”下方找到它。" : "Included with mod support. Press ESC in game: you'll find it below Settings.")
      : (chineseUI ? "随模组支持一同提供：请在“安装”标签页中安装。" : "Comes with mod support: install it on the Install tab.")));
    incCard.append(pad);
    d.append(incCard);
    return;
  }

  if (!isHook && m.switches.length) {
    const sec = el("div", "section-block");
    sec.append(el("div", "section-title", (chineseUI ? "开关" : "Switches")));
    const card = el("div", "card");
    m.switches.forEach((s, j) => {
      const needsOff = s.needs && !switchOn(s.needs);
      const locked = S.running || !S.root;
      const on = switchOn(s.key, s.default_on);
      const r = el("div", "switch-row" + (needsOff || locked ? " disabled" : ""));
      r.setAttribute("role", "switch");
      r.setAttribute("aria-checked", on ? "true" : "false");

      const textCol = el("div", "switch-text");
      const labelLine = el("div", "switch-label-line");
      labelLine.append(el("span", "switch-label", s.label));
      if (needsOff) labelLine.append(el("span", "needs-pill", (chineseUI ? "需要 " : "Requires ") + labelOf(s.needs)));
      textCol.append(labelLine);
      if (s.help) textCol.append(el("div", "switch-help", s.help));

      const toggleEl = el("span", "toggle" + (on ? " on" : ""));
      toggleEl.setAttribute("aria-hidden", "true");
      r.append(textCol, toggleEl);

      const toggle = async (want) => {
        if (needsOff || locked) {
          if (S.running) toast((chineseUI ? "请先关闭游戏，或使用暂停菜单 › 模组设置。" : "Close the game first, or use the pause menu › Mod Settings."));
          else if (!S.root) toast((chineseUI ? "请先选择你的启动器文件夹（安装标签页）。" : "Pick your launcher folder first (Install tab)."));
          else toast((chineseUI ? `请先开启${labelOf(s.needs)}。` : `Turn on ${labelOf(s.needs)} first.`));
          return;
        }
        const to = want === undefined ? !on : want;
        if (to === on) return;
        S = await call("set_switch", { key: s.key, on: to });
        render();
        if (s.key === "intimacy.enabled" && to === true && needsPesterPatch()) {
          const applyNow = await confirmBox(
            (chineseUI ? "应用 Pester 与 Fappages 界面美术补丁？" : "Apply Pester & Fappages UI Art Patch?"),
            (chineseUI ? `VISF 现已开启，但 Pester 与 Fappages 界面美术补丁尚未应用。若不应用，Pester 只会显示原版的占位卡片和图标，而不是 50 张 AI 头像与自定义的 Pester/Fappages 手机图标。\n\n现在应用吗（约 0.5 秒，会自动备份 ttdb_ui.ttpf.6sex-orig）？` : `VISF is now ON, but the Pester & Fappages UI Art Patch isn't applied yet. Without it, Pester shows stock placeholder cards & icons instead of the 50 AI portraits and custom Pester/Fappages phone icons.\n\nApply it now (~0.5 seconds, backs up ttdb_ui.ttpf.6sex-orig automatically)?`),
            (chineseUI ? "立即应用" : "Apply Now"),
            (chineseUI ? "稍后" : "Later")
          );
          if (applyNow) await applyPesterPatch(true);
        }
      };
      r.onclick = () => { n.zone = 1; n.idx[1] = j; toggle(); };
      card.append(r);
      zones[1].push({ el: r, help: s.help, act: () => toggle(), left: () => toggle(false), right: () => toggle(true), disabled: needsOff });
    });
    sec.append(card);
    d.append(sec);
  }

  if (isHook) {
    const sec = el("div", "section-block");
    sec.append(el("div", "section-title", chineseUI ? "模组安装位置" : "Where to put your mods"));
    const card = el("div", "card");
    const pad = el("div", "card-pad");
    const info = {
      vise: chineseUI ? "由 VISE 提供 ViceHook 兼容层。请在 bin 文件夹下安装插件和脚本。" : "VISE provides the ViceHook bridge. Install its plugins and scripts under bin.",
      external: chineseUI ? "保留了已有的 ViceHook。请自行更新。请在现有 DLL 旁安装插件。" : "Your existing ViceHook is managed separately. Install plugins beside its DLL and update it yourself.",
      disabled: chineseUI ? "ViceHook 已禁用。请在启动器中重新启用，或在关闭游戏后移除 DLL 的 .off 或 .disabled 后缀。" : "ViceHook is disabled. Enable it in the launcher or remove the DLL’s .off or .disabled suffix with the game closed.",
      older: chineseUI ? "选择更新模组以升级旧版 ViceHook。" : "Choose Update Mods to upgrade the older ViceHook release.",
    };
    pad.append(el("div", "card-status", info[S.vicehook] || (chineseUI
      ? "关闭游戏。打开含 mods.ini 的启动器文件夹。只安装可信的模组。"
      : "Close the game. Open the launcher folder containing mods.ini. Only install trusted mods.")));
    const folders = el("dl", "kv-table");
    for (const [label, path] of viseBridge ? [
      [chineseUI ? "脚本运行库" : "Script runtime", "bin\\ViceHook.dll"],
      [chineseUI ? "ASI 插件" : "ASI plugins", "bin\\plugins\\*.asi"],
      ["Luau", "bin\\scripts\\"],
      [chineseUI ? "VISE 模组包" : "VISE packages", "bin\\packages\\<id>\\"],
    ] : [
      [chineseUI ? "脚本运行库" : "Script runtime", "mods\\ViceHook.dll"],
      [chineseUI ? "ASI 插件" : "ASI plugins", "mods\\*.asi"],
      [chineseUI ? "Lua 和 Luau 脚本" : "Lua and Luau", "mods\\scripts\\"],
      [chineseUI ? "VISE 模组包" : "VISE packages", "mods\\packages\\<id>\\"],
    ]) {
      folders.append(el("dt", null, label), el("dd", null, path));
    }
    pad.append(folders);
    if (!viseBridge) pad.append(el("div", "card-sub", chineseUI
      ? "请将 Kerosene.asi 和 Kerosene 文件夹放在一起。请勿复制旧版 compat 文件夹中的 DLL。"
      : "Keep Kerosene.asi beside its Kerosene folder. Leave the old compat DLL in place."));

    const actions = el("div", "actions-row");
    const folder = el("button", "btn primary", chineseUI ? "打开启动器文件夹" : "Open launcher folder");
    folder.type = "button";
    folder.disabled = !S.root;
    const openFolder = () => call("open_folder");
    folder.onclick = openFolder;
    actions.append(folder);
    zones[1].push({
      el: folder, act: openFolder, disabled: folder.disabled,
      help: chineseUI ? "打开启动器文件夹。" : "Open the launcher folder.",
    });
    if (!viseBridge) {
      const link = el("button", "btn", chineseUI ? "安装说明与 SDK" : "Setup & SDK");
      link.type = "button";
      const open = () => call("open_vicehook");
      link.onclick = open;
      actions.append(link);
      zones[1].push({ el: link, act: open, help: chineseUI ? "在 GitHub 上查看 ViceHook 安装说明和 SDK。" : "Open the ViceHook setup guide and SDK on GitHub." });
    }
    pad.append(actions);
    card.append(pad);
    sec.append(card);
    d.append(sec);
    return;
  }

  if (m.id === "vi-body") {
    const sec = el("div", "section-block");
    sec.append(el("div", "section-title", (chineseUI ? "CBBE / HIMBO / BodySlide 预设安装器" : "CBBE / HIMBO / BodySlide Preset Installer")));
    const card = el("div", "card");
    const pad = el("div", "card-pad");
    pad.append(el("div", "card-sub", chineseUI
      ? "打开 VI-Body-Preset-Installer.exe，可拖放 Skyrim CBBE / 3BA / BHUNP / UNP / HIMBO / OBody 的 .xml 或 .zip 预设（追加到已安装预设库中，不会覆盖）。"
      : "Launch VI-Body-Preset-Installer.exe to drag & drop CBBE / 3BA / BHUNP / UNP / HIMBO / OBody .xml or .zip presets into your library without overwriting."));
    const actions = el("div", "actions-row");
    const instBtn = el("button", "btn primary", (chineseUI ? "打开预设安装器" : "Open Preset Installer"));
    instBtn.type = "button";
    instBtn.disabled = !S.root;
    const openInstaller = async () => {
      if (!S.root) { toast((chineseUI ? "请先选择你的启动器文件夹（安装标签页）。" : "Pick your launcher folder first (Install tab).")); return; }
      try {
        await call("open_body_preset_installer");
        toast((chineseUI ? "已打开 VI Body 预设安装器。" : "Opened VI Body Preset Installer."), true);
      } catch { /* toast shown */ }
    };
    instBtn.onclick = openInstaller;
    actions.append(instBtn);
    zones[1].push({
      el: instBtn,
      help: (chineseUI ? "打开 VI-Body-Preset-Installer.exe。" : "Opens VI-Body-Preset-Installer.exe."),
      act: openInstaller,
      disabled: !S.root,
    });
    const dirBtn = el("button", "btn", (chineseUI ? "打开预设文件夹" : "Open presets folder"));
    dirBtn.type = "button";
    dirBtn.disabled = !S.root;
    const openDir = async () => {
      if (!S.root) { toast((chineseUI ? "请先选择你的启动器文件夹（安装标签页）。" : "Pick your launcher folder first (Install tab).")); return; }
      await call("open_body_presets_folder");
    };
    dirBtn.onclick = openDir;
    actions.append(dirBtn);
    zones[1].push({
      el: dirBtn,
      help: (chineseUI ? "在资源管理器中打开 mods/body_studio/presets。" : "Opens mods/body_studio/presets in Explorer."),
      act: openDir,
      disabled: !S.root,
    });
    pad.append(actions);
    card.append(pad);
    sec.append(card);
    d.append(sec);
  }

  if (m.id === "intimacy") {
    const warnCard = el("div", "card warn");
    const warnPad = el("div", "card-pad");
    warnPad.append(el(
      "div",
      "card-status",
      (chineseUI ? "开发中兼容性提示：与 VISF 同时启用其它模组可能引发错误或冲突。如果遇到问题，请在使用 VISF 时禁用其它模组。未来更新还会加入更多角色和选项。" : "WIP Compatibility Notice: Having other mods enabled alongside VISF may potentially cause bugs or conflicts. If you run into issues, disable other mods while using VISF. More partners and options are coming in future updates.")
    ));
    warnPad.append(el(
      "div",
      "card-sub",
      (chineseUI ? "Mandy 身体与 Pester 界面美术：VISF 会在运行时自动为 Mandy 换上肤色匹配的阴道与乳头 —— 点击下方的一键补丁，可获得 Pester 的 50 张 AI 头像 + 自定义 Pester/Fappages 手机图标，以及 Mandy 配套的胸部乳晕。" : "Mandy Body & Pester UI Art: VISF automatically equips Mandy's skin-tone-matched vagina & nipples at runtime — click the 1-click patchers below for Pester's 50 AI portraits + custom Pester/Fappages phone icons and Mandy's matching chest areolas.")
    ));
    warnCard.append(warnPad);
    d.append(warnCard);

    const pp = S.pester_patch || { state: "not_set", game_dir: null, ttpf_path: null, backup: false, detail: "" };
    const pSec = el("div", "section-block");
    pSec.id = "pester-patch-section";
    pSec.append(el("div", "section-title", (chineseUI ? "Pester 与 Fappages 界面美术补丁" : "Pester & Fappages UI Art Patch")));
    const pCard = el("div", "card " + (pp.state === "patched" ? "ok" : pp.state === "stock" ? "warn" : pp.state === "unknown" ? "bad" : ""));
    const pPad = el("div", "card-pad");
    const pStatusText = pp.state === "patched"
      ? (chineseUI ? "已打补丁 —— 已安装 50 张 Pester AI 头像 + 自定义 Pester（火焰）与 Fappages（\"FP\"）手机图标。" : "Patched — 50 Pester AI profile portraits + custom Pester (flame) & Fappages (\"FP\") phone icons installed.")
      : pp.state === "stock"
        ? (chineseUI ? "未打补丁 —— 原版游戏只有占位的图标/卡片。请点击下方的应用按钮（约 0.5 秒，会自动备份原始文件）。" : "Not patched — stock game has placeholder icons/cards. Click Apply below (takes ~0.5s, backs up original automatically).")
        : pp.detail || (chineseUI ? "请选择你的 Xbox 版游戏文件夹，以便为 Pester 头像和自定义手机应用图标打补丁。" : "Pick your the Xbox title game folder to patch Pester portraits & custom phone app icons.");
    pPad.append(el("div", "card-status", pStatusText));
    if (pp.game_dir) pPad.append(el("div", "mono-path", pp.game_dir));

    const pActions = el("div", "actions-row");
    if (pp.state !== "patched") {
      const pApplyBtn = el("button", "btn primary", busy ? (chineseUI ? "正在打补丁…" : "Patching…") : (chineseUI ? "应用 Pester 与 Fappages 界面补丁" : "Apply Pester & Fappages UI Patch"));
      pApplyBtn.type = "button";
      pApplyBtn.disabled = busy || S.running || pp.state === "unknown";
      pApplyBtn.onclick = () => applyPesterPatch(false);
      pActions.append(pApplyBtn);
      zones[1].push({
        el: pApplyBtn,
        help: (chineseUI ? `备份 data\\ttdb\\ui\\ttdb_ui.ttpf（.6sex-orig），并仅修补 52 个未使用的槽位。` : `Backs up data\\ttdb\\ui\\ttdb_ui.ttpf (.6sex-orig) and patches ONLY 52 unused slots.`),
        act: () => applyPesterPatch(false),
        disabled: pApplyBtn.disabled,
      });
    } else if (pp.backup) {
      const pRestBtn = el("button", "btn", busy ? (chineseUI ? "正在还原…" : "Restoring…") : (chineseUI ? "还原原始 UI 归档" : "Restore Original UI Archive"));
      pRestBtn.type = "button";
      pRestBtn.disabled = busy || S.running;
      pRestBtn.onclick = restorePesterPatch;
      pActions.append(pRestBtn);
      zones[1].push({
        el: pRestBtn,
        help: (chineseUI ? `从 ttdb_ui.ttpf.6sex-orig 还原原版 ttdb_ui.ttpf。` : `Restores stock ttdb_ui.ttpf from ttdb_ui.ttpf.6sex-orig.`),
        act: restorePesterPatch,
        disabled: pRestBtn.disabled,
      });
    }
    if (pActions.childElementCount) pPad.append(pActions);
    pCard.append(pPad);
    pSec.append(pCard);
    d.append(pSec);
  }

  if (m.id === "undress-wardrobe" || m.id === "intimacy" || m.id === "vi-body") {
    const mp = S.mandy_patch || { state: "not_set", game_dir: null, ttpf_path: null, backup: false, detail: "" };
    const mSec = el("div", "section-block");
    mSec.append(el("div", "section-title", (chineseUI ? "Mandy 皮肤与乳晕贴图补丁" : "Mandy Skin & Areola Texture Patch")));
    const card = el("div", "card " + (mp.state === "patched" ? "ok" : mp.state === "stock" ? "warn" : mp.state === "unknown" ? "bad" : ""));
    const pad = el("div", "card-pad");
    const statusText = mp.state === "patched"
      ? (chineseUI ? "已打补丁 —— Mandy 的胸部皮肤已换上肤色匹配的玫瑰棕色乳晕。" : "Patched — Mandy's chest skin has tone-matched rosy-tan areolas.")
      : mp.state === "stock"
        ? (chineseUI ? "未打补丁 —— 原版游戏中 Mandy 没有绘制乳晕。请点击下方的应用按钮（会自动备份原始文件）。" : "Not patched — stock game has no painted areolas on Mandy. Click Apply below (backs up original automatically).")
        : mp.detail || (chineseUI ? "请选择你的 Xbox 版游戏文件夹，以便为 Mandy 的胸部贴图打补丁。" : "Pick your the Xbox title game folder to patch Mandy's chest texture.");
    pad.append(el("div", "card-status", statusText));
    if (mp.game_dir) pad.append(el("div", "mono-path", mp.game_dir));

    const actions = el("div", "actions-row");
    if (mp.state !== "patched") {
      const applyBtn = el("button", "btn primary", busy ? (chineseUI ? "正在打补丁…" : "Patching…") : (chineseUI ? "应用 Mandy 乳晕补丁" : "Apply Mandy Areola Patch"));
      applyBtn.type = "button";
      applyBtn.disabled = busy || S.running || mp.state === "unknown";
      applyBtn.onclick = applyMandyPatch;
      actions.append(applyBtn);
      zones[1].push({
        el: applyBtn,
        help: (chineseUI ? `备份并修补 Mandy 的胸部漫反射贴图。` : `Backs up and patches Mandy's chest diffuse texture.`),
        act: applyMandyPatch,
        disabled: applyBtn.disabled,
      });
    } else if (mp.backup) {
      const restBtn = el("button", "btn", busy ? (chineseUI ? "正在还原…" : "Restoring…") : (chineseUI ? "还原原始贴图" : "Restore Original Texture"));
      restBtn.type = "button";
      restBtn.disabled = busy || S.running;
      restBtn.onclick = restoreMandyPatch;
      actions.append(restBtn);
      zones[1].push({
        el: restBtn,
        help: (chineseUI ? `从备份还原原始贴图。` : `Restores original texture from backup.`),
        act: restoreMandyPatch,
        disabled: restBtn.disabled,
      });
    }
    const dirBtn = el("button", "btn", mp.game_dir ? (chineseUI ? "更改 Xbox 版游戏文件夹" : "Change Game Folder") : (chineseUI ? "选择 Xbox 版游戏文件夹" : "Pick Game Folder"));
    dirBtn.type = "button";
    dirBtn.disabled = busy || S.running;
    dirBtn.onclick = pickGameDir;
    actions.append(dirBtn);
    zones[1].push({
      el: dirBtn,
      help: (chineseUI ? "选择你的 Xbox 版游戏文件夹。" : "Pick your game folder."),
      act: pickGameDir,
      disabled: dirBtn.disabled,
    });
    pad.append(actions);
    card.append(pad);
    mSec.append(card);
    d.append(mSec);
  }

  if (m.id === "intimacy") {
    const kb = S.visf_keybinds || {
      preset: "default",
      pad_preset: "standard",
      controller_swap_modifiers: false,
      keys: {},
      pad: {},
      ini_path: null,
    };
    const kbSec = el("div", "section-block");
    kbSec.append(el("div", "section-title", (chineseUI ? "VISF 控制与按键绑定（实时热重载）" : "VISF Controls & Keybinds (Live Hot-Reload)")));
    const kbCard = el("div", "card");
    const kbPad = el("div", "card-pad");

    const devRow = el("div", "pill-group");
    [
      ["keyboard", (chineseUI ? "键盘 + 鼠标" : "Keyboard + Mouse")],
      ["controller", (chineseUI ? "手柄（Xbox / PlayStation）" : "Controller (Xbox / PlayStation)")],
    ].forEach(([did, dlbl]) => {
      const db = el("button", "pill-btn" + (kbDeviceTab === did ? " active" : ""), dlbl);
      db.type = "button";
      db.onclick = () => {
        kbDeviceTab = did;
        capturingKeyAction = null;
        kbCapMod = null;
        capturingPadAction = null;
        padCapFirstBtn = null;
        render();
      };
      devRow.append(db);
    });
    kbPad.append(devRow);

    const isPromptCapture = capturingKeyAction === "spend_time" || capturingKeyAction === "send_home";
    const promptKeyList = (kb.prompt_keys && kb.prompt_keys.length)
      ? kb.prompt_keys.join(", ")
      : "F, Space, Shift, R, Tab, Q, RMB, LMB, Ctrl, C, E, Up, Down, Left, V";
    kbPad.append(el(
      "div",
      capturingKeyAction || capturingPadAction ? "card-status" : "card-sub",
      capturingKeyAction
        ? (isPromptCapture
            ? (chineseUI ? `原生提示键帽绑定 —— 按下或组合 bindings.ini 中的按键（${promptKeyList}）（Esc 取消）…` : `Native prompt keycap bind — press or combine keys from your bindings.ini (${promptKeyList}) (Esc to cancel)...`)
            : (chineseUI ? "按下一个按键、按住 Alt/Ctrl/Shift + 按键、点击 RMB/MMB/Mouse4/Mouse5，或使用滚轮（Esc 取消）…" : "Press a key, hold Alt/Ctrl/Shift + key, click RMB/MMB/Mouse4/Mouse5, or scroll wheel (Esc to cancel)..."))
        : capturingPadAction
          ? (chineseUI ? "轻按任意按钮即为单键绑定，或按住一个按钮再按第二个组成组合键（Esc 取消）…" : "Tap any button for a singular bind, or hold any button + press a second for a combo (Esc to cancel)...")
          : kbDeviceTab === "controller"
            ? (chineseUI ? "选择手柄预设，或点击下方任一绑定 —— 轻按一个按钮（如 Y），或按住一个再按另一个组成组合键（如 LB+Y、LT+X、L3+Y）。会保存到 intimacy-keys.ini 并在游戏内实时生效。" : "Pick a controller preset or click any bind below — tap one button (e.g. Y) or hold one + press another for any combo (e.g. LB+Y, LT+X, L3+Y). Saves to intimacy-keys.ini and applies live in-game.")
            : (chineseUI ? "选择键鼠预设，或点击下方任一绑定 —— 轻按一个按键、按住 Ctrl/Shift/Alt + 按键组成组合键（如 Ctrl+E、Ctrl+R）、点击 Mouse4/Mouse5/MMB/RMB，或使用滚轮。「共度时光」和「送回家」使用原生 bindings.ini 键帽图标。" : "Pick a KB+M preset or click any bind below — tap a key, hold Ctrl/Shift/Alt + key for a combo (e.g. Ctrl+E, Ctrl+R), click Mouse4/Mouse5/MMB/RMB, or scroll wheel. Spend Time & Send Home use native bindings.ini keycap icons.")
    ));
    if (kb.ini_path) kbPad.append(el("div", "mono-path", kb.ini_path));

    if (kbDeviceTab === "keyboard") {
      const presetRow = el("div", "pill-group");
      [
        ["default", (chineseUI ? "默认（全键盘）" : "Default (Full KB)")],
        ["tkl", (chineseUI ? "TKL / 60%（无小键盘）" : "TKL / 60% (No Numpad)")],
        ["vodka_safe", (chineseUI ? "无 F7/F10" : "No F7/F10")],
        ...(S.vise ? [["vise", "VISE"]] : []),
        ["vodka_tkl", (chineseUI ? "TKL（无 F7/F10）" : "TKL (No F7/F10)")],
      ].forEach(([pid, plbl]) => {
        const pb = el("button", "pill-btn" + (kb.preset === pid ? " active" : ""), plbl);
        pb.type = "button";
        pb.disabled = !S.root || busy;
        pb.onclick = async () => {
          capturingKeyAction = null;
          kbCapMod = null;
          capturingPadAction = null;
          try { S = await call("apply_visf_keybind_preset", { preset: pid }); toast((chineseUI ? `已应用${plbl}按键绑定。` : `Applied ${plbl} keybinds.`), true); } catch { return; }
          render();
        };
        presetRow.append(pb);
      });
      kbPad.append(presetRow);

      keyboardGroups().forEach((grp) => {
        kbPad.append(el("div", "kb-group-title", grp.title));
        const grid = el("div", "kb-grid");
        grp.items.forEach(([act, lbl]) => {
          const row = el("div", "kb-row");
          const lblEl = el("span", "kb-lbl", lbl);
          lblEl.title = lbl;
          row.append(lblEl);
          const isCap = capturingKeyAction === act;
          const curVal = (kb.keys && kb.keys[act]) || "None";
          const isPromptDefault = (act === "spend_time" || act === "send_home") && curVal === "None";
          const capText = kbCapMod ? (chineseUI ? `${kbCapMod}+…（或松开）` : `${kbCapMod}+… (or release)`) : (chineseUI ? "按下按键 / 鼠标…" : "Press key / mouse…");
          const displayVal = isCap ? capText : (isPromptDefault ? (chineseUI ? "游戏提示按键" : "Game Prompt") : (curVal === "None" ? (chineseUI ? "无" : "None") : curVal));
          const kbtn = el("button", "kb-btn" + (isCap ? " capturing" : ""), displayVal);
          kbtn.type = "button";
          kbtn.disabled = !S.root || busy;
          kbtn.onclick = () => startKeyCapture(act);
          const clr = el("button", "kb-clear", "×");
          clr.type = "button";
          clr.title = isPromptDefault ? (chineseUI ? "已在使用游戏提示按键" : "Already using Game Prompt") : (chineseUI ? "重置为无 / 游戏提示按键" : "Reset to None / Game Prompt");
          clr.disabled = !S.root || busy || curVal === "None";
          clr.onclick = async () => {
            capturingKeyAction = null;
            kbCapMod = null;
            try { S = await call("set_visf_keybind", { action: act, value: "None" }); } catch { return; }
            render();
          };
          row.append(kbtn, clr);
          grid.append(row);
        });
        kbPad.append(grid);
      });
    } else {
      const padPresetRow = el("div", "pill-group");
      [
        ["standard", (chineseUI ? "标准（LB 动作 / RB 移动）" : "Standard (LB Actions / RB Move)")],
        ["swapped", (chineseUI ? "互换（RB 动作 / LB 移动）" : "Swapped (RB Actions / LB Move)")],
        ...(S.vise ? [["vise", "VISE"]] : []),
      ].forEach(([pid, plbl]) => {
        const pb = el("button", "pill-btn" + (kb.pad_preset === pid ? " active" : ""), plbl);
        pb.type = "button";
        pb.disabled = !S.root || busy;
        pb.onclick = async () => {
          capturingKeyAction = null;
          kbCapMod = null;
          capturingPadAction = null;
          padCapFirstBtn = null;
          try { S = await call("set_visf_controller_preset", { preset: pid }); toast((chineseUI ? `已应用${plbl}手柄绑定。` : `Applied ${plbl} controller binds.`), true); } catch { return; }
          render();
        };
        padPresetRow.append(pb);
      });
      kbPad.append(padPresetRow);

      controllerGroups().forEach((grp) => {
        kbPad.append(el("div", "kb-group-title", grp.title));
        const grid = el("div", "kb-grid");
        grp.items.forEach(([act, lbl]) => {
          const row = el("div", "kb-row");
          const lblEl = el("span", "kb-lbl", lbl);
          lblEl.title = lbl;
          row.append(lblEl);
          const isCap = capturingPadAction === act;
          const curVal = (kb.pad && kb.pad[act]) || "None";
          const isPromptDefault = (act === "pad_spend_time" || act === "pad_send_home") && curVal === "None";
          const capText = padCapFirstBtn ? (chineseUI ? `${padCapFirstBtn}+…（或松开）` : `${padCapFirstBtn}+… (or release)`) : (chineseUI ? "按下按钮…" : "Press button…");
          const displayVal = isCap ? capText : (isPromptDefault ? (chineseUI ? "游戏提示按键" : "Game Prompt") : (curVal === "None" ? (chineseUI ? "无" : "None") : curVal));
          const pbtn = el("button", "kb-btn" + (isCap ? " capturing" : ""), displayVal);
          pbtn.type = "button";
          pbtn.disabled = !S.root || busy;
          pbtn.onclick = () => startPadCapture(act);
          const clr = el("button", "kb-clear", "×");
          clr.type = "button";
          clr.title = isPromptDefault ? (chineseUI ? "已在使用游戏提示按键" : "Already using Game Prompt") : (chineseUI ? "重置为无 / 游戏提示按键" : "Reset to None / Game Prompt");
          clr.disabled = !S.root || busy || curVal === "None";
          clr.onclick = async () => {
            capturingPadAction = null;
            padCapFirstBtn = null;
            try { S = await call("set_visf_padbind", { action: act, value: "None" }); } catch { return; }
            render();
          };
          row.append(pbtn, clr);
          grid.append(row);
        });
        kbPad.append(grid);
      });
    }
    kbCard.append(kbPad);
    kbSec.append(kbCard);
    d.append(kbSec);
  }
}

function renderInstall() {
  const n = nav.install;
  zones = [[], []];
  const iNotice = $("install-notice");
  if (iNotice) {
    iNotice.replaceChildren();
    iNotice.hidden = true;
    if (needsPesterPatch() && !S.running) {
      renderPesterWarning(iNotice, false);
    }
  }
  // Step 1
  const detected = Array.isArray(S.detected_launchers) ? S.detected_launchers : [];
  const larpDet = detected.find((d) => d.family === "LARP");
  const activeFam = S.launcher && S.launcher.family ? S.launcher.family : "";
  const bLarp = $("btn-use-larp");
  bLarp.classList.toggle("active", activeFam === "LARP");
  bLarp.textContent = larpDet ? (chineseUI ? `LARP（${larpDet.folder_name}）` : `LARP (${larpDet.folder_name})`) : (chineseUI ? "LARP（浏览…）" : "LARP (Browse...)");
  bLarp.disabled = busy || S.running;
  bLarp.onclick = () => (larpDet ? selectLauncher(larpDet.path) : pickFolder());

  const detBox = $("launcher-detected");
  detBox.replaceChildren();
  if (detected.length > 1) {
    detBox.hidden = false;
    detBox.append(el("span", "det-label", (chineseUI ? "已检测到：" : "Detected:")));
    detected.forEach((d) => {
      const cb = el("button", "det-chip" + (d.active ? " active" : ""), `${d.label} · ${d.folder_name}`);
      cb.title = d.path;
      cb.disabled = busy || S.running || d.active;
      cb.onclick = () => selectLauncher(d.path);
      detBox.append(cb);
    });
  } else {
    detBox.hidden = true;
  }

  $("root-path").textContent = S.root || (chineseUI ? "尚未选择" : "Not picked yet");
  const step1Done = !!S.root;
  $("step1").classList.toggle("done", step1Done);
  $("step1").querySelector(".step-num").textContent = step1Done ? "✓" : "1";
  $("btn-pick").textContent = S.root ? (chineseUI ? "更改" : "Change") : (chineseUI ? "浏览" : "Browse");
  const ls = $("larp-state");
  const ubtn = $("btn-update-larp");
  if (S.larp_update) {
    ls.hidden = false;
    if (S.legacy_compiled_exe) {
      ls.textContent = (chineseUI ? `检测到内置了旧版模组的 larp.exe —— 请点击“安装原版 LARP”（v${S.larp_update.latest}），以便通用模组正常加载（会保留模组和存档）。` : `Older compiled-in modded larp.exe detected — click Install Stock LARP (v${S.larp_update.latest}) so Universal mods load properly (keeps mods & saves).`);
      ls.className = "state warn";
      ubtn.hidden = false;
      ubtn.textContent = (chineseUI ? `安装原版 v${S.larp_update.latest}` : `Install Stock v${S.larp_update.latest}`);
      ubtn.disabled = busy || S.running || !S.larp_update.asset_name;
    } else if (S.larp_update.available) {
      ls.textContent = (chineseUI ? `已安装 LARP v${S.larp_update.current} —— 新版本 v${S.larp_update.latest} 已发布（更新 LARP 的同时会保留你的模组和存档）。` : `LARP v${S.larp_update.current} installed — v${S.larp_update.latest} is out (updates LARP while keeping your mods & saves).`);
      ls.className = "state warn";
      ubtn.hidden = false;
      ubtn.textContent = (chineseUI ? `更新到 v${S.larp_update.latest}` : `Update to v${S.larp_update.latest}`);
      ubtn.disabled = busy || S.running || !S.larp_update.asset_name;
    } else {
      ls.textContent = (chineseUI ? `LARP v${S.larp_update.current} —— 已与 larpcity/larp 保持最新。` : `LARP v${S.larp_update.current} — up to date with larpcity/larp.`);
      ls.className = "state ok";
      ubtn.hidden = true;
    }
  } else if (S.launcher && S.launcher.family === "VODKA") {
    ls.hidden = false;
    ls.textContent = localizeMessage(S.launcher.message);
    ls.className = "state warn";
    ubtn.hidden = true;
  } else {
    ls.hidden = true;
    ubtn.hidden = true;
  }
  // Step 2
  const st = $("install-state");
  let btn = (chineseUI ? "安装" : "Install");
  const blocked = S.launcher && !S.launcher.ok;
  const isVodka = S.launcher && S.launcher.family === "VODKA";
  const modeLabel = S.install_mode === "universal" && !isVodka
    ? (chineseUI ? "（通用 DLL —— 不受 LARP 更新影响）" : " (Universal DLL — survives LARP updates)")
    : "";
  if (!S.root) { st.textContent = (chineseUI ? "请先选择你的启动器文件夹。" : "Pick your launcher folder first."); st.className = "state"; }
  else if (blocked && !S.installed) { st.textContent = localizeMessage(S.launcher.message); st.className = "state bad"; }
  else if (S.legacy_compiled_exe) { st.textContent = (chineseUI ? "内置旧版模组的 larp.exe 仍在 bin\\ 中 —— 请点击安装/更新（会还原备份），或在步骤 1 中安装原版 LARP，以便通用模组正常加载。" : "Older compiled-in modded larp.exe is still in bin\\ — click Install/Update (restores backup) or Install Stock LARP in Step 1 so Universal mods load."); st.className = "state warn"; btn = (chineseUI ? "更新" : "Update"); }
  else if (S.installed && S.up_to_date) { st.textContent = (chineseUI ? `已安装：v${S.installed}${modeLabel}。一切就绪。` : `Installed: v${S.installed}${modeLabel}. You're all set.`); st.className = "state ok"; btn = (chineseUI ? "重新安装" : "Reinstall"); }
  else if (S.installed === "mismatch") { st.textContent = (chineseUI ? "已安装的模组 exe 与此 LARP 版本不匹配。请更新，或安装通用模组支持。" : "Installed mod exe does not match this LARP version. Update or install universal mod support."); st.className = "state warn"; btn = (chineseUI ? "更新" : "Update"); }
  else if (S.installed === "outdated" || S.installed === "custom") { st.textContent = (chineseUI ? `已安装的模组文件已过期${modeLabel}。请更新到 v${S.catalog.version} 以获取全部最新模组和修复。` : `Outdated mod files installed${modeLabel}. Update to v${S.catalog.version} to get all latest mods & fixes.`); st.className = "state warn"; btn = (chineseUI ? "更新" : "Update"); }
  else if (S.installed) { st.textContent = (chineseUI ? `已安装 v${S.installed}${modeLabel}。新版本 v${S.catalog.version} 已发布。` : `v${S.installed}${modeLabel} installed. v${S.catalog.version} is out.`); st.className = "state warn"; btn = (chineseUI ? "更新" : "Update"); }
  else if (S.backup) { st.textContent = (chineseUI ? "未安装：当前的启动器 exe 是原版（或被启动器更新替换过）。" : "Not installed: the launcher exe in place is stock (or changed by a launcher update)."); st.className = "state warn"; }
  else { st.textContent = (chineseUI ? "未安装。" : "Not installed."); st.className = "state"; }
  if (S.vise) st.textContent += chineseUI
    ? " 已检测到 VISE。保留其 XInput 文件，6sex 由 LARP 的原生模组加载器启动。"
    : " VISE keeps XInput. LARP loads 6sex from bin\\mods.";
  const step2Done = !!S.installed && !!S.up_to_date;
  $("step2").classList.toggle("done", step2Done);
  $("step2").querySelector(".step-num").textContent = step2Done ? "✓" : "2";
  $("btn-install").textContent = btn;
  $("btn-install").disabled = !S.root || busy || S.running || blocked;
  // Local .zip manual install link is shown once a valid folder is picked (works offline / custom builds).
  $("btn-zip").hidden = !S.root;
  $("btn-zip").disabled = !S.root || busy || S.running;
  const found = !isVodka && S.launcher && S.launcher.ok ? localizeMessage(S.launcher.message) + " " : "";
  $("btn-getlarp").hidden = !blocked;
  const baseDesc = !S.root
    ? (chineseUI ? `自动从 github.com/${S.release_repo} 下载并安装模组支持。` : `Downloads and installs mod support automatically from github.com/${S.release_repo}.`)
    : blocked
      ? ""
      : S.launcher && S.launcher.universal
        ? (isVodka
            ? ""
            : (chineseUI ? "不会改动 bin\\larp.exe，因此后续 LARP 更新后模组依然可用。" : "Leaves bin\\larp.exe untouched so future LARP updates keep your mods working."))
        : (chineseUI ? "会先备份原始文件，以便随时还原。" : "The manager backs up the original files before installing.");
  $("install-hint").textContent = `${found}${baseDesc}`.trim();
  // Step 3/4
  const step3Done = !!S.installed && Object.values(S.switches).some(Boolean);
  $("step3").classList.toggle("done", step3Done);
  $("step3").querySelector(".step-num").textContent = step3Done ? "✓" : "3";
  $("btn-restore").disabled = !S.backup || busy || S.running;

  const steps = [
    { el: $("step1"), btn: ubtn.hidden ? $("btn-pick") : ubtn, help: ubtn.hidden ? (chineseUI ? "告诉管理器你运行游戏所用的 LARP 文件夹。" : "Show the manager the LARP folder you play from.") : (chineseUI ? "直接从 larpcity/larp 更新 LARP。" : "Updates LARP directly from larpcity/larp.") },
    { el: $("step2"), btn: $("btn-install"), help: blockedHelp() || (chineseUI ? "将模组支持安装到所选文件夹。" : "Installs mod support in the selected folder.") },
    { el: $("step3"), btn: $("btn-gomods"), help: (chineseUI ? "选择要启用哪些模组。" : "Pick which mods are on.") },
    { el: $("step4"), btn: $("btn-restore"), help: (chineseUI ? "移除模组 DLL，或还原备份的原始启动器文件。" : "Removes mod DLLs or restores backed-up original launcher files.") },
  ];
  steps.forEach((s) => {
    zones[0].push({ el: s.el, help: s.help, act: () => s.btn.click(), disabled: s.btn.disabled });
  });
}

function blockedHelp() {
  return S.launcher && !S.launcher.ok ? localizeMessage(S.launcher.message) : "";
}

const settingsRows = () => [
  { name: (chineseUI ? "启动游戏使用" : "Start the game with"), help: (chineseUI ? "“启动游戏”按钮使用哪个启动文件。" : "Which of your start files the Play button uses.") },
  { name: (chineseUI ? "启动器文件夹" : "Launcher folder"), help: (chineseUI ? "你运行游戏所用的 LARP 文件夹。模组选择保存在其中的 mods.ini 里。" : "The LARP folder you play from. Mod choices are saved in mods.ini there.") },
  { name: (chineseUI ? "更新" : "Updates"), help: (chineseUI ? "检查更新的模组包，以及 github.com/larpcity/larp 上更新的 LARP 上游版本。" : "Check for newer mod packages and newer upstream LARP releases from github.com/larpcity/larp.") },
  { name: (chineseUI ? "关于" : "About"), help: (chineseUI ? "本程序会做什么、不会做什么。" : "What this program does and doesn't do.") },
];

function renderSettings() {
  const n = nav.settings;
  zones = [[], []];
  const list = $("settings-list");
  list.replaceChildren();
  const rows = settingsRows();
  rows.forEach((row, i) => {
    const r = el("div", "sidebar-item" + (i === n.idx[0] ? " selected" : ""));
    r.append(el("span", "item-name", row.name));
    r.onclick = () => { n.zone = 0; n.idx[0] = i; n.idx[1] = 0; render(); };
    list.append(r);
    const enter = () => { if (zones[1].length) { n.zone = 1; n.idx[1] = 0; render(); } };
    zones[0].push({ el: r, help: row.help, act: enter, right: enter, select: () => { n.idx[0] = i; n.idx[1] = 0; render(); } });
  });

  const d = $("settings-detail");
  d.replaceChildren();
  const curRow = rows[n.idx[0]];
  const header = el("div", "detail-header");
  header.append(el("h1", "detail-title", curRow.name));
  if (curRow.help) header.append(el("p", "desc", curRow.help));
  d.append(header);

  const addButton = (box, label, fn, help, disabled, primary) => {
    const b = el("button", "btn" + (primary ? " primary" : ""), label);
    b.type = "button";
    b.disabled = !!disabled;
    b.onclick = fn;
    box.append(b);
    zones[1].push({ el: b, act: fn, help, disabled });
  };

  const addKv = (card, k, v, mono) => {
    const row = el("div", "kv-row");
    row.append(el("span", "kv-k", k), el("span", "kv-v" + (mono ? " mono" : ""), v));
    card.append(row);
  };

  if (n.idx[0] === 0) {
    if (!S.root) {
      const c = el("div", "card");
      const p = el("div", "card-pad");
      p.append(el("div", "card-sub", (chineseUI ? "请先选择你的启动器文件夹（安装标签页）。" : "Pick your launcher folder first (Install tab).")));
      c.append(p);
      d.append(c);
      return;
    }
    if (!S.scripts.length) {
      const c = el("div", "card");
      const p = el("div", "card-pad");
      p.append(el("div", "card-sub", (chineseUI ? "在你的启动器文件夹中没有找到启动文件。" : "No start files were found in your launcher folder.")));
      c.append(p);
      d.append(c);
      return;
    }
    const sec = el("div", "section-block");
    sec.append(el("div", "section-title", (chineseUI ? "找到的启动文件" : "Start files found")));
    const card = el("div", "card");
    S.scripts.forEach((name) => {
      const used = name === S.start;
      const r = el("div", "switch-row");
      const textCol = el("div", "switch-text");
      textCol.append(el("span", "switch-label", name));
      r.append(textCol, el("span", "radio-dot" + (used ? " on" : "")));
      const pick = async () => { S = await call("set_start", { name }); render(); };
      r.onclick = pick;
      card.append(r);
      zones[1].push({ el: r, act: pick, help: (chineseUI ? `“启动游戏”会运行 ${name}。` : `Play runs ${name}.`) });
    });
    sec.append(card);
    d.append(sec);
  } else if (n.idx[0] === 1) {
    const card = el("div", "card");
    addKv(card, chineseUI ? "文件夹" : "Folder", S.root || (chineseUI ? "尚未选择" : "Not picked yet"), true);
    addKv(card, chineseUI ? "启动器程序" : "Launcher program", S.exe_name || "-", true);
    addKv(card, chineseUI ? "模组选择文件" : "Mod choices file", S.ini || "-", true);
    d.append(card);
    const box = el("div", "actions-row");
    addButton(box, (chineseUI ? "打开文件夹" : "Open folder"), () => call("open_folder"), (chineseUI ? "在资源管理器中打开启动器文件夹。" : "Opens the launcher folder in Explorer."), !S.root, true);
    addButton(box, S.root ? (chineseUI ? "更改" : "Change") : (chineseUI ? "浏览" : "Browse"), pickFolder, (chineseUI ? "选择另一个启动器文件夹。" : "Pick a different launcher folder."));
    d.append(box);
  } else if (n.idx[0] === 2) {
    const card = el("div", "card");
    addKv(card, chineseUI ? "模组列表" : "Mod list", S.catalog_source === "online" ? (chineseUI ? `在线：最新发布（${S.release_repo}）` : `Online: newest release (${S.release_repo})`) : (chineseUI ? "内置（尚未在线检查）" : "Built in (not checked online yet)"));
    addKv(card, chineseUI ? "最新模组包" : "Newest mod pack", "v" + S.catalog.version + (S.catalog.universal ? (chineseUI ? "（通用 DLL）" : " (Universal DLL)") : S.catalog.package ? "" : (chineseUI ? "（暂无可下载文件）" : " (no download yet)")));
    const instText = !S.installed
      ? (chineseUI ? "否" : "No")
      : (S.installed === "outdated" || S.installed === "custom")
        ? (chineseUI ? `已过期（${S.install_mode || "universal"}）→ 可更新到 v${S.catalog.version}` : `Outdated (${S.install_mode || "universal"}) → v${S.catalog.version} available`)
        : (chineseUI ? `v${S.installed}（${S.install_mode || "legacy"}）` : `v${S.installed} (${S.install_mode || "legacy"})`);
    addKv(card, chineseUI ? "已安装模组" : "Installed mods", instText);
    const isVodkaUpd = S.launcher && S.launcher.family === "VODKA";
    if (isVodkaUpd) {
      addKv(card, "VODKA", localizeMessage(S.launcher.message));
    } else {
      addKv(card, chineseUI ? "上游 LARP" : "Upstream LARP", S.larp_update ? (S.larp_update.available ? (chineseUI ? `可更新：v${S.larp_update.current} → v${S.larp_update.latest}` : `v${S.larp_update.current} → v${S.larp_update.latest} available`) : (chineseUI ? `v${S.larp_update.current}（已是最新）` : `v${S.larp_update.current} (up to date)`)) : (chineseUI ? "尚未检查" : "Not checked yet"));
    }
    addKv(card, chineseUI ? "管理器版本" : "Manager version", "v" + (S.manager_version || "0.1.0") + (S.manager_update_available && S.catalog.manager ? (chineseUI ? ` → 可更新到 v${S.catalog.manager.version}` : ` → v${S.catalog.manager.version} available`) : (chineseUI ? "（已是最新）" : " (up to date)")));
    d.append(card);

    if (!isVodkaUpd) {
      const optCard = el("div", "card");
      const r = el("div", "switch-row");
      r.setAttribute("role", "switch");
      r.setAttribute("aria-checked", S.auto_update_mods ? "true" : "false");
      const textCol = el("div", "switch-text");
      textCol.append(
        el("span", "switch-label", chineseUI ? "自动更新模组" : "Auto-update mods"),
        el("div", "switch-help", chineseUI ? `开启后，每次启动都会自动下载并安装 ${S.release_repo} 上更新的模组包。` : `Automatically downloads and installs newer mod packs from ${S.release_repo} on launch.`)
      );
      r.append(textCol, el("span", "toggle" + (S.auto_update_mods ? " on" : "")));
      const toggleAuto = async () => { S = await call("set_auto_update_mods", { on: !S.auto_update_mods }); render(); };
      r.onclick = toggleAuto;
      optCard.append(r);
      d.append(optCard);
      zones[1].push({ el: r, act: toggleAuto, left: () => S.auto_update_mods && toggleAuto(), right: () => !S.auto_update_mods && toggleAuto() });
    }

    const box = el("div", "actions-row");
    addButton(box, (chineseUI ? "检查更新" : "Check for updates"), checkUpdates, (chineseUI ? `检查 ${S.release_repo} 与 larpcity/larp 是否有更新的发布版本。` : `Checks ${S.release_repo} and larpcity/larp for newer releases.`), false, true);
    if (S.installed && !S.up_to_date && !S.running && (!S.launcher || S.launcher.ok)) {
      addButton(box, (chineseUI ? `将模组更新到 v${S.catalog.version}` : `Update Mods to v${S.catalog.version}`), install, (chineseUI ? "下载最新的模组 DLL 和模组包并安装到你的启动器文件夹。" : "Downloads and installs the newest mod DLLs and packs into your launcher folder."), false, true);
    }
    if (S.manager_update_available && S.catalog.manager) {
      addButton(box, (chineseUI ? `将管理器更新到 v${S.catalog.manager.version}` : `Update Manager to v${S.catalog.manager.version}`), updateManager, (chineseUI ? "下载并替换 6sex Mod Manager，然后重启。" : "Downloads and replaces 6sex Mod Manager, then restarts."), false, true);
    }
    addButton(box, (chineseUI ? "模组发布页" : "Mod releases"), () => call("open_releases"), (chineseUI ? "在浏览器中打开 6sex-mods 的发布页面。" : "Opens the 6sex-mods release page in your browser."));
    addButton(box, (chineseUI ? "LARP 发布页" : "LARP releases"), () => call("open_larp_releases"), (chineseUI ? "在浏览器中打开 github.com/larpcity/larp/releases。" : "Opens github.com/larpcity/larp/releases in your browser."));
    d.append(box);
  } else {
    const card = el("div", "card");
    const pad = el("div", "card-pad");
    pad.append(el("p", "desc",
      (chineseUI ? "6sex Mod Manager 会把模组所用的启动器版本放到合适位置、备份被替换的文件，并开关各个模组。" : "6sex Mod Manager puts the mods' launcher build in place, keeps a backup of what it replaces, and switches mods on and off. ") +
      (chineseUI ? "所有下载都只来自模组自己的 GitHub 发布页面，而且每次下载在改动任何东西之前都会校验（sha256）。" : "Downloads come only from the mods' own GitHub release page, and every download is checked (sha256) before anything is changed. ") +
      (chineseUI ? "它不需要管理员权限，不会改动你启动器文件夹之外的任何内容，也不会在后台运行任何程序。" : "It needs no administrator rights, changes nothing outside your launcher folder, and runs nothing in the background.")));
    pad.append(el("p", "card-sub", (chineseUI ? "基于 GPL-3.0 许可的自由软件。" : "Free software under the GPL-3.0 licence.")));
    card.append(pad);
    d.append(card);
  }
}

// ------------------------------------------------------------------ focus

function applyFocus() {
  document.querySelectorAll(".kb-focus").forEach((e) => e.classList.remove("kb-focus"));
  const n = nav[tab];
  let z = zones[n.zone] || [];
  if (!z.length && n.zone === 1) { n.zone = 0; z = zones[0]; }
  if (!z.length) return;
  n.idx[n.zone] = Math.max(0, Math.min(n.idx[n.zone], z.length - 1));
  const item = z[n.idx[n.zone]];
  item.el.classList.add("kb-focus");
  if (document.body.classList.contains("using-keyboard")) {
    item.el.scrollIntoView({ block: "nearest" });
  }
}

function move(d) {
  const n = nav[tab];
  const z = zones[n.zone];
  if (!z.length) return;
  let i = n.idx[n.zone];
  for (let k = 0; k < z.length; k++) {
    i = (i + d + z.length) % z.length;
    if (!z[i].disabled || n.zone === 1 || tab !== "install") break;
  }
  n.idx[n.zone] = i;
  if (n.zone === 0 && z[i].select) z[i].select(); else applyFocus();
}

function current() {
  const n = nav[tab];
  return (zones[n.zone] || [])[n.idx[n.zone]];
}

function back() {
  const n = nav[tab];
  if (n.zone === 1) { n.zone = 0; render(); }
}

function setTab(t) {
  tab = t;
  render();
}

function key(k) {
  document.body.classList.add("using-keyboard");
  if (!$("modal").hidden) {
    if (k === "enter") confirmBox.open && confirmBox.open(true);
    if (k === "back") confirmBox.open && confirmBox.open(false);
    return;
  }
  const c = current();
  switch (k) {
    case "up": move(-1); break;
    case "down": move(1); break;
    case "left": if (c && c.left) c.left(); else back(); break;
    case "right": if (c && c.right) c.right(); break;
    case "enter": if (c && c.act && !c.disabled) c.act(); break;
    case "back": back(); break;
    case "prevtab": setTab(TABS[(TABS.indexOf(tab) + TABS.length - 1) % TABS.length]); break;
    case "nexttab": setTab(TABS[(TABS.indexOf(tab) + 1) % TABS.length]); break;
    case "play": play(); break;
  }
}

document.addEventListener("keydown", async (e) => {
  if (capturingPadAction) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      capturingPadAction = null;
      padCapFirstBtn = null;
      render();
    }
    return;
  }
  if (capturingKeyAction) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") {
      capturingKeyAction = null;
      kbCapMod = null;
      render();
      return;
    }
    if (e.key === "Meta") {
      return;
    }
    const modName = domModName(e);
    if (modName) {
      if (capturingKeyAction === "kb_move_mod") {
        commitKeyBind(capturingKeyAction, modName);
        return;
      }
      if (!kbCapMod) {
        kbCapMod = modName;
        render();
      }
      return;
    }
    const visfKey = domCodeToVisfKey(e);
    if (!visfKey) {
      toast((chineseUI ? `不支持的按键：${e.code || e.key}` : `Unsupported key: ${e.code || e.key}`));
      return;
    }
    const act = capturingKeyAction;
    const mod = act === "kb_move_mod" ? null : activeEventMod(e);
    const val = mod && mod !== visfKey ? `${mod}+${visfKey}` : visfKey;
    commitKeyBind(act, val);
    return;
  }
  const map = {
    ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right",
    Enter: "enter", " ": "enter", Escape: "back", Backspace: "back",
    q: "prevtab", Q: "prevtab", e: "nexttab", E: "nexttab", p: "play", P: "play",
  };
  if ((e.key === "Enter" || e.key === " ") && document.activeElement && document.activeElement.tagName === "BUTTON" && !document.activeElement.classList.contains("kb-focus")) {
    return;
  }
  const k = map[e.key];
  if (k) { e.preventDefault(); key(k); }
});

document.addEventListener("keyup", (e) => {
  if (!capturingKeyAction || !kbCapMod) return;
  const modName = domModName(e);
  if (modName && modName === kbCapMod) {
    e.preventDefault();
    e.stopPropagation();
    commitKeyBind(capturingKeyAction, kbCapMod);
  }
});

document.addEventListener("mousedown", (e) => {
  if (!capturingKeyAction) return;
  const btnName = domMouseButtonToVisf(e.button);
  if (!btnName) return;
  const act = capturingKeyAction;
  const mod = act === "kb_move_mod" ? null : activeEventMod(e);
  // Let bare left-click interact with buttons (e.g. clicking the capturing button again to cancel);
  // capture LMB when paired with Alt/Ctrl/Shift, and capture RMB/MMB/Mouse4/Mouse5 anytime!
  if (btnName === "LMB" && !mod) return;
  e.preventDefault();
  e.stopPropagation();
  const val = mod ? `${mod}+${btnName}` : btnName;
  commitKeyBind(act, val);
}, true);

document.addEventListener("contextmenu", (e) => {
  if (capturingKeyAction || performance.now() < kbCapSuppressUntil) {
    e.preventDefault();
    e.stopPropagation();
  }
}, true);

document.addEventListener("auxclick", (e) => {
  if (capturingKeyAction || performance.now() < kbCapSuppressUntil) {
    e.preventDefault();
    e.stopPropagation();
  }
}, true);

document.addEventListener("click", (e) => {
  if (performance.now() < kbCapSuppressUntil) {
    e.preventDefault();
    e.stopPropagation();
  }
}, true);

document.addEventListener("wheel", (e) => {
  if (!capturingKeyAction) return;
  if (capturingKeyAction === "kb_move_mod") return;
  if (e.deltaY === 0) return;
  e.preventDefault();
  e.stopPropagation();
  const wName = e.deltaY < 0 ? "WheelUp" : "WheelDown";
  const mod = activeEventMod(e);
  const val = mod ? `${mod}+${wName}` : wName;
  commitKeyBind(capturingKeyAction, val);
}, { capture: true, passive: false });

// Controller: D-pad, A / B, LB / RB, Start.
// Only act when the manager window actually has OS focus so playing the game in the
// foreground with a controller never triggers background manager buttons (e.g. Open folder).
let winFocused = document.hasFocus();
window.addEventListener("focus", () => { winFocused = true; });
window.addEventListener("blur", () => { winFocused = false; });
listen("window-focus", (e) => { winFocused = !!e.payload; });

const padPrev = {};
async function commitPadBind(act, val) {
  capturingPadAction = null;
  padCapFirstBtn = null;
  try {
    S = await call("set_visf_padbind", { action: act, value: val });
    toast((chineseUI ? `手柄已绑定 ${act.replace(/^pad_/, "")} → ${val}` : `Controller bound ${act.replace(/^pad_/, "")} → ${val}`), true);
  } catch { /* toast shown */ }
  render();
}

function pollPad() {
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  const active = winFocused && document.hasFocus() && !document.hidden;

  if (capturingPadAction) {
    if (active) {
      const nowDown = snapshotPadButtons();
      for (const ign of [...padCapIgnore]) {
        if (!nowDown.has(ign)) padCapIgnore.delete(ign);
      }
      const fresh = [...nowDown].filter((i) => !padCapPrevDown.has(i) && !padCapIgnore.has(i));
      const released = [...padCapPrevDown].filter((i) => !nowDown.has(i) && !padCapIgnore.has(i));
      padCapPrevDown = nowDown;

      const act = capturingPadAction;
      if (fresh.length > 0) {
        const names = fresh.map((i) => PAD_BTN_NAMES[i]).filter(Boolean);
        if (padCapFirstBtn) {
          const second = names.find((n) => n !== padCapFirstBtn);
          if (second) commitPadBind(act, `${padCapFirstBtn}+${second}`);
        } else if (act === "pad_move_mod") {
          if (names[0]) commitPadBind(act, names[0]);
        } else if (names.length >= 2) {
          const first = names.find((n) => PAD_MOD_PREF.has(n)) || names[0];
          const second = names.find((n) => n !== first);
          if (second) commitPadBind(act, `${first}+${second}`);
        } else if (names[0]) {
          padCapFirstBtn = names[0];
          render();
        }
      } else if (padCapFirstBtn && released.some((i) => PAD_BTN_NAMES[i] === padCapFirstBtn)) {
        commitPadBind(act, padCapFirstBtn);
      }
    }
    // Keep padPrev synced so releasing captured buttons never triggers menu navigation next frame.
    for (const p of pads) {
      if (!p) continue;
      for (const b of [0, 1, 4, 5, 9, 12, 13, 14, 15]) {
        padPrev[p.index + ":" + b] = !!(p.buttons[b] && p.buttons[b].pressed);
      }
    }
    requestAnimationFrame(pollPad);
    return;
  }

  for (const p of pads) {
    if (!p) continue;
    const map = { 12: "up", 13: "down", 14: "left", 15: "right", 0: "enter", 1: "back", 4: "prevtab", 5: "nexttab", 9: "play" };
    for (const [b, k] of Object.entries(map)) {
      const down = !!(p.buttons[b] && p.buttons[b].pressed);
      const id = p.index + ":" + b;
      if (active && down && !padPrev[id]) key(k);
      padPrev[id] = down;
    }
    const ay = p.axes[1] || 0, ax = p.axes[0] || 0;
    const stick = ay < -0.6 ? "up" : ay > 0.6 ? "down" : ax < -0.6 ? "left" : ax > 0.6 ? "right" : null;
    const sid = p.index + ":stick";
    if (active && stick && padPrev[sid] !== stick) key(stick);
    padPrev[sid] = stick;
  }
  requestAnimationFrame(pollPad);
}
requestAnimationFrame(pollPad);

// ------------------------------------------------------------------ actions

function setBusy(b) {
  busy = b;
  $("ui-language").disabled = b;
  render();
}

function progress(show, stage, done, total) {
  $("progress").hidden = !show;
  const bar = $("bar");
  if (!show) return;
  const pct = total ? Math.round((done / total) * 100) : 0;
  bar.classList.toggle("indeterminate", !total);
  bar.style.width = pct + "%";
  const mb = (x) => (x / 1048576).toFixed(1);
  const downloading = stage.startsWith("Downloading");
  stage = localizeMessage(stage);
  $("progress-text").textContent = total && downloading
    ? `${stage}  ${mb(done)} / ${mb(total)} MB` : total ? `${stage}  ${pct}%` : stage + "…";
}

listen("progress", (e) => progress(true, e.payload.stage, e.payload.done, e.payload.total));

async function pickFolder() {
  try { S = await call("pick_folder"); } catch { return; }
  render();
  if (S.root) toast((chineseUI ? "已设置启动器文件夹。" : "Launcher folder set."), true);
}

async function selectLauncher(path) {
  if (busy) return;
  try { S = await call("select_launcher", { path }); } catch { return; }
  render();
  const fam = S.launcher && S.launcher.family ? S.launcher.family : (chineseUI ? "启动器" : "Launcher");
  toast((chineseUI ? `已切换到 ${fam}。` : `Switched to ${fam}.`), true);
}

async function pickGameDir() {
  if (busy || (S && S.running)) return;
  try { S = await call("pick_game_dir"); } catch { return; }
  render();
  if (S.mandy_patch && S.mandy_patch.game_dir) toast((chineseUI ? "已设置 Xbox 版游戏文件夹。" : "the Xbox title game folder set."), true);
}

async function applyMandyPatch() {
  if (busy || !S) return;
  if (S.running) { toast((chineseUI ? "请先关闭 Xbox 版游戏，再给贴图文件打补丁。" : "Close the Xbox title first before patching the texture file.")); return; }
  const ok = await confirmBox(
    (chineseUI ? "应用 Mandy 皮肤/乳晕补丁？" : "Apply Mandy Skin/Areola Patch?"),
    (chineseUI ? `会把 data\\ttdb\\peds\\ttdb_peds_1_3.ttpf 备份为 ttdb_peds_1_3.ttpf.6sex-orig，并仅修补 Mandy 的胸部漫反射贴图（#988），换上肤色匹配的玫瑰棕色乳晕（约需 2 秒）。Lucia、Vicki 以及所有其它贴图都不会被改动。` : `Backs up data\\ttdb\\peds\\ttdb_peds_1_3.ttpf to ttdb_peds_1_3.ttpf.6sex-orig and patches ONLY Mandy's chest diffuse (#988) with tone-matched rosy-tan areolas (takes ~2 seconds). Lucia, Vicki, and all other textures stay untouched.`),
    (chineseUI ? "应用补丁" : "Apply Patch")
  );
  if (!ok) return;
  setBusy(true);
  progress(true, (chineseUI ? "正在准备 Mandy 乳晕补丁" : "Preparing Mandy areola patch"), 0, 0);
  try {
    S = await call("apply_mandy_patch");
    if (S.mandy_patch && S.mandy_patch.state === "patched") {
      banner((chineseUI ? "Mandy 乳晕补丁已应用" : "Mandy Areola Patch Applied"), (chineseUI ? `原始文件已备份为 ttdb_peds_1_3.ttpf.6sex-orig。` : `Original backed up as ttdb_peds_1_3.ttpf.6sex-orig.`));
    } else {
      toast((chineseUI ? "补丁已取消 —— 未选择 Xbox 版游戏文件夹。" : "Patch cancelled — no the Xbox title folder selected."), true);
    }
  } catch {
    banner((chineseUI ? "Mandy 补丁失败" : "Mandy Patch Failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function restoreMandyPatch() {
  if (busy || !S) return;
  if (S.running) { toast((chineseUI ? "请先关闭 Xbox 版游戏，再还原贴图文件。" : "Close the Xbox title first before restoring the texture file.")); return; }
  const ok = await confirmBox(
    (chineseUI ? "还原原始贴图？" : "Restore Original Texture?"),
    (chineseUI ? `从 ttdb_peds_1_3.ttpf.6sex-orig 还原未经修改的原版 ttdb_peds_1_3.ttpf。` : `Restores the untouched stock ttdb_peds_1_3.ttpf from ttdb_peds_1_3.ttpf.6sex-orig.`),
    (chineseUI ? "还原" : "Restore")
  );
  if (!ok) return;
  setBusy(true);
  progress(true, (chineseUI ? "正在还原原始贴图" : "Restoring original texture"), 0, 0);
  try {
    S = await call("restore_mandy_patch");
    banner((chineseUI ? "原始贴图已还原" : "Original Texture Restored"), (chineseUI ? "Mandy 的贴图已恢复为原版。" : "Mandy's texture is back to stock."));
  } catch {
    banner((chineseUI ? "还原失败" : "Restore Failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function applyPesterPatch(skipConfirm) {
  if (busy || !S) return false;
  if (S.running) { toast((chineseUI ? "请先关闭 Xbox 版游戏，再给 UI 归档打补丁。" : "Close the Xbox title first before patching the UI archive.")); return false; }
  if (skipConfirm !== true) {
    const ok = await confirmBox(
      (chineseUI ? "应用 Pester 与 Fappages 界面美术补丁？" : "Apply Pester & Fappages UI Art Patch?"),
      (chineseUI ? `会把 data\\ttdb\\ui\\ttdb_ui.ttpf 备份为 ttdb_ui.ttpf.6sex-orig，并仅修补 52 个未使用的槽位，写入 50 张 Pester AI 头像以及自定义的 Pester（火焰）和 Fappages（\"FP\"）手机应用图标（约需 0.5 秒）。所有原版 UI 和 HUD 贴图都不会被改动。` : `Backs up data\\ttdb\\ui\\ttdb_ui.ttpf to ttdb_ui.ttpf.6sex-orig and patches ONLY 52 unused slots with 50 AI Pester portraits plus custom Pester (flame) and Fappages (\"FP\") phone app icons (takes ~0.5 seconds). All stock UI and HUD textures stay untouched.`),
      (chineseUI ? "应用补丁" : "Apply Patch")
    );
    if (!ok) return false;
  }
  setBusy(true);
  progress(true, (chineseUI ? "正在应用 Pester 与 Fappages 界面美术补丁" : "Applying Pester & Fappages UI art patch"), 0, 0);
  try {
    S = await call("apply_pester_patch");
    if (S.pester_patch && S.pester_patch.state === "patched") {
      banner((chineseUI ? "Pester 与 Fappages 界面补丁已应用" : "Pester & Fappages UI Patch Applied"), (chineseUI ? `原始文件已备份为 ttdb_ui.ttpf.6sex-orig。` : `Original backed up as ttdb_ui.ttpf.6sex-orig.`));
      return true;
    } else {
      toast((chineseUI ? "补丁已取消 —— 未选择 Xbox 版游戏文件夹。" : "Patch cancelled — no the Xbox title folder selected."), true);
      return false;
    }
  } catch {
    banner((chineseUI ? "Pester 界面补丁失败" : "Pester UI Patch Failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
    return false;
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function restorePesterPatch() {
  if (busy || !S) return;
  if (S.running) { toast((chineseUI ? "请先关闭 Xbox 版游戏，再还原 UI 归档。" : "Close the Xbox title first before restoring the UI archive.")); return; }
  const ok = await confirmBox(
    (chineseUI ? "还原原始 UI 归档？" : "Restore Original UI Archive?"),
    (chineseUI ? `从 ttdb_ui.ttpf.6sex-orig 还原未经修改的原版 ttdb_ui.ttpf。` : `Restores the untouched stock ttdb_ui.ttpf from ttdb_ui.ttpf.6sex-orig.`),
    (chineseUI ? "还原" : "Restore")
  );
  if (!ok) return;
  setBusy(true);
  progress(true, (chineseUI ? "正在还原原始 UI 归档" : "Restoring original UI archive"), 0, 0);
  try {
    S = await call("restore_pester_patch");
    banner((chineseUI ? "原始 UI 归档已还原" : "Original UI Archive Restored"), (chineseUI ? "ttdb_ui.ttpf 已恢复为原版。" : "ttdb_ui.ttpf is back to stock."));
  } catch {
    banner((chineseUI ? "还原失败" : "Restore Failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function updateLarp() {
  if (busy || !S || !S.larp_update) return;
  if (!S.larp_update.available && !S.legacy_compiled_exe) return;
  const title = S.legacy_compiled_exe
    ? (chineseUI ? `要安装原版 LARP v${S.larp_update.latest} 吗？` : `Install stock LARP v${S.larp_update.latest}?`)
    : (chineseUI ? `要将 LARP 更新到 v${S.larp_update.latest} 吗？` : `Update LARP to v${S.larp_update.latest}?`);
  const ok = await confirmBox(
    title,
    (chineseUI ? `会从 github.com/larpcity/larp 下载官方原版 LARP v${S.larp_update.latest} 并就地更新你的文件夹。你的通用模组、mods.ini、存档和着色器缓存都会保持不变。` : `Downloads official stock LARP v${S.larp_update.latest} from github.com/larpcity/larp and updates your folder in place. Your Universal mods, mods.ini, saves and shader cache stay untouched.`),
    S.legacy_compiled_exe ? (chineseUI ? "安装原版 LARP" : "Install Stock LARP") : (chineseUI ? "更新 LARP" : "Update LARP")
  );
  if (!ok) return;
  setBusy(true);
  progress(true, (chineseUI ? "正在检查 larpcity/larp 的发布版本" : "Checking larpcity/larp releases"), 0, 0);
  try {
    S = await call("update_larp");
    banner((chineseUI ? `原版 LARP v${S.larp_update ? S.larp_update.current : ""} 已就绪` : `Stock LARP v${S.larp_update ? S.larp_update.current : ""} ready`), (chineseUI ? "你的模组和存档均已保留。" : "Your mods and saves were kept."));
  } catch {
    banner((chineseUI ? "LARP 更新失败" : "LARP update failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function installStockLarp() {
  if (busy) return;
  if (!S || !S.larp_update) {
    try { S = await call("check_larp_update"); render(); } catch { setTab("install"); return; }
  }
  await updateLarp();
}

async function install() {
  if (busy) return;
  setBusy(true);
  progress(true, (chineseUI ? "正在开始" : "Starting"), 0, 0);
  try {
    S = await call("install_online", { automatic: false });
    banner((chineseUI ? "模组支持已安装" : "Mod support installed"), (chineseUI ? "选择你的模组，然后点击“启动游戏”。" : "Pick your mods, then hit Play."));
  } catch {
    banner((chineseUI ? "安装失败" : "Install failed"), (chineseUI ? "没有改动任何内容。请查看右侧的提示信息。" : "Nothing was changed. See the message on the right."), true);
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function installZip() {
  if (busy) return;
  setBusy(true);
  try {
    let r = await call("install_file", { path: null, force: false });
    if (r.unknown) {
      setBusy(false);
      const ok = await confirmBox((chineseUI ? "未知的安装包" : "Unknown package"),
        (chineseUI ? "这个 zip 不在最新发布版本列出的清单中，因此无法校验。只有在你信任它的来源时才安装。仍要安装吗？" : "This zip isn't the one the newest release lists, so it can't be checked. Only install it if you trust where it came from. Install anyway?"),
        (chineseUI ? "仍然安装" : "Install anyway"));
      if (!ok) return;
      setBusy(true);
      r = await call("install_file", { path: r.path, force: true });
    }
    if (r.status) { S = r.status; banner((chineseUI ? "模组支持已安装" : "Mod support installed"), (chineseUI ? "选择你的模组，然后点击“启动游戏”。" : "Pick your mods, then hit Play.")); }
  } catch {
    banner((chineseUI ? "安装失败" : "Install failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function restore() {
  if (busy) return;
  const ok = await confirmBox((chineseUI ? "要还原为原始文件吗？" : "Restore the original?"),
    (chineseUI ? "这会把启动器文件恢复成安装模组支持之前的样子。你在 mods.ini 中的模组选择仍会保留。" : "This puts back the launcher files that were there before mod support was installed. Your mod choices stay saved in mods.ini."),
    (chineseUI ? "还原" : "Restore"));
  if (!ok) return;
  setBusy(true);
  try {
    S = await call("restore");
    banner((chineseUI ? "已还原为原始文件" : "Original restored"), (chineseUI ? "模组支持已关闭。随时可以重新安装。" : "Mod support is off. Install it again any time."));
  } catch { /* toast shown */ } finally { setBusy(false); }
}

async function play() {
  if (!S || $("btn-play").disabled) return;
  if (needsPesterPatch()) {
    const applyNow = await confirmBox(
      (chineseUI ? "Pester 与 Fappages 界面美术补丁尚未应用" : "Pester & Fappages UI Art Patch Not Applied"),
      (chineseUI ? "VISF 已启用，但 Pester 与 Fappages 界面美术补丁尚未应用（Pester 只会显示原版的占位卡片和图标）。\n\n点击“立即应用”可在约 0.4 秒内完成打补丁后再启动，或选择“仍然启动”。" : "VISF is enabled, but the Pester & Fappages UI Art Patch isn't applied yet (Pester will show stock placeholder cards and icons).\n\nClick Apply Now to patch in ~0.4 seconds before playing, or Launch Anyway."),
      (chineseUI ? "立即应用" : "Apply Now"),
      (chineseUI ? "仍然启动" : "Launch Anyway")
    );
    if (applyNow) {
      const ok = await applyPesterPatch(true);
      if (!ok) return;
    }
  }
  try {
    const isVodkaGui = S.launcher && S.launcher.family === "VODKA" && S.start && S.start.toLowerCase() === "vodka-launcher.exe";
    S = await call("play");
    banner(
      (chineseUI ? "正在启动" : "Starting"),
      isVodkaGui
        ? (chineseUI ? "已打开 VODKA Launcher —— 请在 VODKA Launcher 中点击 Play 启动游戏。" : "VODKA Launcher opened — click Play inside VODKA Launcher to start the game.")
        : (chineseUI ? "游戏会在独立窗口中打开。" : "The game opens in its own window.")
    );
  } catch { /* toast shown */ }
  render();
}

async function updateManager() {
  if (busy) return;
  setBusy(true);
  progress(true, (chineseUI ? "正在检查管理器发布版本" : "Checking manager release"), 0, 0);
  try {
    await call("update_manager");
  } catch {
    banner((chineseUI ? "管理器更新失败" : "Manager update failed"), (chineseUI ? "请查看右侧的提示信息。" : "See the message on the right."), true);
    progress(false);
    setBusy(false);
  }
}

async function autoUpdateModsIfReady() {
  if (busy || !S || S.launcher?.family !== "LARP" || !S.auto_update_mods || !S.root || !S.installed || S.up_to_date || S.running) return;
  if (S.catalog_source !== "online") return;
  if (S.launcher && !S.launcher.ok) return;
  setBusy(true);
  progress(true, (chineseUI ? `正在自动更新模组到 v${S.catalog.version}` : `Auto-updating mods to v${S.catalog.version}`), 0, 0);
  try {
    S = await call("install_online", { automatic: true });
    if (!S.up_to_date || S.launcher?.family !== "LARP") return;
    banner((chineseUI ? `模组已自动更新到 v${S.catalog.version}` : `Mods auto-updated to v${S.catalog.version}`), (chineseUI ? `来自 ${S.release_repo} 的最新模组已就绪。` : `Latest mods from ${S.release_repo} are ready.`));
  } catch {
    toast((chineseUI ? "自动更新失败 —— 请点击“更新模组”重试。" : "Auto-update failed — click Update Mods to retry."));
  } finally {
    progress(false);
    setBusy(false);
  }
}

async function checkUpdates() {
  try {
    S = await call("refresh_catalog");
    if (S.installed && !S.up_to_date && S.auto_update_mods && !S.running && S.launcher?.family === "LARP" && S.launcher.ok) {
      await autoUpdateModsIfReady();
    } else if (S.installed && !S.up_to_date) {
      toast((chineseUI ? `v${S.catalog.version} 已发布 —— 请点击“更新模组”安装最新的 DLL。` : `v${S.catalog.version} is out — click Update Mods to install the latest DLLs.`), true);
    } else {
      toast((chineseUI ? "模组已是最新版本。" : "Mods are up to date."), true);
    }
  } catch { /* toast shown */ }
  render();
}

$("btn-pick").onclick = pickFolder;
$("btn-update-larp").onclick = updateLarp;
$("btn-getlarp").onclick = () => call("open_larp_releases");
$("btn-getlarp2").onclick = () => call("open_larp_releases");
$("btn-install").onclick = install;
$("btn-zip").onclick = installZip;
$("btn-restore").onclick = restore;
$("btn-gomods").onclick = () => setTab("mods");
$("btn-play").onclick = play;
$("ui-language").onclick = () => {
  if (busy || !$("modal").hidden || capturingKeyAction || capturingPadAction) return;
  chineseUI = !chineseUI;
  try { localStorage.setItem("6sex.ui.language", chineseUI ? "zh" : "en"); } catch { /* session only */ }
  applyUILanguage();
  if (S) render();
};
applyUILanguage();
$("win-min").onclick = () => appWindow.minimize();
$("win-max").onclick = () => appWindow.toggleMaximize();
$("win-close").onclick = () => appWindow.close();
$("toast-close").onclick = () => { $("toast").hidden = true; clearTimeout(toast.timer); };
document.addEventListener("pointerdown", () => document.body.classList.remove("using-keyboard"), true);
document.querySelectorAll(".tabs button").forEach((b) => (b.onclick = () => setTab(b.dataset.tab)));
document.addEventListener("contextmenu", (e) => e.preventDefault());

// ------------------------------------------------------------------ start

(async () => {
  await refresh();
  if (S && !S.root) setTab("install");
  invoke("refresh_catalog").then(async (s) => {
    S = s;
    render();
    await autoUpdateModsIfReady();
  }).catch(() => {});
  setInterval(async () => {
    if (busy || !$("modal").hidden) return;
    try {
      const s = await invoke("get_status");
      const changed = !S
        || s.running !== S.running
        || s.installed !== S.installed
        || s.install_mode !== S.install_mode
        || s.legacy_compiled_exe !== S.legacy_compiled_exe
        || (s.larp_update && s.larp_update.latest) !== (S.larp_update && S.larp_update.latest)
        || (s.mandy_patch && s.mandy_patch.state) !== (S.mandy_patch && S.mandy_patch.state)
        || (s.mandy_patch && s.mandy_patch.backup) !== (S.mandy_patch && S.mandy_patch.backup)
        || (s.mandy_patch && s.mandy_patch.game_dir) !== (S.mandy_patch && S.mandy_patch.game_dir)
        || (s.pester_patch && s.pester_patch.state) !== (S.pester_patch && S.pester_patch.state)
        || (s.pester_patch && s.pester_patch.backup) !== (S.pester_patch && S.pester_patch.backup)
        || (s.pester_patch && s.pester_patch.game_dir) !== (S.pester_patch && S.pester_patch.game_dir)
        || JSON.stringify(s.switches) !== JSON.stringify(S.switches)
        || JSON.stringify(s.visf_keybinds) !== JSON.stringify(S.visf_keybinds);
      S = s;
      if (changed && !capturingKeyAction && !capturingPadAction) render(); else renderPlay();
    } catch { /* ignore */ }
  }, 3000);
})();
