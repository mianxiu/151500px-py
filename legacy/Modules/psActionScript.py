import photoshop.api as ps

_app = None


def _open_photoshop_app():
    try:
        from Modules.photoshopCom import open_application
    except ImportError:
        from photoshopCom import open_application
    return open_application()


def set_app(application):
    global _app
    _app = application
    if _app is not None:
        try:
            _app.displayDialogs = _app.displayDialogs.DisplayNoDialogs
        except Exception:
            pass


def reset_app():
    global _app
    _app = None


def get_app():
    global _app
    if _app is None:
        _app = _open_photoshop_app()
    return _app


class _AppProxy:
    def __getattr__(self, name):
        return getattr(get_app(), name)

    def __setattr__(self, name, value):
        setattr(get_app(), name, value)


app = _AppProxy()

def rasterizeLayer():
    desc1 = ps.ActionDescriptor();
    ref1 = ps.ActionReference();
    ref1.putEnumerated( app.charIDToTypeID( "Lyr " ), app.charIDToTypeID( "Ordn" ), app.charIDToTypeID( "Trgt" ) );
    desc1.putReference( app.charIDToTypeID( "null" ), ref1 );
    app.executeAction( app.stringIDToTypeID( "rasterizeLayer" ), desc1, ps.DialogModes.DisplayNoDialogs );

def converToSRGB():                    
    jsx = r"""
    var doc = app.activeDocument;
    doc.convertProfile("sRGB IEC61966-2.1",Intent.PERCEPTUAL,true,true)
    """
    app.doJavaScript(jsx)

def selectAllLayer():
    desc3 = ps.ActionDescriptor();

    ref3 = ps.ActionReference();
    ref3.putEnumerated( app.charIDToTypeID( "Lyr " ), app.charIDToTypeID( "Ordn" ), app.charIDToTypeID( "Trgt" ) );
    desc3.putReference( app.charIDToTypeID( "null" ), ref3 );
    app.executeAction( app.stringIDToTypeID( "selectAllLayers" ), desc3);
    
    
    # applyLocking
def applyLockingProtectAll(isProtectAll:bool):
    typeStringID = "protectAll" if isProtectAll is True else "protectNone"
                            
    desc7 = ps.ActionDescriptor();
    ref9 = ps.ActionReference();
    ref9.putEnumerated( app.charIDToTypeID( "Lyr " ), app.charIDToTypeID( "Ordn" ), app.charIDToTypeID( "Trgt" ) );
    desc7.putReference( app.charIDToTypeID( "null" ), ref9 );
    desc2 = ps.ActionDescriptor();
    desc2.putBoolean( app.stringIDToTypeID( typeStringID ), True );
    desc7.putObject( app.stringIDToTypeID( "layerLocking" ), app.stringIDToTypeID( "layerLocking" ), desc2 );
    app.executeAction( app.stringIDToTypeID( "applyLocking" ), desc7, ps.DialogModes.DisplayNoDialogs );
#

def selectNoneLayer():
        desc0 = ps.ActionDescriptor();
        ref11 = ps.ActionReference();
        ref11.putEnumerated(app.charIDToTypeID( "Lyr " ),app.charIDToTypeID( "Ordn" ),app.charIDToTypeID( "Trgt" ) );
        desc0.putReference(app.charIDToTypeID( "null" ), ref11 );
        app.executeAction( app.stringIDToTypeID( "selectNoLayers" ), desc0, ps.DialogModes.DisplayNoDialogs );
#

def mergeNew():
    jsx=r"""
        var idMrgtwo = charIDToTypeID( "Mrg2" );
        var desc28 = new ActionDescriptor();

        if( app.activeDocument.layers.length > 1){
            executeAction( idMrgtwo, desc28, DialogModes.NO );
        }
        
    """
    app.doJavaScript(jsx)

def showOnly():
    jsx=r"""
        var desc1 = new ActionDescriptor();
        var list1 = new ActionList();
        var ref1 = new ActionReference();
        ref1.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
        list1.putReference( ref1 );
        desc1.putList( charIDToTypeID( "null" ), list1 );
        desc1.putBoolean( charIDToTypeID( "TglO" ), true );
        executeAction( charIDToTypeID( "Shw " ), desc1, DialogModes.NO );
    """
    app.doJavaScript(jsx)
    
def hasFocus():
    desc1 = ps.ActionDescriptor();
    desc1.putBoolean( app.stringIDToTypeID( "active" ), True );
    desc1.putBoolean( app.stringIDToTypeID( "dontRecord" ), True );
    desc1.putBoolean( app.stringIDToTypeID( "forceNotify" ), True );
    app.executeAction( app.stringIDToTypeID( "hostFocusChanged" ), desc1);
    
