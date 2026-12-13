# -*- mode: python ; coding: utf-8 -*-
from pathlib import Path
from PyInstaller.utils.hooks import collect_all

repo_root = Path(SPECPATH)
datas, binaries, photoshop_imports = collect_all('photoshop')

a = Analysis(
    [str(repo_root / 'Modules' / 'openFile.py')],
    pathex=[str(repo_root), str(repo_root / 'Modules')],
    binaries=binaries,
    datas=datas,
    hiddenimports=['Modules.convertTo', 'Modules.photoshopCom', 'psActionScript', 'testWithUac',
                   'win32api', 'win32process', 'pywintypes',
                   'cffi', '_cffi_backend'] + photoshop_imports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name='1500px-export',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=[str(repo_root / 'Assets' / 'icon.ico')],
)
coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name='1500px-export',
)
