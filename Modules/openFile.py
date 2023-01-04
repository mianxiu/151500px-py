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

from PySide6.QtWidgets import (QMainWindow, QTextEdit,QWidget,QCheckBox,QLabel,QLineEdit,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout)
from PySide6.QtGui import QPalette,QColor
from pathlib import Path
import sys,os,re

RootPath = ''
exoportDirPathList = []

exportDirName = 'export_'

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

    def __init__(self):
        super(MainWindow, self).__init__()

        self.setWindowTitle("My App")
        
        folderBtn = QPushButton("选取文件夹")
        traverseBtn = QCheckBox("⚠️包含子文件夹")

        def FolderBtn():
            if traverseBtn.isChecked():
                print("Traverse:",True)
                showFolderDialog(True)
            else:
                print("Traverse:",False)
                showFolderDialog(False)
                
        folderBtn.clicked.connect(FolderBtn)
        
        fileBtn = QPushButton("选PSB/PSD/TIFF文件")
        fileBtn.clicked.connect(showFilesDialog)
        
        listText = QLabel()
        listText.setStyleSheet("border: 1px solid black")
        
        clipWidthLabel = QLabel('Width')
        clipWidthText = QLineEdit('1500')
        clipWidth = QVBoxLayout()
        clipWidth.addWidget(clipWidthLabel)
        clipWidth.addWidget(clipWidthText)
        
        clipHeightText = QLineEdit('1500')
        paddingText = QLineEdit('10')
        
        isSRGB = QCheckBox("to sRGB")
        isSRGB.setChecked(True)
  
        unCompressBtn = QCheckBox("⚠️unCompress")
        
                
        def compress():
            
            if traverseBtn.isChecked():
                print("Traverse:",True)
                createFolder(exoportDirPathList)
            else:
                print("Traverse:",False)
                print(RootPath)
                createFolder(RootPath)
            
        
        compressBtn = QPushButton("😨 Compress Export")
        compressBtn.clicked.connect(compress)


        # add ui
        layout = QVBoxLayout()
        layout.addWidget(traverseBtn)
        layout.addWidget(folderBtn)    
        layout.addWidget(fileBtn)
        layout.addWidget(listText)
        
        layout2 = QHBoxLayout()
        layout2.addWidget(isSRGB)
        layout2.addWidget(unCompressBtn)
        
        
        
        layout3 = QHBoxLayout()
        layout3.addLayout(clipWidth)
        layout3.addWidget(clipHeightText)
        layout3.addWidget(paddingText)
        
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
window.show()

app.exec()