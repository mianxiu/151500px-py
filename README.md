install python extend in vscode
pyvenv

```
python -m venv .
```

restart vscode use Admin

when terminal like this `Administrator in H:\151500px-py via 🐍 v3.9.13 (151500px-py) `

```
pip install photoshop_python_api
```

vscode need run as admin for this to write file?

[parse action descriptor code](https://javieraroche.github.io/parse-action-descriptor-code/)

```powershell
Scripts\python.exe -m pip install PyInstaller==6.0.0 cffi==1.15.1
Scripts\python.exe -m PyInstaller --noconfirm --distpath output --workpath output\build 1500px-export.spec
Copy-Item launcher.exe,elevator.exe,testWithUac.exe output\1500px-export\
Compress-Archive -LiteralPath output\1500px-export -DestinationPath output\1500px-export.zip -Force
```

当前发布仅使用 PyInstaller 目录版，不使用 UPX。发布包需包含完整运行目录及辅助程序，解压后运行 `1500px-export.exe`；旧版本曾使用 Nuitka。

## 导出设置与预设

主窗口左侧选择文件，右侧按保存位置、图像格式、图像大小和处理选项调整导出设置。

- 保存位置可使用源文件旁原有的 `--EXPORT` 目录，或指定输出文件夹；指定位置保留本批次的目录层级，TIFF 仍放在 `TIFF` 子目录。
- 图像格式支持同时导出 JPG / TIFF，至少选一种。JPEG 质量固定为 12（最高）；TIFF 保留图层。
- 默认沿用旧版主体裁剪：1500×1500、内边距 10、转 sRGB，同时导出 JPG 和 TIFF；“压缩（不包括 SIZE）”默认勾选。图像大小也可切换为百分比缩放（初始比例 100%）和指定尺寸。指定尺寸可选择 Fit（适合）或 Fill（填充并居中裁剪），Fit 可按长边、短边或宽高调整，Fill 使用宽高。
- 尺寸单位可选像素、英寸或厘米；指定尺寸可设置分辨率（像素/英寸或像素/厘米）。百分比缩放保持原图分辨率。
- 所有模式只允许缩小或原尺寸导出。需要放大的文件直接跳过，不生成 JPG/TIFF；文件列表标记跳过原因，批次结束提示并提供文件和尺寸详情。该规则覆盖百分比、Fit、Fill 和兼容裁剪模式，旧预设也无法启用放大。兼容模式以裁剪区域（主体边界加内边距）或铺满内容的原画布作为尺寸判断依据。
- 兼容模式区分主体靠边和内容铺满：主体靠边仍走主体方形裁剪；MAIN 可见内容覆盖四边且画布内部没有完全透明像素时，按原画布比例输出，短边为目标尺寸。允许画布四周最多 1 像素的边缘误差；内部透明空洞和分散内容不会仅因包围框覆盖四边就判定铺满。最终宽高按 Photoshop 的整数像素取整。
- 边界在临时副本中测量 MAIN 的实际合成内容，排除隐藏子层、SIZE 和 Photoshop 背景层，不使用其他顶层内容。MAIN 根层按导出时的显示规则参与判断，子层保留各自可见性；副本用完即关闭。空内容或检查失败会跳过并显示具体原因，不静默导出。
- “缩小原图尺寸”仅用于兼容模式的主体内容，缩小 MAIN 后重新测量实际边界，方形主体也使用设置的目标尺寸；铺满内容不预先缩小主体，直接按原画布比例调整。独立的 SIZE 层不随 MAIN 预缩小，MAIN 内的子层仍随组变换。
- 百分比控件限制在 0.01–100%；不提供重采样设置，新增缩放模式内部固定使用两次立方较锐利。
- 原有主体裁剪作为兼容模式保留：目标尺寸范围为 1500–10000 px，内边距为 0–200 px。旧设置及旧预设升级后继续使用兼容模式；可切换为百分比或指定尺寸，再保存预设。新模式按 MAIN 处理后的画布缩放，不套用主体方形裁剪。
- 默认锐化等级适用于本批次；文件列表右键可以单独覆盖（包括设为 0）。单文件调整不保存到预设。
- 本次升级会将以前版本的当前压缩设置恢复为勾选；随后手动调整仍正常保存，命名预设保留各自的压缩设置。
- “保存预设…”可新建命名预设，输入已有名称则确认后更新。选择预设可恢复其设置，“删除”移除命名预设，“恢复默认”恢复初始设置。

有效调整自动保存到 `%APPDATA%\151500px-export\settings.json`，下次启动恢复最后设置；递归选择、宽容模式和自动关闭文档选项也会保存。修改预设后，自动保存只更新当前设置；更新命名预设需要再次点击“保存预设…”。此文件与仓库内的打包配置 `export-setting.json` 无关。

MAIN / SIZE 的压缩与保存流程保留，兼容裁剪增加可见内容边界检查，修正主体预缩小和最终尺寸选择。百分比与指定尺寸仍按 MAIN 处理后的画布调整，明确选择的 Fill 仍执行居中裁剪。`Modules/psActionScript.py` 未修改。本批次同名输出会在导出前提示，已存在输出文件仍沿用原来的 Photoshop 保存行为。

设置与界面集成测试（不连接 Photoshop）：

```powershell
Scripts\python.exe -m unittest discover -s tests -v
```

使用 Photoshop 临时文档验证边界及实际 JPG/TIFF 输出（不修改现有文档；版本参数可按安装年份调整）：

```powershell
Scripts\python.exe tests\photoshop_boundary_smoke.py --version 2023 --exports
```

边界修复与验收记录见 [TODO.md](TODO.md)。
