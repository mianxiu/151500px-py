import ctypes
import subprocess
import sys,time

# this file is only test photoshop

TEST_UAC = {
    "NORMAL":False,
    "UAC":False,
    "ALL_ERROR":False
}

IS_CONNECT = False
def close_program():
    # p.terminate()
        try:
            subprocess.call("taskkill /f /im photoshop.exe", shell=True)
        except:
            subprocess.call("taskkill /f /im Photoshop.exe", shell=True)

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
        doc.close()
        
        global IS_CONNECT
        IS_CONNECT = True
        # for subprocess
        print("True")
        return 
    except:
        return 

close_program()
testPhotoshopConnect()
close_program()



