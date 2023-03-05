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

from PySide6.QtWidgets import (QMainWindow, QTextEdit,QWidget,QCheckBox,QLabel,QLineEdit,QScrollArea,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout)
from PySide6.QtGui import QPalette,QColor
from pathlib import Path
import sys,os,re
import convertTo


RootPath = ''
exoportDirPathList = []

<<<<<<< Updated upstream
exportDirName = 'export_'
=======
SELECT_FOLDER_PATH = ''
ROOTFILE_PATH =''
EXPORT_DIR_PATH_LIST = []
EXPORT_FILE_PATH_LIST = []

NEED_SHARPEN_ITEM_DICT = {}

EXPORT_DIR_NAME = '--EXPORT'

PATH_LIST_TEXT = ''

SHARPEN_LEVEL_ICON = {
        1:"🔼",
        2:"🔼",
        3:"🔼",
        4:"🔼",
        5:"🔼",
        6:"🔼",
        7:"🔼",
        8:"🔼",
        9:"🔼"
    }

class Work(QThread):

    def __init__(self,parent=None,_isSRGB=True,_isCloseFile=True,_EXPORT_FILE_PATH_LIST=[],_EXPORT_DIR_PATH_LIST=[],_isSaveJPG=True,
                 _isSaveTiff=True,_cropBaseSize=1500,_paddingSize=10,_isPermissive=False,_isCompress=True,_sharpenLevel=[]):
        QThread.__init__(self,parent)
        self.__isSRGB = _isSRGB
        self.__isCloseFile = _isCloseFile
        self.__exportfilePathList = _EXPORT_FILE_PATH_LIST
        self.__exportDirPathList = _EXPORT_DIR_PATH_LIST
        self.__isSaveJPG = _isSaveJPG
        self.__isSaveTiff = _isSaveTiff
        self.__cropBaseSize = _cropBaseSize
        self.__paddingSize = _paddingSize
        self.__isPermissive = _isPermissive
        self.__isCompress = _isCompress
        self.__sharpenLevel =_sharpenLevel

    progress = Signal(tuple,int)
    completed = Signal(str)
    
    def run(self):
        
            print("QThread:", self.__exportfilePathList,"isPermissive:",self.__isPermissive)
            listLength = len(self.__exportfilePathList)
            
            import Modules.convertTo as convertTo
            
            for i in range(listLength):

                # i don't know why need to write 2 events
                #QApplication.processEvents()
                
                c = convertTo.exportFile(
                isSRGB=self.__isSRGB,
                isCloseFile=self.__isCloseFile,
                filePath=self.__exportfilePathList[i],
                exportPath=self.__exportDirPathList[i],
                isSaveJPG=self.__isSaveJPG,
                isSaveTIFF=self.__isSaveTiff,
                cropBaseSize=self.__cropBaseSize,
                paddingSize=self.__paddingSize,
                isAnyoneSets=self.__isPermissive,
                isCompress=self.__isCompress,
                sharpenLevel=self.__sharpenLevel[i]
                )
            
                self.progress.emit(c,i)
                
            if len(self.__exportfilePathList) > 0:
                self.completed.emit(self.__exportDirPathList[0])
            else:
                self.completed.emit("")
>>>>>>> Stashed changes

pathListText = ''

def createFolder(pathOrPathList):
    
    def create(path):
        if pathOrPathList !='':
            print("create Folder done")
            os.makedirs(os.path.join(path),exist_ok=True)
 
    print("create Folder:",pathOrPathList)
    
    if isinstance(pathOrPathList,list):
        for p in pathOrPathList:
            create(os.path.join(p,exportDirName))
    elif isinstance(pathOrPathList,str):
        create(os.path.join(pathOrPathList,exportDirName))
    else:
        return




def getFiles(path):
        #print(path)
        global exoportDirPathList
        if path != '':
            for filePath in os.listdir(path):
                if filePath.endswith(".tif") or filePath.endswith(".psd") or filePath.endswith(".psb"):
                    exportDirPath = os.path.join(path, filePath)
                    exoportDirPathList.append(exportDirPath)
                    print(os.path.join(path, filePath))

