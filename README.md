# 151500PX-Export

面向 Windows Photoshop 的批量导出工具，现已迁移为**纯 Rust 单文件 EXE**（`egui` + `windows-rs` + 统一内嵌 ExtendScript），无 Python 运行时与 Qt DLL 依赖，拷贝单个 `1500px-export.exe`（约 4.5 MB）即可运行。

> 旧版 Python + PySide6 源码与辅助程序已归档至 `legacy/` 目录。

## 构建与测试

前置环境：Windows 10/11 x64、MSVC Build Tools、Rust（`stable-x86_64-pc-windows-msvc`）。

```powershell
# 运行单元测试（不连接 Photoshop）
cargo test

# 编译发布版单文件 EXE（输出至 target\release\1500px-export.exe）
cargo build --release

# 命令行只读检查 Photoshop COM 默认版本与连通性
target\release\1500px-export.exe --com-status

# 在真实 Photoshop 中执行临时文档边界与 JPG/TIFF 导出冒烟验证（不修改现有文档）
target\release\1500px-export.exe --smoke-test
```

## 主要改进

- **单栏紧凑界面（复刻 2023 版布局）**：默认 `390×520` 轻量化小窗，内置高清彩色矢量图标与清晰 1px 经典控件边框；后台线程执行批量导出并原地显示进度条，界面不卡顿；点击「说明」弹出独立原生大窗完整查看图层结构说明图。
- **Photoshop 版本（COM）自动读取与默认切换**（位于右上角齿轮「选项」及底栏「切换PS」）：
  - 自动扫描 `HKCR\Photoshop.Application.<数字>` 与 `LocalServer32`，列出全部已注册 COM 及已安装未注册的 Photoshop 版本（支持 2023–2026、Beta 及更早版本）。
  - **免管理员权限切换默认 COM**：仅写入 `HKEY_CURRENT_USER\Software\Classes\Photoshop.Application`（`CLSID` / `CurVer`）；首次切换前原子备份至 `%APPDATA%\151500px-export\photoshop-com-default.json`，写后核验失败自动回滚，支持一键「恢复原设置」。
  - **单入口 COM `DoJavaScript`**：原生通过 Win32 `IDispatch` 调用 Photoshop；若本机已有唯一运行中的 Photoshop，优先连接该实例（避免误启动另一版本），未运行时按当前默认 COM 连接。
  - **只读权限（UIPI）检测与导出前写权限预检**：「测试连接」不关闭或重启 Photoshop；检测双方管理员权限不一致时直接提示并提供一键提权重启入口；导出前自动探测目标目录写权限与只读旧文件，仅勾选 TIFF 时才创建 `TIFF` 子目录。
- **导出稳定性与自动重启续导**（位于右上角齿轮「选项」）：
  - 每导出并自动关闭一个文档后自动清理 PS 历史与内存缓存（`PurgeTarget.ALLCACHES`）。
  - 支持配置「每导出 N 个文件自动安全重启 PS」（默认 `25`，设 `0` 关闭），以及开启「写出失败 / 内存过高 / 连续卡顿时自动重启续导」（自动监测 Photoshop 内存占用、连续超慢文件与写出/COM 异常，重启后自动重试当前文件 1 次；批次开始前若 PS 已有用户其他打开的文档则自动跳过重启以保护原稿）。
- **内置独立 UXP 动作面板（PS 23.3+）**：
  - 完整内嵌在单个 `1500px-export.exe` 中，无需 `.ccx`、完全独立于 `151500px-menu`；在「选项」中点击「一键安装 PS 面板 (UXP)」（需先关闭 PS）即可安装并安全登记到 `PS.json`（只增删改自身条目，不动其他插件）。
  - 在 Photoshop「增效工具 → 1500PX 导出助手」中提供实时文档导出体检灯（`MAIN` / `SIZE` / `MIAN-DONTMERGE`）及 4 个支持**一次 `Ctrl+Z` 撤销**的智能按钮（一键初始化 MAIN 组、选中设为 MAIN、选中设为/新建 SIZE 组、切换不压缩标记）。老版本 PS 仍保留顶部「导入动作 `.atn`」。
- **导出规则与边界检查**：
  - 保留 `MAIN` / `SIZE` / `MIAN-DONTMERGE` 压缩流程、sRGB 转换、右键单文件高反差锐化与宽容模式。
  - 在临时副本中测量 `MAIN` 实际可见内容（排除隐藏子层、`SIZE`、背景与其他顶层内容），区分“主体靠边”（方形裁剪）与“内容铺满”（四边允许 1 px 误差且无内部透明像素，按原画布比例输出）。
  - 所有模式禁止放大，源尺寸不足或边界检查失败时跳过并给出原因提示；常用选项自动保存至 `%APPDATA%\151500px-export\settings.json`。

历史边界修复与验收记录见 [TODO.md](TODO.md)。
