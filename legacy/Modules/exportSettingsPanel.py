"""Bridge-style export settings, reusable named presets, and Photoshop COM selector."""
import sys
from PySide6.QtCore import QTimer
from PySide6.QtWidgets import (QWidget, QVBoxLayout, QHBoxLayout, QGroupBox,
                              QFormLayout, QLabel, QComboBox, QPushButton,
                              QLineEdit, QCheckBox, QSpinBox, QFileDialog,
                              QInputDialog, QMessageBox, QDoubleSpinBox)

from Modules.exportSettings import DEFAULTS, SettingsStore, normalize
from Modules.photoshopCom import (
    PhotoshopComDefault,
    format_item_label,
    running_photoshop_instances,
    test_connection,
)


def _reset_action_script_cache():
    for name in ("psActionScript", "Modules.psActionScript"):
        module = sys.modules.get(name)
        reset = getattr(module, "reset_app", None)
        if callable(reset):
            reset()


class ExportSettingsPanel(QWidget):
    def __init__(self, window, store=None, com_manager=None):
        super().__init__(window)
        self.store = store or SettingsStore()
        self.com_manager = com_manager or PhotoshopComDefault()
        self.loading = True
        self.controls = {
            "srgb": window.isSRGB, "compress": window.isCompressBtn,
            "jpg": window.isSaveJpg, "tiff": window.isSaveTiff,
            "size": window.clipWidthText, "padding": window.paddingText,
            "close_document": window.isCloseFileBtn,
            "shrink_source": window.isCompressSourceToMini,
            "permissive": window.isAnyoneFirstSets, "traverse": window.isTraverseBtn,
        }
        self.destination = QComboBox()
        self.destination.addItem("源文件旁的导出文件夹", "source")
        self.destination.addItem("指定文件夹", "custom")
        self.folder = QLineEdit()
        self.folder.setPlaceholderText("选择输出文件夹")
        self.browse = QPushButton("浏览…")
        self.browse.clicked.connect(self.choose_folder)
        self.open_folder = QCheckBox("导出后打开文件夹")
        self.sharpen = QSpinBox()
        self.sharpen.setRange(0, 3)
        self.sharpen.setSpecialValueText("不锐化")
        self.sharpen.setToolTip("作为批次默认值；文件列表右键仍可单独调整。")
        self.controls.update({"folder": self.folder, "open_folder": self.open_folder,
                              "sharpen": self.sharpen})
        def combo(key, items):
            widget = QComboBox()
            for label, value in items:
                widget.addItem(label, value)
            self.controls[key] = widget
            return widget

        def number(key, low, high, suffix=""):
            widget = QDoubleSpinBox()
            widget.setRange(low, high)
            widget.setDecimals(2)
            widget.setSuffix(suffix)
            self.controls[key] = widget
            return widget

        self.resize_mode = combo("resize_mode", [("百分比缩放（Scale Image）", "scale"),
                                                 ("指定尺寸（Resize To Fit）", "resize"),
                                                 ("原有主体裁剪（兼容模式）", "legacy")])
        self.scale = number("scale_percent", 0.01, 100, " %")
        self.fit = combo("resize_fit", [("适合（Fit）", "fit"), ("填充并裁剪（Fill）", "fill")])
        self.axis = combo("resize_axis", [("长边", "long_edge"), ("短边", "short_edge"), ("宽度 / 高度", "width_height")])
        self.dimension = number("dimension", 0.01, 300000)
        self.height = number("height", 0.01, 300000)
        self.dimension_unit = combo("dimension_unit", [("像素", "pixels"), ("英寸", "inches"), ("厘米", "cm")])
        self.resolution = number("resolution", 1, 12000)
        self.resolution_unit = combo("resolution_unit", [("像素 / 英寸", "ppi"), ("像素 / 厘米", "ppcm")])

        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        preset_row = QHBoxLayout()
        preset_row.addWidget(QLabel("导出预设"))
        self.presets = QComboBox()
        preset_row.addWidget(self.presets, 1)
        save = QPushButton("保存预设…")
        save.clicked.connect(self.save_preset)
        self.delete = QPushButton("删除")
        self.delete.clicked.connect(self.delete_preset)
        reset = QPushButton("恢复默认")
        reset.clicked.connect(lambda: self.apply_defaults())
        for button in (save, self.delete, reset):
            preset_row.addWidget(button)
        layout.addLayout(preset_row)

        ps_com = QGroupBox("Photoshop 版本（COM）")
        ps_com_form = QFormLayout(ps_com)
        self.ps_default_label = QLabel("读取中…")
        self.ps_default_label.setWordWrap(True)
        self.ps_running_label = QLabel("检测中…")
        self.ps_running_label.setWordWrap(True)
        self.ps_versions = QComboBox()
        self.ps_versions.currentIndexChanged.connect(self._update_ps_com_buttons)
        self.ps_refresh_btn = QPushButton("刷新")
        self.ps_refresh_btn.clicked.connect(self.refresh_photoshop_com)
        self.ps_switch_btn = QPushButton("设为默认")
        self.ps_switch_btn.clicked.connect(self.switch_photoshop_default)
        self.ps_restore_btn = QPushButton("恢复原设置")
        self.ps_restore_btn.clicked.connect(self.restore_photoshop_default)
        self.ps_test_btn = QPushButton("测试连接")
        self.ps_test_btn.setToolTip("只读检测当前 Photoshop COM 连通性与权限状态，不会关闭或重启 Photoshop。")
        self.ps_test_btn.clicked.connect(lambda: self.test_photoshop_connection(show_dialog=True))
        ps_btn_row = QHBoxLayout()
        for button in (self.ps_refresh_btn, self.ps_switch_btn, self.ps_restore_btn, self.ps_test_btn):
            ps_btn_row.addWidget(button)
        self.ps_com_tip = QLabel("免管理员权限切换当前用户默认 COM；导出时优先连接唯一运行中的 Photoshop。")
        self.ps_com_tip.setWordWrap(True)
        ps_com_form.addRow("当前默认", self.ps_default_label)
        ps_com_form.addRow("运行状态", self.ps_running_label)
        ps_com_form.addRow("可用版本", self.ps_versions)
        ps_com_form.addRow(ps_btn_row)
        ps_com_form.addRow(self.ps_com_tip)
        layout.addWidget(ps_com)

        saving = QGroupBox("保存位置")
        saving_form = QFormLayout(saving)
        saving_form.addRow("导出到", self.destination)
        folder_row = QHBoxLayout()
        folder_row.addWidget(self.folder, 1)
        folder_row.addWidget(self.browse)
        saving_form.addRow("文件夹", folder_row)
        location_tip = QLabel("源位置使用原有 --EXPORT 目录；指定位置保留批次目录层级。\n同名输出沿用现有保存行为。")
        location_tip.setWordWrap(True)
        saving_form.addRow(location_tip)
        saving_form.addRow(self.open_folder)
        layout.addWidget(saving)

        formats = QGroupBox("图像格式")
        format_form = QFormLayout(formats)
        format_row = QHBoxLayout()
        format_row.addWidget(window.isSaveJpg)
        format_row.addWidget(window.isSaveTiff)
        format_row.addStretch()
        format_form.addRow("导出格式", format_row)
        format_tip = QLabel("JPEG 固定最高质量；TIFF 保留图层，保存到 TIFF 子目录。")
        format_tip.setWordWrap(True)
        format_form.addRow(format_tip)
        format_form.addRow(window.isSRGB)
        layout.addWidget(formats)

        size = QGroupBox("图像大小")
        size_form = QFormLayout(size)
        size_form.addRow("调整方式", self.resize_mode)
        size_form.addRow("缩放比例", self.scale)
        fit_row = QHBoxLayout()
        fit_row.addWidget(self.fit)
        fit_row.addWidget(self.axis)
        size_form.addRow("尺寸方式", fit_row)
        dimension_row = QHBoxLayout()
        dimension_row.addWidget(self.dimension)
        dimension_row.addWidget(self.dimension_unit)
        size_form.addRow("尺寸 / 宽度", dimension_row)
        size_form.addRow("高度", self.height)
        resolution_row = QHBoxLayout()
        resolution_row.addWidget(self.resolution)
        resolution_row.addWidget(self.resolution_unit)
        size_form.addRow("分辨率", resolution_row)
        self.legacy_size = QWidget()
        legacy_form = QFormLayout(self.legacy_size)
        legacy_form.setContentsMargins(0, 0, 0, 0)
        legacy_form.addRow("原裁剪尺寸（px）", window.clipWidthText)
        legacy_form.addRow("裁剪内边距（px）", window.paddingText)
        size_form.addRow(self.legacy_size)
        size_tip = QLabel("百分比与指定尺寸按处理后的画布缩放；Fill 居中裁剪。\n兼容模式：主体方形裁剪，铺满内容保持原比例。百分比模式保持原分辨率。")
        size_tip.setWordWrap(True)
        size_form.addRow(size_tip)
        skip_tip = QLabel("仅缩小或保持原尺寸；源尺寸不足的文件自动跳过并提示。")
        skip_tip.setWordWrap(True)
        size_form.addRow(skip_tip)
        layout.addWidget(size)

        processing = QGroupBox("处理选项")
        processing_form = QFormLayout(processing)
        processing_form.addRow(window.isCompressBtn)
        processing_form.addRow(window.isCompressSourceToMini)
        processing_form.addRow("默认锐化等级", self.sharpen)
        layout.addWidget(processing)
        self.status = QLabel()
        self.status.setWordWrap(True)
        layout.addWidget(self.status)

        self.timer = QTimer(self)
        self.timer.setSingleShot(True)
        self.timer.setInterval(400)
        self.timer.timeout.connect(self.persist)
        for widget in self.controls.values():
            if isinstance(widget, QCheckBox):
                widget.toggled.connect(self.changed)
            elif isinstance(widget, (QSpinBox, QDoubleSpinBox)):
                widget.valueChanged.connect(self.changed)
            elif isinstance(widget, QComboBox):
                widget.currentIndexChanged.connect(self.changed)
            else:
                widget.textChanged.connect(self.changed)
        self.destination.currentIndexChanged.connect(self.changed)
        self.presets.currentIndexChanged.connect(self.select_preset)
        self.refresh_presets(self.store.selected)
        self.apply(self.store.current)
        self.loading = False
        self.status.setText("设置已恢复，调整后自动保存。" if not self.store.load_error
                            else "设置文件无法读取，已使用默认值：" + self.store.load_error)
        self.refresh_photoshop_com()

    def _update_ps_com_buttons(self, *args):
        selected_id = self.ps_versions.currentData()
        self.ps_switch_btn.setEnabled(bool(selected_id))

    def refresh_photoshop_com(self, *, status_message=None):
        try:
            com_status = self.com_manager.status()
            registered = [item for item in com_status["versions"] if item.get("id")]
            running = running_photoshop_instances(registered)
        except Exception as error:
            self.ps_default_label.setText("读取失败")
            self.ps_running_label.setText("无法检测")
            self.ps_versions.blockSignals(True)
            self.ps_versions.clear()
            self.ps_versions.blockSignals(False)
            self.ps_switch_btn.setEnabled(False)
            self.ps_restore_btn.setEnabled(False)
            self.ps_com_tip.setText("读取 Photoshop COM 信息失败：{}".format(error))
            return None

        default_item = com_status.get("default")
        if default_item:
            default_text = format_item_label(default_item)
            if default_item.get("id"):
                default_text += " · " + default_item["id"]
            self.ps_default_label.setText(default_text)
            self.ps_default_label.setToolTip(default_item.get("path", ""))
        else:
            self.ps_default_label.setText("未检测到默认 COM 版本")
            self.ps_default_label.setToolTip("")

        running_paths = {item["path"].casefold() for item in running if item.get("path")}
        default_path = (default_item or {}).get("path", "").casefold()

        if not running:
            self.ps_running_label.setText("未运行（导出时按默认 COM 启动）")
            self.ps_running_label.setToolTip("")
        elif len(running) == 1:
            inst = running[0]
            label = format_item_label(inst)
            if inst["integrity_mismatch"]:
                self.ps_running_label.setText("⚠️ " + inst["integrity_message"])
            elif not inst.get("id") and (not default_path or inst.get("path", "").casefold() != default_path):
                self.ps_running_label.setText("⚠️ 运行中：{}（未注册 COM）".format(label))
            elif default_path and inst.get("path", "").casefold() != default_path:
                self.ps_running_label.setText("运行中：{}（与默认不同，导出优先连接此实例）".format(label))
            else:
                self.ps_running_label.setText("运行中：{}（已就绪）".format(label))
            self.ps_running_label.setToolTip(inst.get("path", ""))
        else:
            names = "、".join(format_item_label(inst) for inst in running)
            self.ps_running_label.setText("⚠️ 同时运行多个实例：{}".format(names))
            self.ps_running_label.setToolTip("\n".join(inst.get("path", "") for inst in running if inst.get("path")))

        previous_choice = self.ps_versions.currentData()
        self.ps_versions.blockSignals(True)
        self.ps_versions.clear()
        for item in com_status["versions"]:
            tags = []
            if default_path and item.get("path", "").casefold() == default_path:
                tags.append("默认")
            if item.get("path", "").casefold() in running_paths:
                tags.append("运行中")
            if not item.get("id"):
                tags.append("未注册 COM")
            suffix = " [{}]".format(" / ".join(tags)) if tags else ""
            prog = " ({})".format(item["id"]) if item.get("id") else ""
            self.ps_versions.addItem(format_item_label(item) + prog + suffix, item.get("id"))
            idx = self.ps_versions.count() - 1
            self.ps_versions.setItemData(idx, item.get("path", ""), 3)  # Qt.ToolTipRole = 3
        target_id = previous_choice or (default_item.get("id") if default_item else None)
        if target_id:
            found = self.ps_versions.findData(target_id)
            if found >= 0:
                self.ps_versions.setCurrentIndex(found)
        self.ps_versions.blockSignals(False)

        self.ps_restore_btn.setEnabled(bool(com_status.get("can_restore")))
        self._update_ps_com_buttons()
        if status_message:
            self.ps_com_tip.setText(status_message)
        elif com_status.get("pending_recovery"):
            self.ps_com_tip.setText("⚠️ 上次 COM 切换未完成，请先点击“恢复原设置”。")
        else:
            self.ps_com_tip.setText("免管理员权限切换当前用户默认 COM；导出时优先连接唯一运行中的 Photoshop。")
        return com_status

    def switch_photoshop_default(self):
        choice = self.ps_versions.currentData()
        if not choice:
            QMessageBox.warning(self, "切换默认 Photoshop", "所选版本未注册 COM，无法设为默认。")
            return
        try:
            result = self.com_manager.switch(choice)
        except Exception as error:
            self.refresh_photoshop_com(status_message="切换失败：{}".format(error))
            QMessageBox.warning(self, "切换默认 Photoshop 失败", str(error))
            return
        _reset_action_script_cache()
        self.refresh_photoshop_com(status_message=result.get("message", "已切换默认 Photoshop 版本。"))

    def restore_photoshop_default(self):
        try:
            result = self.com_manager.restore()
        except Exception as error:
            self.refresh_photoshop_com(status_message="恢复失败：{}".format(error))
            QMessageBox.warning(self, "恢复原 Photoshop 设置失败", str(error))
            return
        _reset_action_script_cache()
        self.refresh_photoshop_com(status_message=result.get("message", "已恢复原 Photoshop COM 设置。"))

    def test_photoshop_connection(self, *, show_dialog=False):
        self.refresh_photoshop_com()
        report = test_connection(manager=self.com_manager, prefer_running=True)
        message = report.get("message", "")
        self.ps_com_tip.setText(("✅ " if report.get("ok") else "⚠️ ") + message)
        if show_dialog:
            if report.get("ok"):
                QMessageBox.information(self, "Photoshop 连接检查", message)
            else:
                QMessageBox.warning(self, "Photoshop 连接检查", message)
        return report

    def values(self):
        result = {"destination": self.destination.currentData(), "jpeg_quality": 12,
                  "dont_enlarge": True, "resample": DEFAULTS["resample"]}
        for key, widget in self.controls.items():
            if isinstance(widget, QCheckBox):
                result[key] = widget.isChecked()
            elif isinstance(widget, (QSpinBox, QDoubleSpinBox)):
                result[key] = widget.value()
            elif isinstance(widget, QComboBox):
                result[key] = widget.currentData()
            elif key in ("size", "padding"):
                if not widget.hasAcceptableInput():
                    if self.resize_mode.currentData() != "legacy":
                        result[key] = DEFAULTS[key]
                        continue
                    raise ValueError("请输入有效尺寸（1500–10000）和内边距（0–200）。")
                result[key] = int(widget.text())
            else:
                result[key] = widget.text().strip()
        if not result["jpg"] and not result["tiff"]:
            raise ValueError("请至少选择一种导出格式。")
        return result

    def apply(self, values):
        was_loading = self.loading
        self.loading = True
        values = normalize(values)
        # Restore checkboxes first: permissive mode toggles the size fields' enabled state.
        for key, widget in self.controls.items():
            value = values[key]
            if isinstance(widget, QCheckBox):
                widget.setChecked(value)
            elif isinstance(widget, (QSpinBox, QDoubleSpinBox)):
                widget.setValue(value)
            elif isinstance(widget, QComboBox):
                widget.setCurrentIndex(widget.findData(value))
            else:
                widget.setText(str(value))
        self.destination.setCurrentIndex(self.destination.findData(values["destination"]))
        self.update_destination()
        self.update_resize()
        self.loading = was_loading

    def update_destination(self):
        custom = self.destination.currentData() == "custom"
        self.folder.setEnabled(custom)
        self.browse.setEnabled(custom)

    def changed(self, *args):
        self.update_destination()
        if self.loading:
            return
        self.update_resize()
        self.status.setText("设置已调整，正在保存…")
        self.timer.start()

    def update_resize(self):
        mode = self.resize_mode.currentData()
        resizing = mode == "resize"
        filling = self.fit.currentData() == "fill"
        if filling:
            self.axis.setCurrentIndex(self.axis.findData("width_height"))
        self.scale.setEnabled(mode == "scale")
        for widget in (self.fit, self.dimension, self.dimension_unit, self.resolution,
                       self.resolution_unit):
            widget.setEnabled(resizing)
        self.axis.setEnabled(resizing and not filling)
        self.height.setEnabled(resizing and self.axis.currentData() == "width_height")
        self.legacy_size.setVisible(mode == "legacy")
        self.controls["shrink_source"].setEnabled(mode == "legacy" and not self.controls["permissive"].isChecked())

    def persist(self):
        self.timer.stop()
        try:
            self.store.current = self.values()
            self.store.selected = self.presets.currentData() or ""
            self.store.save()
        except (OSError, ValueError) as error:
            self.status.setText("设置未保存：" + str(error))
            return False
        name = self.store.selected
        modified = name and self.store.current != self.store.presets[name]
        self.status.setText("当前调整已自动保存；命名预设尚未更新。" if modified else "设置已自动保存。")
        return True

    def choose_folder(self):
        path = QFileDialog.getExistingDirectory(self, "选择输出文件夹", self.folder.text())
        if path:
            self.folder.setText(path)

    def refresh_presets(self, selected=""):
        self.presets.blockSignals(True)
        self.presets.clear()
        self.presets.addItem("自定导出", "")
        for name in self.store.presets:
            self.presets.addItem(name, name)
        self.presets.setCurrentIndex(max(0, self.presets.findData(selected)))
        self.presets.blockSignals(False)
        self.delete.setEnabled(bool(selected))

    def select_preset(self, *args):
        name = self.presets.currentData()
        self.delete.setEnabled(bool(name))
        if name:
            self.apply(self.store.presets[name])
        if not self.loading:
            self.persist()

    def save_preset(self):
        try:
            values = self.values()
        except ValueError as error:
            QMessageBox.warning(self, "无法保存预设", str(error))
            return
        name, accepted = QInputDialog.getText(self, "保存导出预设", "预设名称：",
                                             text=self.presets.currentData() or "")
        name = name.strip()
        if not accepted or not name:
            return
        if name in self.store.presets and QMessageBox.question(
                self, "更新预设", "覆盖预设“{}”的设置？".format(name)) != QMessageBox.Yes:
            return
        self.store.presets[name] = values
        self.refresh_presets(name)
        self.persist()

    def delete_preset(self):
        name = self.presets.currentData()
        if name and QMessageBox.question(self, "删除预设", "删除预设“{}”？".format(name)) == QMessageBox.Yes:
            del self.store.presets[name]
            self.refresh_presets()
            self.persist()

    def apply_defaults(self):
        self.refresh_presets()
        self.apply(DEFAULTS)
        self.persist()