def getFilesTraverse(path):
        #print(path)
        global exoportDirPathList
        if path != '':
            for root,subDir, files in os.walk(path,topdown=False):
                #print("@@@",root,subDir)   
                for dir in subDir:
                    exportDirPath = os.path.join(root.replace(RootPath,os.path.join(RootPath,exportDirName)),dir)
                    exoportDirPathList.append(exportDirPath)
                    print('#####',exportDirPath)
                    
                
                for filePath in files:
                    if filePath.endswith(".tif") or filePath.endswith(".psd") or filePath.endswith(".psb"):  
                        print(os.path.join(root,filePath))


def showFolderDialog(traverse:bool):
        global RootPath
        if traverse == True:
            RootPath = QFileDialog.getExistingDirectory()
            print('___',RootPath)
            getFilesTraverse(RootPath)
        else:
            RootPath = QFileDialog.getExistingDirectory()
            print('___',RootPath)
            getFiles(RootPath)
        
        
def showFilesDialog():  
        # use global key to change var 
        global RootPath
        r = QFileDialog.getOpenFileNames(filter="Images (*.tif *.psd *.psb)")
        RootPath = list(map(lambda s:os.path.split(s)[0],r[0]))
        
        print ("$$$",RootPath)

class Color(QWidget):

    def __init__(self, color):
        super(Color, self).__init__()
        self.setAutoFillBackground(True)

        palette = self.palette()
        palette.setColor(QPalette.Window, QColor(color))
        self.setPalette(palette)
        
class MainWindow(QMainWindow):
<<<<<<< Updated upstream
=======
    
    def dragEnterEvent(self, event):
        print("drage-enter")
        if event.mimeData().hasUrls():
            print('has urls')
            event.accept()
        else:
            event.ignore()
            
    def dropEvent(self, event):
        clearExportPathList()
        #lines=[]
        global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST
        
        for url in event.mimeData().urls():
            #lines.append('dropped: %r' % url.toLocalFile())
            p = url.toLocalFile()
            if os.path.isfile(p):   
                exportDirPathCache =os.path.join(os.path.split(p)[0],EXPORT_DIR_NAME)
                exportFilePathCache= p

                EXPORT_DIR_PATH_LIST.append(exportDirPathCache)
                EXPORT_FILE_PATH_LIST.append(exportFilePathCache)
                
                print("is file:",p,exportDirPathCache)
            elif os.path.isdir(p):
                print("is dir:",p)
                getFiles(p)
                      
        self.listPsdRfresh()
    
    def listPsdRfresh(self):
        global NEED_SHARPEN_ITEM_DICT
        updateSharpenList()
        self.listPsd.setEnabled(True)
        self.listPsd.clear()
        self.listPsd.addItems(EXPORT_FILE_PATH_LIST) 
    
    
    def compress(self):
            """ compress button"""

            self.setEnabled(False)

            self.listPsd.setEnabled(False)

            global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST

            createFolder(EXPORT_DIR_PATH_LIST)

            print("File Name Lists: ",EXPORT_FILE_PATH_LIST)

     
            self.progressDialog = QProgressDialog("Please wait..", None, 0, 0, self)
            # work compress thread
            self.work = Work(_isSRGB = self.isSRGB.isChecked(),
            _isCloseFile=self.isCloseFileBtn.isChecked(),
            _EXPORT_FILE_PATH_LIST = EXPORT_FILE_PATH_LIST,
            _EXPORT_DIR_PATH_LIST = EXPORT_DIR_PATH_LIST,
            _isSaveJPG = self.isSaveJpg.isChecked(),
            _isSaveTiff = self.isSaveTiff.isChecked(),
            _cropBaseSize = int(self.clipWidthText.text()),
            _paddingSize = int(self.paddingText.text()),
            _isPermissive = self.isPermissiveBtn.isChecked(),
            _isCompress = self.isCompressBtn.isChecked(),
            _sharpenLevel = NEED_SHARPEN_ITEM_DICT)


            # self.work.finished(deleteProgress)
            self.work.progress.connect(self.compressProgress)
            self.work.completed.connect(self.compressComplete)
            self.work.start()

        
            # open export folder
            

            clearExportPathList()
            self.setEnabled(True)
    
    def compressProgress(self,c,i):
            compressSuccessTextIcon = "✅ "
            compressAnyoneSuccessTextIcon = "🟨 "
            compressMainLayerTextIcon = "🟩 "
            compressFaileTextIcon = "⛔ "
            
            if c[0] == True:
                    if c[1]["IS_MAIN_SET"]:
                        self.listPsd.item(i).setText(compressSuccessTextIcon+self.listPsd.item(i).text())
                    elif c[1]["IS_ANYONE_SET"]:
                        self.listPsd.item(i).setText(compressAnyoneSuccessTextIcon+self.listPsd.item(i).text())
                    elif c[1]["IS_MAIN_LAYER"]:
                        self.listPsd.item(i).setText(compressMainLayerTextIcon+self.listPsd.item(i).text())
                    elif c[1]["IS_NOT_MAIN"]:
                        self.listPsd.item(i).setText(compressFaileTextIcon+self.listPsd.item(i).text())
                    
            elif c[0] == False:
                self.listPsd.item(i).setText(compressFaileTextIcon+self.listPsd.item(i).text())
            else:
                self.listPsd.item(i).setText('❓ '+self.listPsd.item(i).text())
            # QApplication.processEvents()
              
