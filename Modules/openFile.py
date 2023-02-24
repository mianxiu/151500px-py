# file: file_dialog.py
#!/usr/bin/python

"""
ZetCode PyQt6 tutorial

In this example, we select a file with a
QFileDialog and display its contents
in a QTextEdit.

Author: Jan Bodnar
Website: zetcode.com
"""

from PySide6.QtWidgets import (QMainWindow, QListWidget,QWidget,QCheckBox,QLabel,QLineEdit,QDialog,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout,QMessageBox,QMenu)
from PySide6.QtGui import QPixmap,QIntValidator,QIcon,QFont,QAction
from PySide6.QtCore import QTemporaryDir,QFile,Qt
from PySide6.QtNetwork import QLocalServer,QLocalSocket
import sys,os,re
import convertTo
import psActionScript
import Modules.rc_resources as rc_resources


SelectFolderPath = ''
RootFilePath =''
exportDirPathList = []
exportFilePathList = []

exportDirName = '--EXPORT'

pathListText = ''

def createFolder(pathOrPathList):
    
    print("wait for create",pathOrPathList)
    
    def create(path):
        if pathOrPathList !='':
            print("create Folder done",path)
            os.makedirs(os.path.join(path,"TIFF"),exist_ok=True)
    
    # print("create Folder:",pathOrPathList)
    
    if isinstance(pathOrPathList,list):
        for p in pathOrPathList:
            create(p)

def getFiles(path):
        #print(path)
        global exportDirPathList,RootFilePath,exportFilePathList
        if path != '':
            for filePath in os.listdir(path):
                if filePath.endswith(".tif") or filePath.endswith(".psd") or filePath.endswith(".psb"):
                    d = os.path.join(path, exportDirName).replace("\\","/")
                    f = os.path.join(path, filePath).replace("\\","/")
                    exportDirPathList.append(d)
                    exportFilePathList.append(f)
                    #RootFilePath = exportDirPathList
                    print('GetFiles(exportFilePathList)',f)


def getFilesTraverse(path):
        #print(path)
        global exportDirPathList,RootFilePath,exportFilePathList
        RootFilePath = list(())
        if path != '' :
            for root,subDir, files in os.walk(path,topdown=False):          
                for fileName in files:
                    if fileName.endswith(".tif") or fileName.endswith(".psd") or fileName.endswith(".psb"):  
                        
                        r = f"{SelectFolderPath}.{exportDirName}"
                        isHasFileDirPath = re.search(r,root)
                                        
                        # don't traverse export dir
                        if isHasFileDirPath is None: 
                            
                            print('ROOT: ',root,"FileName: ",fileName,"Is Has File Dir Path: ",isHasFileDirPath)
                            
                            d = root.replace(path,os.path.join(SelectFolderPath,exportDirName)).replace("\\","/")
                            f = os.path.join(root,fileName).replace("\\","/")
                            
                            exportDirPathList.append(d)  
                            exportFilePathList.append(f)
                        else:
                            print('//////',root,fileName,isHasFileDirPath,r)

def showFolderDialog(traverse:bool):
        global SelectFolderPath
        if traverse == True:
            SelectFolderPath = QFileDialog.getExistingDirectory()
            print('SelectFolder(Traverse): ',SelectFolderPath)
            if len(SelectFolderPath) > 0: getFilesTraverse(SelectFolderPath)
        else:
            SelectFolderPath = QFileDialog.getExistingDirectory()
            print('SelectFolder: ',SelectFolderPath)
            if len(SelectFolderPath) > 0: getFiles(SelectFolderPath)
        

def showFilesDialog():  
        # use global key to change var 
        global exportDirPathList,exportFilePathList
        r = QFileDialog.getOpenFileNames(filter="Images (*.tif *.psd *.psb)")
        print("r:",r)
        exportDirPathListCache = list(map(lambda s:os.path.join(os.path.split(s)[0],exportDirName),r[0]))
        exportFilePathListCache= list(r[0])

        exportDirPathList+=exportDirPathListCache
        exportFilePathList+=exportFilePathListCache
        
        print ("Export Dir Name: ",exportDirPathList,'Has Files: ',exportFilePathList)

def clearExportPathList():
    global exportDirPathList,exportFilePathList
    exportDirPathList = []
    exportFilePathList = []

