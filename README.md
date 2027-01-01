# 151500PX-Export

面向 Windows Photoshop 的批量导出工具，现已迁移为**纯 Rust 单文件 EXE**（`egui` + `windows-rs` + 统一内嵌 ExtendScript），无 Python 运行时与 Qt DLL 依赖，拷贝单个 `1500px-export 产品图导出插件.exe`（约 4.5 MB）即可运行。

> 旧版 Python + PySide6 源码与辅助程序已归档至 `legacy/` 目录。

## 从 GitHub 更新

第一次使用请下载 [最新正式版 1500px-export.exe](https://github.com/mianxiu/151500px-py/releases/latest/download/1500px-export.exe)。v0.5.9 及更早版本需要手动换到 v0.5.10 或更高版本，已有设置会保留。

1. 点击窗口底部的「更新」或「有新版」，选择「检查更新」。默认启动后自动检查，随后每 30 分钟检查一次，网络失败 5 分钟后重试。可在这个窗口关闭自动检查。
2. 点击「下载并校验」。从 v0.5.11 起，程序依次尝试 `gh-proxy.org`、`gh-proxy.com` 和 GitHub 官方源，窗口中显示 EXE 的下载线路。关闭更新窗口不会中断下载，退出整个工具后需重新下载。
3. 等导出结束，再点「安装并重启」。程序会复核产品名称、版本和摘要，保留同目录的 `.exe.v旧版本号.bak` 备份，并从原路径重新启动。重启会清空本次文件列表，保留设置，不重启 Photoshop。新版进程无法启动时会尝试恢复原文件。

镜像仅用于获取公开的 EXE 和校验文件。版本号、文件大小和预期 SHA-256 来自 GitHub 官方接口或本仓库的正式版清单。下载前半段镜像速度连续 5 秒平均低于 150 KiB/s 时会切换线路。服务器支持续传时复用已下载部分，校验失败会丢弃损坏的文件，全部线路失败时保留原版。

v0.5.10 用户可直接在工具内升级，本次升级使用旧版的 GitHub 直连。若下载困难或目录不可写，请手动下载到可写目录。内嵌 UXP 面板随 EXE 一起更新，已安装到 Photoshop 的面板仍需关闭 PS 后从「导入 UXP」更新。

## 启动 Photoshop

PS 已运行时，导出工具会核对进程、安装路径和版本，再连接现有会话。PS 未运行时，采用与 151500px-menu 相同的桌面启动方式。由 Windows 桌面的 Explorer 调起导出程序内置的助手，助手核对 COM 注册路径后启动选定的 Photoshop。无需安装或运行菜单程序。

同一启动请求只能执行一次。启动结果未知时，程序会提示并停止重复启动。

### 自动关闭与原稿保护

拖入单个文件和选择整个文件夹都走同一套导出流程。程序核对文件路径和文档 ID，直接在本次打开的文档中处理图层和画布，全程不复制文档。只将 JPG、TIFF 另存到输出目录。已在 Photoshop 中打开的源文件会跳过，原有文档保持打开。

右上角齿轮里的 **导出后自动关闭原稿（不保存更改）** 默认开启。每份文件完成、跳过或失败时，程序都会丢弃更改并确认文档已关闭。取消勾选时，成功导出的文档会回到打开时的历史状态并保持打开。如果无法确认关闭，程序会尝试还原仍打开的目标文档、停止批次并保留已写出的路径。此时请勿手动保存原稿。

保存分层 TIFF 时，程序仅在核对目标进程、源文件名、本次保存标识、提示全文和“确定”按钮后，自动确认嵌套图层组在低于 Photoshop CS6 的版本中可能改变外观的提示。支持已识别的简体中文和英文提示，不勾选“不再显示”，不更改手动保存 PSD 或 PSB 的兼容性偏好。其他提示仍由用户处理。

### 批量导出期间 PS 退出

右上角齿轮里的 **PS 退出后自动启动并续导** 默认开启。它不会关闭正在运行的 PS。仅当批次开始时没有打开文档，且勾选了自动关闭原稿时生效。手动退出 PS 也可能触发续导，需要手动关掉 PS 时可提前取消勾选。

- 两份文件之间退出时，程序重新启动原版本，从第一份未开始的文件继续。已完成的文件不会重做。
- 如果 PS 已收到脚本但没有返回可靠结果，该文件会在界面和日志中标为结果未知。程序继续下一份，不自动重发这份文件。请核对该文件的 JPG 和 TIFF。
- 只有 Windows 确认原进程已退出且还有文件未开始时才会启动。原进程仍在、出现其他 PS 会话、启动结果未知或重新打开后出现恢复文档时，程序会停止续导并保留日志。每批最多恢复 3 次。

续导依靠仍在运行的导出程序维护队列。导出程序本身退出或电脑重启后不会自动恢复。

## 排查批量导出中断

点击窗口底部的 **日志**，或直接打开 Windows 桌面的 **151500PX-Export 导出日志** 文件夹。程序会跟随 Windows 实际的桌面位置。完全正常的批次结束后不保留日志。发生跳过、失败、结果未知、长时间无进度、重启或中断时，保留整批 `.log`，包含异常前已成功处理的文件。

1. 先看末尾的 **批次结束** 或 **批次中断**，核对成功、跳过、失败、结果未知及未开始的数量。发生中断时可查看最后执行的步骤和错误信息。
2. 按文件序号查 **文件开始** 和对应的结果。记录包含输入、输出路径、耗时、图层类型、PS 进程和内存。若 TIFF 保存完成后 JPG 出错，仍会列出已保存的 TIFF。
3. 连续 60 秒没有新进度时，界面会写入 **等待中**。这条记录不能证明 PS 已崩溃。遇到断电、进程被强制结束等情况，可能没有结束记录。只有开始记录的文件结果未知，需核对输出目录，未开始的文件可对照队列确认。

导出期间会有一份 `.临时记录.txt`，正常完成后自动清除。如果突然断电或强制关闭后没有 `.log`，可查看同一目录留下的临时记录。无法创建或写入日志时，程序会提示并继续导出。记录包含完整文件路径和 PS 报错，分享前请检查敏感信息。桌面若由 OneDrive 管理，会遵循现有的同步设置。

## 构建与测试

前置环境：Windows 10/11 x64、MSVC Build Tools、Rust（`stable-x86_64-pc-windows-msvc`）。

发布时在项目根目录运行 `.\dist.ps1`。脚本编译并校验发布版，生成 `dist\1500px-export 产品图导出插件.exe` 和同名的 `.exe.sha256` 校验文件。

GitHub 正式版使用与 Cargo 版本对应的 `v主版本.次版本.补丁号` 标签。先在草稿中上传 `dist\github\` 下的 `1500px-export.exe`、`1500px-export.exe.sha256` 和 `1500px-export-update.json`，再发布。最后一个文件供 GitHub API 无法访问时检查版本使用。

```powershell
# 运行单元测试（不连接 Photoshop）
cargo test

# 可选，用 Node.js 模拟文档关闭失败和部分写出（不连接 Photoshop）
node --test tests/export-lifecycle.cjs

# 打包发布版
.\dist.ps1
$exe = '.\dist\1500px-export 产品图导出插件.exe'

# 只读查询正式版。可选的在线测试还会下载并校验 EXE，不运行下载文件
& $exe --check-update
cargo test --locked github_download -- --ignored --nocapture

# 命令行只读检查 Photoshop COM 默认版本与连通性
& $exe --com-status

# 连接目标 Photoshop，未运行时通过桌面助手启动
& $exe --start-photoshop

# 在真实 Photoshop 中执行临时文档边界与 JPG/TIFF 导出冒烟验证（不修改现有文档）
& $exe --smoke-test

# 在已启动且没有打开文档的 Photoshop 中连续导出 26 份临时 SIZE，验证默认不重启
cargo test live_size_batch_crosses_old_restart_interval -- --ignored
```

### 跨版本分层文件导出测试

在独立测试目录准备两个**分层副本**。将带顶层 `MAIN` 组的文件命名为 `MAIN.psd`，将只有顶层 `SIZE` 组的文件命名为 `SIZE.psb`。两份文件都应有可见图像细节，原图尺寸足以导出短边 1500 像素。请为每个版本单独启动 Photoshop，保持只有一个实例且没有打开文档。

```powershell
$psInstances = @(Get-Process -Name Photoshop -ErrorAction SilentlyContinue)
if ($psInstances.Count -ne 1) { throw "请确认只有一个目标 Photoshop 实例" }
$env:STRESS_PS_PID = $psInstances[0].Id
$env:STRESS_INPUT = (Resolve-Path -LiteralPath '.\分层样本').Path
$env:STRESS_REPORT = Join-Path $PWD ('.runtime\layered-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path .runtime -Force | Out-Null
cargo test --locked live_layered_batch -- --ignored --nocapture
```

测试使用默认导出设置，关闭自动续导和打开文件夹。每次运行都在新目录保留两组 JPG 和 TIFF，核对批次回执，再用 Photoshop 重新打开四张图检查尺寸、画面是否为纯色、TIFF 分层和 SIZE 组可见性。还会在另一份文档已打开时按单文件拖入的流程导出 PSB，检查自动关闭、已打开文件保护、文档历史和偏好设置。

### 154 份混合文件连续导出测试

测试通过批量导出入口生成 150 对 JPG 和分层 TIFF，另有 2 份空内容和 2 份尺寸不足的样本应跳过。使用临时文件，运行结束清理图像，在新建的报告目录保留逐项进度和解码结果。额外的 Python 和 Pillow 仅用于测试结果校验。

在已打开、无文档的目标 Photoshop 会话中运行以下 PowerShell 命令。测试会校验进程和文档状态，期间请保留该会话。

```powershell
$psInstances = @(Get-Process -Name Photoshop)
if ($psInstances.Count -ne 1) { throw "请确认只有一个目标 Photoshop 实例" }
$env:STRESS_PS_PID = $psInstances[0].Id
$env:STRESS_DOC_STATE = '0|0'
$env:STRESS_PYTHON = (Get-Command python.exe).Source
& $env:STRESS_PYTHON -c 'from PIL import Image'
if ($LASTEXITCODE -ne 0) { throw "需要带 Pillow 的 Python" }
$env:STRESS_REPORT = Join-Path $PWD ("stress-" + (Get-Date -Format yyyyMMdd-HHmmss))
cargo test --locked live_mixed_stress -- --ignored --nocapture
```

要验证日志，可在相同测试条件下指定新的 `STRESS_REPORT` 目录，再运行 `cargo test --locked live_export_log -- --ignored --nocapture`。此测试包含 35 份文件，第 25 份模拟源文件缺失，检查第 26 份继续导出以及最终计数。

在 Photoshop 2022 空会话下运行 `cargo test --locked live_ps2022_150 -- --ignored --nocapture`，可连续导出 150 份有效样本。该测试使用桌面日志目录，从临时记录中核对每份文件的队列、开始和结果及两种输出路径，核验 300 张图片，并确认正常批次不留下日志。每次测试使用新的 `STRESS_REPORT` 目录。

## 主要改进

- **单栏紧凑界面（复刻 2023 版布局）**：默认 `390×520` 轻量化小窗，内置高清彩色矢量图标与清晰 1px 经典控件边框；后台线程执行批量导出并原地显示进度条，界面不卡顿；点击「说明」弹出独立原生大窗完整查看图层结构说明图。
- **Photoshop 版本（COM）自动读取与默认切换**（位于右上角齿轮「选项」及底栏「切换PS」）：
  - 自动扫描 `HKCR\Photoshop.Application.<数字>` 与 `LocalServer32`，列出全部已注册 COM 及已安装未注册的 Photoshop 版本（支持 2023–2026、Beta 及更早版本）。
  - **免管理员权限切换默认 COM**：仅写入 `HKEY_CURRENT_USER\Software\Classes\Photoshop.Application`（`CLSID` / `CurVer`）；首次切换前原子备份至 `%APPDATA%\151500px-export\photoshop-com-default.json`，写后核验失败自动回滚，支持一键「恢复原设置」。
  - **单入口 COM `DoJavaScript`** 使用 Win32 `IDispatch` 调用 Photoshop。每次导出都核对独立的请求标识，防止把上一份文件的结果算到当前文件。
  - **只读权限（UIPI）检测与导出前写权限预检**：「测试连接」不关闭或重启 Photoshop；检测双方管理员权限不一致时直接提示并提供一键提权重启入口；导出前自动探测目标目录写权限与只读旧文件，仅勾选 TIFF 时才创建 `TIFF` 子目录。
- **导出稳定性与自动重启续导**（位于右上角齿轮「选项」）：
  - 默认只关闭本次打开的导出文档。源文件已在 PS 中打开时跳过，其他文档仍打开时不清理全局缓存。
  - **主动重启 PS 默认关闭**，和退出后续导分开设置。启用后，可按间隔（预设 25，0 关闭定期重启）、内存占用、连续慢文件或明确的写出失败触发正常退出。批次开始和重启前都必须确认没有打开的文档。不会强制结束 PS，也不会重发结果未知的导出请求。
- **内置 UXP 面板「1500PX 导出助手」（PS 23.3+）**
  - 关闭 Photoshop，在工具顶部点击「导入 UXP」→「安装 UXP 面板」。已安装时可更新、修复或重装，卸载入口在「选项」中。
  - 面板已内嵌在 EXE 中，无需 `.ccx`，可独立于 `151500px-menu` 使用。若已有 `PS.json`，安装时仅更新本面板的登记信息。
  - 重新打开 Photoshop，在「增效工具 → 1500PX 导出助手」中查看 `MAIN`、`SIZE` 和 `MIAN-DONTMERGE` 状态。面板支持初始化 MAIN 组、将选中图层设为 MAIN、设置或新建 SIZE 组、切换不压缩标记。每项操作都可按一次 `Ctrl+Z` 撤销。
- **导出规则与边界检查**：
  - 顶层 `SIZE` 组或图层可独立导出，兼容旧稿里的空 `MAIN` 占位组。传统模式按原画布比例缩放至短边为目标尺寸，忽略主体预缩小和内边距。SIZE 不参与压缩或锐化，TIFF 保留其图层结构。若 SIZE 也没有画布内可见内容则跳过。
  - 同时有可用的 `MAIN` 和顶层 `SIZE` 时，由 MAIN 决定传统模式的裁剪边界，SIZE 随画布处理。边界检查临时隐藏无关层，将测量操作合为一个历史步骤，测量结束立即还原。检查出错时报告错误并跳过。
  - 保留 `MAIN` / `SIZE` / `MIAN-DONTMERGE` 压缩流程、sRGB 转换、右键单文件高反差锐化与宽容模式。
  - 测量 `MAIN` 实际可见内容（排除隐藏子层、`SIZE`、背景与其他顶层内容），区分“主体靠边”（方形裁剪）与“内容铺满”（四边允许 1 px 误差且无内部透明像素，按原画布比例输出）。
  - 所有模式禁止放大，源尺寸不足或边界检查失败时跳过并给出原因提示；常用选项自动保存至 `%APPDATA%\151500px-export\settings.json`。

历史边界修复与验收记录见 [TODO.md](TODO.md)。
