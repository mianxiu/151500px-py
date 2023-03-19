import time,ctypes,subprocess,sys
import Modules.openFile as openFile


TEST_UAC = {
    "NORMAL":False,
    "UAC":False,
    "ALL_ERROR":False
}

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
        #doc.close()

        return True
    except:
        return False





def process_exists(process_name):
    progs = str(subprocess.check_output('tasklist'))
    if process_name in progs:
        return True
    else:
        return False

def main():   
    openFile.openFile() 
    # time.sleep(3)
    testPhotoshopConnect()
    try:
        openFile.openFile() 
        # time.sleep(3)
        testPhotoshopConnect()
    except:
        print("someting has wrrong")
        pass
    

def checkConnectPs():
    c = testPhotoshopConnect()
    if c:
        if not ctypes.windll.shell32.IsUserAnAdmin():
            print("not an admin, restarting...") 
            print(sys.argv)
            subprocess.run(["launcher.exe", sys.executable, *sys.argv])
            
        else:
                print("I'm an admin now.")
                main()

if process_exists('Photoshop.exe') or process_exists("photoshop.exe"):
    print("photoshop run [Photoshop.exe or photoshop.exe]")
    openFile.openFile() 
    checkConnectPs()
else:
    print("no photoshop run..")
    