def DeduplicationExportPathList():
    global exportDirPathList,exportFilePathList

    exportDirPathListCache= []
    exportFilePathLisCache = []

    for index,f in enumerate(exportFilePathList):
        if f not in exportFilePathLisCache:
            exportFilePathLisCache.append(f)
            exportDirPathListCache.append(exportDirPathList[index])

    # deduplication
    # exportDirPathListCache.sort(key=exportDirPathList.index)
    # exportFilePathLisCache.sort(key=exportFilePathList.index)

    exportDirPathList = exportDirPathListCache
    exportFilePathList = exportFilePathLisCache

    print("dir len: ",len(exportDirPathList),"file len: ",len(exportFilePathList))

class ListWeight(QListWidget):
    def __init__(self):
        super().__init__()

class MainWindow(QMainWindow):

    def __init__(self):
        super().__init__()

        self.setWindowTitle("151500PX-Export")
        
        folderBtn = QPushButton("📂 选取文件夹")
        isTraverseBtn = QCheckBox("⚠️包含子文件夹")
        
        tipBtn = QPushButton("📘 说明")
        tipBtn.setMaximumWidth(50)
        

        

        def insertAtn():
            dir = QTemporaryDir()
            if dir.isValid():
                p = os.path.join(dir.path(),'20230221.atn')
                print(p)
                QFile.copy(":/atn",p)
                psActionScript.loadAtnFile(p)

        def loadPhotoshopAtn():
            font = QFont()
            font.setPixelSize(12)
            atnDlg = QMessageBox()
            atnDlg.setWindowIcon(QIcon(":/icon"))
            atnDlg.setFont(font)
            atnDlg.setWindowTitle("导入PS动作")
            atnDlg.setText("导入初始化MAIN动作到PS里（PS内打开动作面板）？")
            atnDlg.setStandardButtons(QMessageBox.Ok | QMessageBox.Cancel)
            res = atnDlg.exec()
            if res == QMessageBox.Ok:
                print(res)
                insertAtn()
                


        
        
        insertPhotoshopAtnBtn = QPushButton("📝 导入动作")
        insertPhotoshopAtnBtn.setToolTip("写入初始化MAIN动作（PS内打开动作面板）")
        insertPhotoshopAtnBtn.setMaximumWidth(80)
        insertPhotoshopAtnBtn.clicked.connect(loadPhotoshopAtn)
        

        isAnyoneFirstSets = QCheckBox("批量初始化")
        

        def openTip():
            dlg = QDialog()
            dlg.setWindowIcon(QIcon(":/icon"))
            labelImg = QLabel()
            labelImg.setPixmap(QPixmap(":/tip"))
            labelImg.setMinimumSize(500,500)
            l = QVBoxLayout()
            l.addWidget(labelImg)
            
            
            dlg.setLayout(l)
            dlg.setWindowTitle("PSD/PSB/TIFF文件图层结构说明")
            dlg.exec()
            return
        
        tipBtn.clicked.connect(openTip)
        
        layout1 = QHBoxLayout()
        layout1.addWidget(isTraverseBtn)
        #layout1.addWidget(isJustInitMainSets)
        layout1.addWidget(insertPhotoshopAtnBtn)
        layout1.addWidget(tipBtn)
        
        
        
        def listPsdRfresh():
            listPsd.setEnabled(True)
            listPsd.clear()
            listPsd.addItems(exportFilePathList) 
        
        def FolderBtn():
            clearExportPathList()
            print("Traverse:",isTraverseBtn.isChecked())
            showFolderDialog(isTraverseBtn.isChecked())
            listPsdRfresh()
            # output log
            print("LogsWindow:",listPsd.height(),len(exportDirPathList))
        
        # get more files
        def GetMoreFileBtn():
            showFilesDialog()
            DeduplicationExportPathList()
            listPsdRfresh()
        def FileBtn():        
            clearExportPathList()
            showFilesDialog()
            listPsdRfresh()
            
        folderBtn.clicked.connect(FolderBtn)
        
        
        getMoreFileBtn = QPushButton()
        getMoreFileBtn.setIcon(QIcon(":/add_2"))
        getMoreFileBtn.setToolTip("添加更多文件")
 
            
        getMoreFileBtn.clicked.connect(GetMoreFileBtn)
        getMoreFileBtn.setMaximumWidth(24)
        getFileBtn = QPushButton("🅿️ 选PSB/PSD/TIFF文件")
        getFileBtn.clicked.connect(FileBtn)
        

        def delItems():
            global exportDirPathList,exportFilePathList
            
            itemIndexs = listPsd.selectedIndexes()
            print(len(itemIndexs))
            dirPathDict = { i : exportDirPathList[i] for i in range(0, len(exportDirPathList) ) }
            filePathDict = { i : exportFilePathList[i] for i in range(0, len(exportFilePathList) ) }
            
            for index in itemIndexs:
                i = index.row()
                del dirPathDict[i]
                del filePathDict[i]
                print(dirPathDict,filePathDict,"row",i)
                
            exportDirPathList = list(dirPathDict.values())
            exportFilePathList = list(filePathDict.values())
            
            listPsd.clear()
            listPsd.addItems(exportFilePathList)
            

        def contextMenuEvent(position):
            font =QFont()
            font.setPixelSize(12)
            
            context = QMenu()
            context.setFont(font)
            
            d = QAction("删除")
            d.setIcon(QIcon(":/del"))
            d.triggered.connect(delItems)
            context.addAction(d)
            context.exec(listPsd.mapToGlobal(position))

        listPsd = QListWidget()
        listPsd.setSelectionMode(QListWidget.ExtendedSelection)
        listPsd.setContextMenuPolicy(Qt.CustomContextMenu)
        listPsd.customContextMenuRequested.connect(contextMenuEvent)

        
        
        clipOnlyInt = QIntValidator(1500,10000)

        clipWidthLabel = QLabel('输出宽高')
        clipWidthText = QLineEdit('1500')
        clipWidthText.setValidator(clipOnlyInt)
        clipWidthText.setToolTip("范围：1500-10000（默认：1500）")

        paddingOnlyInt = QIntValidator(0,200)
        paddingTextLabel = QLabel('内边距')
        paddingText = QLineEdit('10')
        paddingText.setToolTip("范围：0-200（默认：10）")
        paddingText.setValidator(paddingOnlyInt)
        
        clipWidth_height = QHBoxLayout()
        clipWidth_height.addWidget(clipWidthLabel)
        clipWidth_height.addWidget(clipWidthText)
        
        paddingNum =QHBoxLayout()
        paddingNum.addWidget(paddingTextLabel)
        paddingNum.addWidget(paddingText)
        
        
        isSRGB = QCheckBox("转换成sRGB配置")
        isSRGB.setChecked(True)
        
        isSharpen = QCheckBox("锐化TIFF")
        isSharpen.setChecked(False)
  
        isCompressBtn = QCheckBox("压缩")
        isCompressBtn.setChecked(True)
        isCompressBtn.setToolTip("❗ 不压缩可能会因为源文件过大无法裁剪")
        

        
        def compress():
            listPsd.setEnabled(False)

            global exportDirPathList,exportFilePathList

            createFolder(exportDirPathList)

            print("File Name Lists: ",exportFilePathList)
            
    
            listLength = len(exportFilePathList)

            compressSuccessTextIcon = "✅ "
            compressAnyoneSuccessTextIcon = "🟨 "
            compressMainLayerTextIcon = "🟩 "
            compressFaileTextIcon = "⛔ "

            for i in range(listLength):

                # i don't know why need to write 2 events
                QApplication.processEvents()
                
    
                c = convertTo.exportFile(isSRGB.isChecked(),
                isCompressBtn.isChecked(),
                exportFilePathList[i],
                exportDirPathList[i],
                isSaveJPG=isSaveJpg.isChecked(),
                isSaveTIFF=isSaveTiff.isChecked(),
                cropBaseSize=int(clipWidthText.text()),
                paddingSize=int(paddingText.text()),
                isAnyoneSets=isAnyoneFirstSets.isChecked()
                )

                
                
                if c[0] == True:

                    if c[1]["IS_MAIN_SET"]:
                        listPsd.item(i).setText(compressSuccessTextIcon+listPsd.item(i).text())
                    elif c[1]["IS_ANYONE_SET"]:
                        listPsd.item(i).setText(compressAnyoneSuccessTextIcon+listPsd.item(i).text())
                    elif c[1]["IS_MAIN_LAYER"]:
                        listPsd.item(i).setText(compressMainLayerTextIcon+listPsd.item(i).text())
                    elif c[1]["IS_NOT_MAIN"]:
                        listPsd.item(i).setText(compressFaileTextIcon+listPsd.item(i).text())
                    
                elif c[0] == False:
                    listPsd.item(i).setText(compressFaileTextIcon+listPsd.item(i).text())
                else:
                    print("restart photoshop")
                QApplication.processEvents()
              
            if isCompressJpg2zip.isChecked() and not isAnyoneFirstSets.isChecked():
                print(isCompressJpg2zip.isChecked(),SelectFolderPath)
                convertTo.exportJpg2Zip()

            
            # open export folder
            os.startfile(exportDirPathList[0])

            clearExportPathList()
            
            

        compressText = "😨 导出"
        compressBtn = QPushButton(compressText)

        compressBtn.clicked.connect(compress)
        
        def justInitMainSets():

            def gray():
                isTraverseBtn.setDisabled(True)
                isSRGB.setDisabled(True)
                isSharpen.setDisabled(True)
                isCompressBtn.setDisabled(True)
                isCompressJpg2zip.setDisabled(True)
                isSaveJpg.setDisabled(True)
                isSaveTiff.setDisabled(True)
                clipWidthText.setDisabled(True)
                paddingText.setDisabled(True)
                compressBtn.setText("⚠ 只初始化为MAIN组") 

            def default():
                isTraverseBtn.setDisabled(False)
                isSRGB.setDisabled(False)
                isSharpen.setDisabled(False)
                isCompressBtn.setDisabled(False)
                isCompressJpg2zip.setDisabled(False)
                isSaveJpg.setDisabled(False)
                isSaveTiff.setDisabled(False)
                clipWidthText.setDisabled(False)
                paddingText.setDisabled(False)
                compressBtn.setText(compressText)
            if isAnyoneFirstSets.isChecked():
                gray()
            else: 
                default()
            

        
        switchJustInitMainSetsBtnText1 = "😶 宽容模式"
        switchJustInitMainSetsBtnText2 = "📦 正常模式"
        
        def switchJustInitMainSets():
            if not isAnyoneFirstSets.isChecked():
                    isAnyoneFirstSets.setChecked(True)
                    switchJustInitMainSetsBtn.setText(switchJustInitMainSetsBtnText1)
            else:
                    isAnyoneFirstSets.setChecked(False)
                    switchJustInitMainSetsBtn.setText(switchJustInitMainSetsBtnText2)
                    
        isAnyoneFirstSets.toggled.connect(justInitMainSets)
        
        switchJustInitMainSetsBtn = QPushButton(switchJustInitMainSetsBtnText2)
        switchJustInitMainSetsBtn.clicked.connect(switchJustInitMainSets)
        # add ui
        layout1.addWidget(switchJustInitMainSetsBtn)
        
        layout = QVBoxLayout()
        layout.addLayout(layout1)
        layout.addWidget(folderBtn)
        
        fileLayout = QHBoxLayout()
        fileLayout.addWidget(getFileBtn)
        fileLayout.addWidget(getMoreFileBtn)
        layout.addLayout(fileLayout)
        layout.addWidget(listPsd)
        
        layout2 = QHBoxLayout()
        layout2.addWidget(isSRGB)
        # shrpen
        #layout2.addWidget(isSharpen)
        
        isCompressJpg2zip = QCheckBox("💼 压缩JPG为ZIP")
        isCompressJpg2zip.setChecked(True)
        layout2.addWidget(isCompressBtn)
        layout2.addWidget(isCompressJpg2zip)

        layout3 = QHBoxLayout()
        layout3.addLayout(clipWidth_height)
        layout3.addLayout(paddingNum)
    
        
        
        
        
        saveLabel = QLabel("导出格式")
        saveLabel.setFixedWidth(50)
        isSaveJpg = QCheckBox("JPG")
        isSaveJpg.setChecked(True)
        isSaveJpg.setFixedWidth(40)
        isSaveTiff = QCheckBox("TIFF")
        isSaveTiff.setChecked(True)
        isSaveTiff.setFixedWidth(50)
        
        layout4=QHBoxLayout()
        layout4.addWidget(saveLabel)
        layout4.addWidget(isSaveJpg)
        layout4.addWidget(isSaveTiff)
        layout4.addWidget(compressBtn)
        
        
        
        layout.addLayout(layout3)
        layout.addLayout(layout2)
        layout.addLayout(layout4)

        widget = QWidget()
        widget.setLayout(layout)
        self.setCentralWidget(widget)


try:

    app = QApplication(sys.argv)
    serverName = "151500px-export-server"
    sokect = QLocalSocket()
    sokect.connectToServer(serverName)

    if sokect.waitForConnected(500):
            app.quit()
            print("151500px-export app is running")
    else:
        localServer = QLocalServer()
        localServer.listen(serverName)

        window = MainWindow()

        font = QFont()
        font.setPixelSize(12)
        window.setFont(font)
        window.setWindowIcon(QIcon(":/icon"))
        window.resize(200,400)
        window.show()

        app.exec()
except:
    print("someting has wrrong")
    pass