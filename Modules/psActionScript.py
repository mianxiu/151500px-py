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

        if(app.activeDocument.Layers.length >1){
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
        idDlt =app.charIDToTypeID( "Dlt " );
        desc228 = ps.ActionDescriptor();
        idnull =app.charIDToTypeID( "null" );
        ref1 = ps.ActionReference();
        idLyr =app.charIDToTypeID( "Lyr " );
        idOrdn =app.charIDToTypeID( "Ordn" );
        idhidden = app.stringIDToTypeID( "hidden" );
        ref1.putEnumerated( idLyr, idOrdn, idhidden );
        desc228.putReference( idnull, ref1 );
        app.executeAction( idDlt, desc228 );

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
    app.doJavaScript(jsx)

