TEST_UAC = {
    "NORMAL":False,
    "UAC":False,
    "ALL_ERROR":False
}

def close_program():
    # p.terminate()
    subprocess.call("taskkill /f /im photoshop.exe", shell=True)

def testPhotoshopConnect():
    try:  
        import photoshop.api as ps
        app = ps.Application()
        app.displayDialogs = app.displayDialogs.DisplayNoDialogs
        start_ruler_units = app.preferences.rulerUnits
        app.preferences.rulerUnits = ps.Units.Pixels
        
        doc = app.documents.add(width=100,height=100)
        new_doc = doc.artLayers.add()
        text_color = ps.SolidColor()
        text_color.rgb.red = 0
        text_color.rgb.green = 0
        text_color.rgb.blue = 0
        new_text_layer = new_doc
        new_text_layer.kind = ps.LayerKind.TextLayer
        new_text_layer.textItem.contents = 'PS!'
        new_text_layer.textItem.position = [0, 100]
        new_text_layer.textItem.size = 100
        new_text_layer.textItem.color = text_color
        app.preferences.rulerUnits = start_ruler_units
        #doc.close()

        return True
    except:
        return False





#! /usr/bin/env python3
import ctypes
import enum
import subprocess
import sys
import time

# Reference:
# msdn.microsoft.com/en-us/library/windows/desktop/bb762153(v=vs.85).aspx


# noinspection SpellCheckingInspection
class SW(enum.IntEnum):
    HIDE = 0
    MAXIMIZE = 3
    MINIMIZE = 6
    RESTORE = 9
    SHOW = 5
    SHOWDEFAULT = 10
    SHOWMAXIMIZED = 3
    SHOWMINIMIZED = 2
    SHOWMINNOACTIVE = 7
    SHOWNA = 8
    SHOWNOACTIVATE = 4
    SHOWNORMAL = 1


class ERROR(enum.IntEnum):
    ZERO = 0
    FILE_NOT_FOUND = 2
    PATH_NOT_FOUND = 3
    BAD_FORMAT = 11
    ACCESS_DENIED = 5
    ASSOC_INCOMPLETE = 27
    DDE_BUSY = 30
    DDE_FAIL = 29
    DDE_TIMEOUT = 28
    DLL_NOT_FOUND = 32
    NO_ASSOC = 31
    OOM = 8
    SHARE = 26


def bootstrap():
    if ctypes.windll.shell32.IsUserAnAdmin():
        main()
    else:
       # noinspection SpellCheckingInspection
        hinstance = ctypes.windll.shell32.ShellExecuteW(
            None,
            'runas',
            sys.executable,
            subprocess.list2cmdline(sys.argv),
            None,
            SW.SHOWNORMAL
        )
        if hinstance <= 32:
            raise RuntimeError(ERROR(hinstance))


def main():
    # Your Code Here 
    close_program()
    testPhotoshopConnect()


def runTest():
        
    c = testPhotoshopConnect()
    if c:
        print("Photoshop Connect [Normal]",c)
        close_program()
    else:
        print("Photoshop Connect [Normal]",c)
        bootstrap()
        time.sleep(3)
            
        # Seacond run
        c = testPhotoshopConnect()
        if c:
            print("Photoshop Connect [Normal] Second Time run",c)
            close_program()
        else:
            print("Has Error!")


# runTest()