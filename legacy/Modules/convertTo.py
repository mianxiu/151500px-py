
# Import built-in modules

import os, sys, zipfile
import psActionScript
# import photoshop.api as ps



# Import third-party modules

# Import local modules
from photoshop import Session
from Modules.exportSettings import normalize
from Modules.exportResize import apply_resize, ensure_no_enlargement, EnlargeRequired
from Modules.exportBounds import measure_main, shrink_main, BoundaryError
from Modules.photoshopCom import PhotoshopConnectionError, prepare_session_version


def _has_real_photoshop_api():
    mod = sys.modules.get("photoshop")
    if mod is not None and not hasattr(mod, "__path__") and not hasattr(mod, "api"):
        return False
    return True


def preflight_photoshop():
    """Validate and bind the target Photoshop COM version before starting a batch."""
    if not _has_real_photoshop_api():
        return None
    suffix, target = prepare_session_version(prefer_running=True)
    return {"suffix": suffix, "target": target}

MAIN = "MAIN"
MAIN_DONT_MERGE = "MIAN-DONTMERGE"
CONVERT = "CONVERT"
SIZE = "SIZE"
ACTLAYER_BOUNDS = [0,0,0,0]
ART_LAYER_WIDTH = 0
ART_LAYER_HEIGHT = 0

EXPORT_JPG_FILE_PATH = []

IS_MAIN_TYPE = {
    "IS_MAIN_SET" : False,
    "IS_ANYONE_SET" : False,
    "IS_MAIN_LAYER" : False,
    "IS_NOT_MAIN":False
}



def initMainSets(filePathList):
    # for p in filePathList:
    #     with Session(p, action="open") as ps:
    #         ps.active_document.layerSets[0].name = "MAIN"
            
            return

def exportJpg2Zip(jpgPathList=EXPORT_JPG_FILE_PATH):
    if len(jpgPathList) > 0 and os.path.exists(jpgPathList[0]):
        dir = os.path.split(os.path.split(jpgPathList[0])[0])[0]
    
        dirName = os.path.split(dir)[1]
        with zipfile.ZipFile(os.path.join(dir,dirName+"--JPG.zip"), mode="w",compression=zipfile.ZIP_DEFLATED) as archive:
            for i in range(len(jpgPathList)):
                archive.write(jpgPathList[i],os.path.basename(jpgPathList[i]))
            archive.close()
        print("exportJpg2File Done：",dir)