>>>>>>> Stashed changes


    def compressComplete(self,path):
            self.progressDialog.hide()
            os.startfile(path)
            
            # if self.isCompressJpg2zip.isChecked():      
            #     print(self.isCompressJpg2zip.isChecked(),SELECT_FOLDER_PATH)           
            #     import Modules.convertTo as convertTo      
            #     convertTo.exportJpg2Zip()
            
    def __init__(self):
<<<<<<< Updated upstream
        super(MainWindow, self).__init__()
=======
        super().__init__()
        
        self.setAcceptDrops(True)
        self.setWindowTitle("151500PX-Export"+VERSION)
        
        folderBtn = QPushButton("📂 选取文件夹")
        isTraverseBtn = QCheckBox("⚠️包含子文件夹")
        
        tipBtn = QPushButton("📘 说明")
        tipBtn.setMaximumWidth(50)
        
>>>>>>> Stashed changes

        self.setWindowTitle("151500PX-Export")
        
        folderBtn = QPushButton("选取文件夹")
        traverseBtn = QCheckBox("⚠️包含子文件夹")

<<<<<<< Updated upstream
=======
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
        
        
        

        
>>>>>>> Stashed changes
        def FolderBtn():
            if traverseBtn.isChecked():
                print("Traverse:",True)
                showFolderDialog(True)
            else:
                print("Traverse:",False)
                showFolderDialog(False)
            # output log
            listText.setText('\n'.join(exoportDirPathList))
            listText.setMinimumHeight(listText.height()*len(exoportDirPathList))
            print(listText.height(),len(exoportDirPathList))
                
        folderBtn.clicked.connect(FolderBtn)
        
        fileBtn = QPushButton("选PSB/PSD/TIFF文件")
        fileBtn.clicked.connect(showFilesDialog)
        
<<<<<<< Updated upstream
        listText = QLabel("--输出记录--")
        listText.setMinimumWidth(300)
        #listText.setStyleSheet("border: 1px solid black")
