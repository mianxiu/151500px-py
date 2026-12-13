"""Measure visible MAIN content without changing the source document."""
import json
import math


class BoundaryError(ValueError):
    """The source cannot be classified safely and must not be exported."""


def classify_bounds(bounds, width, height, transparent_pixels=None, tolerance=1):
    """Four borders are necessary; alpha coverage is also required for full_canvas."""
    try:
        left, top, right, bottom = map(float, bounds)
        width, height = float(width), float(height)
    except (TypeError, ValueError) as error:
        raise BoundaryError("主体边界数据无效。") from error
    if (not all(math.isfinite(v) for v in (left, top, right, bottom, width, height))
            or width <= 0 or height <= 0 or right <= left or bottom <= top
            or right <= 0 or bottom <= 0 or left >= width or top >= height):
        raise BoundaryError("MAIN 没有画布内的有效可见内容。")
    edges = (left <= tolerance, top <= tolerance,
             right >= width - tolerance, bottom >= height - tolerance)
    if all(edges) and transparent_pixels == 0:
        return "full_canvas"
    return "edge_subject" if any(edges) else "subject"


# ExtendScript has no built-in JSON on older Photoshop versions. Return a small
# numeric array using join; parse it with Python's JSON decoder.
MEASURE_MAIN_JS = r"""
(function () {
    var source = app.activeDocument, copy = null;
    var units = app.preferences.rulerUnits, dialogs = app.displayDialogs;
    try {
        app.preferences.rulerUnits = Units.PIXELS;
        app.displayDialogs = DialogModes.NO;
        copy = source.duplicate("__export_bounds_check__", false);
        app.activeDocument = copy;
        // Add a transparent layer so merging a single MAIN/group also works.
        var empty = copy.artLayers.add();
        empty.name = "__export_bounds_empty__";
        var found = false;
        for (var i = copy.layers.length - 1; i >= 0; i--) {
            var layer = copy.layers[i];
            if (layer == empty) continue;
            if (layer.name == "MAIN") {
                found = true;
                // MAIN is explicitly selected by the export workflow, even
                // when its root was hidden. Descendant visibility is respected.
                layer.visible = true;
            } else {
                layer.allLocked = false;
                layer.remove();
            }
        }
        if (!found) throw new Error("MAIN not found");
        function clean(container) {
            for (var j = container.layers.length - 1; j >= 0; j--) {
                var l = container.layers[j];
                if (l == empty) continue;
                if (!l.visible || l.name == "SIZE" ||
                        (l.typename == "ArtLayer" && l.isBackgroundLayer)) {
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
        var w = copy.width.as("px"), h = copy.height.as("px");
        if (bounds[2] <= bounds[0] || bounds[3] <= bounds[1])
            throw new Error("MAIN is empty");
        var missing = -1;
        if (bounds[0] <= 1 && bounds[1] <= 1 && bounds[2] >= w - 1 && bounds[3] >= h - 1) {
            // Ignore at most one pixel around the canvas for edge rounding.
            // Check every interior pixel, not a few corner samples.
            var margin = (w > 2 && h > 2) ? 1 : 0;
            if (margin) copy.crop([margin, margin, w - margin, h - margin]);
            if (copy.bitsPerChannel != BitsPerChannelType.EIGHT)
                copy.bitsPerChannel = BitsPerChannelType.EIGHT;
            var d = new ActionDescriptor(), selection = new ActionReference();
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
            var histogram = channel.histogram, total = 0;
            for (var k = 0; k < histogram.length; k++) total += histogram[k];
            if (total != copy.width.as("px") * copy.height.as("px"))
                throw new Error("Incomplete transparency histogram");
            missing = histogram[0];
        }
        return "[" + bounds.concat([w, h, missing]).join(",") + "]";
    } finally {
        try {
            if (copy) copy.close(SaveOptions.DONOTSAVECHANGES);
        } finally {
            app.activeDocument = source;
            app.preferences.rulerUnits = units;
            app.displayDialogs = dialogs;
        }
    }
}());
"""


def measure_main(application):
    try:
        values = json.loads(application.doJavaScript(MEASURE_MAIN_JS))
        if not isinstance(values, list) or len(values) != 7:
            raise ValueError("invalid measurement result")
        bounds, width, height, missing = values[:4], values[4], values[5], values[6]
        if not isinstance(missing, (int, float)) or not math.isfinite(missing) or missing < -1:
            raise ValueError("invalid transparency measurement")
        kind = classify_bounds(bounds, width, height, missing)
        return {"bounds": bounds, "width": width, "height": height, "kind": kind}
    except BoundaryError:
        raise
    except Exception as error:
        raise BoundaryError("无法检查 MAIN 可见边界或透明区域，已跳过：{}".format(error)) from error


def shrink_main(application, measurement, target):
    """Shrink MAIN uniformly; standalone SIZE layers are not selected."""
    left, top, right, bottom = measurement["bounds"]
    width, height = right - left, bottom - top
    if measurement["kind"] == "full_canvas" or min(width, height) <= target:
        return measurement
    percent = target / min(width, height) * 100
    try:
        application.doJavaScript(r"""
    (function () {
        var layers = app.activeDocument.layers;
        for (var i = 0; i < layers.length; i++) {
            if (layers[i].name == "MAIN") {
                layers[i].allLocked = false;
                layers[i].resize(%s, %s, AnchorPosition.MIDDLECENTER);
                return;
            }
        }
        throw new Error("MAIN not found for resizing");
    }());
        """ % (percent, percent))
    except Exception as error:
        raise BoundaryError("MAIN 缩小失败，已跳过：{}".format(error)) from error
    return measure_main(application)
