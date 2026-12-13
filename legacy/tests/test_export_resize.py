import importlib
import json
import sys
import types
import unittest
from unittest.mock import patch, Mock

from Modules.exportSettings import DEFAULTS
from Modules.exportResize import resize_plan, EnlargeRequired


class ResizeTests(unittest.TestCase):
    def plan(self, source_width, source_height, **settings):
        return resize_plan(source_width, source_height, 72, dict(DEFAULTS, resize_mode="resize", **settings))

    def test_percentage_preserves_original_resolution(self):
        plan = resize_plan(4000, 2000, 72, dict(DEFAULTS, resize_mode="scale", scale_percent=50.0))
        self.assertEqual((plan["width"], plan["height"], plan["resolution"]), (2000, 1000, 72))
        self.assertIsNone(plan["crop"])

    def test_long_and_short_edge_landscape_and_portrait(self):
        for source, axis, expected in [((4000, 2000), "long_edge", (1920, 960)),
                                       ((2000, 4000), "long_edge", (960, 1920)),
                                       ((4000, 2000), "short_edge", (3840, 1920)),
                                       ((2000, 4000), "short_edge", (1920, 3840))]:
            with self.subTest(source=source, axis=axis):
                plan = self.plan(*source, resize_axis=axis)
                self.assertEqual((plan["width"], plan["height"]), expected)

    def test_fit_width_height_retains_entire_image(self):
        plan = self.plan(4000, 2000, resize_axis="width_height", dimension=1000.0, height=1000.0)
        self.assertEqual((plan["width"], plan["height"]), (1000, 500))
        self.assertIsNone(plan["crop"])

    def test_fill_crops_center_and_matches_rectangle(self):
        plan = self.plan(4000, 2000, resize_fit="fill", dimension=1000.0, height=1000.0)
        self.assertEqual(plan["crop"], [1000, 0, 3000, 2000])
        self.assertEqual((plan["width"], plan["height"]), (1000, 1000))

    def test_enlargement_is_skipped_even_for_old_presets(self):
        for options in ({}, {"dont_enlarge": False},
                        {"resize_fit": "fill", "dimension": 1000.0, "height": 1000.0}):
            with self.subTest(options=options), self.assertRaises(EnlargeRequired):
                self.plan(800, 400, **options)
        with self.assertRaises(EnlargeRequired):
            resize_plan(800, 400, 72, dict(DEFAULTS, resize_mode="scale", scale_percent=101.0))
        plan = self.plan(800, 400, dimension=800.0)
        self.assertEqual((plan["width"], plan["height"]), (800, 400))

    def test_physical_units_use_requested_resolution(self):
        plan = self.plan(4000, 2000, dimension=10.0, dimension_unit="inches", resolution=300.0)
        self.assertEqual(plan["width"], 3000)
        plan = self.plan(4000, 2000, dimension=25.4, dimension_unit="cm", resolution=300.0)
        self.assertEqual(plan["width"], 3000)
        plan = self.plan(4000, 2000, dimension=10.0, dimension_unit="cm", resolution=100.0, resolution_unit="ppcm")
        self.assertEqual(plan["width"], 1000)
        self.assertEqual(plan["resolution"], 254)

    def test_all_resample_methods_and_limits(self):
        for name, method in (("automatic", 8), ("bicubic", 4), ("bicubic_sharper", 5),
                             ("bilinear", 3), ("nearest", 2)):
            self.assertEqual(self.plan(4000, 2000, resample=name)["resample"], method)
        with self.assertRaises(ValueError):
            resize_plan(100000, 100000, 72, dict(DEFAULTS, resize_mode="scale", scale_percent=1000.0))

    def test_engine_applies_resize_and_jpeg_quality(self):
        class Layers(list):
            @property
            def length(self):
                return len(self)

        main = types.SimpleNamespace(name="MAIN", bounds=[100, 100, 3900, 1900], kind=17)
        doc = Mock(width=4000, height=2000, resolution=72, name="sample.psd",
                   layers=Layers([main]), activeLayer=main)
        doc.name = "sample.psd"
        doc.layerSets.getByName.side_effect = lambda name: main if name == "MAIN" else (_ for _ in ()).throw(KeyError(name))
        doc.artLayers.getByName.side_effect = KeyError
        app = types.SimpleNamespace(activeDocument=doc, preferences=types.SimpleNamespace(rulerUnits=1),
                                    displayDialogs=types.SimpleNamespace(DisplayNoDialogs=0))
        app.doJavaScript = Mock(side_effect=lambda script: json.dumps(main.bounds + [doc.width, doc.height, 0]))
        context = Mock()
        context.__enter__ = Mock(return_value=types.SimpleNamespace(
            active_document=doc, app=app, Units=types.SimpleNamespace(Pixels=1), echo=Mock(),
            TiffSaveOptions=lambda: types.SimpleNamespace(),
            JPEGSaveOptions=lambda **kwargs: types.SimpleNamespace(**kwargs)))
        context.__exit__ = Mock(return_value=False)
        photoshop = types.ModuleType("photoshop")
        photoshop.Session = Mock(return_value=context)
        actions = types.ModuleType("psActionScript")
        actions.__getattr__ = lambda name: Mock()
        with patch.dict(sys.modules, {"photoshop": photoshop, "psActionScript": actions}):
            sys.modules.pop("Modules.convertTo", None)
            engine = importlib.import_module("Modules.convertTo")
            result = engine.exportFile(filePath="sample.psd", exportPath="out", isCompress=False,
                                       isCloseFile=False, exportSettings=dict(DEFAULTS, resize_mode="scale", scale_percent=50.0, jpeg_quality=8))
            self.assertTrue(result[0])
            doc.resizeImage.assert_called_once_with(2000, 1000, 72, 5)
            doc.crop.assert_not_called()
            self.assertEqual(doc.saveAs.call_args_list[1].args[1].quality, 12)
            self.assertTrue(doc.saveAs.call_args_list[0].args[1].layers)
            original_history = doc.activeHistoryState
            for options, bounds in [({"resize_mode": "scale", "scale_percent": 200.0}, [100, 100, 3900, 1900]),
                                    ({"resize_mode": "legacy"}, [100, 100, 600, 600]),
                                    ({"resize_mode": "legacy"}, [0, 0, 600, 600])]:
                with self.subTest(options=options, bounds=bounds):
                    doc.reset_mock()
                    doc.width, doc.height = 600, 600
                    main.bounds = bounds
                    app.displayDialogs = types.SimpleNamespace(DisplayNoDialogs=0)
                    app.preferences.rulerUnits = 9
                    result = engine.exportFile(filePath="sample.psd", exportPath="out", isCompress=False,
                                               isCloseFile=False, exportSettings=dict(DEFAULTS, **options))
                    self.assertFalse(result[0])
                    self.assertTrue(result[1]["SKIPPED_ENLARGEMENT"])
                    self.assertIn("已跳过", result[1]["MESSAGE"])
                    doc.resizeImage.assert_not_called()
                    doc.crop.assert_not_called()
                    doc.saveAs.assert_not_called()
                    self.assertIs(doc.activeHistoryState, original_history)
                    self.assertEqual(app.preferences.rulerUnits, 9)
            for width, height, bounds, output, cropped in [
                    (4000, 2000, [0, 0, 4000, 2000], (3000, 1500), False),
                    (2000, 4000, [0, 0, 2000, 4000], (1500, 3000), False),
                    (2000, 2001, [0, 0, 2000, 2001], (1500, 1500.75), False),
                    (4000, 2000, [0, 100, 3000, 1900], (1500, 1500), True),
                    (4000, 2000, [0, 0, 3000, 1900], (1500, 1500), True),
                    (4000, 2000, [0, 100, 4000, 1900], (1500, 1500), True),
                    (2000, 4000, [100, 100, 1900, 3500], (1500, 1500), True)]:
                with self.subTest(width=width, height=height, bounds=bounds):
                    doc.reset_mock()
                    doc.width, doc.height = width, height
                    main.bounds = bounds
                    app.displayDialogs = types.SimpleNamespace(DisplayNoDialogs=0)
                    result = engine.exportFile(filePath="sample.psd", exportPath="out", isCompress=False,
                                               isCloseFile=False, exportSettings=dict(DEFAULTS, resize_mode="legacy"))
                    self.assertTrue(result[0], result)
                    doc.resizeImage.assert_called_once_with(*output, 72)
                    self.assertEqual(doc.crop.called, cropped)
            doc.reset_mock()
            app.doJavaScript.side_effect = RuntimeError("alpha unavailable")
            result = engine.exportFile(isCompress=False, isCloseFile=False)
            self.assertFalse(result[0])
            self.assertTrue(result[1]["SKIPPED_BOUNDARY"])
            doc.saveAs.assert_not_called()
            doc.crop.assert_not_called()
            self.assertIs(doc.activeHistoryState, original_history)
        sys.modules.pop("Modules.convertTo", None)


if __name__ == "__main__":
    unittest.main()
