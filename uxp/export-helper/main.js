const photoshop = require("photoshop");
const { app, core, action, constants } = photoshop;

const MAIN = "MAIN";
const SIZE = "SIZE";
const DONT_MERGE = "MIAN-DONTMERGE";

const $docName = document.getElementById("docName");
const $badgeMain = document.getElementById("badgeMain");
const $badgeSize = document.getElementById("badgeSize");
const $badgeTag = document.getElementById("badgeTag");
const $statusDot = document.getElementById("statusDot");
const $statusText = document.getElementById("statusText");
const $btnToggleDontMerge = document.getElementById("btnToggleDontMerge");
const $descDontMerge = document.getElementById("descDontMerge");
const $actionBtns = [
  document.getElementById("btnInitMain"),
  document.getElementById("btnSetMain"),
  document.getElementById("btnSetSize"),
  $btnToggleDontMerge,
];

function setBadge(el, text, cls) {
  el.textContent = text;
  el.className = "badge " + cls;
}

function setStatus(msg, level) {
  $statusText.textContent = msg;
  $statusText.title = msg;
  $statusDot.className = "status-dot" + (level ? " " + level : "");
}

function setNoDocState(noDoc) {
  for (const btn of $actionBtns) {
    if (!btn) continue;
    if (noDoc) btn.classList.add("no-doc");
    else btn.classList.remove("no-doc");
  }
}

function isGroup(layer) {
  return layer && (layer.kind === constants.LayerKind.GROUP || layer.kind === "groupSection");
}

function isSmartObject(layer) {
  return layer && (layer.kind === constants.LayerKind.SMARTOBJECT || layer.kind === "smartObject");
}

function inspectDocument() {
  const doc = app.activeDocument;
  if (!doc) {
    $docName.textContent = "未打开文档";
    $docName.title = "";
    $docName.classList.add("empty");
    setBadge($badgeMain, "无文档", "neutral");
    setBadge($badgeSize, "—", "neutral");
    setBadge($badgeTag, "—", "neutral");
    $btnToggleDontMerge.classList.remove("is-active");
    $descDontMerge.textContent = "添加 MIAN-DONTMERGE 保护层";
    setNoDocState(true);
    return;
  }

  setNoDocState(false);
  $docName.classList.remove("empty");
  $docName.textContent = doc.title || "未命名文档";
  $docName.title = doc.title || "";

  let mainGroup = null;
  let mainSmart = null;
  let mainOther = null;
  let sizeLayer = null;
  let dontMergeLayer = null;

  for (const layer of doc.layers) {
    if (layer.name === MAIN) {
      if (isGroup(layer)) mainGroup = layer;
      else if (isSmartObject(layer)) mainSmart = layer;
      else mainOther = layer;
    } else if (layer.name === SIZE) {
      sizeLayer = layer;
    } else if (layer.name === DONT_MERGE) {
      dontMergeLayer = layer;
    }
  }

  if (mainGroup) {
    setBadge($badgeMain, "✓ 图层组", "ok");
  } else if (mainSmart) {
    setBadge($badgeMain, "✓ 智能对象", "ok");
  } else if (mainOther) {
    setBadge($badgeMain, "⚠ 普通图层", "warn");
  } else if (sizeLayer) {
    setBadge($badgeMain, "SIZE 可单独导出", "ok");
  } else {
    setBadge($badgeMain, "✕ 缺少 MAIN", "err");
  }

  if (sizeLayer) {
    setBadge($badgeSize, isGroup(sizeLayer) ? "✓ SIZE 组" : "✓ SIZE 层", "info");
  } else {
    setBadge($badgeSize, "无", "neutral");
  }

  if (dontMergeLayer) {
    setBadge($badgeTag, "✓ 已标记", "warn");
    $btnToggleDontMerge.classList.add("is-active");
    $descDontMerge.textContent = "已启用 · 点击移除不压缩标记";
  } else {
    setBadge($badgeTag, "未标记", "neutral");
    $btnToggleDontMerge.classList.remove("is-active");
    $descDontMerge.textContent = "添加 MIAN-DONTMERGE 保护层";
  }
}

async function selectLayerIds(ids) {
  if (!ids || ids.length === 0) return;
  await action.batchPlay(
    [
      {
        _obj: "select",
        _target: ids.map((id) => ({ _ref: "layer", _id: id })),
        makeVisible: false,
      },
    ],
    {}
  );
}

async function groupSelectedAs(name) {
  await action.batchPlay(
    [
      {
        _obj: "make",
        _target: [{ _ref: "layerSection" }],
        from: { _ref: "layer", _enum: "ordinal", _value: "targetEnum" },
        using: { _obj: "layerSection", name },
      },
    ],
    {}
  );
}

async function createEmptyGroup(name) {
  await action.batchPlay(
    [
      {
        _obj: "make",
        _target: [{ _ref: "layerSection" }],
        using: { _obj: "layerSection", name },
      },
    ],
    {}
  );
}

async function createEmptyLayerAtTop(name) {
  const doc = app.activeDocument;
  if (doc && doc.layers.length > 0) {
    await selectLayerIds([doc.layers[0].id]);
  }
  await action.batchPlay(
    [
      {
        _obj: "make",
        _target: [{ _ref: "layer" }],
        using: { _obj: "layer", name },
      },
    ],
    {}
  );
}

