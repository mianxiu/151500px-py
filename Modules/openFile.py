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
import sys,os,re
import convertTo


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
                    exportDirPathList.append(os.path.join(path, exportDirName))
                    exportFilePathList.append(os.path.join(path, filePath))
                    #RootFilePath = exportDirPathList
                    print('GetFiles(exportFilePathList)',os.path.join(path, filePath))

def getFilesTraverse(path):
        #print(path)
        global exportDirPathList,RootFilePath,exportFilePathList
        RootFilePath = list(())
        if path != '':
            for root,subDir, files in os.walk(path,topdown=False):
                
                # print("@@@",root,subDir)   
                # for dir in subDir:
                #     exportDirPath = os.path.join(root.replace(RootPath,os.path.join(RootPath,exportDirName)),dir)
                #     exportDirPathList.append(exportDirPath)
                #     #RootFilePath = exportDirPathList
                #     #print('+++++Traverse',exportDirPath)
                #     #print(RootFilePath)
                    
                #
                
                for fileName in files:
                    if fileName.endswith(".tif") or fileName.endswith(".psd") or fileName.endswith(".psb"):  
                        
                        r = f"{SelectFolderPath}.{exportDirName}"
                        isHasFileDirPath = re.search(r,root)
                                        
                        # don't traverse export dir
                        if isHasFileDirPath is None: 
                            
                            print('ROOT: ',root,"FileName: ",fileName,"Is Has File Dir Path: ",isHasFileDirPath)
                            
                            exportDirPathCache = root.replace(path,os.path.join(SelectFolderPath,exportDirName))
                            exportDirPathList.append(exportDirPathCache)    
                            #print('replace: ',exportDirPathCache)
                            exportFilePathList.append(os.path.join(root,fileName))
                        else:
                            print('//////',root,fileName,isHasFileDirPath,r)


def showFolderDialog(traverse:bool):
        global SelectFolderPath
        if traverse == True:
            SelectFolderPath = QFileDialog.getExistingDirectory()
            print('SelectFolder(Traverse): ',SelectFolderPath)
            getFilesTraverse(SelectFolderPath)
        else:
            SelectFolderPath = QFileDialog.getExistingDirectory()
            print('SelectFolder: ',SelectFolderPath)
            getFiles(SelectFolderPath)
        
        
def showFilesDialog():  
        # use global key to change var 
        global exportDirPathList,exportFilePathList
        r = QFileDialog.getOpenFileNames(filter="Images (*.tif *.psd *.psb)")
        print("r:",r)
        exportDirPathList = list(map(lambda s:os.path.join(os.path.split(s)[0],exportDirName),r[0]))
        exportFilePathList= list(r[0])
        print ("Export Dir Name: ",exportDirPathList,'Has Files: ',exportFilePathList)

class Color(QWidget):

    def __init__(self, color):
        super(Color, self).__init__()
        self.setAutoFillBackground(True)

        palette = self.palette()
        palette.setColor(QPalette.Window, QColor(color))
        self.setPalette(palette)
        
class MainWindow(QMainWindow):

    def __init__(self):
        super(MainWindow, self).__init__()

        self.setWindowTitle("151500PX-Export")
        
        folderBtn = QPushButton("选取文件夹")
        traverseBtn = QCheckBox("⚠️包含子文件夹")

        def FolderBtn():
            if traverseBtn.isChecked():
                print("Traverse:",True)
                showFolderDialog(True)
            else:
                print("Traverse:",False)
                showFolderDialog(False)
            # output log
            listText.setText('\n'.join(exportDirPathList))
            listText.setMinimumHeight(listText.height()*len(exportDirPathList))
            print("LogsWindow:",listText.height(),len(exportDirPathList))
                
        folderBtn.clicked.connect(FolderBtn)
        
        fileBtn = QPushButton("选PSB/PSD/TIFF文件")
        fileBtn.clicked.connect(showFilesDialog)
        
        listText = QLabel("--输出记录--")
        listText.setMinimumWidth(300)
        #listText.setStyleSheet("border: 1px solid black")
    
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
        
        
        
        def compress():
            global exportDirPathList,exportFilePathList
            # if traverseBtn.isChecked():
            #     #print("Traverse:",True)
            #     createFolder(exportDirPathList)
            #     #for i in exportFilePathList:
            #         #convertTo.exportFile(True,True,i)
            #     exportDirPathList = []
            #     exportFilePathList = []
            # else:
                #print("Traverse:",False)
                #print("Root Path: ",exportDirPathList)
            createFolder(exportDirPathList)
                        
            print("File Name Lists: ",exportFilePathList)
            for i in range(len(exportFilePathList)):
                #file_path = os.path.join(SelectFolderPath[i],RootFilePath[i])
                export_path = os.path.join(exportDirPathList[i],exportDirName)
                convertTo.exportFile(True,True,exportFilePathList[i],export_path)
                
            exportDirPathList = []
            exportFilePathList = []
     
        
        
        compressBtn = QPushButton("😨 Compress Export")
        compressBtn.clicked.connect(compress)
        

        # add ui
        layout = QVBoxLayout()
        layout.addWidget(traverseBtn)
        layout.addWidget(folderBtn)    
        layout.addWidget(fileBtn)
        layout.addWidget(listTextScroll)
        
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