"""Photoshop COM discovery, per-user default switching, and session binding.

Adapted from 151500px-menu's per-user HKCU COM switching and process matching:
- Scans all registered ``Photoshop.Application.<N>`` COM classes plus installed
  (even unregistered) Photoshop binaries without requiring admin privileges.
- Switches the default ``Photoshop.Application`` alias under
  ``HKEY_CURRENT_USER\\Software\\Classes`` with atomic backup, triple
  verification, rollback on failure, and one-click restore.
- Detects running Photoshop processes and Windows UIPI integrity mismatches
  without terminating or disturbing active Photoshop sessions.
- Dynamically registers the resolved numeric COM ProgID into
  ``photoshop.api.constants.PHOTOSHOP_VERSION_MAPPINGS`` so ``photoshop-python-api``
  binds every COM object (Application, ActionDescriptor, SaveOptions, etc.) to
  the exact target Photoshop version (including 2025/2026/Beta and older).
"""

import ctypes
from ctypes import wintypes as W
from functools import lru_cache
import json
import os
from pathlib import Path
import re
import tempfile
from uuid import UUID


ALIAS = "Photoshop.Application"
USER_ALIAS = r"Software\Classes\Photoshop.Application"
VERSIONED = re.compile(r"Photoshop\.Application\.(\d+)", re.I)
FIELDS = ("CLSID", "CurVer")

INTEGRITY_NAMES = (
    (0x0000, "untrusted"),
    (0x1000, "low"),
    (0x2000, "medium"),
    (0x2100, "medium-plus"),
    (0x3000, "high"),
    (0x4000, "system"),
)

INTEGRITY_LABELS = {
    "untrusted": "不受信任",
    "low": "低权限",
    "medium": "普通权限",
    "medium-plus": "普通+权限",
    "high": "管理员权限",
    "system": "系统权限",
    "access-denied": "更高权限（管理员）",
    "unknown": "未知权限",
}


class PhotoshopComError(RuntimeError):
    """Base error for Photoshop COM discovery or switching."""


class PhotoshopConnectionError(PhotoshopComError):
    """Raised when Photoshop cannot be safely connected or matched."""


def default_data_dir():
    base = Path(os.environ.get("APPDATA", str(Path.home())))
    return base / "151500px-export"


def atomic_json(path, payload):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, temporary = tempfile.mkstemp(prefix=path.stem + "-", suffix=".tmp", dir=path.parent)
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as output:
            json.dump(payload, output, ensure_ascii=False, indent=2)
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def version_tuple(value, *, default=(0, 0, 0)):
    if not isinstance(value, str) or not re.fullmatch(r"\d+(?:\.\d+){1,3}", value.strip()):
        if default is not None:
            return default
        raise ValueError("无法识别 Photoshop 版本")
    parts = tuple(int(part) for part in value.strip().split("."))
    return (parts + (0, 0, 0))[:3]


def prog_id_suffix(prog_id):
    if not isinstance(prog_id, str):
        return None
    match = VERSIONED.fullmatch(prog_id.strip())
    return match.group(1) if match else None


def exe_version(path):
    try:
        import win32api
        info = win32api.GetFileVersionInfo(str(path), "\\")
        return ".".join(
            str(n)
            for n in (
                info["FileVersionMS"] >> 16,
                info["FileVersionMS"] & 65535,
                info["FileVersionLS"] >> 16,
            )
        )
    except Exception:
        return ""


def registry_value(hive, path):
    import winreg
    try:
        key = winreg.OpenKey(hive, path)
    except FileNotFoundError:
        return False, None
    with key:
        try:
            value, kind = winreg.QueryValueEx(key, None)
        except FileNotFoundError:
            return True, None
    if kind != winreg.REG_SZ:
        raise PhotoshopComError("Photoshop COM 注册格式无法识别")
    return True, value


