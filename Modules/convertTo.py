"""Add slate information dynamically."""

# Import built-in modules
from datetime import datetime
import os
from tempfile import mkdtemp

# Import third-party modules

# Import local modules
from photoshop import Session

def exportFile(isSRGB=True,isCompress=True,filePath=''):

    file_path = filePath

    cropBaseSize = 1500
    paddingSize = 10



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
            descriptor = ps.ActionDescriptor
            # to smartobject
            a = ps.app.stringIDToTypeID("newPlacedLayer")
            b =ps.app.stringIDToTypeID("placedLayerConvertToLayers")
            ps.app.executeAction(a,descriptor)

            # for main_layer in layer_set.layers:
            #     ps.echo(main_layer.name,main_layer.bounds)
            
            actLayer_bounds = ps.active_document.activeLayer.bounds
            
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

            def converToSRGB():
                    desc1 = ps.ActionDescriptor();
                    ref1 = ps.ActionReference();
                    ref1.putEnumerated(ps.app.charIDToTypeID( "Dcmn" ),ps.app.charIDToTypeID( "Ordn" ),ps.app.charIDToTypeID( "Trgt" ) );
                    desc1.putReference(ps.app.charIDToTypeID( "null" ), ref1 );
                    desc1.putString(ps.app.charIDToTypeID( "T   " ), """sRGB IEC61966-2.1""" );
                    desc1.putEnumerated(ps.app.charIDToTypeID( "Inte" ),ps.app.charIDToTypeID( "Inte" ),ps.app.charIDToTypeID( "Img " ) );
                    desc1.putBoolean(ps.app.charIDToTypeID( "MpBl" ), True );
                    desc1.putBoolean(ps.app.charIDToTypeID( "Dthr" ), True );
                    desc1.putBoolean(ps.app.charIDToTypeID( "Fltt" ), False );
                    desc1.putBoolean(ps.app.stringIDToTypeID( "rasterizePlaced" ), False );
                    desc1.putInteger(ps.app.charIDToTypeID( "sdwM" ), -1 );
                    ps.app.executeAction(ps.app.stringIDToTypeID( "convertToProfile" ), desc1, ps.DialogModes.DisplayNoDialogs );
        
            def selectAllLayer():
                desc1 = ps.ActionDescriptor();
                ref1 = ps.ActionReference();
                ref1.putEnumerated( ps.app.charIDToTypeID( "Lyr " ), ps.app.charIDToTypeID( "Ordn" ), ps.app.charIDToTypeID( "Trgt" ) );
                desc1.putReference( ps.app.charIDToTypeID( "null" ), ref1 );
                ps.app.executeAction( ps.app.stringIDToTypeID( "selectAllLayers" ), desc1);
                
             # applyLocking
            def applyLockingProtectAll():
                desc1 = ps.ActionDescriptor();
                ref1 = ps.ActionReference();
                ref1.putEnumerated( ps.app.charIDToTypeID( "Lyr " ), ps.app.charIDToTypeID( "Ordn" ), ps.app.charIDToTypeID( "Trgt" ) );
                desc1.putReference( ps.app.charIDToTypeID( "null" ), ref1 );
                desc2 = ps.ActionDescriptor();
                desc2.putBoolean( ps.app.stringIDToTypeID( "protectAll" ), True );
                desc1.putObject( ps.app.stringIDToTypeID( "layerLocking" ), ps.app.stringIDToTypeID( "layerLocking" ), desc2 );
                ps.app.executeAction( ps.app.stringIDToTypeID( "applyLocking" ), desc1, ps.DialogModes.DisplayNoDialogs );
            #
                         # applyLocking
            def applyLockingProtectNone():
                desc1 = ps.ActionDescriptor();
                ref1 = ps.ActionReference();
                ref1.putEnumerated( ps.app.charIDToTypeID( "Lyr " ), ps.app.charIDToTypeID( "Ordn" ), ps.app.charIDToTypeID( "Trgt" ) );
                desc1.putReference( ps.app.charIDToTypeID( "null" ), ref1 );
                desc2 = ps.ActionDescriptor();
                desc2.putBoolean( ps.app.stringIDToTypeID( "protectNone" ), True );
                desc1.putObject( ps.app.stringIDToTypeID( "layerLocking" ), ps.app.stringIDToTypeID( "layerLocking" ), desc2 );
                ps.app.executeAction( ps.app.stringIDToTypeID( "applyLocking" ), desc1, ps.DialogModes.DisplayNoDialogs );
            #
            if actWidth >= cropBaseSize and actHeight >= cropBaseSize:
                ps.echo("artlayer width:",actWidth, "and height:",actHeight," >",cropBaseSize)
                cropToSquare("a")
                selectAllLayer()
                applyLockingProtectAll()
                applyLockingProtectNone()
                
                if isSRGB:
                    converToSRGB()

            elif actWidth >= cropBaseSize or actHeight >= cropBaseSize:
                cropToSquare("a")
                ps.echo("artlayer width:",actWidth, "and height:",actHeight," ~~>",cropBaseSize)
                
            else:
                cropToSquare("b")
                ps.echo("artlayer width:",actWidth, "and height:",actHeight," <<<",cropBaseSize)
                
            # delete ohter layers
  
            # select all layer


            
            #need use layer bounds
        
            #canvas resolution
            # doc_height = ps.active_document.height
            # doc_width = ps.active_document.width
            
        
    
            ps.echo(ps.active_document.activeLayer.bounds,ps.active_document.activeLayer.kind)
            
            
        #ps.app.executeAction(b,descriptor)
    
      
exportFile(True,True,r"H:\Github\PSB压缩测试文件\a3.psb")
    
