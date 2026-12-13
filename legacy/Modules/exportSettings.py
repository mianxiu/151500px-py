"""Validated, atomic storage for export preferences (independent of Photoshop)."""
import json
import os
import tempfile
import math
from pathlib import Path


DEFAULTS = {
    "srgb": True, "compress": True, "jpg": True, "tiff": True,
    "size": 1500, "padding": 10, "close_document": True,
    "shrink_source": False, "permissive": False, "traverse": False,
    "destination": "source", "folder": "", "open_folder": True,
    "sharpen": 0,
    "jpeg_quality": 12, "resize_mode": "legacy", "scale_percent": 100.0,
    "resize_fit": "fit", "resize_axis": "long_edge",
    "dimension": 1920.0, "height": 1920.0, "dimension_unit": "pixels",
    "resolution": 300.0, "resolution_unit": "ppi", "dont_enlarge": True,
    "resample": "bicubic_sharper",
}


def normalize(values):
    result = dict(DEFAULTS)
    if not isinstance(values, dict):
        return result
    for key, default in DEFAULTS.items():
        value = values.get(key, default)
        if type(value) is type(default):
            result[key] = value
        elif isinstance(default, float) and type(value) is int:
            result[key] = float(value)
    for key, low, high in (("size", 1500, 10000), ("padding", 0, 200), ("sharpen", 0, 3),
                           ("jpeg_quality", 0, 12), ("scale_percent", 0.01, 1000),
                           ("dimension", 0.01, 300000), ("height", 0.01, 300000),
                           ("resolution", 1, 12000)):
        if not math.isfinite(result[key]) or not low <= result[key] <= high:
            result[key] = DEFAULTS[key]
    choices = {"resize_mode": ("legacy", "scale", "resize"),
               "resize_fit": ("fit", "fill"),
               "resize_axis": ("long_edge", "short_edge", "width_height"),
               "dimension_unit": ("pixels", "inches", "cm"),
               "resolution_unit": ("ppi", "ppcm"),
               "resample": ("automatic", "bicubic", "bicubic_sharper", "bilinear", "nearest")}
    for key, options in choices.items():
        if result[key] not in options:
            result[key] = DEFAULTS[key]
    if result["resize_fit"] == "fill":
        result["resize_axis"] = "width_height"
    if result["destination"] not in ("source", "custom"):
        result["destination"] = "source"
    if not result["jpg"] and not result["tiff"]:
        result["jpg"] = True
    # These are application rules, including when loading older presets.
    result["jpeg_quality"] = 12
    result["dont_enlarge"] = True
    return result


class SettingsStore:
    def __init__(self, path=None):
        base = Path(os.environ.get("APPDATA", str(Path.home())))
        self.path = Path(path) if path else base / "151500px-export" / "settings.json"
        self.current = dict(DEFAULTS)
        self.presets = {}
        self.selected = ""
        self.load_error = ""
        try:
            data = json.loads(self.path.read_text(encoding="utf-8"))
            if not isinstance(data, dict) or data.get("version") != 1:
                raise ValueError("不支持的设置文件格式")
            self.current = self.migrate(data.get("current"))
            # Apply the revised compression default once to earlier installations.
            if data.get("defaults_revision") != 1:
                self.current["compress"] = True
            presets = data.get("presets", {})
            if isinstance(presets, dict):
                self.presets = {name: self.migrate(value) for name, value in presets.items()
                                if isinstance(name, str) and name.strip() and isinstance(value, dict)}
            selected = data.get("selected", "")
            self.selected = selected if isinstance(selected, str) and selected in self.presets else ""
        except FileNotFoundError:
            pass
        except (OSError, ValueError) as error:
            self.load_error = str(error)

    @staticmethod
    def migrate(values):
        result = normalize(values)
        # Old presets retain their original square-crop export behavior.
        if isinstance(values, dict) and "resize_mode" not in values:
            result["resize_mode"] = "legacy"
        return result

    def save(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        data = {"version": 1, "current": normalize(self.current),
                "presets": self.presets, "selected": self.selected, "defaults_revision": 1}
        handle, temporary = tempfile.mkstemp(prefix="settings-", suffix=".tmp", dir=self.path.parent)
        try:
            with os.fdopen(handle, "w", encoding="utf-8") as output:
                json.dump(data, output, ensure_ascii=False, indent=2)
            os.replace(temporary, self.path)
        finally:
            if os.path.exists(temporary):
                os.unlink(temporary)


def resolve_destinations(original, values):
    """Keep existing folder layout when redirecting an export to a specific folder."""
    if values["destination"] == "source":
        return list(original)
    folder = values["folder"].strip()
    if not folder or not os.path.isabs(folder):
        raise ValueError("请选择一个有效的绝对路径作为输出文件夹。")
    if os.path.exists(folder) and not os.path.isdir(folder):
        raise ValueError("输出位置必须是文件夹。")
    if not original:
        return []
    paths = [os.path.abspath(path) for path in original]
    try:
        base = os.path.commonpath(paths)
        return [os.path.join(folder, os.path.relpath(path, base)) for path in paths]
    except ValueError:
        # Different drives have no common root; retain the drive in the layout.
        return [os.path.join(folder, os.path.splitdrive(path)[0].rstrip(":"),
                             os.path.splitdrive(path)[1].lstrip("\\/")) for path in paths]
