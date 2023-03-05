"""Add slate information dynamically."""

# Import built-in modules
from datetime import datetime
import os,time
from tempfile import mkdtemp

# Import third-party modules

# Import local modules
from photoshop import Session

def exportFile(isSRGB=True,isCompress=True,soureFilePath=''):

    file_path = soureFilePath

    cropBaseSize = 1500
    paddingSize = 10

    def toSmartObject():
            descriptor = ps.ActionDescriptor
            # to smartobject
            a = ps.app.stringIDToTypeID("newPlacedLayer")
            b =ps.app.stringIDToTypeID("placedLayerConvertToLayers")
            ps.app.executeAction(a,descriptor)


    with Session(file_path, action="open") as ps:

        try:
            layer_set = ps.active_document.layerSets.getByName("MAIN")
        except:
            ps.echo(ps.active_document.name,"NO MAIN ERROR")
        else:
            layer_set = ps.active_document.layerSets.getByName("MAIN")
            #select active layer
            ps.active_document.activeLayer =layer_set 
            
                
            ps.echo(layer_set.layers.length)
            

            toSmartObject()
            
<<<<<<< Updated upstream
=======
            def compress(isLayerSet=True):
                #ps.app.displayDialogs = ps.app.displayDialogs.DisplayNoDialogs

                psActionScript.unLockAllLayerExceptBG()
                print("c2")
                psActionScript.delBackgroundLayer()
                print("c3")
                if isLayerSet : 
                    psActionScript.selectLaySetNameMAIN()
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

                psActionScript.toSmartObject()
>>>>>>> Stashed changes
  

            # for main_layer in layer_set.layers:
            #     ps.echo(main_layer.name,main_layer.bounds)
            
<<<<<<< Updated upstream
            actLayer_bounds = ps.active_document.activeLayer.bounds
