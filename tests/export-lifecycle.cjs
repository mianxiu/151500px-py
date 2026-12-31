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
    let armed = false;
    class Folder {
        constructor(path) { this.path = path; }
        create() { return armed = this.path === "C:/temp/abc"; }
        remove() { armed = false; }
    }
    const globals = {};
    function close(option) {
        events.push(["close", this.id, option, app.activeDocument.id]);
        if (fault === "source stays" && this === source) return;
        docs.splice(docs.indexOf(this), 1);
        app.activeDocument = docs.at(-1);
        if (fault === "late error" && this === source) throw Error("close failed");
    }
    const pixels = n => ({ as: () => n });
    const size = { width: pixels(2400), height: pixels(1600) };
    const layers = [{ id: 5, name: "SIZE", typename: "ArtLayer", visible: true }];
    const source = {
        ...size, id: 2, name: "input.psb", fullName: new File("C:/input.psb"), close,
        layers: [...layers], artLayers: { add() {} },
        get activeHistoryState() { return "initial"; },
        set activeHistoryState(history) {
            events.push(["restore", history]);
            if (fault === "undo fails") throw Error("history unavailable");
            this.layers = [...layers];
        },
        suspendHistory(_, call) {
            const key = call.slice("$.global.".length, -2);
            globals[key]();
        },
        mergeVisibleLayers() {
            events.push("measure");
            this.layers = [];
            if (fault === "measurement fails") throw Error("cannot merge");
            this.activeLayer = { bounds: [0, 0, 2400, 1600].map(pixels) };
        },
        resizeImage() {
            events.push("resize");
            this.layers.push({ isBackgroundLayer: true });
        },
        saveAs(file, options, asCopy) {
            events.push(["save", file.fsName, asCopy, app.activeDocument.id, app.displayDialogs, armed]);
            if (fault === "jpg error" && file.fsName.endsWith(".jpg")) throw Error("disk full");
            file.exists = true;
        },
    };
    if (fault === "already open") docs.push(source);
    const exportFile = script.runInNewContext({
        app, File, Folder, $: { global: globals },
        DialogModes: { NO: 0 }, SaveOptions: { DONOTSAVECHANGES: 2 }, Units: { PIXELS: 1 },
        JPEGSaveOptions: class {}, TiffSaveOptions: class {}, UnitValue: pixels,
        LayerCompression: { RLE: 1 }, TIFFEncoding: { NONE: 0 }, Extension: { LOWERCASE: 1 },
    });
    const result = JSON.parse(exportFile({
        file_path: "C:/input.psb", export_dir: "C:/out", close_document: autoClose,
        request_id: "abc", save_gate: "C:/temp/abc", size: 1500, resize_mode: "legacy", tiff: true, jpg: true,
    }));
    assert.equal(result.request_id, "abc");
    assert.equal(app.preferences.rulerUnits, 5);
    assert.equal(app.displayDialogs, 7);
    assert.equal(docs[0], guard);
    assert.deepEqual(globals, {});
    assert.equal(armed, false);
    if (docs.includes(source)) assert.deepEqual(source.layers, layers);
    return { events, result, ids: docs.map(d => d.id) };
}

const close = id => ["close", id, 2, id];
const restore = ["restore", "initial"];
const start = ["open", "measure", restore];
const tiff = "C:/out/TIFF/input.tif";
const jpg = "C:/out/input.jpg";
const saved = [...start, "resize", ["save", tiff, true, 2, 0, true], ["save", jpg, true, 2, 0, false]];

test("never reopen or edit a path already open in Photoshop", () => {
    const open = run("already open");
    assert.deepEqual(open.events, []);
    assert.deepEqual(open.ids, [1, 2]);
    assert.equal(open.result.ok, false);
});

test("measurement and rollback failures must stop before any output", () => {
    for (const fault of ["measurement fails", "undo fails"]) {
        const { result, events, ids } = run(fault, false);
        assert.equal(result.ok, false);
        assert.deepEqual(events, [...start, close(2)]);
        assert.deepEqual(ids, [1]);
    }
});

test("never retry a late close error on the next active document", () => {
    const { result, events, ids } = run("late error");
    assert.equal(result.main_type, "close_error");
    assert.deepEqual(events, [...saved, close(2)]);
    assert.deepEqual(ids, [1]);
});

test("a silent close failure restores the source and preserves output paths", () => {
    const { result, events, ids } = run("source stays");
    assert.deepEqual(events, [...saved, close(2), restore]);
    assert.deepEqual(ids, [1, 2]);
    assert.equal(result.ok, false);
    assert.equal(result.main_type, "close_error");
    assert.equal(result.tif_path, tiff);
    assert.equal(result.jpg_path, jpg);
});

test("direct export discards edits on close or restores an intentionally retained source", () => {
    for (const autoClose of [true, false]) {
        const { events, result, ids } = run(null, autoClose);
        assert.equal(result.ok, true, result.message);
        assert.deepEqual(events, [...saved, autoClose ? close(2) : restore]);
        assert.deepEqual(ids, autoClose ? [1] : [1, 2]);
        const partial = run("jpg error", autoClose);
        assert.deepEqual(partial.events, [...saved, close(2)]);
        assert.deepEqual(partial.ids, [1]);
        assert.equal(partial.result.ok, false);
        assert.equal(partial.result.tif_path, tiff);
        assert.equal(partial.result.jpg_path, "");
    }
});
