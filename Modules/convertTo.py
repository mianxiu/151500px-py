"""Add slate information dynamically."""

# Import built-in modules
from datetime import datetime
import os
from tempfile import mkdtemp

# Import third-party modules

# Import local modules
from photoshop import Session



file_path = r"H:\Github\PSB压缩测试文件\a3.psb"

def checkMAINlayerSet(file_path):
    return

def mergeToSmartLayer(ps:Session):
    
    return

        # weight and height
def getSize(layer):
    
    
    return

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
        
        ps.echo("w:",actWidth,"h:",actHeight)
        
        #need use layer bounds
        ps.active_document.crop(bounds=[-10,170,340,1070])
        #canvas resolution
        doc_height = ps.active_document.height
        doc_width = ps.active_document.width
        
        

   
        ps.echo(ps.active_document.activeLayer.bounds,ps.active_document.activeLayer.kind)
        
        
        #ps.app.executeAction(b,descriptor)
    
      
        
    
