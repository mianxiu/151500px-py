"""Opt-in integration checks using temporary Photoshop documents only.

Run: Scripts/python.exe tests/photoshop_boundary_smoke.py
"""
import os
import sys
import argparse
import json
import tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from photoshop.api import Application
from Modules.exportBounds import measure_main, shrink_main, BoundaryError


CREATE = r"""
(function () {
    var units = app.preferences.rulerUnits;
    try {
        app.preferences.rulerUnits = Units.PIXELS;
        var doc = app.documents.add(%s, %s, 72, "__boundary_smoke__", NewDocumentMode.RGB,
                                    DocumentFill.TRANSPARENT);
        doc.activeLayer.name = "MAIN";
        var color = new SolidColor(); color.rgb.red = 80; color.rgb.green = 120; color.rgb.blue = 160;
        function fill(rect) {
            doc.selection.select([[rect[0],rect[1]],[rect[2],rect[1]],
                                  [rect[2],rect[3]],[rect[0],rect[3]]]);
            doc.selection.fill(color); doc.selection.deselect();
        }
        %s
        return doc.id;
    } finally { app.preferences.rulerUnits = units; }
}());
"""


def run(version=None):
    app = Application(version=version) if version else Application()
    previous = app.doJavaScript("app.documents.length ? app.activeDocument.id : -1")
    initial_count = int(app.doJavaScript("app.documents.length"))
    cases = [
        ("center", 400, 200, "fill([100,50,300,150]);", "subject"),
        ("left edge", 400, 200, "fill([0,50,300,150]);", "edge_subject"),
        ("corner", 400, 200, "fill([0,0,300,150]);", "edge_subject"),
        ("two edges", 400, 200, "fill([0,50,400,150]);", "edge_subject"),
        ("landscape full", 400, 200, "fill([0,0,400,200]);", "full_canvas"),
        ("portrait full", 200, 400, "fill([0,0,200,400]);", "full_canvas"),
        ("portrait interior", 200, 400, "fill([20,30,180,350]);", "subject"),
        ("almost square", 200, 201, "fill([0,0,200,201]);", "full_canvas"),
        ("edge tolerance", 400, 200, "fill([1,1,399,199]);", "full_canvas"),
        ("transparent hole", 400, 200,
         "fill([0,0,400,200]); doc.selection.select([[195,95],[205,95],[205,105],[195,105]]);"
         "doc.selection.clear(); doc.selection.deselect();", "edge_subject"),
        ("scattered pixels", 400, 200, "fill([0,0,10,10]); fill([390,190,400,200]);", "edge_subject"),
        ("off-canvas full", 400, 200,
         "fill([0,0,400,200]); doc.activeLayer.resize(150,150,AnchorPosition.MIDDLECENTER);", "full_canvas"),
        ("off-canvas subject", 400, 200,
         "fill([100,50,300,150]); doc.activeLayer.translate(-150,0);", "edge_subject"),
        ("SIZE excluded", 400, 200,
         "fill([100,50,300,150]); var size=doc.artLayers.add(); size.name='SIZE'; fill([0,0,400,200]);", "subject"),
        ("hidden excluded", 400, 200,
         "fill([100,50,300,150]); var other=doc.artLayers.add(); other.name='hidden'; fill([0,0,400,200]); other.visible=false;", "subject"),
        ("background excluded", 400, 200,
         "var bg=doc.activeLayer; fill([0,0,400,200]); bg.isBackgroundLayer=true;"
         "var main=doc.artLayers.add(); main.name='MAIN'; fill([100,50,300,150]);", "subject"),
        ("group hidden and SIZE", 400, 200,
         "fill([100,50,300,150]); var main=doc.activeLayer; var group=doc.layerSets.add(); group.name='MAIN';"
         "main.name='product'; main.move(group,ElementPlacement.INSIDE);"
         "var size=doc.artLayers.add(); size.name='SIZE'; fill([0,0,400,200]); size.move(group,ElementPlacement.INSIDE);"
         "var hidden=doc.artLayers.add(); fill([0,0,400,200]); hidden.visible=false; hidden.move(group,ElementPlacement.INSIDE);", "subject"),
        ("16-bit full", 400, 200,
         "fill([0,0,400,200]); doc.bitsPerChannel=BitsPerChannelType.SIXTEEN;", "full_canvas"),
        ("empty MAIN", 400, 200, "", "error"),
        ("shrink square", 2000, 2000, "fill([100,100,1900,1900]);", "subject"),
    ]
    for name, width, height, jsx, expected in cases:
        fixture = None
        try:
            fixture = int(app.doJavaScript(CREATE % (width, height, jsx)))
            before = app.doJavaScript("app.activeDocument.historyStates.length")
            if expected == "error":
                try:
                    measure_main(app)
                except BoundaryError:
                    pass
                else:
                    raise AssertionError("empty MAIN was accepted")
            else:
                result = measure_main(app)
                assert result["kind"] == expected, (name, result)
                assert app.doJavaScript("app.activeDocument.historyStates.length") == before
                if name == "shrink square":
                    result = shrink_main(app, result, 1500)
                    b = result["bounds"]
                    assert abs(b[2] - b[0] - 1500) <= 1 and abs(b[3] - b[1] - 1500) <= 1, result
            print("PASS:", name)
        finally:
            if fixture is not None:
                app.doJavaScript("(function(){for(var i=app.documents.length-1;i>=0;i--)"
                                 "{if(app.documents[i].id==%d)app.documents[i].close(SaveOptions.DONOTSAVECHANGES);}}());" % fixture)
            app.doJavaScript("(function(){for(var i=0;i<app.documents.length;i++)"
                             "{if(app.documents[i].id==%s)app.activeDocument=app.documents[i];}}());" % previous)
    assert int(app.doJavaScript("app.documents.length")) == initial_count
    print("{} Photoshop checks passed; temporary documents closed.".format(len(cases)))


