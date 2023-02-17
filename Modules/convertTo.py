"""Add slate information dynamically."""

# Import built-in modules
from datetime import datetime
import os,time
from tempfile import mkdtemp

# Import third-party modules

# Import local modules
from photoshop import Session

def exportFile(isSRGB=True,isCompress=True,filePath='',exportPath='',isSaveTIFF=True,isSaveJPG=True):

    PSBFilePath = filePath

    cropBaseSize = 1500
    paddingSize = 10

    def toSmartObject():
            descriptor = ps.ActionDescriptor
            # to smartobject
            a = ps.app.stringIDToTypeID("newPlacedLayer")
            b =ps.app.stringIDToTypeID("placedLayerConvertToLayers")
            ps.app.executeAction(a,descriptor)


    with Session(PSBFilePath, action="open") as ps:

        try:
            layer_set = ps.active_document.layerSets.getByName("MAIN")
        except:
            ps.echo(ps.active_document.name,"NO MAIN ERROR")
        else:
            layer_set = ps.active_document.layerSets.getByName("MAIN")
            #select active layer
            ps.active_document.activeLayer =layer_set 
            
                
            ps.echo(layer_set.layers.length)
            
            # Start up Photoshop application and set units to px
            start_ruler_units = ps.app.preferences.rulerUnits
            ps.app.preferences.rulerUnits = ps.Units.Pixels
  
            toSmartObject()
            # for main_layer in layer_set.layers:
            #     ps.echo(main_layer.name,main_layer.bounds)
            
            actLayer_bounds = ps.active_document.activeLayer.bounds
            
            artLayerWidth = actLayer_bounds[2]-actLayer_bounds[0]
            artLayerHeight = actLayer_bounds[3]-actLayer_bounds[1]
            
            ps.echo(ps.active_document.activeLayer.name,"w:",artLayerWidth,"h:",artLayerHeight)
            
            
            #
            def cropToSquare(type):
                
                if artLayerWidth>artLayerHeight:
                    
                    leftPadding = paddingSize
                    topPadding = ((artLayerWidth+2*paddingSize) - artLayerHeight)/2

                    ps.echo("horizontal leftPadding",leftPadding,"topPadding",topPadding)
                    
                elif artLayerWidth < artLayerHeight:
                    
                    leftPadding = ((artLayerHeight+2*paddingSize) - artLayerWidth)/2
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
                    leftMargin = (cropBaseSize-artLayerWidth)/2
                    topMargin = (cropBaseSize-artLayerHeight)/2
                    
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
            
            def newBackground():
                jsx=r"""
                var desc1 = new ActionDescriptor();
                var ref1 = new ActionReference();
                ref1.putClass( charIDToTypeID( "BckL" ) );
                desc1.putReference( charIDToTypeID( "null" ), ref1 );
                var ref2 = new ActionReference();
                ref2.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
                desc1.putReference( charIDToTypeID( "Usng" ), ref2 );
                executeAction( charIDToTypeID( "Mk  " ), desc1, DialogModes.NO );
                """
                ps.app.doJavaScript(jsx)
            
            
            
            #need use layer bounds

            toSmartObject()
            selectAllLayer()
            applyLockingProtectAll(True)
            applyLockingProtectAll(False)
            showOnly()
            
 
            # toSmartObject()
            # rasterizeLayer()
            # #mergeNew()   

            selectLayerNameMain()
            toSmartObject()
            if isSRGB:
                converToSRGB()          
            
            
            # document size
            doc = ps.app.activeDocument
            canvasWidth = doc.width
            canvasHeight = doc.height
            ps.echo("canvasWidth:",canvasWidth,"canvasHeight",canvasHeight,"actLayer_bound",actLayer_bounds)
            
            
            if any(map(lambda b:b<=0,actLayer_bounds)) or any(map(lambda b:b>=canvasWidth,actLayer_bounds)) and abs(canvasWidth-canvasHeight) <= 2 :
                ps.echo("Is detail file",artLayerWidth,artLayerHeight)
                doc.resizeImage(cropBaseSize,cropBaseSize,doc.resolution)
                
                ps.echo("artlayer width:",artLayerWidth, "and height:",artLayerHeight)

                return
            else:
                if artLayerWidth >= cropBaseSize and artLayerHeight >= cropBaseSize: 
                    cropToSquare("a")
                    ps.echo("artlayer width:",artLayerWidth, "and height:",artLayerHeight," >",cropBaseSize)

                elif artLayerWidth >= cropBaseSize or artLayerHeight >= cropBaseSize:
                    cropToSquare("a")
                    ps.echo("artlayer width:",artLayerWidth, "and height:",artLayerHeight," ~~>",cropBaseSize)     
                else:
                    cropToSquare("b")
                    ps.echo("artlayer width:",artLayerWidth, "and height:",artLayerHeight," <<<",cropBaseSize)
                    
                doc.resizeImage(cropBaseSize,cropBaseSize,doc.resolution)
            # Make sure to set the ruler units prior to creating the document.
            ps.app.preferences.rulerUnits = start_ruler_units
  
            # create BG
            bg =  ps.app.activeDocument.artLayers.add()
            bg.name = "BG"
            newBackground()
            
          
            ps.echo(ps.active_document.activeLayer.bounds,ps.active_document.activeLayer.kind)
            
            
        #ps.app.executeAction(b,descriptor)
    
      
#exportFile(True,True,r"H:\Github\PSB压缩测试文件\a3.psb")
    