def delHideLayer():
    jsx=r"""
        var desc1 = new ActionDescriptor();
        var ref1 = new ActionReference();
        ref1.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), stringIDToTypeID( "hidden" ) );
        desc1.putReference( charIDToTypeID( "null" ), ref1 );
        try{
        executeAction( charIDToTypeID( "Dlt " ), desc1, DialogModes.NO );
        }catch(e){}
    """
    app.doJavaScript(jsx)

def delBackgroundLayer():
    jsx=r"""
        function jsx(){
            doc = app.activeDocument
            layers=doc.layers
            firstLayer = layers[layers.length-1]
            
            if(firstLayer.isBackgroundLayer){
            
                //l = doc.artLayers.add()
                //l.name="MAIN"
                doc.activeLayer = firstLayer

                var desc1 = new ActionDescriptor();
                var ref1 = new ActionReference();
                ref1.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
                desc1.putReference( charIDToTypeID( "null" ), ref1 );
                var list1 = new ActionList();
                list1.putInteger( 1 );
                desc1.putList( charIDToTypeID( "LyrI" ), list1 );
                executeAction( charIDToTypeID( "Dlt " ), desc1, DialogModes.NO );

                }
        }

        app.activeDocument.suspendHistory ("DeleteBG", "jsx()")
    """
    app.doJavaScript(jsx)

def unLockAllLayerExceptBG():
    jsx=r"""
        function jsx(){
            var desc1 = new ActionDescriptor();
            var ref1 = new ActionReference();
            ref1.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
            desc1.putReference( charIDToTypeID( "null" ), ref1 );
            executeAction( stringIDToTypeID( "selectAllLayers" ), desc1, DialogModes.NO );
            
            var desc2 = new ActionDescriptor();
            var ref2 = new ActionReference();
            ref2.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
            desc2.putReference( charIDToTypeID( "null" ), ref2 );
            var desc3 = new ActionDescriptor();
            desc3.putBoolean( stringIDToTypeID( "protectAll" ), true );
            desc2.putObject( stringIDToTypeID( "layerLocking" ), stringIDToTypeID( "layerLocking" ), desc3 );
            executeAction( stringIDToTypeID( "applyLocking" ), desc2, DialogModes.NO );
            
            var desc4 = new ActionDescriptor();
            var ref3 = new ActionReference();
            ref3.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
            desc4.putReference( charIDToTypeID( "null" ), ref3 );
            var desc5 = new ActionDescriptor();
            desc5.putBoolean( stringIDToTypeID( "protectNone" ), true );
            desc4.putObject( stringIDToTypeID( "layerLocking" ), stringIDToTypeID( "layerLocking" ), desc5 );
            executeAction( stringIDToTypeID( "applyLocking" ), desc4, DialogModes.NO );
            
            var desc6 = new ActionDescriptor();
            var ref4 = new ActionReference();
            ref4.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
            desc6.putReference( charIDToTypeID( "null" ), ref4 );
            executeAction( stringIDToTypeID( "selectNoLayers" ), desc6, DialogModes.NO );

        }

        app.activeDocument.suspendHistory ("UnLockAllLayer(excpet BG)", "jsx()")
    """
    app.doJavaScript(jsx)

def selectLayerNameMAIN():
    jsx=r"""
      function select(){
      doc =   app.activeDocument
      a =doc.artLayers.add()
      a.name = "----active----"
      doc.artLayers.getByName("----active----").remove()
      doc.activeLayer= doc.artLayers.getByName("MAIN")
      }
    app.activeDocument.suspendHistory ("Select MAIN Layer", "select()")
    """
    app.doJavaScript(jsx)


def selectLaySetNameMAIN():
    jsx=r"""
      function select(){
      doc = app.activeDocument
      a =doc.artLayers.add()
      a.name = "----active----"
      doc.artLayers.getByName("----active----").remove()
      doc.activeLayer= doc.layerSets.getByName("MAIN")
      }
    app.activeDocument.suspendHistory ("Select MAIN Set", "select()")
    """
    app.doJavaScript(jsx)

