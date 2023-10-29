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

function selectById(id){
var desc1 = new ActionDescriptor();
var ref1 = new ActionReference();
ref1.putIdentifier(charIDToTypeID("Lyr "), id);
desc1.putReference( charIDToTypeID( "null" ), ref1 );
desc1.putBoolean( charIDToTypeID( "MkVs" ), false );
//var list1 = new ActionList();//
//list1.putInteger( 105 );
//desc1.putList( charIDToTypeID( "LyrI" ), list1 );
executeAction( charIDToTypeID( "slct" ), desc1, DialogModes.NO );
    
    }

function toSmartObject() {
  // =======================================================
  var idnewPlacedLayer = stringIDToTypeID("newPlacedLayer");
  executeAction(idnewPlacedLayer, undefined, DialogModes.NO);
}

// before use must select MAIN group
doc = activeDocument;
M = doc.activeLayer;

MKind = M.kind;
MName = M.name;
$.writeln(MKind);
MChildLayers = M.layers;
MChildLayerLength = MChildLayers.length;

var clipParentIndex = [];
var clipIsBegin = false;
var normalLayerIndex =[]

for (var i = 0; i < MChildLayerLength; i++) {
  layer = MChildLayers[i];
  layerName = layer.name;
  layerGrouped = layer.grouped;
  layerKind =layer.kind
  
  if (layerGrouped == true) {
    clipIsBegin = true;
  } else {
    clipIsBegin = false;
  }
  if (i > 0 && clipIsBegin == true) {
    afterLayer = MChildLayers[i + 1];
    if (afterLayer.grouped == false || afterLayer.grouped == undefined) {
      clipParentIndex.push(afterLayer.id);
      i+=1
    }
    // close clip end
    clipIsBegin = false;
    //$.writeln(layerName,"|",layer.kind,"|",layer.grouped,"|layerId: ",layer.id,"|afterId: ",afterLayer)
  }
  $.writeln(layerName, "|", layer.kind, "|", layer.grouped, "|layerId: ", layer.id);
// not smartobj layer
if((layerKind == LayerKind.NORMAL && layerGrouped == false)|| layerKind == undefined){
    normalLayerIndex.push(layer.id);
    }
}
for (var k = 0; k < normalLayerIndex.length; k++) {
  selectById(normalLayerIndex[k])
  toSmartObject();
}


for (var j = 0; j < clipParentIndex.length; j++) {
  groupById(clipParentIndex[j]);
  toSmartObject();
}


$.writeln(clipParentIndex,"|",normalLayerIndex);
