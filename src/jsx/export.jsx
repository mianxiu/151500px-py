// Unified ExtendScript (ES3) export engine for 151500PX-Export (Rust single-EXE).
// Executes the complete MAIN/SIZE compression, visible-content boundary check,
// resize/crop (no enlargement), sRGB conversion, sharpening, and JPG/TIFF saving
// in a single COM DoJavaScript round-trip per document.
(function (cfg) {
    function esc(s) {
        s = String(s === undefined || s === null ? "" : s);
        return '"' + s
            .replace(/\\/g, "\\\\")
            .replace(/"/g, '\\"')
            .replace(/\r/g, "\\r")
            .replace(/\n/g, "\\n")
            .replace(/\t/g, "\\t") + '"';
    }

    function encodeResult(obj) {
        return "{"
            + '"ok":' + (obj.ok ? "true" : "false")
            + ',"request_id":' + esc(cfg.request_id)
            + ',"main_type":' + esc(obj.main_type || "none")
            + ',"skipped_enlargement":' + (obj.skipped_enlargement ? "true" : "false")
            + ',"skipped_boundary":' + (obj.skipped_boundary ? "true" : "false")
            + ',"message":' + esc(obj.message || "")
            + ',"jpg_path":' + esc(obj.jpg_path || "")
            + ',"tif_path":' + esc(obj.tif_path || "")
            + "}";
    }

    function makeTaggedError(tag, msg) {
        var e = new Error(msg);
        e.__tag = tag;
        return e;
    }

    var MAIN = "MAIN";
    var MAIN_DONT_MERGE = "MIAN-DONTMERGE";
    var SIZE = "SIZE";

    function topLayer(doc, name) {
        var art = null;
        for (var i = 0; i < doc.layers.length; i++) {
            var layer = doc.layers[i];
            if (layer.name != name || layer.isBackgroundLayer) continue;
            if (layer.typename == "LayerSet") return layer;
            if (!art) art = layer;
        }
        return art;
    }

    function hideNestedSize(group) {
        for (var i = 0; i < group.layers.length; i++) {
            var child = group.layers[i];
            if (!child.visible) continue;
            if (child.name == SIZE) child.visible = false;
            else if (child.typename == "LayerSet") hideNestedSize(child);
        }
    }

    // Group the temporary merge, crop and alpha channel into a single undo.
    // suspendHistory evaluates a string outside the local function scope.
    function measureContent(sourceDoc, name, checkCoverage) {
        assertSource();
        var before = sourceDoc.activeHistoryState;
        var units = app.preferences.rulerUnits;
        var dialogs = app.displayDialogs;
        var key = "__1500px_measure_" + cfg.request_id;
        var result, error, ran = false;
        if ($.global[key] !== undefined) throw Error("边界检查标识冲突");
        $.global[key] = function () {
            try {
                assertSource();
                result = measureComposite(sourceDoc, name, checkCoverage);
                ran = true;
            } catch (e) { error = e; }
        };
        try {
            app.preferences.rulerUnits = Units.PIXELS;
            app.displayDialogs = DialogModes.NO;
            sourceDoc.suspendHistory("1500PX 检查可见边界", "$.global." + key + "()");
        } finally {
            delete $.global[key];
            try {
                assertSource();
                sourceDoc.activeHistoryState = before;
            } finally {
                app.preferences.rulerUnits = units;
                app.displayDialogs = dialogs;
            }
        }
        if (error) throw error;
        if (!ran) throw Error("未完成边界检查");
        return result;
    }

    // Only a confirmed empty composite returns null. Photoshop errors must
    // never switch a MAIN job to a SIZE-only export.
    function measureComposite(target, name, checkCoverage) {
        try {
            var root = topLayer(target, name);
            if (!root) throw new Error("文档中找不到 " + name);
            root.visible = true;
            for (var i = 0; i < target.layers.length; i++) {
                var layer = target.layers[i];
                if (layer.id != root.id && layer.visible) layer.visible = false;
            }
            if (name == MAIN && root.typename == "LayerSet") hideNestedSize(root);
            // Keep Merge Visible available even for a completely empty group.
            target.activeLayer = root;
            target.artLayers.add();
            target.artLayers.add();
            target.mergeVisibleLayers();

            var b = target.activeLayer.bounds;
            var bounds = [b[0].as("px"), b[1].as("px"), b[2].as("px"), b[3].as("px")];
            var w = Math.round(target.width.as("px"));
            var h = Math.round(target.height.as("px"));
            if (!isFinite(w) || !isFinite(h) || w <= 0 || h <= 0 ||
                !isFinite(bounds[0]) || !isFinite(bounds[1]) || !isFinite(bounds[2]) || !isFinite(bounds[3])) {
                throw new Error("无效画布或边界数据");
            }
            if (bounds[2] <= bounds[0] || bounds[3] <= bounds[1]
                || bounds[2] <= 0 || bounds[3] <= 0 || bounds[0] >= w || bounds[1] >= h) {
                return null;
            }

            var missing = -1;
            if (checkCoverage && bounds[0] <= 1 && bounds[1] <= 1 && bounds[2] >= w - 1 && bounds[3] >= h - 1) {
                var margin = (w > 2 && h > 2) ? 1 : 0;
                if (margin) target.crop([margin, margin, w - margin, h - margin]);
                if (target.bitsPerChannel != BitsPerChannelType.EIGHT) {
                    target.bitsPerChannel = BitsPerChannelType.EIGHT;
                }
                var d = new ActionDescriptor();
                var selection = new ActionReference();
                selection.putProperty(charIDToTypeID("Chnl"), charIDToTypeID("fsel"));
                d.putReference(charIDToTypeID("null"), selection);
                var alpha = new ActionReference();
                alpha.putEnumerated(charIDToTypeID("Chnl"), charIDToTypeID("Chnl"), charIDToTypeID("Trsp"));
                d.putReference(charIDToTypeID("T   "), alpha);
                executeAction(charIDToTypeID("setd"), d, DialogModes.NO);

                var channel = target.channels.add();
                target.selection.store(channel);
                target.selection.deselect();
                target.activeChannels = [channel];
                var histogram = channel.histogram;
                var total = 0;
                for (var k = 0; k < histogram.length; k++) total += histogram[k];
                // UnitValue can round-trip a 300 ppi canvas as fractional
                // pixels. The histogram must still cover every whole pixel.
                var pixels = Math.round(target.width.as("px")) * Math.round(target.height.as("px"));
                if (histogram.length !== 256 || total !== pixels || pixels <= 0) {
                    throw makeTaggedError("BOUNDARY", "无法检查 MAIN 可见边界或透明区域，已跳过：Incomplete transparency histogram");
                }
                missing = histogram[0];
            }

            var eL = bounds[0] <= 1;
            var eT = bounds[1] <= 1;
            var eR = bounds[2] >= w - 1;
            var eB = bounds[3] >= h - 1;
            var kind = (eL && eT && eR && eB && missing === 0)
                ? "full_canvas"
                : ((eL || eT || eR || eB) ? "edge_subject" : "subject");

            return { bounds: bounds, width: w, height: h, kind: kind };
        } catch (err) {
            if (err && err.__tag) throw err;
            throw makeTaggedError("BOUNDARY", "无法检查 " + name + " 可见边界或透明区域，已跳过：" + err);
        }
    }

    function shrinkMain(sourceDoc, measurement, target) {
        var b = measurement.bounds;
        var bw = b[2] - b[0];
        var bh = b[3] - b[1];
        if (measurement.kind == "full_canvas" || Math.min(bw, bh) <= target) {
            return measurement;
        }
        var percent = target / Math.min(bw, bh) * 100;
        try {
            var layers = sourceDoc.layers;
            var resized = false;
            for (var i = 0; i < layers.length; i++) {
                if (layers[i].name == MAIN) {
                    layers[i].allLocked = false;
                    layers[i].resize(percent, percent, AnchorPosition.MIDDLECENTER);
                    resized = true;
                    break;
                }
            }
            if (!resized) throw new Error("MAIN not found for resizing");
        } catch (err) {
            throw makeTaggedError("BOUNDARY", "MAIN 缩小失败，已跳过：" + err);
        }
        var result = measureContent(sourceDoc, MAIN, true);
        if (!result) throw makeTaggedError("BOUNDARY", "MAIN 缩小后没有画布内的有效可见内容。");
        return result;
    }

    function unLockAllLayerExceptBG(doc) {
        doc.suspendHistory("UnLockAllLayer(excpet BG)", "(function(){"
            + "var d1=new ActionDescriptor(),r1=new ActionReference();"
            + "r1.putEnumerated(charIDToTypeID('Lyr '),charIDToTypeID('Ordn'),charIDToTypeID('Trgt'));"
            + "d1.putReference(charIDToTypeID('null'),r1);"
            + "executeAction(stringIDToTypeID('selectAllLayers'),d1,DialogModes.NO);"
            + "var d2=new ActionDescriptor(),r2=new ActionReference();"
            + "r2.putEnumerated(charIDToTypeID('Lyr '),charIDToTypeID('Ordn'),charIDToTypeID('Trgt'));"
            + "d2.putReference(charIDToTypeID('null'),r2);"
            + "var d3=new ActionDescriptor();d3.putBoolean(stringIDToTypeID('protectAll'),true);"
            + "d2.putObject(stringIDToTypeID('layerLocking'),stringIDToTypeID('layerLocking'),d3);"
            + "executeAction(stringIDToTypeID('applyLocking'),d2,DialogModes.NO);"
            + "var d4=new ActionDescriptor(),r3=new ActionReference();"
            + "r3.putEnumerated(charIDToTypeID('Lyr '),charIDToTypeID('Ordn'),charIDToTypeID('Trgt'));"
            + "d4.putReference(charIDToTypeID('null'),r3);"
            + "var d5=new ActionDescriptor();d5.putBoolean(stringIDToTypeID('protectNone'),true);"
            + "d4.putObject(stringIDToTypeID('layerLocking'),stringIDToTypeID('layerLocking'),d5);"
            + "executeAction(stringIDToTypeID('applyLocking'),d4,DialogModes.NO);"
            + "var d6=new ActionDescriptor(),r4=new ActionReference();"
            + "r4.putEnumerated(charIDToTypeID('Lyr '),charIDToTypeID('Ordn'),charIDToTypeID('Trgt'));"
            + "d6.putReference(charIDToTypeID('null'),r4);"
            + "executeAction(stringIDToTypeID('selectNoLayers'),d6,DialogModes.NO);"
            + "}())");
    }

    function delBackgroundLayer(doc) {
        var layers = doc.layers;
        var last = layers[layers.length - 1];
        if (last.isBackgroundLayer) {
            doc.activeLayer = last;
            var d = new ActionDescriptor();
            var r = new ActionReference();
            r.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
            d.putReference(charIDToTypeID("null"), r);
            var list = new ActionList();
            list.putInteger(1);
            d.putList(charIDToTypeID("LyrI"), list);
            executeAction(charIDToTypeID("Dlt "), d, DialogModes.NO);
        }
    }

    function toSmartObject() {
        executeAction(stringIDToTypeID("newPlacedLayer"), undefined, DialogModes.NO);
    }

    function showOnly() {
        var d = new ActionDescriptor();
        var list = new ActionList();
        var r = new ActionReference();
        r.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
        list.putReference(r);
        d.putList(charIDToTypeID("null"), list);
        d.putBoolean(charIDToTypeID("TglO"), true);
        executeAction(charIDToTypeID("Shw "), d, DialogModes.NO);
    }

    function delHideLayer() {
        var d = new ActionDescriptor();
        var r = new ActionReference();
        r.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), stringIDToTypeID("hidden"));
        d.putReference(charIDToTypeID("null"), r);
        try { executeAction(charIDToTypeID("Dlt "), d, DialogModes.NO); } catch (e) {}
    }

    function selectAllLayer() {
        var d = new ActionDescriptor();
        var r = new ActionReference();
        r.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
        d.putReference(charIDToTypeID("null"), r);
        executeAction(stringIDToTypeID("selectAllLayers"), d, DialogModes.NO);
    }

    function mergeNew(doc) {
        if (doc.layers.length > 1) {
            executeAction(charIDToTypeID("Mrg2"), new ActionDescriptor(), DialogModes.NO);
        }
    }

    function mergeVis() {
        executeAction(charIDToTypeID("MrgV"), undefined, DialogModes.NO);
    }

    function rasterizeLayer() {
        var d = new ActionDescriptor();
        var r = new ActionReference();
        r.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
        d.putReference(charIDToTypeID("null"), r);
        executeAction(stringIDToTypeID("rasterizeLayer"), d, DialogModes.NO);
    }

    function selectById(id) {
        var d = new ActionDescriptor();
        var r = new ActionReference();
        r.putIdentifier(charIDToTypeID("Lyr "), id);
        d.putReference(charIDToTypeID("null"), r);
        d.putBoolean(charIDToTypeID("MkVs"), false);
        executeAction(charIDToTypeID("slct"), d, DialogModes.NO);
    }

    function allChildrenToSmartObjInGroup(doc) {
        function groupById(id) {
            var d = new ActionDescriptor();
            var r1 = new ActionReference();
            r1.putClass(stringIDToTypeID("layerSection"));
            d.putReference(charIDToTypeID("null"), r1);
            var r2 = new ActionReference();
            r2.putIdentifier(charIDToTypeID("Lyr "), id);
            d.putReference(charIDToTypeID("From"), r2);
            executeAction(charIDToTypeID("Mk  "), d, DialogModes.NO);
        }
        var M = doc.activeLayer;
        var children = M.layers;
        var clipParentIds = [];
        var normalIds = [];
        var clipIsBegin = false;
        for (var i = 0; i < children.length; i++) {
            var layer = children[i];
            if (!layer.visible) continue;
            clipIsBegin = (layer.grouped == true);
            if (i > 0 && clipIsBegin && i + 1 < children.length) {
                var afterLayer = children[i + 1];
                if (afterLayer.grouped == false || afterLayer.grouped == undefined) {
                    clipParentIds.push(afterLayer.id);
                    i += 1;
                }
                clipIsBegin = false;
            }
            if ((layer.kind == LayerKind.NORMAL && layer.grouped == false) || layer.kind == undefined) {
                normalIds.push(layer.id);
            }
        }
        for (var k = 0; k < normalIds.length; k++) {
            selectById(normalIds[k]);
            toSmartObject();
        }
        for (var j = 0; j < clipParentIds.length; j++) {
            groupById(clipParentIds[j]);
            toSmartObject();
        }
    }

    function sharpenLayers(level) {
        for (var i = 0; i <= level; i++) {
            if (i == 1) {
                executeAction(charIDToTypeID("CpTL"), undefined, DialogModes.NO);
                var d1 = new ActionDescriptor();
                d1.putUnitDouble(charIDToTypeID("Rds "), charIDToTypeID("#Pxl"), 1.0);
                executeAction(charIDToTypeID("HghP"), d1, DialogModes.NO);

                var d2 = new ActionDescriptor();
                var r1 = new ActionReference();
                r1.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
                d2.putReference(charIDToTypeID("null"), r1);
                var d3 = new ActionDescriptor();
                d3.putEnumerated(charIDToTypeID("Md  "), charIDToTypeID("BlnM"), charIDToTypeID("Ovrl"));
                d2.putObject(charIDToTypeID("T   "), charIDToTypeID("Lyr "), d3);
                executeAction(charIDToTypeID("setd"), d2, DialogModes.NO);

                var d11 = new ActionDescriptor();
                var r11 = new ActionReference();
                r11.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
                d11.putReference(charIDToTypeID("null"), r11);
                var d21 = new ActionDescriptor();
                d21.putString(charIDToTypeID("Nm  "), MAIN);
                d11.putObject(charIDToTypeID("T   "), charIDToTypeID("Lyr "), d21);
                executeAction(charIDToTypeID("setd"), d11, DialogModes.NO);
            } else if (i > 1) {
                executeAction(charIDToTypeID("CpTL"), undefined, DialogModes.NO);
                var dn = new ActionDescriptor();
                var rn = new ActionReference();
                rn.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
                dn.putReference(charIDToTypeID("null"), rn);
                var dnm = new ActionDescriptor();
                dnm.putString(charIDToTypeID("Nm  "), MAIN);
                dn.putObject(charIDToTypeID("T   "), charIDToTypeID("Lyr "), dnm);
                executeAction(charIDToTypeID("setd"), dn, DialogModes.NO);
            }
        }
    }

    function newBackground(doc) {
        var layers = doc.layers;
        if (!layers[layers.length - 1].isBackgroundLayer) {
            var l = doc.artLayers.add();
            l.name = "--BG--";
            var d1 = new ActionDescriptor();
            var r1 = new ActionReference();
            r1.putClass(charIDToTypeID("BckL"));
            d1.putReference(charIDToTypeID("null"), r1);
            var r2 = new ActionReference();
            r2.putEnumerated(charIDToTypeID("Lyr "), charIDToTypeID("Ordn"), charIDToTypeID("Trgt"));
            d1.putReference(charIDToTypeID("Usng"), r2);
            executeAction(charIDToTypeID("Mk  "), d1, DialogModes.NO);

            var d2 = new ActionDescriptor();
            d2.putEnumerated(charIDToTypeID("Usng"), charIDToTypeID("FlCn"), charIDToTypeID("Wht "));
            d2.putUnitDouble(charIDToTypeID("Opct"), charIDToTypeID("#Prc"), 100.0);
            d2.putEnumerated(charIDToTypeID("Md  "), charIDToTypeID("BlnM"), charIDToTypeID("Nrml"));
            executeAction(charIDToTypeID("Fl  "), d2, DialogModes.NO);
        }
    }

    function ensureNoEnlargement(srcW, srcH, dstW, dstH) {
        if (dstW > srcW + 1e-7 || dstH > srcH + 1e-7) {
            throw makeTaggedError(
                "ENLARGE",
                "需要放大：可用尺寸 " + Math.round(srcW) + "×" + Math.round(srcH)
                + " px，目标 " + Math.round(dstW) + "×" + Math.round(dstH) + " px，已跳过。"
            );
        }
    }

    function resampleMethodFromName(name) {
        if (name == "automatic") return ResampleMethod.AUTOMATIC;
        if (name == "bicubic") return ResampleMethod.BICUBIC;
        if (name == "bicubic_smoother") return ResampleMethod.BICUBICSMOOTHER;
        if (name == "bilinear") return ResampleMethod.BILINEAR;
        if (name == "nearest") return ResampleMethod.NEARESTNEIGHBOR;
        return ResampleMethod.BICUBICSHARPER;
    }

    function applyNonLegacyResize(doc, cfg) {
        var width = Math.round(doc.width.as("px"));
        var height = Math.round(doc.height.as("px"));
        var origRes = doc.resolution;
        if (!isFinite(width) || !isFinite(height) || width <= 0 || height <= 0) {
            throw new Error("源图像尺寸无效。");
        }
        var crop = null;
        var factor = 1.0;
        var resolution = origRes;
        if (cfg.resize_mode == "scale") {
            factor = cfg.scale_percent / 100.0;
            resolution = origRes;
        } else {
            resolution = cfg.resolution * (cfg.resolution_unit == "ppcm" ? 2.54 : 1.0);
            var unitFactor = cfg.dimension_unit == "inches"
                ? resolution
                : (cfg.dimension_unit == "cm" ? resolution / 2.54 : 1.0);
            var targetW = cfg.dimension * unitFactor;
            var targetH = cfg.height * unitFactor;
            if (cfg.resize_fit == "fill") {
                var ratio = targetW / targetH;
                var cropW = Math.min(width, height * ratio);
                var cropH = Math.min(height, width / ratio);
                var left = (width - cropW) / 2.0;
                var top = (height - cropH) / 2.0;
                crop = [left, top, left + cropW, top + cropH];
                width = cropW;
                height = cropH;
                factor = targetW / width;
            } else if (cfg.resize_axis == "long_edge") {
                factor = targetW / Math.max(width, height);
            } else if (cfg.resize_axis == "short_edge") {
                factor = targetW / Math.min(width, height);
            } else {
                factor = Math.min(targetW / width, targetH / height);
            }
        }
        ensureNoEnlargement(width, height, width * factor, height * factor);
        var outW = Math.max(1, Math.round(width * factor));
        var outH = Math.max(1, Math.round(height * factor));
        if (Math.max(outW, outH) > 300000) {
            throw new Error("输出尺寸超过 Photoshop 的 300000 像素范围，请减小尺寸或缩放比例。");
        }
        if (crop) {
            doc.crop([
                UnitValue(crop[0], "px"),
                UnitValue(crop[1], "px"),
                UnitValue(crop[2], "px"),
                UnitValue(crop[3], "px")
            ]);
        }
        doc.resizeImage(
            UnitValue(outW, "px"),
            UnitValue(outH, "px"),
            resolution,
            resampleMethodFromName(cfg.resample)
        );
    }

    function hasDontMergeLayer(doc) {
        try {
            doc.artLayers.getByName(MAIN_DONT_MERGE);
            return true;
        } catch (e) {
            return false;
        }
    }

    function baseNameNoExt(name) {
        var idx = name.lastIndexOf(".");
        return idx > 0 ? name.substring(0, idx) : name;
    }

    function assertSource() {
        if (!workId || existingIds[workId] || doc.id !== workId || app.activeDocument.id !== workId ||
            doc.fullName.fsName.toLowerCase() !== inputPath) {
            throw Error("当前文档与本次打开的源文件不符");
        }
    }

    function openedSource() {
        for (var i = 0; i < app.documents.length; i++) {
            if (app.documents[i].id === workId) return app.documents[i];
        }
        return null;
    }

    function restoreSource() {
        assertSource();
        if (!initialHistory) throw Error("无法确认源文件初始历史记录");
        doc.activeHistoryState = initialHistory;
        assertSource();
    }

    // Close once, without saving. On a late exception never retry on the
    // next active document. Restore only if our exact source is still open.
    function finish(result) {
        if (doc) {
            var closing = cfg.close_document || !result.ok;
            try {
                assertSource();
                if (closing) {
                    doc.close(SaveOptions.DONOTSAVECHANGES);
                    if (openedSource()) throw Error("文档仍然打开");
                } else {
                    restoreSource();
                }
            } catch (e) {
                result.ok = false;
                result.main_type = "close_error";
                result.skipped_enlargement = result.skipped_boundary = false;
                result.message = (result.message ? result.message + "；" : "")
                    + (closing ? "未能确认关闭文档" : "未能还原文档") + " ID " + workId + "：" + e;
                if (closing) {
                    try {
                        if (openedSource()) restoreSource();
                    } catch (restoreError) {
                        result.message += "；未能还原，请勿保存原稿：" + restoreError;
                    }
                }
            }
            doc = null;
        }
        if (result.ok && cfg.close_document && !app.documents.length) {
            try { app.purge(PurgeTarget.ALLCACHES); } catch (ep) {}
        }
        return encodeResult(result);
    }

    function saveLayeredTiff(file) {
        // An incomplete Action Manager descriptor can still open TIFF
        // Options in PS 2022. Supply the layered save options directly.
        assertSource();
        var options = new TiffSaveOptions();
        options.layers = true;
        options.layerCompression = LayerCompression.RLE;
        options.imageCompression = TIFFEncoding.NONE;
        options.embedColorProfile = true;
        app.displayDialogs = DialogModes.NO;
        // The dialog watcher is armed only for this synchronous TIFF save.
        var gate = new Folder(cfg.save_gate);
        if (gate.exists || !gate.create()) throw Error("无法建立本次 TIFF 保存标识");
        try {
            doc.saveAs(file, options, true, Extension.LOWERCASE);
        } finally {
            gate.remove();
        }
        if (!file.exists) throw Error("未生成指定的 TIFF 文件");
    }

    var origUnits = app.preferences.rulerUnits;
    var origDialogs = app.displayDialogs;
    var existingIds = {};
    var workId = null, initialHistory = null;
    var doc = null;
    var mainType = "none";
    var stage = "打开源文件";
    var savedTif = "";
    var savedJpg = "";

    try {
        app.displayDialogs = DialogModes.NO;
        var input = new File(cfg.file_path);
        var inputPath = input.fsName.toLowerCase();
        for (var di = 0; di < app.documents.length; di++) {
            var existing = app.documents[di], path = "";
            existingIds[existing.id] = true;
            try { path = existing.fullName.fsName; } catch (unsaved) {}
            if (path.toLowerCase() === inputPath) throw new Error("源文件已在 Photoshop 打开，为保护原稿已跳过。");
        }
        var opened = app.open(input);
        if (existingIds[opened.id]) throw new Error("源文件已在 Photoshop 打开，为保护原稿已跳过。");
        if (opened.fullName.fsName.toLowerCase() !== inputPath) {
            throw new Error("打开的文件与导出目标不符，未修改或关闭文档。");
        }
        workId = opened.id;
        doc = opened;
        assertSource();
        initialHistory = doc.activeHistoryState;
        var stem = baseNameNoExt(doc.name);

        stage = "识别 MAIN 和 SIZE";
        var main = topLayer(doc, MAIN);
        var size = topLayer(doc, SIZE);
        var hasDontMerge = hasDontMergeLayer(doc);
        if (main) {
            mainType = main.typename == "LayerSet" ? "main_set" : "main_layer";
        } else if (!size && cfg.permissive && doc.layerSets.length) {
            main = doc.layerSets[0];
            main.name = MAIN;
            mainType = "anyone_set";
        } else if (!size) {
            mainType = "not_main";
            return finish({ ok: false, main_type: mainType, message: "未找到顶层 MAIN 或 SIZE。" });
        }

        var legacy = cfg.resize_mode == "legacy";
        var measurement = null;
        if (main && (legacy || size)) {
            stage = "检查 MAIN 边界";
            measurement = measureContent(doc, MAIN, legacy);
            if (!measurement && !size) {
                throw makeTaggedError("BOUNDARY", "MAIN 没有画布内的有效可见内容。");
            }
        }
        var sizeOnly = size && !measurement;
        if (sizeOnly) {
            stage = "检查 SIZE 可见内容";
            if (!measureContent(doc, SIZE, false)) {
                throw makeTaggedError("BOUNDARY", "SIZE 没有画布内的有效可见内容，且没有可用的 MAIN。");
            }
            mainType = "size_only";
        } else {
            if (main.typename != "LayerSet" && main.kind != LayerKind.SMARTOBJECT) {
                mainType = "not_main";
                return finish({ ok: false, main_type: mainType, message: "MAIN 图层不是智能对象。" });
            }
            if (legacy && cfg.shrink_source) {
                stage = "预缩小 MAIN";
                measurement = shrinkMain(doc, measurement, cfg.size);
            }
        }

        // Undoing a temporary merge can invalidate DOM layer handles.
        assertSource();
        main = topLayer(doc, MAIN);
        size = topLayer(doc, SIZE);
        if (sizeOnly ? !size : !main) throw Error("边界检查后未找到目标图层");
        stage = "整理图层与处理压缩";
        app.preferences.rulerUnits = Units.PIXELS;
        if (size) {
            // Keep SIZE (including hidden children) out of every MAIN action.
            // Prune only unrelated roots from the layered export.
            size.visible = true;
            if (!sizeOnly) main.visible = true;
            for (var li = doc.layers.length - 1; li >= 0; li--) {
                var other = doc.layers[li];
                if (other.id == size.id || (!sizeOnly && other.id == main.id)) continue;
                if (other.isBackgroundLayer) other.isBackgroundLayer = false;
                if (other.allLocked) other.allLocked = false;
                other.remove();
            }
            if (!sizeOnly) {
                selectById(main.id);
                if (cfg.compress && main.typename == "LayerSet") {
                    allChildrenToSmartObjInGroup(doc);
                }
            }
        } else {
            unLockAllLayerExceptBG(doc);
            delBackgroundLayer(doc);
            selectById(main.id);
            if (!hasDontMerge) toSmartObject();
            var layerLen = doc.layers.length;
            if (!hasDontMerge) showOnly();
            if (layerLen > 1) delHideLayer();
            selectAllLayer();
            if (cfg.compress) {
                if (!hasDontMerge) {
                    if (layerLen > 1) mergeNew(doc);
                    rasterizeLayer();
                } else {
                    selectById(main.id);
                    showOnly();
                    if (layerLen > 1) delHideLayer();
                    if (main.typename == "LayerSet") allChildrenToSmartObjInGroup(doc);
                }
            }
        }

        if (cfg.srgb) {
            stage = "转换 sRGB";
            doc.convertProfile("sRGB IEC61966-2.1", Intent.PERCEPTUAL, true, true);
        }

        if (!sizeOnly && cfg.sharpen > 0) {
            stage = "锐化";
            if (size) {
                selectById(main.id);
                if (main.typename == "LayerSet") toSmartObject();
            }
            sharpenLayers(cfg.sharpen);
            if (size) {
                for (var si = 0; si < cfg.sharpen; si++) mergeNew(doc);
            } else {
                mergeVis();
            }
        }

        stage = "准备缩放图层";
        if (!size && cfg.compress && !hasDontMerge) toSmartObject();
        if (!size) selectAllLayer();

        stage = "裁剪与缩放";
        var canvasW = Math.round(doc.width.as("px"));
        var canvasH = Math.round(doc.height.as("px"));

        if (cfg.resize_mode != "legacy") {
            applyNonLegacyResize(doc, cfg);
        } else if (sizeOnly || measurement.kind == "full_canvas") {
            var factor = cfg.size / Math.min(canvasW, canvasH);
            ensureNoEnlargement(canvasW, canvasH, canvasW * factor, canvasH * factor);
            doc.resizeImage(
                UnitValue(canvasW * factor, "px"),
                UnitValue(canvasH * factor, "px"),
                doc.resolution
            );
        } else {
            var b = measurement.bounds;
            var artW = b[2] - b[0];
            var artH = b[3] - b[1];
            var squareSide = Math.max(artW, artH) + 2 * cfg.padding;
            ensureNoEnlargement(squareSide, squareSide, cfg.size, cfg.size);

            var left, top, right, bottom;
            if (artW >= cfg.size || artH >= cfg.size) {
                var leftPad, topPad;
                if (artW > artH) {
                    leftPad = cfg.padding;
                    topPad = ((artW + 2 * cfg.padding) - artH) / 2.0;
                } else if (artW < artH) {
                    leftPad = ((artH + 2 * cfg.padding) - artW) / 2.0;
                    topPad = cfg.padding;
                } else {
                    leftPad = cfg.padding;
                    topPad = cfg.padding;
                }
                left = b[0] - leftPad;
                top = b[1] - topPad;
                right = b[2] + leftPad;
                bottom = b[3] + topPad;
            } else {
                var leftMargin = (cfg.size - artW) / 2.0;
                var topMargin = (cfg.size - artH) / 2.0;
                left = b[0] - leftMargin;
                top = b[1] - topMargin;
                right = b[2] + leftMargin;
                bottom = b[3] + topMargin;
            }
            doc.crop([
                UnitValue(left, "px"),
                UnitValue(top, "px"),
                UnitValue(right, "px"),
                UnitValue(bottom, "px")
            ]);
            doc.resizeImage(UnitValue(cfg.size, "px"), UnitValue(cfg.size, "px"), doc.resolution);
        }

        app.preferences.rulerUnits = origUnits;
        stage = "创建背景";
        newBackground(doc);

        var tifFile = cfg.export_dir + "/TIFF/" + stem + ".tif";
        var jpgFile = cfg.export_dir + "/" + stem + ".jpg";
        if ((cfg.tiff && new File(tifFile).fsName.toLowerCase() === inputPath) ||
            (cfg.jpg && new File(jpgFile).fsName.toLowerCase() === inputPath)) {
            throw Error("输出路径与源文件相同，已停止写入。");
        }

        if (cfg.tiff) {
            stage = "保存 TIFF";
            saveLayeredTiff(new File(tifFile));
            savedTif = tifFile;
        }
        if (cfg.jpg) {
            stage = "保存 JPG";
            assertSource();
            var jpgOpt = new JPEGSaveOptions();
            jpgOpt.quality = 12;
            doc.saveAs(new File(jpgFile), jpgOpt, true);
            savedJpg = jpgFile;
        }

        return finish({
            ok: true,
            main_type: mainType,
            jpg_path: savedJpg,
            tif_path: savedTif
        });
    } catch (err) {
        var tag = (err && err.__tag) ? err.__tag : "";
        var msg = "【" + stage + "】" + ((err && err.message) ? err.message : String(err));
        if (!tag && err && err.line) msg += " (JSX " + err.line + ")";
        return finish({
            ok: false,
            main_type: mainType,
            skipped_enlargement: tag == "ENLARGE",
            skipped_boundary: tag == "BOUNDARY",
            jpg_path: savedJpg,
            tif_path: savedTif,
            message: msg
        });
    } finally {
        try { app.preferences.rulerUnits = origUnits; } catch (e3) {}
        try { app.displayDialogs = origDialogs; } catch (e4) {}
    }
})