def exportFile(isSRGB=True,isCompress=True,filePath='',exportPath='',isSaveTIFF=True,isSaveJPG=True,cropBaseSize=1500,paddingSize=10,isAnyoneSets=False,isCloseFile=True,sharpenLevel=0,isCompressSoureImageToMinSize=False,exportSettings=None):

    
    PSBFilePath = filePath
    output_settings = normalize(exportSettings) if exportSettings is not None else normalize({"resize_mode": "legacy"})
    skip_state = {}

    if cropBaseSize<1500 or cropBaseSize>10000: cropBaseSize = 1500

    if paddingSize<0 or paddingSize>200: paddingSize = 10

    def open():
        session_kwargs = {}
        if _has_real_photoshop_api():
            suffix, _ = prepare_session_version(prefer_running=True)
            if suffix:
                session_kwargs["ps_version"] = suffix
        setter = getattr(psActionScript, "set_app", None)
        with Session(PSBFilePath, action="open", **session_kwargs) as ps:
            if callable(setter):
                setter(ps.app)
            skip_state.update(document=ps.active_document, app=ps.app,
                              history=ps.active_document.activeHistoryState,
                              ruler_units=ps.app.preferences.rulerUnits,
                              dialogs=ps.app.displayDialogs)
            
            def setSizeLayerSetOrArtlayer():
                try:
                    c =  ps.active_document.layerSets.getByName(SIZE)
                except :
                    try:
                       c =  ps.active_document.artLayers.getByName(SIZE)
                    except :
                        return False  
                    else:
                        ps.active_document.activeLayer = c
                        return True
                else:
                    ps.active_document.activeLayer = c
                    return True
            
            def setDontMergeLayerTag():
                try:
                    d = ps.active_document.artLayers.getByName(MAIN_DONT_MERGE)
                except:
                    return False
                else:
                    return True

            
            def compress(isLayerSet=True):
                # Measure MAIN before merging can absorb SIZE or background.
                # The diagnostic copy preserves the source's layers and history.
                measurement = None
                if output_settings["resize_mode"] == "legacy":
                    measurement = measure_main(ps.app)
                    if isCompressSoureImageToMinSize:
                        measurement = shrink_main(ps.app, measurement, cropBaseSize)
                ps.app.displayDialogs = ps.app.displayDialogs.DisplayNoDialogs

                psActionScript.unLockAllLayerExceptBG()
                #
                psActionScript.delBackgroundLayer()

                if isLayerSet : psActionScript.selectLaySetNameMAIN()
                else:
                    s = ps.active_document.activeLayer
                    if s.name == MAIN and s.kind == 17:
                        psActionScript.selectLayerNameMAIN()
                        pass
                    else:
                        l = ps.active_document.artLayers
                        for i in l:
                            # check is smartobject
                            if not( i.name == MAIN and i.kind == 17):     
                                IS_MAIN_TYPE["IS_MAIN_LAYER"] = False
                                IS_MAIN_TYPE["IS_NOT_MAIN"] = True
                                if isCloseFile : ps.active_document.close()
                                return False
                            elif i.name == MAIN and not i.kind == 17:
                                i.name = "__"+i.name
                            else:
                                psActionScript.selectLayerNameMAIN()
                                break
                        
                                
                
                ps.echo("Has MAIN")
                


                # Start up Photoshop application and set units to px
                start_ruler_units = ps.app.preferences.rulerUnits
                ps.app.preferences.rulerUnits = ps.Units.Pixels
                
                hasSize = setSizeLayerSetOrArtlayer()
                if hasSize: print("HAS--SIZE") 
                else: print("NO--SIZE")
                
                hasDontMergeTagLayer = setDontMergeLayerTag()
                print("HAS_MERGELAYERTAG_INFO: ",hasDontMergeTagLayer)
                if hasDontMergeTagLayer:print("HAS--DON'T--MERGE-LAYER")
                else:print("JUST--MERGE")
                
                if hasSize is False and hasDontMergeTagLayer is False:
                    psActionScript.toSmartObject()
                elif hasSize is False and hasDontMergeTagLayer is False:
                    psActionScript.toSmartObject()
                
                #need use layer bounds
                # to smartobject in line 45
                layerLenght = ps.active_document.layers.length
                if hasSize is False and hasDontMergeTagLayer is False:
                    psActionScript.showOnly()
                elif hasSize is False and hasDontMergeTagLayer is False:
                    psActionScript.showOnly()
                
                if setSizeLayerSetOrArtlayer() : psActionScript.showSIZE()
            
            
                if layerLenght > 1: psActionScript.delHideLayer()
                psActionScript.selectAllLayer()
                
                # before hassize function
                #
                if isCompress is True:
                    if hasSize is False and hasDontMergeTagLayer is False:
                        if layerLenght > 1: psActionScript.mergeNew()
                        psActionScript.rasterizeLayer()
                        print("Convert &　Merge Done")
                    else:
                        if hasDontMergeTagLayer is False:
                            #if layerLenght > 1: psActionScript.mergeNew()
                            # 2023-10-27 close merge Size Psd or other
                            psActionScript.selectLaySetNameMAIN()
                            psActionScript.showOnly()
                            psActionScript.showSIZE()
                            if layerLenght >1: psActionScript.delHideLayer()
                            
                            psActionScript.AllArtlayerOrLaysetToSmartObjInGroup()
                            print("Convert Size Child Done")
                            #psActionScript.rasterizeLayer()
                            #psActionScript.selectLayerNameMAIN()
                        # psActionScript.toSmartObject()
                    
                        elif hasDontMergeTagLayer is True:
                                psActionScript.selectLaySetNameMAIN()
                                psActionScript.showOnly()
                                #psActionScript.showSIZE()
                                if layerLenght >1: psActionScript.delHideLayer()
                                
                                psActionScript.AllArtlayerOrLaysetToSmartObjInGroup()
                                print("Don't Merge Convert Done")
                                #psActionScript.rasterizeLayer()
                            #psActionScript.selectLayerNameMAIN()

                if isSRGB:psActionScript.converToSRGB()
                
                

                if sharpenLevel>0:
                    psActionScript.sharpen(sharpenLevel)
                    if hasSize is True:
                        for i in range(sharpenLevel):
                            psActionScript.mergeNew()
                    else:
                        psActionScript.mergeVis() 
                    
                if isCompress is True:
                    if hasDontMergeTagLayer is False:
                        psActionScript.toSmartObject()

                psActionScript.selectAllLayer()
                # if isLayerSet: psActionScript.selectLayerNameMAIN()
                # else: psActionScript.selectLayerNameMAIN()
                
                # Crop Documents
                
                doc = ps.app.activeDocument
                canvasWidth = doc.width
                canvasHeight = doc.height
  
                global ACTLAYER_BOUNDS, ART_LAYER_WIDTH, ART_LAYER_HEIGHT
                if measurement is not None:
                    ACTLAYER_BOUNDS = measurement["bounds"]
                    ART_LAYER_WIDTH = ACTLAYER_BOUNDS[2] - ACTLAYER_BOUNDS[0]
                    ART_LAYER_HEIGHT = ACTLAYER_BOUNDS[3] - ACTLAYER_BOUNDS[1]
                    
                ps.echo(doc.activeLayer.name,"w:",ART_LAYER_WIDTH,"h:",ART_LAYER_HEIGHT)
                
                ps.echo("canvasWidth:",canvasWidth,"canvasHeight",canvasHeight,"actLayer_bound",ACTLAYER_BOUNDS)
                

                    
                def cropToSquare(type):
                    global ART_LAYER_WIDTH,ART_LAYER_HEIGHT
                    
                    if ART_LAYER_WIDTH>ART_LAYER_HEIGHT:
                        
                        leftPadding = paddingSize
                        topPadding = ((ART_LAYER_WIDTH+2*paddingSize) - ART_LAYER_HEIGHT)/2

                        ps.echo("horizontal leftPadding",leftPadding,"topPadding",topPadding)
                        
                    elif ART_LAYER_WIDTH < ART_LAYER_HEIGHT:
                        
                        leftPadding = ((ART_LAYER_HEIGHT+2*paddingSize) - ART_LAYER_WIDTH)/2
                        topPadding = paddingSize

                        ps.echo("vertical leftPadding",leftPadding,"topPadding",topPadding)
                    else :
                        # equal
                        leftPadding = paddingSize
                        topPadding = paddingSize
                        ps.echo("equal leftPadding",leftPadding,"topPadding",topPadding)
                #ps.active_document.crop(bounds=[-10,170,340,1070])           
                    
                    if type=="a":
                        ps.echo("cropType:a",ACTLAYER_BOUNDS)
                        left = ACTLAYER_BOUNDS[0]-leftPadding
                        top = ACTLAYER_BOUNDS[1]-topPadding
                        right = ACTLAYER_BOUNDS[2]+leftPadding
                        bottom = ACTLAYER_BOUNDS[3]+topPadding
                        ps.active_document.crop(bounds=[left,top,right,bottom])
                    
                    if type=="b":
                        ps.echo("cropType:b",ACTLAYER_BOUNDS)
                        # if object bound size limit cropsize                
                        leftMargin = (cropBaseSize-ART_LAYER_WIDTH)/2
                        topMargin = (cropBaseSize-ART_LAYER_HEIGHT)/2
                        
                        left = ACTLAYER_BOUNDS[0]-leftMargin
                        top = ACTLAYER_BOUNDS[1]-topMargin
                        right = ACTLAYER_BOUNDS[2]+leftMargin
                        bottom = ACTLAYER_BOUNDS[3]+topMargin
                        ps.active_document.crop(bounds=[left,top,right,bottom])

                
                if output_settings["resize_mode"] != "legacy":
                    apply_resize(doc, output_settings)
                elif measurement["kind"] == "full_canvas":
                    ps.echo("Content fills canvas",ART_LAYER_WIDTH,ART_LAYER_HEIGHT)
                    factor = cropBaseSize / min(canvasWidth, canvasHeight)
                    ensure_no_enlargement(canvasWidth, canvasHeight, canvasWidth * factor, canvasHeight * factor)
                    doc.resizeImage(canvasWidth * factor, canvasHeight * factor, doc.resolution)
                    
                    ps.echo("artlayer width:",ART_LAYER_WIDTH, "and height:",ART_LAYER_HEIGHT)

                else:
                    square_side = max(ART_LAYER_WIDTH, ART_LAYER_HEIGHT) + 2 * paddingSize
                    ensure_no_enlargement(square_side, square_side, cropBaseSize, cropBaseSize)
                    
                    if ART_LAYER_WIDTH >= cropBaseSize and ART_LAYER_HEIGHT >= cropBaseSize: 
                        cropToSquare("a")
                        ps.echo("artlayer width:",ART_LAYER_WIDTH, "and height:",ART_LAYER_HEIGHT," >",cropBaseSize)

                    elif ART_LAYER_WIDTH >= cropBaseSize or ART_LAYER_HEIGHT >= cropBaseSize:
                        cropToSquare("a")
                        ps.echo("artlayer width:",ART_LAYER_WIDTH, "and height:",ART_LAYER_HEIGHT," ~~>",cropBaseSize)     
                    else:
                        cropToSquare("b")
                        ps.echo("artlayer width:",ART_LAYER_WIDTH, "and height:",ART_LAYER_HEIGHT," <<<",cropBaseSize)
                        
                    doc.resizeImage(cropBaseSize,cropBaseSize,doc.resolution)
                # Make sure to set the ruler units prior to creating the document.
                ps.app.preferences.rulerUnits = start_ruler_units
    
                # create BG
                psActionScript.newBackground()
                
            
                ps.echo(ps.active_document.activeLayer.bounds,ps.active_document.activeLayer.kind)
                

                # SaveAs to TIFF & JPG

                
                def savePath(folder=""):
                    return os.path.splitext(os.path.join(exportPath,folder,ps.active_document.name))

                tiffOption = ps.TiffSaveOptions()
                tiffOption.layers=True
                if isSaveTIFF: ps.active_document.saveAs(savePath("TIFF")[0],tiffOption,asCopy=True)

                jpegOption = ps.JPEGSaveOptions(quality=12)
                if isSaveJPG: ps.active_document.saveAs(savePath()[0],jpegOption,asCopy=True)

                print("SaveAs TIFF: ",savePath("TIFF")[0],".tif\n",savePath()[0],".jpg")
                
                
                
                global EXPORT_JPG_FILE_PATH
                EXPORT_JPG_FILE_PATH.append(savePath()[0]+".jpg")
                
                ps.echo("Convert Done")
                
                # this is success done
                if isCloseFile: ps.active_document.close()


                
            def AnyoneSet():
                print("AnyoneSet mode")
                try:                    
                    ps.active_document.layerSets.getByName(MAIN)                                   
                except:
                    try:  
                        ps.active_document.layerSets[0]                       
                    except:
                        ps.echo(ps.active_document.name,"NO MAIN ERROR - AnyoneSet Mode")
                        IS_MAIN_TYPE["IS_NOT_MAIN"] = True
                        if isCloseFile:ps.active_document.close()
                        return False
                    else:
                        print(2)
                        ps.active_document.activeLayer =  ps.active_document.layerSets[0]
                        ps.active_document.activeLayer.name = MAIN
                        IS_MAIN_TYPE["IS_ANYONE_SET"] = True
                        compress()
                else:
                    print(1)
                    #ps.active_document.activeLayer = ps.active_document.layerSets.getByName(MAIN)
                    psActionScript.selectLaySetNameMAIN()
                    IS_MAIN_TYPE["IS_MAIN_SET"] = True 
                    compress()
            # Find MAIN Sets
            try:               
                ps.active_document.layerSets.getByName(MAIN)            
            except:
                try:
                    ps.active_document.artLayers.getByName(MAIN)
                except:
                    if isAnyoneSets:
                        AnyoneSet()
                    else:
                        IS_MAIN_TYPE["IS_NOT_MAIN"] = True
                        if isCloseFile: ps.active_document.close()
                        return False
                else:
                    psActionScript.selectLayerNameMAIN()
                    # l = ps.active_document.activeLayer
                    # print("layer kind",l.kind)
                    # if l.kind ==17:
                    IS_MAIN_TYPE["IS_MAIN_LAYER"] = True
                    compress(False)

  
            else:
                print(3)
                psActionScript.selectLaySetNameMAIN()
                IS_MAIN_TYPE["IS_MAIN_SET"] = True
                compress()
            
            print(EXPORT_JPG_FILE_PATH)
            return True
        

    # global IS_MAIN_TYPE
    # IS_MAIN_TYPE = IS_MAIN_TYPE.fromkeys(IS_MAIN_TYPE,False)
    # c = open()

    setter = getattr(psActionScript, "set_app", None)
    try:   
       global IS_MAIN_TYPE
       IS_MAIN_TYPE = IS_MAIN_TYPE.fromkeys(IS_MAIN_TYPE,False)
       c = open()
    except PhotoshopConnectionError as error:
        return False, dict(IS_MAIN_TYPE, CONNECTION_ERROR=True, MESSAGE=str(error))
    except (EnlargeRequired, BoundaryError) as error:
        # Undo preparation when a file is skipped, including when kept open.
        if skip_state:
            try:
                skip_state["document"].activeHistoryState = skip_state["history"]
            finally:
                skip_state["app"].preferences.rulerUnits = skip_state["ruler_units"]
                skip_state["app"].displayDialogs = skip_state["dialogs"]
                if isCloseFile:
                    skip_state["document"].close(2)  # SaveOptions.DoNotSaveChanges
        return False, dict(IS_MAIN_TYPE, SKIPPED_ENLARGEMENT=isinstance(error, EnlargeRequired),
                           SKIPPED_BOUNDARY=isinstance(error, BoundaryError), MESSAGE=str(error))
    except Exception as error:
        return None, dict(IS_MAIN_TYPE, MESSAGE=str(error))
    else:
        print(IS_MAIN_TYPE)
        return c,IS_MAIN_TYPE
    finally:
        if callable(setter):
            setter(None)