def registered_executable(prog_id=ALIAS):
    import winreg
    clsid = winreg.QueryValue(winreg.HKEY_CLASSES_ROOT, prog_id + r"\CLSID")
    with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT, "CLSID\\" + clsid + r"\LocalServer32") as key:
        try:
            value = winreg.QueryValueEx(key, "ServerExecutable")[0]
        except OSError:
            command = winreg.QueryValueEx(key, None)[0]
            match = re.match(r'^\s*"?(.+?\.exe)"?(?:\s|$)', command, re.I)
            if not match:
                raise PhotoshopComError("无法识别 Photoshop COM 启动路径")
            value = match.group(1)
    path = Path(os.path.expandvars(value)).resolve(strict=True)
    if path.name.lower() != "photoshop.exe":
        raise PhotoshopComError("COM 注册未指向 Photoshop.exe")
    return path


def installed_paths(explicit=None):
    if explicit:
        return [Path(explicit)]
    if os.name != "nt":
        return []
    candidates = []
    import winreg

    def locations(hive, view, root, field, display_prefix=None):
        try:
            with winreg.OpenKey(hive, root, 0, winreg.KEY_READ | view) as key:
                for i in range(winreg.QueryInfoKey(key)[0]):
                    try:
                        with winreg.OpenKey(key, winreg.EnumKey(key, i)) as entry:
                            if display_prefix and not str(
                                winreg.QueryValueEx(entry, "DisplayName")[0]
                            ).startswith(display_prefix):
                                continue
                            location = winreg.QueryValueEx(entry, field)[0]
                            if isinstance(location, str) and location.strip(' "'):
                                yield Path(os.path.expandvars(location.strip(' "'))) / "Photoshop.exe"
                    except OSError:
                        continue
        except OSError:
            return

    for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
        for view in (winreg.KEY_WOW64_64KEY, winreg.KEY_WOW64_32KEY):
            candidates.extend(locations(hive, view, r"SOFTWARE\Adobe\Photoshop", "ApplicationPath"))
            candidates.extend(
                locations(
                    hive,
                    view,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                    "InstallLocation",
                    "Adobe Photoshop",
                )
            )
    for name in ("ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"):
        if os.environ.get(name):
            candidates.extend((Path(os.environ[name]) / "Adobe").glob("Adobe Photoshop*/Photoshop.exe"))
    return list(dict.fromkeys(p for p in candidates if p.is_file()))


def versions():
    if os.name != "nt":
        return []
    import winreg
    with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT, "") as key:
        names = [winreg.EnumKey(key, i) for i in range(winreg.QueryInfoKey(key)[0])]
    items = []
    for name in names:
        if not VERSIONED.fullmatch(name):
            continue
        try:
            raw_clsid = registry_value(winreg.HKEY_CLASSES_ROOT, name + r"\CLSID")[1]
            clsid = UUID(raw_clsid)
            path = registered_executable(name)
            items.append(
                {
                    "id": name,
                    "clsid": "{" + str(clsid) + "}",
                    "name": path.parent.name,
                    "path": str(path),
                    "version": exe_version(path),
                }
            )
        except (OSError, ValueError, TypeError, RuntimeError):
            continue
    return sorted(items, key=lambda item: (version_tuple(item["version"]), item["id"]), reverse=True)


def installation_list(registered, current_path):
    items = {item["path"].casefold(): item for item in reversed(registered)}
    for candidate in [*installed_paths(), *([current_path] if current_path else [])]:
        try:
            path = Path(candidate).resolve(strict=True)
            key = str(path).casefold()
            if key not in items:
                items[key] = {
                    "id": None,
                    "clsid": None,
                    "name": path.parent.name,
                    "path": str(path),
                    "version": exe_version(path),
                }
        except OSError:
            continue
    return sorted(
        items.values(),
        key=lambda item: (version_tuple(item.get("version", "")), item.get("id") or ""),
        reverse=True,
    )


def verify_default(item):
    import pywintypes
    import winreg
    clsid = registry_value(winreg.HKEY_CLASSES_ROOT, ALIAS + r"\CLSID")[1]
    preferred = registry_value(winreg.HKEY_CLASSES_ROOT, ALIAS + r"\CurVer")[1]
    if (
        not clsid
        or UUID(clsid) != UUID(item["clsid"])
        or preferred != item["id"]
        or UUID(str(pywintypes.IID(ALIAS))) != UUID(item["clsid"])
        or registered_executable() != Path(item["path"])
    ):
        raise PhotoshopComError("Windows 默认 COM 入口未指向所选 Photoshop")


