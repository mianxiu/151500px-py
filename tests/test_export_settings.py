import ast
import json
import os
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest.mock import patch, Mock

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtWidgets import QApplication, QMessageBox, QInputDialog
from PySide6.QtTest import QTest
from Modules.exportSettings import SettingsStore, DEFAULTS, resolve_destinations


class ExportSettingsTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = QApplication.instance() or QApplication([])
        # Load definitions only: the legacy module starts its event loop on import.
        path = Path(__file__).resolve().parents[1] / "Modules" / "openFile.py"
        tree = ast.parse(path.read_text(encoding="utf-8"))
        tree.body = [node for node in tree.body if not
                     (isinstance(node, ast.Expr) and isinstance(node.value, ast.Call)
                      and isinstance(node.value.func, ast.Name) and node.value.func.id == "openFile")
                     and not (isinstance(node, ast.Assign) and any(
                         isinstance(target, ast.Name) and target.id == "app" for target in node.targets))]
        cls.module = types.ModuleType("export_ui_test")
        exec(compile(tree, str(path), "exec"), cls.module.__dict__)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.path = Path(self.temp.name) / "settings.json"
        self.store_patch = patch("Modules.exportSettingsPanel.SettingsStore",
                                 side_effect=lambda: SettingsStore(self.path))
        self.store_patch.start()
        self.window = self.module.MainWindow()
        self.panel = self.window.exportSettings
        self.module.clearExportPathList()
        self.module.NEED_SHARPEN_ITEM_DICT = {}

    def tearDown(self):
        self.window.close()
        self.store_patch.stop()
        self.temp.cleanup()

    def test_named_preset_and_last_adjustment_survive_restart(self):
        self.window.clipWidthText.setText("2400")
        self.window.paddingText.setText("25")
        self.window.isSaveTiff.setChecked(False)
        self.panel.sharpen.setValue(2)
        with patch.object(QInputDialog, "getText", return_value=("商城", True)):
            self.panel.save_preset()
        self.window.clipWidthText.setText("3000")
        self.assertTrue(self.panel.persist())
        reloaded = SettingsStore(self.path)
        self.assertEqual(reloaded.presets["商城"]["size"], 2400)
        self.assertEqual(reloaded.current["size"], 3000)
        self.window.close()
        self.window = self.module.MainWindow()
        self.panel = self.window.exportSettings
        self.assertEqual(self.panel.values()["size"], 3000)
        self.panel.presets.setCurrentIndex(0)
        self.panel.presets.setCurrentIndex(1)
        self.assertEqual(self.panel.values()["size"], 2400)
        self.assertEqual(self.panel.values()["sharpen"], 2)
        with patch.object(QMessageBox, "question", return_value=QMessageBox.Yes):
            self.panel.delete_preset()
        self.assertEqual(SettingsStore(self.path).presets, {})

    def test_invalid_settings_do_not_replace_saved_settings(self):
        self.panel.resize_mode.setCurrentIndex(self.panel.resize_mode.findData("legacy"))
        self.assertTrue(self.panel.persist())
        before = self.path.read_bytes()
        self.window.clipWidthText.setText("")
        self.assertFalse(self.panel.persist())
        self.assertEqual(before, self.path.read_bytes())
        self.window.clipWidthText.setText("1500")
        self.window.isSaveJpg.setChecked(False)
        self.window.isSaveTiff.setChecked(False)
        self.assertFalse(self.panel.persist())
        self.assertEqual(before, self.path.read_bytes())

    def test_automatic_save_restores_processing_and_application_options(self):
        values = dict(DEFAULTS, srgb=False, compress=False, jpg=False,
                      close_document=False, shrink_source=True, permissive=True,
                      traverse=True, open_folder=False, sharpen=3, size=2500,
                      padding=40, destination="custom", folder=self.temp.name)
        self.panel.apply(values)
        self.panel.changed()
        QTest.qWait(550)
        self.assertEqual(SettingsStore(self.path).current, values)
        self.window.close()
        self.window = self.module.MainWindow()
        self.panel = self.window.exportSettings
        self.assertEqual(self.panel.values(), values)
        self.assertFalse(self.window.clipWidthText.isEnabled())

    def test_custom_destination_and_engine_arguments(self):
        root = Path(self.temp.name)
        sources = [str(root / "a.psd"), str(root / "b.psb")]
        self.module.EXPORT_FILE_PATH_LIST = sources
        self.module.EXPORT_DIR_PATH_LIST = [str(root / "source--EXPORT")] * 2
        self.window.listPsdRfresh()
        self.window.clipWidthText.setText("2200")
        self.window.paddingText.setText("30")
        self.panel.sharpen.setValue(2)
        self.module.NEED_SHARPEN_ITEM_DICT[1] = 0
        self.panel.destination.setCurrentIndex(1)
        self.panel.folder.setText(str(root / "output"))
        self.panel.open_folder.setChecked(False)
        calls = []
        engine = types.ModuleType("Modules.convertTo")
        engine.exportFile = lambda **kwargs: (calls.append(kwargs) or
            (True, {"IS_MAIN_SET": True}))
        with patch.dict(sys.modules, {"Modules.convertTo": engine}), patch("Modules.convertTo", engine, create=True):
            self.window.compress()
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0]["cropBaseSize"], 2200)
        self.assertEqual(calls[0]["paddingSize"], 30)
        self.assertEqual(calls[0]["sharpenLevel"], 2)
        self.assertEqual(calls[1]["sharpenLevel"], 0)
        self.assertEqual(Path(calls[0]["exportPath"]), root / "output")
        self.assertTrue((root / "output" / "TIFF").is_dir())
        self.assertTrue(self.window.isEnabled())

    def test_corrupt_file_and_invalid_types_use_defaults(self):
        self.path.write_text("invalid json", encoding="utf-8")
        store = SettingsStore(self.path)
        self.assertEqual(store.current, DEFAULTS)
        self.assertTrue(store.load_error)
        self.path.write_text('{"version":1,"current":{"size":true,"padding":-1},"selected":[]}', encoding="utf-8")
        self.assertEqual(SettingsStore(self.path).current, dict(DEFAULTS, resize_mode="legacy"))

    def test_bridge_settings_persist_and_control_dependencies(self):
        values = dict(DEFAULTS, resize_mode="resize", resize_fit="fill",
                      resize_axis="width_height", dimension=8.0, height=6.0,
                      dimension_unit="inches", resolution=150.0)
        self.panel.apply(values)
        self.assertTrue(self.panel.height.isEnabled())
        self.assertFalse(self.panel.axis.isEnabled())
        self.assertFalse(self.panel.scale.isEnabled())
        self.assertNotIn("jpeg_quality", self.panel.controls)
        self.assertNotIn("dont_enlarge", self.panel.controls)
        self.assertEqual(self.panel.scale.maximum(), 100)
        self.assertNotIn("resample", self.panel.controls)
        self.assertTrue(self.panel.persist())
        self.assertEqual(SettingsStore(self.path).current, values)
        self.panel.resize_mode.setCurrentIndex(self.panel.resize_mode.findData("scale"))
        self.assertTrue(self.panel.scale.isEnabled())
        self.assertFalse(self.panel.dimension.isEnabled())

    def test_redirect_preserves_subfolders_and_rejects_relative_folder(self):
        root = Path(self.temp.name)
        original = [str(root / "export"), str(root / "export" / "child")]
        values = dict(DEFAULTS, destination="custom", folder=str(root / "out"))
        outputs = resolve_destinations(original, values)
        self.assertEqual([Path(path) for path in outputs], [root / "out", root / "out" / "child"])
        with self.assertRaises(ValueError):
            resolve_destinations(original, dict(values, folder="relative"))

    def test_skipped_file_is_reported_and_batch_continues(self):
        root = Path(self.temp.name)
        self.module.EXPORT_FILE_PATH_LIST = [str(root / "small.psd"), str(root / "large.psd")]
        self.module.EXPORT_DIR_PATH_LIST = [str(root / "out")] * 2
        self.window.listPsdRfresh()
        self.panel.open_folder.setChecked(False)
        engine = types.ModuleType("Modules.convertTo")
        engine.exportFile = Mock(side_effect=[
            (False, {"SKIPPED_ENLARGEMENT": True, "MESSAGE": "600×600 → 1500×1500，已跳过"}),
            (True, {"IS_MAIN_SET": True})])
        with patch.dict(sys.modules, {"Modules.convertTo": engine}), patch("Modules.convertTo", engine, create=True), \
                patch.object(QMessageBox, "exec", return_value=0) as notice:
            self.window.compress()
        self.assertEqual(engine.exportFile.call_count, 2)
        self.assertIn("已跳过", self.window.listPsd.item(0).text())
        self.assertIn("600×600", self.window.listPsd.item(0).toolTip())
        self.assertIn("✅", self.window.listPsd.item(1).text())
        notice.assert_called_once()

    def test_compression_default_migrates_once_and_remains_editable(self):
        self.assertTrue(self.window.isCompressBtn.isChecked())
        self.path.write_text(json.dumps({"version": 1, "current": dict(DEFAULTS, compress=False)}), encoding="utf-8")
        store = SettingsStore(self.path)
        self.assertTrue(store.current["compress"])
        store.current["compress"] = False
        store.save()
        self.assertFalse(SettingsStore(self.path).current["compress"])

    def test_boundary_failure_reports_reason_and_continues_batch(self):
        root = Path(self.temp.name)
        self.module.EXPORT_FILE_PATH_LIST = [str(root / "empty.psd"), str(root / "valid.psd")]
        self.module.EXPORT_DIR_PATH_LIST = [str(root / "out")] * 2
        self.window.listPsdRfresh()
        self.panel.open_folder.setChecked(False)
        engine = types.ModuleType("Modules.convertTo")
        engine.exportFile = Mock(side_effect=[
            (False, {"SKIPPED_BOUNDARY": True, "MESSAGE": "MAIN 没有有效可见内容"}),
            (True, {"IS_MAIN_SET": True})])
        with patch.dict(sys.modules, {"Modules.convertTo": engine}), patch("Modules.convertTo", engine, create=True), \
                patch.object(QMessageBox, "exec", return_value=0) as notice:
            self.window.compress()
        self.assertEqual(engine.exportFile.call_count, 2)
        self.assertIn("边界检查失败", self.window.listPsd.item(0).text())
        self.assertIn("可见内容", self.window.listPsd.item(0).toolTip())
        self.assertIn("✅", self.window.listPsd.item(1).text())
        notice.assert_called_once()


if __name__ == "__main__":
    unittest.main()
