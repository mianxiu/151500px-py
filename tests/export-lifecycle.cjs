// Exercise the shipped JSX with close failures that are unsafe to provoke in Photoshop.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { test } = require("node:test");
const { Script } = require("node:vm");

const script = new Script(readFileSync(require.resolve("../src/jsx/export.jsx"), "utf8"));

function run(fault, autoClose = true) {
    const guard = { id: 1 };
    const docs = [guard];
    const events = [];
    const app = {
        documents: docs, activeDocument: guard, preferences: { rulerUnits: 5 }, displayDialogs: 7,
        open() {
            events.push("open");
            docs.push(source);
            return app.activeDocument = source;
        },
    };
    function File(path) { this.fsName = path; }
    function close(option) {
        events.push(["close", this.id, option, app.activeDocument.id]);
        if (fault === "source stays" && this === source) return;
        if (fault === "copy stays" && this === copy) return;
        docs.splice(docs.indexOf(this), 1);
        app.activeDocument = docs.at(-1);
        if (fault === "late error" && this === source) throw Error("close failed");
    }
    const source = {
        id: 2, name: "input.psb", fullName: new File("C:/input.psb"), close,
        duplicate(name, merged) {
            events.push(["duplicate", name, merged]);
            if (fault === "alias") return this;
            docs.push(copy);
            return app.activeDocument = copy;
        },
    };
    const pixels = n => ({ as: () => n });
    const size = { width: pixels(2400), height: pixels(1600) };
    const copy = {
        ...size, id: 3, close, layers: [{ id: 5, name: "SIZE", typename: "ArtLayer", visible: true }],
        duplicate() {
            const probe = {
                ...size, id: 4, close, layers: [{ id: 6, name: "SIZE" }],
                artLayers: { add() {} },
                mergeVisibleLayers() { this.activeLayer = { bounds: [0, 0, 2400, 1600].map(pixels) }; },
            };
            docs.push(probe);
            return app.activeDocument = probe;
        },
        resizeImage() {
            events.push("resize");
            this.layers.push({ isBackgroundLayer: true });
        },
        saveAs(file, options, asCopy) {
            events.push(["save", file.fsName, asCopy, app.activeDocument.id, app.displayDialogs]);
            if (fault === "jpg error" && file.fsName.endsWith(".jpg")) throw Error("disk full");
            file.exists = true;
        },
    };
    if (fault === "already open") docs.push(source);
    const exportFile = script.runInNewContext({
        app, File, DialogModes: { NO: 0 }, SaveOptions: { DONOTSAVECHANGES: 2 }, Units: { PIXELS: 1 },
        JPEGSaveOptions: class {}, TiffSaveOptions: class {}, UnitValue: pixels,
        LayerCompression: { RLE: 1 }, TIFFEncoding: { NONE: 0 }, Extension: { LOWERCASE: 1 },
    });
    const result = JSON.parse(exportFile({
        file_path: "C:/input.psb", export_dir: "C:/out", close_document: autoClose,
        request_id: "abc", size: 1500, resize_mode: "legacy", tiff: true, jpg: true,
    }));
    assert.equal(result.request_id, "abc");
    assert.equal(app.preferences.rulerUnits, 5);
    assert.equal(app.displayDialogs, 7);
    assert.equal(docs[0], guard);
    return { events, result, ids: docs.map(d => d.id) };
}

const close = id => ["close", id, 2, id];
const start = ["open", ["duplicate", "__1500px_export_abc__", false], close(2)];
const tiff = "C:/out/TIFF/input.tif";
const jpg = "C:/out/input.jpg";
const saved = [...start, close(4), "resize", ["save", tiff, true, 3, 0], ["save", jpg, true, 3, 0]];

test("never reopen an existing path or edit a duplicate that aliases the source", () => {
    const open = run("already open");
    assert.deepEqual(open.events, []);
    assert.deepEqual(open.ids, [1, 2]);
    assert.equal(open.result.ok, false);
    const alias = run("alias");
    assert.deepEqual(alias.events, start);
    assert.equal(alias.result.ok, false);
});

test("a failed source close stops edits and never retries on the next active document", () => {
    for (const fault of ["source stays", "late error"]) {
        const { result, events, ids } = run(fault);
        assert.equal(result.main_type, "close_error");
        assert.deepEqual(events, [...start, close(3)]);
        assert.deepEqual(ids, fault === "source stays" ? [1, 2] : [1]);
    }
});

test("a silent close failure preserves output paths and cannot report success", () => {
    const { result, events, ids } = run("copy stays");
    assert.deepEqual(events, [...saved, close(3)]);
    assert.deepEqual(ids, [1, 3]);
    assert.equal(result.ok, false);
    assert.equal(result.main_type, "close_error");
    assert.equal(result.tif_path, tiff);
    assert.equal(result.jpg_path, jpg);
});

test("only a successful detached copy can be kept with auto-close disabled", () => {
    for (const autoClose of [true, false]) {
        const { events, result, ids } = run(null, autoClose);
        assert.equal(result.ok, true, result.message);
        assert.deepEqual(events, autoClose ? [...saved, close(3)] : saved);
        assert.deepEqual(ids, autoClose ? [1] : [1, 3]);
        const partial = run("jpg error", autoClose);
        assert.deepEqual(partial.events, [...saved, close(3)]);
        assert.deepEqual(partial.ids, [1]);
        assert.equal(partial.result.ok, false);
        assert.equal(partial.result.tif_path, tiff);
        assert.equal(partial.result.jpg_path, "");
    }
});