async function runModalWithSingleUndo(historyName, fn) {
  const doc = app.activeDocument;
  if (!doc) {
    setStatus("请先在 Photoshop 中打开文档", "warn");
    return;
  }
  try {
    await core.executeAsModal(
      async (executionContext) => {
        const suspensionID = await executionContext.hostControl.suspendHistory({
          documentID: doc.id,
          name: historyName,
        });
        let commit = false;
        try {
          const msg = await fn(doc);
          commit = true;
          setStatus(msg || historyName + " 完成", "ok");
        } finally {
          await executionContext.hostControl.resumeHistory(suspensionID, commit);
        }
      },
      { commandName: historyName }
    );
  } catch (err) {
    setStatus("操作失败：" + (err && err.message ? err.message : String(err)), "err");
  } finally {
    inspectDocument();
  }
}

// 1. 一键初始化 MAIN 组（自动处理有无背景层，跳过 SIZE 与不压缩标记）
async function onInitMainGroup() {
  await runModalWithSingleUndo("初始化 MAIN 组", async (doc) => {
    const existingMain = doc.layers.find((l) => l.name === MAIN && isGroup(l));
    if (existingMain) {
      await selectLayerIds([existingMain.id]);
      return "已存在 MAIN 组，已定位选中";
    }
    const targets = [];
    for (const layer of doc.layers) {
      if (layer.isBackgroundLayer) continue;
      if (layer.name === SIZE || layer.name === DONT_MERGE) continue;
      targets.push(layer.id);
    }
    if (targets.length === 0) {
      await createEmptyGroup(MAIN);
      return "未发现可归组图层，已新建空 MAIN 组";
    }
    await selectLayerIds(targets);
    await groupSelectedAs(MAIN);
    return `已将 ${targets.length} 个顶层项编组为 MAIN`;
  });
}

// 2. 选中设为 MAIN（单选组/智能对象直接改名，多选或普通层自动编组）
async function onSetSelectedMain() {
  await runModalWithSingleUndo("设为 MAIN", async (doc) => {
    const active = (doc.activeLayers || []).filter((l) => !l.isBackgroundLayer);
    if (active.length === 0) {
      return "请先选中非背景图层或图层组";
    }
    if (active.length === 1 && (isGroup(active[0]) || isSmartObject(active[0]))) {
      active[0].name = MAIN;
      return "已将所选对象重命名为 MAIN";
    }
    await selectLayerIds(active.map((l) => l.id));
    await groupSelectedAs(MAIN);
    return `已将所选 ${active.length} 项编组为 MAIN`;
  });
}

// 3. 选中设为 / 新建 SIZE 组
async function onSetOrCreateSize() {
  await runModalWithSingleUndo("设置 SIZE 组", async (doc) => {
    const active = (doc.activeLayers || []).filter((l) => !l.isBackgroundLayer);
    if (active.length === 0) {
      await createEmptyGroup(SIZE);
      return "已新建空 SIZE 组";
    }
    if (active.length === 1 && isGroup(active[0])) {
      active[0].name = SIZE;
      return "已将所选图层组重命名为 SIZE";
    }
    await selectLayerIds(active.map((l) => l.id));
    await groupSelectedAs(SIZE);
    return `已将所选 ${active.length} 项编组为 SIZE`;
  });
}

// 4. 切换不压缩标记（MIAN-DONTMERGE）
async function onToggleDontMerge() {
  await runModalWithSingleUndo("切换不压缩 MAIN 标记", async (doc) => {
    const existing = doc.layers.find((l) => l.name === DONT_MERGE);
    if (existing) {
      existing.locked = false;
      existing.delete();
      return "已移除不压缩标记（MIAN-DONTMERGE）";
    }
    await createEmptyLayerAtTop(DONT_MERGE);
    return "已添加不压缩标记（MIAN-DONTMERGE）";
  });
}

function bindAction(id, handler) {
  const el = document.getElementById(id);
  if (!el) return;
  const trigger = () => {
    if (typeof el.blur === "function") el.blur();
    handler();
  };
  el.addEventListener("click", trigger);
  el.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter" || ev.key === " ") {
      ev.preventDefault();
      trigger();
    }
  });
}

bindAction("btnInitMain", onInitMainGroup);
bindAction("btnSetMain", onSetSelectedMain);
bindAction("btnSetSize", onSetOrCreateSize);
bindAction("btnToggleDontMerge", onToggleDontMerge);
bindAction("btnRefresh", () => {
  inspectDocument();
  setStatus("已刷新文档体检", "ok");
});

let inspectTimer = null;
function scheduleInspect() {
  if (inspectTimer) clearTimeout(inspectTimer);
  inspectTimer = setTimeout(() => {
    inspectTimer = null;
    try {
      inspectDocument();
    } catch (_) {}
  }, 120);
}

try {
  action.addNotificationListener(
    ["select", "make", "delete", "set", "open", "close", "historyStateChanged"],
    scheduleInspect
  );
} catch (_) {}

inspectDocument();