=======
        getMoreFileBtn = QPushButton()
        getMoreFileBtn.setIcon(QIcon(":/add_2"))
        getMoreFileBtn.setToolTip("添加更多文件")
 
            
        getMoreFileBtn.clicked.connect(GetMoreFileBtn)
        getMoreFileBtn.setMaximumWidth(24)
        getFileBtn = QPushButton("🅿️ 选PSB/PSD/TIFF文件")
        getFileBtn.clicked.connect(FileBtn)
        
        


    
        def delItems():
            """ delete list items"""
            global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST
            
            itemIndexs = self.listPsd.selectedIndexes()
            print(len(itemIndexs))
            dirPathDict = { i : EXPORT_DIR_PATH_LIST[i] for i in range(0, len(EXPORT_DIR_PATH_LIST) ) }
            filePathDict = { i : EXPORT_FILE_PATH_LIST[i] for i in range(0, len(EXPORT_FILE_PATH_LIST) ) }
            
            for index in itemIndexs:
                i = index.row()
                del dirPathDict[i]
                del filePathDict[i]
                print(dirPathDict,filePathDict,"row",i)
                
            EXPORT_DIR_PATH_LIST = list(dirPathDict.values())
            EXPORT_FILE_PATH_LIST = list(filePathDict.values())
            
            self.listPsd.clear()
            self.listPsd.addItems(EXPORT_FILE_PATH_LIST)
        
        def addSharpenLv():
            itemIndexs = self.listPsd.selectedIndexes()
            for index in itemIndexs:
                i = index.row()
                l = NEED_SHARPEN_ITEM_DICT[i]
                if l<3 : 
                    NEED_SHARPEN_ITEM_DICT[i] = l+1
                    self.listPsd.item(i).setText(self.listPsd.item(i).text()+SHARPEN_LEVEL_ICON[NEED_SHARPEN_ITEM_DICT[i]])
                
            print(NEED_SHARPEN_ITEM_DICT)
        
                
        def delSharpenLv():
            itemIndexs = self.listPsd.selectedIndexes()
            for index in itemIndexs:
                i = index.row()
                l = NEED_SHARPEN_ITEM_DICT[i]
                if l>0 : 
                    NEED_SHARPEN_ITEM_DICT[i] = l-1
                    self.listPsd.item(i).setText(self.listPsd.item(i).text()[:-1])
            print(NEED_SHARPEN_ITEM_DICT)
        def contextMenuEvent(position):
            font =QFont()
            font.setPixelSize(12)
            context = QMenu()
            context.setFont(font)
>>>>>>> Stashed changes
    
        listTextScroll = QScrollArea()
        listTextScroll.setMaximumHeight(60)
        listTextScroll.setWidget(listText)
        # listText.setMaximumHeight(50)
        
        clipWidthLabel = QLabel('W')
        clipWidthText = QLineEdit('1500')
        
        clipHeightLabel = QLabel('H')
        clipHeightText = QLineEdit('1500')
  
        paddingTextLabel = QLabel('Padding')
        paddingText = QLineEdit('10')
        
        clipWidth = QHBoxLayout()
        clipWidth.addWidget(clipWidthLabel)
        clipWidth.addWidget(clipWidthText)
        
        clipHeight = QHBoxLayout()
        clipHeight.addWidget(clipHeightLabel)
        clipHeight.addWidget(clipHeightText)
        
        paddingNum =QHBoxLayout()
        paddingNum.addWidget(paddingTextLabel)
        paddingNum.addWidget(paddingText)
        
        
        isSRGB = QCheckBox("转换成sRGB配置")
        isSRGB.setChecked(True)
        
        isSharpen = QCheckBox("锐化TIFF")
        isSharpen.setChecked(False)
  
        unCompressBtn = QCheckBox("⚠️不压缩") 
        
        
<<<<<<< Updated upstream
        
        def compress():
            
            if traverseBtn.isChecked():
                print("Traverse:",True)
                createFolder(exoportDirPathList)
            else:
                print("Traverse:",False)
                print(RootPath)
                createFolder(RootPath)
                convertTo.exportFile(True,True,RootPath)