=======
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
                        #ps.active_document.close()
                        return False
                    else:
                        print(2)
                        ps.active_document.activeLayer =  ps.active_document.layerSets[0]
                        ps.active_document.activeLayer.name = MAIN
                        IS_MAIN_TYPE["IS_ANYONE_SET"] = True
                        compress(True)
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
                    if isAnyoneSets is True:
                        print("isAnyoneSet:",isAnyoneSets)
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
>>>>>>> Stashed changes
            
            actWidth = actLayer_bounds[2]-actLayer_bounds[0]
            actHeight = actLayer_bounds[3]-actLayer_bounds[1]
            
            ps.echo(ps.active_document.activeLayer.name,"w:",actWidth,"h:",actHeight)
            
            
            #
            def cropToSquare(type):
                
                if actWidth>actHeight:
                    
                    leftPadding = paddingSize
                    topPadding = ((actWidth+2*paddingSize) - actHeight)/2

                    ps.echo("horizontal leftPadding",leftPadding,"topPadding",topPadding)
                    
                elif actWidth < actHeight:
                    
                    leftPadding = ((actHeight+2*paddingSize) - actWidth)/2
                    topPadding = paddingSize

                    ps.echo("vertical leftPadding",leftPadding,"topPadding",topPadding)
                else :
                    # equal
                    leftPadding = paddingSize
                    topPadding = paddingSize
                    ps.echo("equal leftPadding",leftPadding,"topPadding",topPadding)
            #ps.active_document.crop(bounds=[-10,170,340,1070])           
                
                if type=="a":
                    ps.echo("cropType:b",actLayer_bounds)
                    left = actLayer_bounds[0]-leftPadding
                    top = actLayer_bounds[1]-topPadding
                    right = actLayer_bounds[2]+leftPadding
                    bottom = actLayer_bounds[3]+topPadding
                    ps.active_document.crop(bounds=[left,top,right,bottom])
                
                if type=="b":
                    ps.echo("cropType:b",actLayer_bounds)
                    # if object bound size limit cropsize                
                    leftMargin = (cropBaseSize-actWidth)/2
                    topMargin = (cropBaseSize-actHeight)/2
                    
                    left = actLayer_bounds[0]-leftMargin
                    top = actLayer_bounds[1]-topMargin
                    right = actLayer_bounds[2]+leftMargin
                    bottom = actLayer_bounds[3]+topMargin
                    ps.active_document.crop(bounds=[left,top,right,bottom])
            def rasterizeLayer():
                desc1 = ps.ActionDescriptor();
                ref1 = ps.ActionReference();
                ref1.putEnumerated( ps.app.charIDToTypeID( "Lyr " ), ps.app.charIDToTypeID( "Ordn" ), ps.app.charIDToTypeID( "Trgt" ) );
                desc1.putReference( ps.app.charIDToTypeID( "null" ), ref1 );
                ps.app.executeAction( ps.app.stringIDToTypeID( "rasterizeLayer" ), desc1, ps.DialogModes.DisplayNoDialogs );
                
                
            def converToSRGB():                   
                jsx = r"""
                var doc = app.activeDocument;
                doc.convertProfile("sRGB IEC61966-2.1",Intent.PERCEPTUAL,true,true)
                """
                ps.app.doJavaScript(jsx)
        
            def selectAllLayer():
                desc3 = ps.ActionDescriptor();
                ref3 = ps.ActionReference();
                ref3.putEnumerated( ps.app.charIDToTypeID( "Lyr " ), ps.app.charIDToTypeID( "Ordn" ), ps.app.charIDToTypeID( "Trgt" ) );
                desc3.putReference( ps.app.charIDToTypeID( "null" ), ref3 );
                ps.app.executeAction( ps.app.stringIDToTypeID( "selectAllLayers" ), desc3);
                
                
             # applyLocking
            def applyLockingProtectAll(isProtectAll:bool):
                typeStringID = "protectAll" if isProtectAll is True else "protectNone"
                                      
                desc7 = ps.ActionDescriptor();
                ref9 = ps.ActionReference();
                ref9.putEnumerated( ps.app.charIDToTypeID( "Lyr " ), ps.app.charIDToTypeID( "Ordn" ), ps.app.charIDToTypeID( "Trgt" ) );
                desc7.putReference( ps.app.charIDToTypeID( "null" ), ref9 );
                desc2 = ps.ActionDescriptor();
                desc2.putBoolean( ps.app.stringIDToTypeID( typeStringID ), True );
                desc7.putObject( ps.app.stringIDToTypeID( "layerLocking" ), ps.app.stringIDToTypeID( "layerLocking" ), desc2 );
                ps.app.executeAction( ps.app.stringIDToTypeID( "applyLocking" ), desc7, ps.DialogModes.DisplayNoDialogs );
            #
            
            def selectNoneLayer():
                    desc0 = ps.ActionDescriptor();
                    ref11 = ps.ActionReference();
                    ref11.putEnumerated(ps.app.charIDToTypeID( "Lyr " ),ps.app.charIDToTypeID( "Ordn" ),ps.app.charIDToTypeID( "Trgt" ) );
                    desc0.putReference(ps.app.charIDToTypeID( "null" ), ref11 );
                    ps.app.executeAction( ps.app.stringIDToTypeID( "selectNoLayers" ), desc0, ps.DialogModes.DisplayNoDialogs );
            #
            def mergeNew():
                # desc1 = ps.ActionDescriptor;
                # charId = ps.app.stringIDToTypeID("mergeLayersNew")
                # ps.app.executeAction(charId, desc1);
                desc1 = ps.ActionDescriptor();
                desc1.putBoolean( ps.app.stringIDToTypeID( "active" ), False );
                desc1.putBoolean( ps.app.stringIDToTypeID( "dontRecord" ), True );
                desc1.putBoolean( ps.app.stringIDToTypeID( "forceNotify" ), True );
                ps.app.executeAction( ps.app.stringIDToTypeID( "hostFocusChanged" ), desc1, ps.DialogModes.DisplayNoDialogs);
                desc2 = ps.ActionDescriptor();
                ps.app.executeAction( ps.app.charIDToTypeID( "Mrg2" ), desc2, ps.DialogModes.DisplayNoDialogs);
            
            def showOnly():
                desc1 = ps.ActionDescriptor();
                list1 = ps.ActionList();
                ref1 = ps.ActionReference();
                ref1.putName(ps.app.charIDToTypeID( "Lyr " ), "MAIN" );
                list1.putReference( ref1 );
                desc1.putList(ps.app.charIDToTypeID( "null" ), list1 );
                desc1.putBoolean(ps.app.charIDToTypeID( "TglO" ), True );
                ps.app.executeAction(ps.app.charIDToTypeID( "Shw " ), desc1, ps.DialogModes.DisplayNoDialogs );
                
            def hasFocus():
                desc1 = ps.ActionDescriptor();
                desc1.putBoolean( ps.app.stringIDToTypeID( "active" ), True );
                desc1.putBoolean( ps.app.stringIDToTypeID( "dontRecord" ), True );
                desc1.putBoolean( ps.app.stringIDToTypeID( "forceNotify" ), True );
                ps.app.executeAction( ps.app.stringIDToTypeID( "hostFocusChanged" ), desc1);
            def delHideLayer():
                    idDlt =ps.app.charIDToTypeID( "Dlt " );
                    desc228 = ps.ActionDescriptor();
                    idnull =ps.app.charIDToTypeID( "null" );
                    ref1 = ps.ActionReference();
                    idLyr =ps.app.charIDToTypeID( "Lyr " );
                    idOrdn =ps.app.charIDToTypeID( "Ordn" );
                    idhidden = ps.app.stringIDToTypeID( "hidden" );
                    ref1.putEnumerated( idLyr, idOrdn, idhidden );
                    desc228.putReference( idnull, ref1 );
                    ps.app.executeAction( idDlt, desc228 );

            def selectLayerNameMain():
                desc1 =ps.ActionDescriptor();
                ref1 =ps.ActionReference();
                ref1.putName( ps.app.charIDToTypeID( "Lyr " ), "MAIN" );
                desc1.putReference( ps.app.charIDToTypeID( "null" ), ref1 );
                desc1.putBoolean( ps.app.charIDToTypeID( "MkVs" ), False );
                list1 =ps.ActionList();
                list1.putInteger(1);
                desc1.putList( ps.app.charIDToTypeID( "LyrI" ), list1 );
                ps.app.executeAction( ps.app.charIDToTypeID( "slct" ), desc1 );
                
            if actWidth >= cropBaseSize and actHeight >= cropBaseSize:
                

                    
                
                cropToSquare("a")
                ps.echo("artlayer width:",actWidth, "and height:",actHeight," >",cropBaseSize)
     
                


            elif actWidth >= cropBaseSize or actHeight >= cropBaseSize:
                cropToSquare("a")
                ps.echo("artlayer width:",actWidth, "and height:",actHeight," ~~>",cropBaseSize)
                
            else:
                cropToSquare("b")
                ps.echo("artlayer width:",actWidth, "and height:",actHeight," <<<",cropBaseSize)
                
            # delete ohter layers
  
            # select all layer


           
            
            #need use layer bounds

            #if isSRGB:
            

            selectAllLayer()
            applyLockingProtectAll(True)
            applyLockingProtectAll(False)
            showOnly()
            
            # newLayer = ps.active_document.artLayers.add()
            # newLayer.name="--ACTIVE--"
            # ps.active_document.activeLayer = ps.active_document.artLayers.getByName("--ACTIVE--")
            toSmartObject()
            rasterizeLayer()
            #mergeNew()   
            
            #delHideLayer()
            #selectNoneLayer()
            #selectLayerNameMain()
            toSmartObject()

            converToSRGB()
            
            
            
            #delHideLayer()

            #canvas resolution
            # doc_height = ps.active_document.height
            # doc_width = ps.active_document.width
            
        
    
            ps.echo(ps.active_document.activeLayer.bounds,ps.active_document.activeLayer.kind)
            
            
        #ps.app.executeAction(b,descriptor)
    
      
#exportFile(True,True,r"H:\Github\PSB压缩测试文件\a3.psb")
exportFile(True,True,r"E:\文档\Tencent Files\848107860\FileRecv\openFile\test psb\IMG_8004-1.psb")
    
