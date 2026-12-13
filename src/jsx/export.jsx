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

    function measureMain(sourceDoc) {
        var copy = null;
        var units = app.preferences.rulerUnits;
        var dialogs = app.displayDialogs;
        try {
            app.preferences.rulerUnits = Units.PIXELS;
            app.displayDialogs = DialogModes.NO;
            copy = sourceDoc.duplicate("__export_bounds_check__", false);
            app.activeDocument = copy;
            var empty = copy.artLayers.add();
            empty.name = "__export_bounds_empty__";
            var found = false;
            for (var i = copy.layers.length - 1; i >= 0; i--) {
                var layer = copy.layers[i];
                if (layer == empty) continue;
                if (layer.name == MAIN) {
                    found = true;
                    layer.visible = true;
                } else {
                    layer.allLocked = false;
                    layer.remove();
                }
            }
            if (!found) throw makeTaggedError("BOUNDARY", "无法检查 MAIN 可见边界或透明区域，已跳过：MAIN not found");

            function clean(container) {
                for (var j = container.layers.length - 1; j >= 0; j--) {
                    var l = container.layers[j];
                    if (l == empty) continue;
                    if (!l.visible || l.name == SIZE || (l.typename == "ArtLayer" && l.isBackgroundLayer)) {
                        l.allLocked = false;
                        l.remove();
                    } else if (l.typename == "LayerSet") {
                        clean(l);
                    }
                }
            }
            clean(copy);
            copy.mergeVisibleLayers();

            var b = copy.activeLayer.bounds;
            var bounds = [b[0].as("px"), b[1].as("px"), b[2].as("px"), b[3].as("px")];
            var w = copy.width.as("px");
            var h = copy.height.as("px");
            if (!isFinite(w) || !isFinite(h) || w <= 0 || h <= 0
                || bounds[2] <= bounds[0] || bounds[3] <= bounds[1]
                || bounds[2] <= 0 || bounds[3] <= 0 || bounds[0] >= w || bounds[1] >= h) {
                throw makeTaggedError("BOUNDARY", "MAIN 没有画布内的有效可见内容。");
            }

            var missing = -1;
            if (bounds[0] <= 1 && bounds[1] <= 1 && bounds[2] >= w - 1 && bounds[3] >= h - 1) {
                var margin = (w > 2 && h > 2) ? 1 : 0;
                if (margin) copy.crop([margin, margin, w - margin, h - margin]);
                if (copy.bitsPerChannel != BitsPerChannelType.EIGHT) {
                    copy.bitsPerChannel = BitsPerChannelType.EIGHT;
                }
                var d = new ActionDescriptor();
                var selection = new ActionReference();
                selection.putProperty(charIDToTypeID("Chnl"), charIDToTypeID("fsel"));
                d.putReference(charIDToTypeID("null"), selection);
                var alpha = new ActionReference();
                alpha.putEnumerated(charIDToTypeID("Chnl"), charIDToTypeID("Chnl"), charIDToTypeID("Trsp"));
                d.putReference(charIDToTypeID("T   "), alpha);
                executeAction(charIDToTypeID("setd"), d, DialogModes.NO);

                var channel = copy.channels.add();
                copy.selection.store(channel);
                copy.selection.deselect();
                copy.activeChannels = [channel];
                var histogram = channel.histogram;
                var total = 0;
                for (var k = 0; k < histogram.length; k++) total += histogram[k];
                if (total != copy.width.as("px") * copy.height.as("px")) {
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
            throw makeTaggedError("BOUNDARY", "无法检查 MAIN 可见边界或透明区域，已跳过：" + err);
        } finally {
            try {
                if (copy) copy.close(SaveOptions.DONOTSAVECHANGES);
            } finally {
                app.activeDocument = sourceDoc;
                app.preferences.rulerUnits = units;
                app.displayDialogs = dialogs;
            }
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
        return measureMain(sourceDoc);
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

    function selectNamedMAIN(doc, isLayerSet) {
        var tmp = doc.artLayers.add();
        tmp.name = "----active----";
        doc.artLayers.getByName("----active----").remove();
        doc.activeLayer = isLayerSet ? doc.layerSets.getByName(MAIN) : doc.artLayers.getByName(MAIN);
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

    function showSIZE() {
        var d = new ActionDescriptor();
        var list = new ActionList();
        var r = new ActionReference();
        r.putName(charIDToTypeID("Lyr "), SIZE);
        list.putReference(r);
        d.putList(charIDToTypeID("null"), list);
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
        function selectById(id) {
            var d = new ActionDescriptor();
            var r = new ActionReference();
            r.putIdentifier(charIDToTypeID("Lyr "), id);
            d.putReference(charIDToTypeID("null"), r);
            d.putBoolean(charIDToTypeID("MkVs"), false);
            executeAction(charIDToTypeID("slct"), d, DialogModes.NO);
        }
        var M = doc.activeLayer;
        var children = M.layers;
        var clipParentIds = [];
        var normalIds = [];
        var clipIsBegin = false;
        for (var i = 0; i < children.length; i++) {
            var layer = children[i];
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
        var width = doc.width.as("px");
        var height = doc.height.as("px");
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

    function hasSizeLayer(doc) {
        try {
            doc.activeLayer = doc.layerSets.getByName(SIZE);
            return true;
        } catch (e1) {
            try {
                doc.activeLayer = doc.artLayers.getByName(SIZE);
                return true;
            } catch (e2) {
                return false;
            }
        }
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

    var origUnits = app.preferences.rulerUnits;
    var origDialogs = app.displayDialogs;
    var doc = null;
    var initialHistory = null;
    var mainType = "none";

    try {
        app.displayDialogs = DialogModes.NO;
        doc = app.open(new File(cfg.file_path));
        app.activeDocument = doc;
        initialHistory = doc.activeHistoryState;

        var isLayerSet = true;
        var hasMainSet = false;
        try {
            doc.layerSets.getByName(MAIN);
            hasMainSet = true;
        } catch (e) {}

        if (hasMainSet) {
            selectNamedMAIN(doc, true);
            mainType = "main_set";
            isLayerSet = true;
        } else {
            var hasMainArt = false;
            try {
                doc.artLayers.getByName(MAIN);
                hasMainArt = true;
            } catch (e) {}
            if (hasMainArt) {
                selectNamedMAIN(doc, false);
                mainType = "main_layer";
                isLayerSet = false;
            } else if (cfg.permissive) {
                if (doc.layerSets.length > 0) {
                    doc.activeLayer = doc.layerSets[0];
                    doc.activeLayer.name = MAIN;
                    mainType = "anyone_set";
                    isLayerSet = true;
                } else {
                    mainType = "not_main";
                    if (cfg.close_document) doc.close(SaveOptions.DONOTSAVECHANGES);
                    return encodeResult({ ok: false, main_type: mainType, message: "未找到 MAIN 图层或图层组。" });
                }
            } else {
                mainType = "not_main";
                if (cfg.close_document) doc.close(SaveOptions.DONOTSAVECHANGES);
                return encodeResult({ ok: false, main_type: mainType, message: "未找到 MAIN 图层或图层组。" });
            }
        }

        // Legacy boundary measurement before merging can absorb SIZE or background.
        var measurement = null;
        if (cfg.resize_mode == "legacy") {
            measurement = measureMain(doc);
            if (cfg.shrink_source) {
                measurement = shrinkMain(doc, measurement, cfg.size);
            }
        }

        app.displayDialogs = DialogModes.NO;
        unLockAllLayerExceptBG(doc);
        delBackgroundLayer(doc);

        if (isLayerSet) {
            selectNamedMAIN(doc, true);
        } else {
            var s = doc.activeLayer;
            if (s.name == MAIN && s.kind == LayerKind.SMARTOBJECT) {
                selectNamedMAIN(doc, false);
            } else {
                var matchedSO = false;
                for (var li = 0; li < doc.artLayers.length; li++) {
                    var al = doc.artLayers[li];
                    if (!(al.name == MAIN && al.kind == LayerKind.SMARTOBJECT)) {
                        if (al.name == MAIN && al.kind != LayerKind.SMARTOBJECT) {
                            al.name = "__" + al.name;
                        } else {
                            mainType = "not_main";
                            if (cfg.close_document) doc.close(SaveOptions.DONOTSAVECHANGES);
                            return encodeResult({ ok: false, main_type: mainType, message: "MAIN 图层不是智能对象。" });
                        }
                    } else {
                        selectNamedMAIN(doc, false);
                        matchedSO = true;
                        break;
                    }
                }
                if (!matchedSO) {
                    mainType = "not_main";
                    if (cfg.close_document) doc.close(SaveOptions.DONOTSAVECHANGES);
                    return encodeResult({ ok: false, main_type: mainType, message: "MAIN 图层不是智能对象。" });
                }
            }
        }

        app.preferences.rulerUnits = Units.PIXELS;

        var hasSize = hasSizeLayer(doc);
        var hasDontMerge = hasDontMergeLayer(doc);
        if (!hasSize && !hasDontMerge) {
            toSmartObject();
        }
        var layerLen = doc.layers.length;
        if (!hasSize && !hasDontMerge) {
            showOnly();
        }
        if (hasSizeLayer(doc)) {
            showSIZE();
        }
        if (layerLen > 1) {
            delHideLayer();
        }
        selectAllLayer();

        if (cfg.compress) {
            if (!hasSize && !hasDontMerge) {
                if (layerLen > 1) mergeNew(doc);
                rasterizeLayer();
            } else if (!hasDontMerge) {
                selectNamedMAIN(doc, true);
                showOnly();
                showSIZE();
                if (layerLen > 1) delHideLayer();
                allChildrenToSmartObjInGroup(doc);
            } else {
                selectNamedMAIN(doc, true);
                showOnly();
                if (layerLen > 1) delHideLayer();
                allChildrenToSmartObjInGroup(doc);
            }
        }

        if (cfg.srgb) {
            doc.convertProfile("sRGB IEC61966-2.1", Intent.PERCEPTUAL, true, true);
        }

        if (cfg.sharpen > 0) {
            sharpenLayers(cfg.sharpen);
            if (hasSize) {
                for (var si = 0; si < cfg.sharpen; si++) mergeNew(doc);
            } else {
                mergeVis();
            }
        }

        if (cfg.compress && !hasDontMerge) {
            toSmartObject();
        }

        selectAllLayer();

        var canvasW = doc.width.as("px");
        var canvasH = doc.height.as("px");

        if (cfg.resize_mode != "legacy") {
            applyNonLegacyResize(doc, cfg);
        } else if (measurement.kind == "full_canvas") {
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
        newBackground(doc);

        var stem = baseNameNoExt(doc.name);
        var tifFile = cfg.export_dir + "/TIFF/" + stem + ".tif";
        var jpgFile = cfg.export_dir + "/" + stem + ".jpg";

        if (cfg.tiff) {
            var tiffOpt = new TiffSaveOptions();
            tiffOpt.layers = true;
            doc.saveAs(new File(tifFile), tiffOpt, true);
        }
        if (cfg.jpg) {
            var jpgOpt = new JPEGSaveOptions();
            jpgOpt.quality = 12;
            doc.saveAs(new File(jpgFile), jpgOpt, true);
        }

        if (cfg.close_document) {
            doc.close(SaveOptions.DONOTSAVECHANGES);
            try { app.purge(PurgeTarget.ALLCACHES); } catch (ep) {}
        }

        return encodeResult({
            ok: true,
            main_type: mainType,
            jpg_path: cfg.jpg ? jpgFile : "",
            tif_path: cfg.tiff ? tifFile : ""
        });
    } catch (err) {
        var tag = (err && err.__tag) ? err.__tag : "";
        var msg = (err && err.message) ? err.message : String(err);
        if (doc && (tag == "ENLARGE" || tag == "BOUNDARY")) {
            try {
                if (initialHistory) doc.activeHistoryState = initialHistory;
            } catch (e1) {}
            try {
                if (cfg.close_document) doc.close(SaveOptions.DONOTSAVECHANGES);
            } catch (e2) {}
        }
        return encodeResult({
            ok: false,
            main_type: mainType,
            skipped_enlargement: tag == "ENLARGE",
            skipped_boundary: tag == "BOUNDARY",
            message: msg
        });
    } finally {
        try { app.preferences.rulerUnits = origUnits; } catch (e3) {}
        try { app.displayDialogs = origDialogs; } catch (e4) {}
    }
})