=======
        # photoshopProgress = QProgressDialog("🅿️ 等待启动Photoshop...",None,0,0,self)
        # photoshopProgress.setWindowTitle("🅿️ 等待启动Photoshop...")
        # work = Work()
        def compressProgress(self):
            return
            # work.start()
        
            
        compressText = "导出"
        compressBtn = QPushButton(compressText)

        compressBtn.clicked.connect(self.compress)
        
        def justInitMainSets():

            def gray():
                isTraverseBtn.setDisabled(True)
                self.isSRGB.setDisabled(True)
                isSharpen.setDisabled(True)
                self.isCompressBtn.setDisabled(True)
                self.isCompressJpg2zip.setDisabled(True)
                self.isSaveJpg.setDisabled(True)
                self.isSaveTiff.setDisabled(True)
                self.clipWidthText.setDisabled(True)
                self.paddingText.setDisabled(True)
                compressBtn.setText("😨 导出") 

            def default():
                isTraverseBtn.setDisabled(False)
                self.isSRGB.setDisabled(False)
                isSharpen.setDisabled(False)
                self.isCompressBtn.setDisabled(False)
                self.isCompressJpg2zip.setDisabled(False)
                self.isSaveJpg.setDisabled(False)
                self.isSaveTiff.setDisabled(False)
                self.clipWidthText.setDisabled(False)
                self.paddingText.setDisabled(False)
                compressBtn.setText(compressText)
                
            if self.isPermissiveBtn.isChecked():
                gray()
            else: 
                default()
            
        self.isPermissiveBtn = QCheckBox("宽容模式")
        
        switchJustInitMainSetsBtnText1 = "😶 宽容模式"
        switchJustInitMainSetsBtnText2 = "📦 正常模式"
        
        def switchJustInitMainSets():
            if not self.isPermissiveBtn.isChecked():
                    self.isPermissiveBtn.setChecked(True)
                    switchJustInitMainSetsBtn.setText(switchJustInitMainSetsBtnText1)
            else:
                    self.isPermissiveBtn.setChecked(False)
                    switchJustInitMainSetsBtn.setText(switchJustInitMainSetsBtnText2)
                    
        self.isPermissiveBtn.toggled.connect(justInitMainSets)
        
        switchJustInitMainSetsBtn = QPushButton(switchJustInitMainSetsBtnText2)
        switchJustInitMainSetsBtn.clicked.connect(switchJustInitMainSets)
        # add ui
        layout1.addWidget(switchJustInitMainSetsBtn)
        
        
        self.isCloseFileBtn = QCheckBox("自动关闭文档")
        self.isCloseFileBtn.setChecked(True)
        settingVbox = QVBoxLayout()
        settingVbox.addWidget(self.isCloseFileBtn)
        settingDialog =QDialog()
        settingDialog.setLayout(settingVbox)
        settingDialog.setWindowTitle("选项")
        settingDialog.setWindowIcon(QIcon(":/icon"))
        def settingContext():
            p = MainWindow.pos(self)
            settingDialog.move(p)
            settingDialog.exec()   
        settingBtn = QPushButton("⚙️")
        settingBtn.setMaximumWidth(24)

        settingBtn.clicked.connect(settingContext)
        layout1.addWidget(settingBtn)
        
>>>>>>> Stashed changes
            
        
        
<<<<<<< Updated upstream
        compressBtn = QPushButton("😨 Compress Export")
        compressBtn.clicked.connect(compress)
        

        # add ui
        layout = QVBoxLayout()
        layout.addWidget(traverseBtn)
        layout.addWidget(folderBtn)    
        layout.addWidget(fileBtn)
        layout.addWidget(listTextScroll)
=======
        fileLayout = QHBoxLayout()
        fileLayout.addWidget(getFileBtn)
        fileLayout.addWidget(getMoreFileBtn)
        layout.addLayout(fileLayout)
        layout.addWidget(self.listPsd)
        #layout.addWidget(self.isPermissiveBtn)
>>>>>>> Stashed changes
        
        layout2 = QHBoxLayout()
        layout2.addWidget(isSRGB)
        layout2.addWidget(isSharpen)
        layout2.addWidget(unCompressBtn)
        
        
        
        layout3 = QHBoxLayout()
        layout3.addLayout(clipWidth)
        layout3.addLayout(clipHeight)
        layout3.addLayout(paddingNum)
        
        layout.addLayout(layout3)
        layout.addLayout(layout2)
        
        
        layout.addWidget(compressBtn)
        layout.addWidget(Color('red'))
        layout.addWidget(Color('green'))
        layout.addWidget(Color('blue'))

        widget = QWidget()
        widget.setLayout(layout)
        self.setCentralWidget(widget)



  
app = QApplication(sys.argv)

window = MainWindow()
#if the size < current size,is min
window.resize(200,400)
window.show()

app.exec()