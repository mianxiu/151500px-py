from copy import deepcopy
import importlib
import json
import os
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest.mock import Mock, patch

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtWidgets import QApplication, QMessageBox

from Modules import photoshopCom
from Modules.exportSettings import SettingsStore
from Modules.photoshopCom import (
    ALIAS,
    PhotoshopComDefault,
    PhotoshopConnectionError,
    compare_integrity,
    configure_photoshop_api,
    installation_list,
    resolve_target,
    test_connection,
)


class PhotoshopComUnitTests(unittest.TestCase):
    def test_switch_verifies_rolls_back_on_failure_and_restores_original(self):
        old = {"root": False, "CLSID": [False, None], "CurVer": [False, None]}
        first = {
            "id": ALIAS + ".170",
            "version": "24.0.1",
            "clsid": "{00000000-0000-0000-0000-000000000170}",
            "name": "Adobe Photoshop 2023",
            "path": "C:/Adobe/2023/Photoshop.exe",
        }
        second = {
            "id": ALIAS + ".190",
            "version": "26.1.0",
            "clsid": "{00000000-0000-0000-0000-000000000190}",
            "name": "Adobe Photoshop 2025",
            "path": "C:/Adobe/2025/Photoshop.exe",
        }
        current = deepcopy(old)
        fail_default = False

        def write(value):
            current.clear()
            current.update(deepcopy(value))

        def read_value(hive, path):
            key = path.rsplit("\\", 1)[-1]
            default = first["id"] if key == "CurVer" else first["clsid"]
            return True, current[key][1] or default

        def resolve_iid(name):
            self.assertEqual(name, ALIAS)
            return first["clsid"] if fail_default else read_value(None, "CLSID")[1]

        def executable():
            cur = read_value(None, "CurVer")[1]
            return Path(next(item["path"] for item in (first, second) if item["id"] == cur))

        fake_winreg = types.ModuleType("winreg")
        fake_winreg.HKEY_CLASSES_ROOT = 1
        fake_pywintypes = types.ModuleType("pywintypes")
        fake_pywintypes.IID = resolve_iid

        mod = "Modules.photoshopCom."
        with tempfile.TemporaryDirectory() as folder, \
                patch.dict("sys.modules", winreg=fake_winreg, pywintypes=fake_pywintypes), \
                patch(mod + "versions", return_value=[second, first]), \
                patch(mod + "installed_paths", return_value=[]), \
                patch(mod + "registered_executable", side_effect=executable), \
                patch(mod + "registry_value", side_effect=read_value), \
                patch(mod + "user_state", side_effect=lambda: deepcopy(current)), \
                patch(mod + "write_user_state", side_effect=write) as writer:
            manager = PhotoshopComDefault(Path(folder))
            with self.assertRaisesRegex(RuntimeError, "不可用|未注册"):
                manager.switch(ALIAS + ".999")
            writer.assert_not_called()

            switched = manager.switch(second["id"])
            self.assertEqual(switched["default"]["id"], second["id"])
            self.assertTrue(switched["can_restore"])
            saved = json.loads(manager.backup.read_text(encoding="utf-8"))
            self.assertEqual(saved["original"], old)
            self.assertFalse(saved["pending"])

            changed = deepcopy(current)
            fail_default = True
            with self.assertRaisesRegex(RuntimeError, "已恢复切换前"):
                manager.switch(second["id"])
            self.assertEqual(current, changed)

            restored = manager.restore()
            self.assertEqual(restored["default"]["id"], first["id"])
            self.assertFalse(restored["can_restore"])
            self.assertEqual(current, old)
            self.assertFalse(manager.backup.exists())

    def test_installation_list_includes_unregistered_and_deduplicates_by_path(self):
        with tempfile.TemporaryDirectory() as folder:
            paths = [Path(folder) / year / "Photoshop.exe" for year in ("2024", "2025")]
            for path in paths:
                path.parent.mkdir()
                path.touch()
            registered = {
                "id": ALIAS + ".180",
                "clsid": "{00000000-0000-0000-0000-000000000180}",
                "name": "2024",
                "version": "25.5.1",
                "path": str(paths[0].resolve()),
            }
            with patch("Modules.photoshopCom.installed_paths", return_value=paths), \
                    patch("Modules.photoshopCom.exe_version", return_value="26.0.0"):
                items = installation_list([registered], paths[0])
            self.assertEqual([item["id"] for item in items], [None, registered["id"]])

    def test_resolve_target_prefers_running_instance_over_mismatched_default(self):
        default_item = {
            "id": ALIAS + ".170",
            "version": "24.0.1",
            "name": "Adobe Photoshop 2023",
            "path": r"C:\Adobe\2023\Photoshop.exe",
        }
        running_item = {
            "pid": 1234,
            "id": ALIAS + ".190",
            "version": "26.1.0",
            "name": "Adobe Photoshop 2025",
            "path": r"C:\Adobe\2025\Photoshop.exe",
            "integrity": {"pid": 1234, "rid": 0x2000, "level": "medium"},
            "integrity_mismatch": False,
            "integrity_message": "",
        }
        manager = Mock()
        manager.status.return_value = {
            "versions": [running_item, default_item],
            "default": default_item,
            "can_restore": False,
            "pending_recovery": False,
        }
        with patch("Modules.photoshopCom.running_photoshop_instances", return_value=[running_item]):
            target = resolve_target(manager=manager, prefer_running=True)
        self.assertEqual(target["prog_id"], ALIAS + ".190")
        self.assertEqual(target["suffix"], "190")
        self.assertTrue(target["differs_from_default"])
        self.assertEqual(target["source"], "running")

        with patch("Modules.photoshopCom.running_photoshop_instances", return_value=[]):
            fallback = resolve_target(manager=manager, prefer_running=True)
        self.assertEqual(fallback["prog_id"], ALIAS + ".170")
        self.assertEqual(fallback["source"], "default")
        self.assertFalse(fallback["running"])

    def test_integrity_mismatch_raises_clear_connection_error(self):
        self.assertTrue(
            compare_integrity({"rid": 0x2000, "level": "medium"}, {"rid": None, "level": "access-denied"})["mismatch"]
        )
        self.assertTrue(
            compare_integrity({"rid": 0x3000, "level": "high"}, {"rid": 0x2000, "level": "medium"})["mismatch"]
        )
        self.assertFalse(
            compare_integrity({"rid": 0x2000, "level": "medium"}, {"rid": 0x2000, "level": "medium"})["mismatch"]
        )

        running_elevated = {
            "pid": 4321,
            "id": ALIAS + ".170",
            "version": "24.0.1",
            "name": "Adobe Photoshop 2023",
            "path": r"C:\Adobe\2023\Photoshop.exe",
            "integrity": {"pid": 4321, "rid": 0x3000, "level": "high"},
            "integrity_mismatch": True,
            "integrity_message": "Photoshop 正在以管理员权限运行",
        }
        manager = Mock()
        manager.status.return_value = {"versions": [running_elevated], "default": running_elevated}
        with patch("Modules.photoshopCom.running_photoshop_instances", return_value=[running_elevated]):
            with self.assertRaisesRegex(PhotoshopConnectionError, "管理员"):
                resolve_target(manager=manager, prefer_running=True)

    def test_configure_photoshop_api_supports_future_numeric_prog_ids(self):
        from photoshop.api import constants
        previous_env = os.environ.get("PS_VERSION")
        previous_map = dict(constants.PHOTOSHOP_VERSION_MAPPINGS)
        try:
            suffix = configure_photoshop_api("Photoshop.Application.200")
            self.assertEqual(suffix, "200")
            self.assertEqual(constants.PHOTOSHOP_VERSION_MAPPINGS["200"], "200")
            self.assertEqual(os.environ["PS_VERSION"], "200")
        finally:
            constants.PHOTOSHOP_VERSION_MAPPINGS.clear()
            constants.PHOTOSHOP_VERSION_MAPPINGS.update(previous_map)
            if previous_env is None:
                os.environ.pop("PS_VERSION", None)
            else:
                os.environ["PS_VERSION"] = previous_env

    def test_ps_action_script_is_lazy_on_import_and_tracks_bound_app(self):
        sys.modules.pop("Modules.psActionScript", None)
        with patch("photoshop.api.Application", side_effect=AssertionError("should not connect on import")):
            module = importlib.import_module("Modules.psActionScript")
        fake_app = Mock()
        fake_app.displayDialogs = types.SimpleNamespace(DisplayNoDialogs=2)
        module.set_app(fake_app)
        module.toSmartObject()
        fake_app.doJavaScript.assert_called_once()
        module.reset_app()
        self.assertIsNone(module._app)

    def test_connection_diagnostic_does_not_launch_when_photoshop_not_running(self):
        default_item = {
            "id": ALIAS + ".180",
            "version": "25.5.0",
            "name": "Adobe Photoshop 2024",
            "path": r"C:\Adobe\2024\Photoshop.exe",
        }
        manager = Mock()
        manager.status.return_value = {"versions": [default_item], "default": default_item}
        with patch("Modules.photoshopCom.running_photoshop_instances", return_value=[]):
            report = test_connection(manager=manager)
        self.assertTrue(report["ok"])
        self.assertFalse(report["connected"])
        self.assertIn("未运行", report["message"])
        self.assertIn("Photoshop.Application.180", report["message"])


class PhotoshopComUiTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = QApplication.instance() or QApplication([])
        import ast
        path = Path(__file__).resolve().parents[1] / "Modules" / "openFile.py"
        tree = ast.parse(path.read_text(encoding="utf-8"))
        tree.body = [
            node
            for node in tree.body
            if not (
                isinstance(node, ast.Expr)
                and isinstance(node.value, ast.Call)
                and isinstance(node.value.func, ast.Name)
                and node.value.func.id == "openFile"
            )
            and not (
                isinstance(node, ast.Assign)
                and any(isinstance(target, ast.Name) and target.id == "app" for target in node.targets)
            )
        ]
        cls.module = types.ModuleType("export_com_ui_test")
        exec(compile(tree, str(path), "exec"), cls.module.__dict__)

    def test_panel_displays_switches_and_restores_com_versions(self):
        v1 = {
            "id": ALIAS + ".170",
            "clsid": "{00000000-0000-0000-0000-000000000170}",
            "name": "Adobe Photoshop 2023",
            "path": r"C:\Adobe\2023\Photoshop.exe",
            "version": "24.0.1",
        }
        v2 = {
            "id": ALIAS + ".190",
            "clsid": "{00000000-0000-0000-0000-000000000190}",
            "name": "Adobe Photoshop 2025",
            "path": r"C:\Adobe\2025\Photoshop.exe",
            "version": "26.1.0",
        }
        unregistered = {
            "id": None,
            "clsid": None,
            "name": "Adobe Photoshop Beta",
            "path": r"C:\Adobe\Beta\Photoshop.exe",
            "version": "26.5.0",
        }
        state = {"default": v1, "can_restore": False}

        fake_manager = Mock()
        fake_manager.status.side_effect = lambda: {
            "versions": [unregistered, v2, v1],
            "default": state["default"],
            "can_restore": state["can_restore"],
            "pending_recovery": False,
        }

        def do_switch(choice):
            state["default"] = v2 if choice == v2["id"] else v1
            state["can_restore"] = True
            return {**fake_manager.status(), "message": "已切换"}

        def do_restore():
            state["default"] = v1
            state["can_restore"] = False
            return {**fake_manager.status(), "message": "已恢复"}

        fake_manager.switch.side_effect = do_switch
        fake_manager.restore.side_effect = do_restore

        with tempfile.TemporaryDirectory() as folder, \
                patch("Modules.exportSettingsPanel.SettingsStore", side_effect=lambda: SettingsStore(Path(folder) / "s.json")), \
                patch("Modules.exportSettingsPanel.PhotoshopComDefault", return_value=fake_manager), \
                patch("Modules.exportSettingsPanel.running_photoshop_instances", return_value=[]), \
                patch("Modules.photoshopCom.running_photoshop_instances", return_value=[]):
            window = self.module.MainWindow()
            try:
                panel = window.exportSettings
                self.assertIn("2023", panel.ps_default_label.text())
                self.assertEqual(panel.ps_versions.count(), 3)
                self.assertFalse(panel.ps_restore_btn.isEnabled())

                # Selecting unregistered version disables the switch button.
                panel.ps_versions.setCurrentIndex(0)
                self.assertFalse(panel.ps_switch_btn.isEnabled())

                # Selecting v2 enables switch and updates default + restore button.
                idx_v2 = panel.ps_versions.findData(v2["id"])
                panel.ps_versions.setCurrentIndex(idx_v2)
                self.assertTrue(panel.ps_switch_btn.isEnabled())
                panel.switch_photoshop_default()
                fake_manager.switch.assert_called_once_with(v2["id"])
                self.assertIn("2025", panel.ps_default_label.text())
                self.assertTrue(panel.ps_restore_btn.isEnabled())

                panel.restore_photoshop_default()
                fake_manager.restore.assert_called_once()
                self.assertIn("2023", panel.ps_default_label.text())
                self.assertFalse(panel.ps_restore_btn.isEnabled())

                with patch.object(QMessageBox, "information") as info_box, \
                        patch.object(QMessageBox, "warning") as warn_box:
                    report = panel.test_photoshop_connection(show_dialog=True)
                self.assertTrue(report["ok"])
                info_box.assert_called_once()
                warn_box.assert_not_called()
            finally:
                window.close()

    def test_preflight_failure_stops_batch_before_creating_output_folders(self):
        with tempfile.TemporaryDirectory() as folder, \
                patch("Modules.exportSettingsPanel.SettingsStore", side_effect=lambda: SettingsStore(Path(folder) / "s.json")), \
                patch("Modules.exportSettingsPanel.running_photoshop_instances", return_value=[]):
            window = self.module.MainWindow()
            try:
                root = Path(folder)
                self.module.EXPORT_FILE_PATH_LIST = [str(root / "a.psd")]
                self.module.EXPORT_DIR_PATH_LIST = [str(root / "out")]
                window.listPsdRfresh()
                engine = types.ModuleType("Modules.convertTo")
                engine.preflight_photoshop = Mock(side_effect=PhotoshopConnectionError("权限不匹配"))
                engine.exportFile = Mock()
                with patch.dict(sys.modules, {"Modules.convertTo": engine}), \
                        patch("Modules.convertTo", engine, create=True), \
                        patch.object(QMessageBox, "warning") as warn:
                    window.compress()
                engine.exportFile.assert_not_called()
                self.assertFalse((root / "out").exists())
                warn.assert_called_once()
                self.assertIn("权限不匹配", warn.call_args.args[2])
            finally:
                window.close()


if __name__ == "__main__":
    unittest.main()