def user_state():
    import winreg
    with_root = registry_value(winreg.HKEY_CURRENT_USER, USER_ALIAS)[0]
    return {
        "root": with_root,
        **{
            field: list(registry_value(winreg.HKEY_CURRENT_USER, USER_ALIAS + "\\" + field))
            for field in FIELDS
        },
    }


def write_user_state(state):
    _com_choices.cache_clear()
    import winreg
    root = winreg.HKEY_CURRENT_USER

    def remove_if_empty(path):
        try:
            with winreg.OpenKey(root, path) as key:
                subkeys, values, _ = winreg.QueryInfoKey(key)
            if not subkeys and not values:
                winreg.DeleteKey(root, path)
        except FileNotFoundError:
            pass

    for field in FIELDS:
        path = USER_ALIAS + "\\" + field
        exists, value = state[field]
        if exists:
            with winreg.CreateKey(root, path) as key:
                if value is not None:
                    winreg.SetValueEx(key, "", 0, winreg.REG_SZ, value)
                else:
                    try:
                        winreg.DeleteValue(key, "")
                    except FileNotFoundError:
                        pass
        else:
            try:
                with winreg.OpenKey(root, path, 0, winreg.KEY_SET_VALUE) as key:
                    try:
                        winreg.DeleteValue(key, "")
                    except FileNotFoundError:
                        pass
            except FileNotFoundError:
                pass
            remove_if_empty(path)
    if state["root"]:
        with winreg.CreateKey(root, USER_ALIAS):
            pass
    else:
        remove_if_empty(USER_ALIAS)
    if user_state() != state:
        raise PhotoshopComError("未能核对 Windows COM 用户设置")


