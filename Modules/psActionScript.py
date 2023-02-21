import photoshop.api as ps
app = ps.Application()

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
    desc1 = ps.ActionDescriptor();
    list1 = ps.ActionList();
    ref1 = ps.ActionReference();
    ref1.putName(app.charIDToTypeID( "Lyr " ), "MAIN" );
    list1.putReference( ref1 );
    desc1.putList(app.charIDToTypeID( "null" ), list1 );
    desc1.putBoolean(app.charIDToTypeID( "TglO" ), True );
    app.executeAction(app.charIDToTypeID( "Shw " ), desc1, ps.DialogModes.DisplayNoDialogs );
    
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
        executeAction( charIDToTypeID( "Dlt " ), desc1, DialogModes.NO );
    """
    app.doJavaScript(jsx)

def delBackgroundLayer():
    jsx=r"""
        function jsx(){
            doc = app.activeDocument
            layers=doc.layers


            if(layers[layers.length-1].isBackgroundLayer){
            
                l = doc.artLayers.add()
                l.name="MAIN"
                doc.activeLayer = layers[layers.length-1]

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

def selectLayerNameMain():
    desc1 =ps.ActionDescriptor();
    ref1 =ps.ActionReference();
    ref1.putName( app.charIDToTypeID( "Lyr " ), "MAIN" );
    desc1.putReference( app.charIDToTypeID( "null" ), ref1 );
    desc1.putBoolean( app.charIDToTypeID( "MkVs" ), False );
    list1 =ps.ActionList();
    list1.putInteger(1);
    desc1.putList( app.charIDToTypeID( "LyrI" ), list1 );
    app.executeAction( app.charIDToTypeID( "slct" ), desc1 );

def selectLaySetNameMAIN():
    jsx=r'''
        var desc1 = new ActionDescriptor();
        var ref1 = new ActionReference();
        ref1.putEnumerated( charIDToTypeID( "Lyr " ), charIDToTypeID( "Ordn" ), charIDToTypeID( "Trgt" ) );
        desc1.putReference( charIDToTypeID( "null" ), ref1 );
        var desc2 = new ActionDescriptor();
        desc2.putString( charIDToTypeID( "Nm  " ), """MAIN""" );
        desc1.putObject( charIDToTypeID( "T   " ), charIDToTypeID( "Lyr " ), desc2 );
        executeAction( charIDToTypeID( "setd" ), desc1, DialogModes.NO );
    '''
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

            }

        }

        app.activeDocument.suspendHistory ("CreateBG", "jsx()")
    """
    app.doJavaScript(jsx)


def loadAtnFile(atnFilePath):
    app = ps.Application()
    try:      
        app.load(atnFilePath)
        return
    except:
        return
    else:
        return