def newBackground():
    jsx=r"""
        function jsx(){
            doc = app.activeDocument
            layers=doc.layers

            if(!layers[layers.length-1].isBackgroundLayer){

                l = doc.artLayers.add()
                l.name="--BG--"

                var desc1 = new ActionDescriptor();
                var ref1 = new ActionReference();
                ref1.putClass( charIDToTypeID( "BckL" ) );
                desc1.putReference( charIDToTypeID( "null" ), ref1 );
                var ref2 = new ActionReference();
                ref2.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
                desc1.putReference( charIDToTypeID( "Usng" ), ref2 );
                executeAction( charIDToTypeID( "Mk  " ), desc1, DialogModes.NO );
                
                var desc2= new ActionDescriptor();
                desc2.putEnumerated( charIDToTypeID( "Usng" ), charIDToTypeID( "FlCn" ), charIDToTypeID( "Wht " ) );
                desc2.putUnitDouble( charIDToTypeID( "Opct" ), charIDToTypeID( "\#Prc" ), 100.000000 );
                desc2.putEnumerated( charIDToTypeID( "Md  " ), charIDToTypeID( "BlnM" ), charIDToTypeID( "Nrml" ) );
                executeAction( charIDToTypeID( "Fl  " ), desc2, DialogModes.NO );

            }

        }

        app.activeDocument.suspendHistory ("CreateBG", "jsx()")
    """
    app.doJavaScript(jsx)


def loadAtnFile(atnFilePath):
    target = _open_photoshop_app()
    set_app(target)
    target.load(atnFilePath)


def toSmartObject():
    jsx=r"""
        var idnewPlacedLayer = stringIDToTypeID( "newPlacedLayer" );
        executeAction( idnewPlacedLayer, undefined, DialogModes.NO );
    """
    app.doJavaScript(jsx)

def mergeVis():
    jsx="""
    var idMrgV = charIDToTypeID( "MrgV" );
    executeAction( idMrgV, undefined, DialogModes.NO );
"""
    app.doJavaScript(jsx)

def sharpen(sharpenLevel):
    jsx='''
    function jsx(){
        
            for(var i=0;i<=%s;i++){
                
                if(i==1){
                    executeAction( charIDToTypeID( "CpTL" ), undefined, DialogModes.NO );   
                         
                    var desc1 = new ActionDescriptor();
                    desc1.putUnitDouble( charIDToTypeID( "Rds " ), charIDToTypeID( "\#Pxl" ), 1.000000 );
                    executeAction( charIDToTypeID( "HghP" ), desc1, DialogModes.NO );
            
                    var desc2 = new ActionDescriptor();
                    var ref1 = new ActionReference();
                    ref1.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
                    desc2.putReference( charIDToTypeID( "null" ), ref1 );
                    var desc3 = new ActionDescriptor();
                    desc3.putEnumerated( charIDToTypeID( "Md  " ), charIDToTypeID( "BlnM" ), charIDToTypeID( "Ovrl" ) );
                    desc2.putObject( charIDToTypeID( "T   " ), charIDToTypeID( "Lyr " ), desc3 );
                    executeAction( charIDToTypeID( "setd" ), desc2, DialogModes.NO );
                    
                    // set activeLayer name
                    var desc11 = new ActionDescriptor();
                    var ref11 = new ActionReference();
                    ref11.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
                    desc11.putReference( charIDToTypeID( "null" ), ref11 );
                    var desc21 = new ActionDescriptor();
                    desc21.putString( charIDToTypeID( "Nm  " ), """MAIN""" );
                    desc11.putObject( charIDToTypeID( "T   " ), charIDToTypeID( "Lyr " ), desc21 );
                    executeAction( charIDToTypeID( "setd" ), desc11, DialogModes.NO );
                    
                }else if(i>1){
                    executeAction( charIDToTypeID( "CpTL" ), undefined, DialogModes.NO ); 
                    var desc11 = new ActionDescriptor();
                    var ref11 = new ActionReference();
                    ref11.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
                    desc11.putReference( charIDToTypeID( "null" ), ref11 );
                    var desc21 = new ActionDescriptor();
                    desc21.putString( charIDToTypeID( "Nm  " ), """MAIN""" );
                    desc11.putObject( charIDToTypeID( "T   " ), charIDToTypeID( "Lyr " ), desc21 );
                    executeAction( charIDToTypeID( "setd" ), desc11, DialogModes.NO );
                            }
                    }              
            }  
        app.activeDocument.suspendHistory ("Sharpen", "jsx()")
    '''%(sharpenLevel)
    app.doJavaScript(jsx)

def showSIZE():
    """show name is "SIZE" layer"""
    jsx = r"""
    var desc1 = new ActionDescriptor();
    var list1 = new ActionList();
    var ref1 = new ActionReference();
    ref1.putName( charIDToTypeID( "Lyr " ), "SIZE" );
    list1.putReference( ref1 );
    desc1.putList( charIDToTypeID( "null" ), list1 );
    executeAction( charIDToTypeID( "Shw " ), desc1, DialogModes.NO );
    """
    app.doJavaScript(jsx)