class PhotoshopComDefault:
    """Read and switch per-user Photoshop COM default under HKCU."""

    def __init__(self, runtime=None):
        root = Path(runtime) if runtime else default_data_dir()
        self.backup = root / "photoshop-com-default.json"

    def status(self):
        if os.name != "nt":
            return {"versions": [], "default": None, "can_restore": False, "pending_recovery": False}
        import winreg
        clsid = registry_value(winreg.HKEY_CLASSES_ROOT, ALIAS + r"\CLSID")[1] or ""
        preferred = registry_value(winreg.HKEY_CLASSES_ROOT, ALIAS + r"\CurVer")[1]
        registered = versions()
        matches = [item for item in registered if item["clsid"].lower() == clsid.lower()]
        current = next(
            (item for item in matches if item["id"] == preferred),
            matches[0] if matches else None,
        )
        path = Path(current["path"]) if current else None
        if path is None and clsid:
            try:
                path = registered_executable()
            except (OSError, RuntimeError, ValueError):
                pass
        items = installation_list(registered, path)
        current = next(
            (item for item in items if path and Path(item["path"]) == path),
            None,
        )
        pending = False
        try:
            saved = self.saved()
            pending = bool(saved and saved.get("pending"))
        except RuntimeError:
            pending = True
        return {
            "versions": items,
            "default": current,
            "can_restore": self.backup.is_file(),
            "pending_recovery": pending,
        }

    def saved(self):
        if not self.backup.is_file():
            return None
        try:
            record = json.loads(self.backup.read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            raise PhotoshopComError("Photoshop COM 设置备份无法读取") from error
        original = record.get("original") if isinstance(record, dict) else None
        if (
            not isinstance(original, dict)
            or type(original.get("root")) is not bool
            or any(
                not isinstance(original.get(key), list)
                or len(original[key]) != 2
                or type(original[key][0]) is not bool
                or (
                    original[key][1] is not None
                    and (not original[key][0] or not isinstance(original[key][1], str))
                )
                for key in FIELDS
            )
        ):
            raise PhotoshopComError("Photoshop COM 设置备份无法读取")
        return record

    def switch(self, choice):
        if not isinstance(choice, str) or not VERSIONED.fullmatch(choice):
            raise ValueError("请选择已登记 COM 的 Photoshop 版本")
        item = next((entry for entry in versions() if entry["id"] == choice), None)
        if item is None:
            raise PhotoshopComError("所选 Photoshop 版本已不可用或未注册 COM")
        original = self.saved()
        if original and original.get("pending"):
            raise PhotoshopComError("上次 COM 切换待恢复，请先点击“恢复原设置”")
        before = user_state()
        record = original or {"original": before}
        atomic_json(self.backup, {**record, "pending": True})
        result = {"root": True, "CLSID": [True, item["clsid"]], "CurVer": [True, choice]}
        try:
            write_user_state(result)
            verify_default(item)
            response = self.status()
            atomic_json(self.backup, {**record, "pending": False})
            return {**response, "message": "Photoshop COM 默认版本已切换为 {}".format(format_item_label(item))}
        except Exception as error:
            try:
                write_user_state(before)
            finally:
                if original is None:
                    self.backup.unlink(missing_ok=True)
                else:
                    atomic_json(self.backup, original)
            raise PhotoshopComError("COM 默认版本切换失败，已恢复切换前的设置：{}".format(error)) from error

    def restore(self):
        record = self.saved()
        if record is None:
            return {**self.status(), "message": "当前已使用原 Photoshop COM 设置"}
        write_user_state(record["original"])
        self.backup.unlink(missing_ok=True)
        return {**self.status(), "message": "已恢复原 Photoshop COM 设置"}


def integrity_name(rid):
    if not isinstance(rid, int) or rid < 0:
        return "unknown"
    chosen = "untrusted"
    for threshold, name in INTEGRITY_NAMES:
        if rid >= threshold:
            chosen = name
    return chosen


def process_integrity(pid):
    """Return {'pid', 'rid', 'level'} for a running Windows process (read-only)."""
    if os.name != "nt" or not isinstance(pid, int) or pid <= 0:
        return {"pid": pid, "rid": None, "level": "unknown"}
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    advapi = ctypes.WinDLL("advapi32", use_last_error=True)
    kernel.OpenProcess.argtypes = (W.DWORD, W.BOOL, W.DWORD)
    kernel.OpenProcess.restype = W.HANDLE
    kernel.CloseHandle.argtypes = (W.HANDLE,)
    advapi.OpenProcessToken.argtypes = (W.HANDLE, W.DWORD, ctypes.POINTER(W.HANDLE))
    advapi.GetTokenInformation.argtypes = (
        W.HANDLE,
        ctypes.c_int,
        ctypes.c_void_p,
        W.DWORD,
        ctypes.POINTER(W.DWORD),
    )
    advapi.GetSidSubAuthorityCount.argtypes = (ctypes.c_void_p,)
    advapi.GetSidSubAuthorityCount.restype = ctypes.POINTER(ctypes.c_ubyte)
    advapi.GetSidSubAuthority.argtypes = (ctypes.c_void_p, W.DWORD)
    advapi.GetSidSubAuthority.restype = ctypes.POINTER(W.DWORD)

    process = kernel.OpenProcess(0x1000, False, pid)
    if not process:
        error = ctypes.get_last_error()
        return {
            "pid": pid,
            "rid": None,
            "level": "access-denied" if error == 5 else "unknown",
            "error": error,
        }
    token = W.HANDLE()
    try:
        if not advapi.OpenProcessToken(process, 8, ctypes.byref(token)):
            error = ctypes.get_last_error()
            return {
                "pid": pid,
                "rid": None,
                "level": "access-denied" if error == 5 else "unknown",
                "error": error,
            }
        length = W.DWORD(0)
        advapi.GetTokenInformation(token, 25, None, 0, ctypes.byref(length))
        if not length.value:
            return {"pid": pid, "rid": None, "level": "unknown"}
        buf = ctypes.create_string_buffer(length.value)
        if not advapi.GetTokenInformation(token, 25, buf, length, ctypes.byref(length)):
            return {"pid": pid, "rid": None, "level": "unknown"}
        sid = ctypes.cast(buf, ctypes.POINTER(ctypes.c_void_p))[0]
        count = advapi.GetSidSubAuthorityCount(sid).contents.value
        if not count:
            return {"pid": pid, "rid": None, "level": "unknown"}
        rid = int(advapi.GetSidSubAuthority(sid, count - 1).contents.value)
        return {"pid": pid, "rid": rid, "level": integrity_name(rid)}
    finally:
        if token:
            kernel.CloseHandle(token)
        kernel.CloseHandle(process)


def photoshop_process_ids():
    if os.name != "nt":
        return ()

    class Entry(ctypes.Structure):
        _fields_ = [
            ("size", W.DWORD),
            ("usage", W.DWORD),
            ("pid", W.DWORD),
            ("heap", ctypes.c_size_t),
            ("module", W.DWORD),
            ("threads", W.DWORD),
            ("parent", W.DWORD),
            ("priority", W.LONG),
            ("flags", W.DWORD),
            ("name", W.WCHAR * 260),
        ]

    api = ctypes.WinDLL("kernel32", use_last_error=True)
    api.CreateToolhelp32Snapshot.restype = W.HANDLE
    api.Process32FirstW.argtypes = api.Process32NextW.argtypes = [W.HANDLE, ctypes.POINTER(Entry)]
    api.CloseHandle.argtypes = [W.HANDLE]
    handle = api.CreateToolhelp32Snapshot(2, 0)
    if handle == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        entry = Entry()
        entry.size = ctypes.sizeof(entry)
        result = []
        ok = api.Process32FirstW(handle, ctypes.byref(entry))
        while ok:
            if entry.name.lower() == "photoshop.exe":
                result.append(int(entry.pid))
            ok = api.Process32NextW(handle, ctypes.byref(entry))
        if ctypes.get_last_error() != 18:
            raise ctypes.WinError(ctypes.get_last_error())
        return tuple(result)
    finally:
        api.CloseHandle(handle)


def process_executable_path(pid):
    """Best-effort read of a process's executable path (works across Medium->High IL)."""
    if os.name != "nt" or not isinstance(pid, int) or pid <= 0:
        return None
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.argtypes = (W.DWORD, W.BOOL, W.DWORD)
    kernel.OpenProcess.restype = W.HANDLE
    kernel.QueryFullProcessImageNameW.argtypes = (W.HANDLE, W.DWORD, W.LPWSTR, ctypes.POINTER(W.DWORD))
    kernel.QueryFullProcessImageNameW.restype = W.BOOL
    kernel.CloseHandle.argtypes = (W.HANDLE,)

    handle = kernel.OpenProcess(0x1000, False, pid)
    if handle:
        try:
            size = W.DWORD(32768)
            buf = ctypes.create_unicode_buffer(size.value)
            if kernel.QueryFullProcessImageNameW(handle, 0, buf, ctypes.byref(size)):
                try:
                    return Path(buf.value).resolve(strict=True)
                except OSError:
                    return Path(buf.value)
        finally:
            kernel.CloseHandle(handle)
    try:
        import win32api
        import win32process
        handle = win32api.OpenProcess(0x410, False, pid)
        try:
            return Path(win32process.GetModuleFileNameEx(handle, 0)).resolve(strict=True)
        finally:
            handle.Close()
    except Exception:
        return None


@lru_cache(maxsize=8)
def _com_choices(path, mtime_ns):
    expected = version_tuple(exe_version(path))[:2]
    choices = [item["id"] for item in versions() if Path(item["path"]) == path]
    try:
        if registered_executable() == path:
            choices.append(ALIAS)
    except (OSError, RuntimeError, ValueError):
        pass
    return expected, tuple(choices)


def compare_integrity(app_info, ps_info):
    """Check whether Windows COM / UIPI integrity levels match between app and PS."""
    app_rid = (app_info or {}).get("rid")
    ps_rid = (ps_info or {}).get("rid")
    ps_level = (ps_info or {}).get("level")
    if ps_level == "access-denied":
        return {
            "ok": False,
            "mismatch": True,
            "message": "Photoshop 正在以管理员权限运行，当前导出工具为普通权限，Windows COM 无法连接。请以普通权限重启 Photoshop，或以管理员身份运行本程序。",
        }
    if isinstance(app_rid, int) and isinstance(ps_rid, int) and app_rid != ps_rid:
        if app_rid < ps_rid:
            return {
                "ok": False,
                "mismatch": True,
                "message": "Photoshop 权限（{}）高于当前导出工具（{}），Windows COM 无法连接。请以普通权限重启 Photoshop，或以管理员身份运行本程序。".format(
                    INTEGRITY_LABELS.get(ps_level, ps_level),
                    INTEGRITY_LABELS.get((app_info or {}).get("level"), "当前权限"),
                ),
            }
        return {
            "ok": False,
            "mismatch": True,
            "message": "当前导出工具为管理员权限，而运行中的 Photoshop 为普通权限，COM 实例隔离可能导致连接失败或重复启动。建议两者使用相同权限（推荐均为普通权限）。",
        }
    return {"ok": True, "mismatch": False, "message": ""}


def running_photoshop_instances(registered=None):
    """Inspect all running Photoshop.exe processes (read-only)."""
    if os.name != "nt":
        return []
    registered = versions() if registered is None else list(registered)
    by_path = {item["path"].casefold(): item for item in registered if item.get("path")}
    app_integrity = process_integrity(os.getpid())
    instances = []
    for pid in photoshop_process_ids():
        path = process_executable_path(pid)
        integrity = process_integrity(pid)
        verdict = compare_integrity(app_integrity, integrity)
        matched = by_path.get(str(path).casefold()) if path else None
        ver = (matched["version"] if matched else "") or (exe_version(path) if path else "")
        name = (matched["name"] if matched else "") or (path.parent.name if path else "Photoshop")
        instances.append(
            {
                "pid": pid,
                "path": str(path) if path else "",
                "name": name,
                "version": ver,
                "id": matched["id"] if matched else None,
                "clsid": matched["clsid"] if matched else None,
                "integrity": integrity,
                "integrity_mismatch": verdict["mismatch"],
                "integrity_message": verdict["message"],
            }
        )
    return instances


def format_item_label(item):
    if not item:
        return "未检测到"
    name = item.get("name") or "Photoshop"
    version = item.get("version") or ""
    return "{} ({})".format(name, version) if version else name


def resolve_target(manager=None, *, prefer_running=True):
    """Choose the exact Photoshop COM ProgID to connect to.

    Policy (prefer_running=True):
    1. If a single Photoshop instance is running, connect to its exact registered
       COM version (even if Windows' default COM points elsewhere) so we never
       silently launch a second Photoshop version.
    2. If multiple Photoshop instances are running, prefer the one matching the
       current default COM; otherwise ask the user to keep only one running.
    3. If no Photoshop is running, use the current Windows default COM version
       (or the newest registered COM version if default is unset).
    """
    manager = manager or PhotoshopComDefault()
    status = manager.status()
    registered = [item for item in status["versions"] if item.get("id")]
    running = running_photoshop_instances(registered)
    default_item = status.get("default")

    def _same_path(a, b):
        return bool(a and b and a.casefold() == b.casefold())

    if prefer_running and running:
        if len(running) == 1:
            inst = running[0]
            if inst["integrity_mismatch"]:
                raise PhotoshopConnectionError(inst["integrity_message"])
            prog_id = inst.get("id")
            if not prog_id and default_item and _same_path(default_item.get("path"), inst.get("path")):
                prog_id = default_item.get("id") or ALIAS
            if not prog_id:
                raise PhotoshopConnectionError(
                    "当前运行中的 {} 未注册 COM 接口，无法连接。请在右侧切换并启动已注册 COM 的 Photoshop 版本。".format(
                        format_item_label(inst)
                    )
                )
            differs_from_default = bool(
                default_item and inst.get("path") and not _same_path(default_item.get("path"), inst.get("path"))
            )
            return {
                "prog_id": prog_id,
                "suffix": prog_id_suffix(prog_id),
                "item": inst,
                "source": "running",
                "running": True,
                "differs_from_default": differs_from_default,
                "default": default_item,
            }

        # Multiple Photoshop processes running simultaneously.
        if default_item:
            for inst in running:
                if _same_path(default_item.get("path"), inst.get("path")):
                    if inst["integrity_mismatch"]:
                        raise PhotoshopConnectionError(inst["integrity_message"])
                    prog_id = inst.get("id") or default_item.get("id")
                    if prog_id:
                        return {
                            "prog_id": prog_id,
                            "suffix": prog_id_suffix(prog_id),
                            "item": inst,
                            "source": "running_default",
                            "running": True,
                            "differs_from_default": False,
                            "default": default_item,
                        }
        names = "、".join(format_item_label(inst) for inst in running)
        raise PhotoshopConnectionError(
            "检测到多个 Photoshop 同时运行（{}），请仅保留一个目标版本或将目标版本设为默认后再试。".format(names)
        )

    if default_item and default_item.get("id"):
        return {
            "prog_id": default_item["id"],
            "suffix": prog_id_suffix(default_item["id"]),
            "item": default_item,
            "source": "default",
            "running": False,
            "differs_from_default": False,
            "default": default_item,
        }
    if registered:
        chosen = registered[0]
        return {
            "prog_id": chosen["id"],
            "suffix": prog_id_suffix(chosen["id"]),
            "item": chosen,
            "source": "fallback",
            "running": False,
            "differs_from_default": False,
            "default": default_item,
        }
    raise PhotoshopConnectionError("未检测到已注册 COM 的 Photoshop，请确认 Photoshop 已正确安装。")


def configure_photoshop_api(prog_id):
    """Bind photoshop-python-api's global version table to ``prog_id`` without patching site-packages."""
    suffix = prog_id_suffix(prog_id)
    if not suffix:
        return None
    try:
        from photoshop.api import constants
    except Exception:
        return suffix
    constants.PHOTOSHOP_VERSION_MAPPINGS[suffix] = suffix
    os.environ["PS_VERSION"] = suffix
    return suffix


def prepare_session_version(manager=None, *, prefer_running=True):
    """Resolve target Photoshop and configure photoshop-python-api before opening a Session."""
    target = resolve_target(manager=manager, prefer_running=prefer_running)
    suffix = configure_photoshop_api(target["prog_id"])
    return suffix, target


def open_application(manager=None, *, prefer_running=True):
    """Return a configured ``photoshop.api.Application`` bound to the resolved target."""
    suffix, _ = prepare_session_version(manager=manager, prefer_running=prefer_running)
    import photoshop.api as ps
    try:
        app = ps.Application(version=suffix)
        app.displayDialogs = app.displayDialogs.DisplayNoDialogs
        return app
    except Exception as error:
        raise PhotoshopConnectionError("无法连接 Photoshop COM：{}".format(error)) from error


def test_connection(manager=None, *, prefer_running=True):
    """Read-only, non-destructive Photoshop COM diagnostic (never kills or launches PS)."""
    try:
        target = resolve_target(manager=manager, prefer_running=prefer_running)
    except PhotoshopConnectionError as error:
        return {"ok": False, "connected": False, "message": str(error), "target": None}

    item = target["item"]
    prog_id = target["prog_id"]
    if not target["running"]:
        return {
            "ok": True,
            "connected": False,
            "message": "Photoshop 未运行。当前默认 COM：{}（{}），导出时将自动启动该版本。".format(
                format_item_label(item), prog_id
            ),
            "target": target,
        }

    try:
        from comtypes.client import GetActiveObject
        com_app = GetActiveObject(prog_id, dynamic=True)
        live_version = str(getattr(com_app, "version", "") or getattr(com_app, "Version", ""))
        doc_count = int(com_app.documents.count)
        expected = version_tuple(item.get("version", ""))[:2]
        actual = version_tuple(live_version)[:2]
        if expected != (0, 0) and actual != (0, 0) and expected != actual:
            return {
                "ok": False,
                "connected": False,
                "message": "COM 实例版本（{}）与运行中的 Photoshop（{}）不匹配。".format(
                    live_version, item.get("version")
                ),
                "target": target,
            }
        note = ""
        if target["differs_from_default"] and target.get("default"):
            note = "（与默认 COM {} 不同，已自动匹配当前运行版本）".format(
                format_item_label(target["default"])
            )
        return {
            "ok": True,
            "connected": True,
            "version": live_version,
            "documents": doc_count,
            "message": "已连通 {}（{}，当前打开 {} 个文档）{}".format(
                format_item_label(item), prog_id, doc_count, note
            ),
            "target": target,
        }
    except Exception as error:
        return {
            "ok": False,
            "connected": False,
            "message": "检测到运行中的 {}，但 COM（{}）暂无法连接：{}。若刚启动请稍候重试，或确认未以不同管理员权限运行。".format(
                format_item_label(item), prog_id, error
            ),
            "target": target,
        }