def run_exports(version=None):
    app = Application(version=version) if version else Application()
    # Import only after Application sets the Photoshop version for this process.
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(__file__)), "Modules"))
    from Modules.convertTo import exportFile
    previous = app.doJavaScript("app.documents.length ? app.activeDocument.id : -1")
    count = int(app.doJavaScript("app.documents.length"))
    units = app.doJavaScript("Number(app.preferences.rulerUnits)")
    cases = [
        ("full_landscape", 4000, 2000, "fill([0,0,4000,2000]);", (3000, 1500), False),
        ("full_portrait", 2000, 4000, "fill([0,0,2000,4000]);", (1500, 3000), False),
        ("near_square", 2000, 2001, "fill([0,0,2000,2001]);", (1500, 1501), False),
        ("edge_subject", 4000, 2000, "fill([0,100,3000,1900]);", (1500, 1500), False),
        ("shrink_square", 3000, 3000, "fill([100,100,2900,2900]);", (1500, 1500), True),
        ("full_with_shrink", 4000, 2000, "fill([0,0,4000,2000]);", (3000, 1500), True),
        ("small_full", 600, 600, "fill([0,0,600,600]);", "SKIPPED_ENLARGEMENT", False),
        ("empty", 2000, 2000, "", "SKIPPED_BOUNDARY", False),
    ]
    with tempfile.TemporaryDirectory(prefix="ps-export-", dir=os.path.dirname(__file__)) as directory:
        try:
            for name, width, height, body, expected, shrink in cases:
                source_path = os.path.join(directory, name + ".psd")
                export_path = os.path.join(directory, name)
                os.makedirs(os.path.join(export_path, "TIFF"))
                # Use a MAIN group to exercise the application's original actions.
                body += "var subject=doc.activeLayer; var group=doc.layerSets.add(); group.name='MAIN';"
                body += "subject.name='product'; subject.move(group,ElementPlacement.INSIDE);"
                create = CREATE % (width, height, body)
                save = "var options=new PhotoshopSaveOptions(); options.layers=true;"
                save += "doc.saveAs(new File(%s),options,true); doc.close(SaveOptions.DONOTSAVECHANGES); return 0;" % json.dumps(source_path)
                app.doJavaScript(create.replace("return doc.id;", save))
                result = exportFile(filePath=source_path, exportPath=export_path,
                                    isCompressSoureImageToMinSize=shrink)
                jpg = os.path.join(export_path, name + ".jpg")
                tif = os.path.join(export_path, "TIFF", name + ".tif")
                if isinstance(expected, str):
                    assert not result[0] and result[1].get(expected), (name, result)
                    assert not os.path.exists(jpg) and not os.path.exists(tif), name
                else:
                    assert result[0], (name, result)
                    for path in (jpg, tif):
                        assert os.path.exists(path), path
                        dimensions = app.doJavaScript("(function(){var u=app.preferences.rulerUnits;var d=null;try{"
                            "app.preferences.rulerUnits=Units.PIXELS;d=app.open(new File(%s));"
                            "return '['+d.width.as('px')+','+d.height.as('px')+']';"
                            "}finally{if(d)d.close(SaveOptions.DONOTSAVECHANGES);app.preferences.rulerUnits=u;}}());" % json.dumps(path))
                        assert tuple(json.loads(dimensions)) == expected, (name, path, dimensions)
                print("PASS export:", name)
        finally:
            # Close only test documents, also when an original action fails.
            app.doJavaScript("(function(){for(var i=app.documents.length-1;i>=0;i--)"
                "{var d=app.documents[i];try{if(d.fullName.parent.fsName.indexOf(%s)==0)"
                "d.close(SaveOptions.DONOTSAVECHANGES);}catch(e){}}"
                "for(var j=0;j<app.documents.length;j++){if(app.documents[j].id==%s)app.activeDocument=app.documents[j];}}());"
                % (json.dumps(directory), previous))
    assert int(app.doJavaScript("app.documents.length")) == count
    assert app.doJavaScript("Number(app.preferences.rulerUnits)") == units
    print("8 real JPG/TIFF export checks passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", help="Photoshop year, e.g. 2023, if auto-detection is unavailable")
    parser.add_argument("--exports", action="store_true", help="Also check real JPG/TIFF outputs in a temporary directory")
    arguments = parser.parse_args()
    run(arguments.version)
    if arguments.exports:
        run_exports(arguments.version)
