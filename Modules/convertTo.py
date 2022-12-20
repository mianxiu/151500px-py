"""Add slate information dynamically."""

# Import built-in modules
from datetime import datetime
import os
from tempfile import mkdtemp

# Import third-party modules

# Import local modules
from photoshop import Session

file_path = "H:\Github\PSB压缩测试文件\\a.psb"

with Session(file_path, action="open", auto_close=True) as ps:

    try:
        layer_set = ps.active_document.layerSets.getByName("MAIN")
    except:
        ps.echo(ps.active_document.name,"NO MAIN ERROR")
    else:
        layer_set = ps.active_document.layerSets.getByName("MAIN")
        for layer in layer_set.layers:
            ps.echo(layer.name)
    