def transformLayer(widthScalePer,heightScalePer):
    jsx = """
        var desc1 = new ActionDescriptor();
        desc1.putEnumerated( charIDToTypeID( "FTcs" ), charIDToTypeID( "QCSt" ), charIDToTypeID( "Qcsa" ) );
        var desc2 = new ActionDescriptor();
        desc2.putUnitDouble( charIDToTypeID( "Hrzn" ), charIDToTypeID( "#Pxl" ), 0.000000 );
        desc2.putUnitDouble( charIDToTypeID( "Vrtc" ), charIDToTypeID( "#Pxl" ), 0.000000 );
        desc1.putObject( charIDToTypeID( "Ofst" ), charIDToTypeID( "Ofst" ), desc2 );
        desc1.putUnitDouble( charIDToTypeID( "Wdth" ), charIDToTypeID( "#Prc" ), %s );
        desc1.putUnitDouble( charIDToTypeID( "Hght" ), charIDToTypeID( "#Prc" ), %s );
        var desc3 = new ActionDescriptor();
        var ref1 = new ActionReference();
        ref1.putIdentifier( charIDToTypeID( "Lyr " ), 213 );
        desc3.putReference( charIDToTypeID( "From" ), ref1 );
        var ref2 = new ActionReference();
        ref2.putIdentifier( charIDToTypeID( "Lyr " ), 213 );
        desc3.putReference( charIDToTypeID( "T   " ), ref2 );
        desc1.putObject( stringIDToTypeID( "replaceLayer" ), charIDToTypeID( "Trnf" ), desc3 );
        executeAction( charIDToTypeID( "Trnf" ), desc1, DialogModes.NO );
        """%(widthScalePer,heightScalePer)
    app.doJavaScript(jsx)
    
    
def AllArtlayerOrLaysetToSmartObjInGroup():
        """ before use must select to MAIN layerSet """
        jsx="""
        //
        function groupById(id) {
            var desc1 = new ActionDescriptor();
            var ref1 = new ActionReference();
            ref1.putClass(stringIDToTypeID("layerSection"));
            desc1.putReference(charIDToTypeID("null"), ref1);
            var ref2 = new ActionReference();
            // layer,id
            ref2.putIdentifier(charIDToTypeID("Lyr "), id);
            desc1.putReference(charIDToTypeID("From"), ref2);
            executeAction(charIDToTypeID("Mk  "), desc1, DialogModes.NO);
        }   
        function selectById(id) {
            var desc1 = new ActionDescriptor();
            var ref1 = new ActionReference();
            ref1.putIdentifier(charIDToTypeID("Lyr "), id);
            desc1.putReference(charIDToTypeID("null"), ref1);
            desc1.putBoolean(charIDToTypeID("MkVs"), false);
            executeAction(charIDToTypeID("slct"), desc1, DialogModes.NO);
        }
        function toSmartObject() {
        var idnewPlacedLayer = stringIDToTypeID("newPlacedLayer");
        executeAction(idnewPlacedLayer, undefined, DialogModes.NO);
        }
        // before use must select MAIN group
        doc = activeDocument;
        M = doc.activeLayer;

        MKind = M.kind;
        MName = M.name;
       
        MChildLayers = M.layers;
        MChildLayerLength = MChildLayers.length;

        var clipParentIndex = [];
        var clipIsBegin = false;
        var normalLayerIndex = [];

        for (var i = 0; i < MChildLayerLength; i++) {
        layer = MChildLayers[i];
        layerName = layer.name;
        layerGrouped = layer.grouped;
        layerKind = layer.kind;

        if (layerGrouped == true) {
            clipIsBegin = true;
        } else {
            clipIsBegin = false;
        }
        if (i > 0 && clipIsBegin == true) {
            afterLayer = MChildLayers[i + 1];
            if (afterLayer.grouped == false || afterLayer.grouped == undefined) {
            clipParentIndex.push(afterLayer.id);
            i += 1;
            }
            // close clip end
            clipIsBegin = false;
        }
        $.writeln(layerName, "|", layer.kind, "|", layer.grouped, "|layerId: ", layer.id);
        // not smartobj layer
        if ((layerKind == LayerKind.NORMAL && layerGrouped == false) || layerKind == undefined) {
            normalLayerIndex.push(layer.id);
        }
        }
        for (var k = 0; k < normalLayerIndex.length; k++) {
        selectById(normalLayerIndex[k]);
        toSmartObject();
        }
        for (var j = 0; j < clipParentIndex.length; j++) {
        groupById(clipParentIndex[j]);
        toSmartObject();
        } 
        """
        app.doJavaScript(jsx)