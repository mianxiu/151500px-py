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

from PySide6.QtWidgets import (QMainWindow, QTextEdit,QWidget,QCheckBox,QLabel,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout)
from PySide6.QtGui import QPalette,QColor
from pathlib import Path
import sys,os

RootPath = ''

def getFiles(path):
        print(path)
        if path != '':
            for filePath in os.listdir(path):
                if filePath.endswith(".tif") or filePath.endswith(".psd") or filePath.endswith(".psb"):
                    print(os.path.join(path, filePath))

def getFilesTraverse(path):
        print(path)
        if path != '':
            for root,dir, files in os.walk(path,topdown=False):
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
        global RootPath
        RootPath = QFileDialog.getOpenFileNames(filter="Images (*.tif *.psd *.psb)")
        print (RootPath[0])

def createFolder():
    print("create Folder:",RootPath)
    if RootPath !='':
        print("create Folder done")
        os.makedirs(RootPath+'/export_',exist_ok=True)
 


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
        
        folderBtn = QPushButton("Folder")
        traverseBtn = QCheckBox("Traverse")

        def FolderBtn():
            if traverseBtn.isChecked():
                print("Traverse:",True)
                showFolderDialog(True)
            else:
                print("Traverse:",False)
                showFolderDialog(False)
                
        folderBtn.clicked.connect(FolderBtn)
        
        fileBtn = QPushButton("Select PSB/PSD/TIFF")
        fileBtn.clicked.connect(showFilesDialog)
        
        listText = QLabel()
        listText.setStyleSheet("border: 1px solid black")
        
        
        
        def compress():
            print(RootPath,"~~~~~")
            createFolder()
        
        doBtn = QPushButton("😨 Compress Export")
        doBtn.clicked.connect(compress)

        layout = QVBoxLayout()
        layout.addWidget(folderBtn)
        layout.addWidget(traverseBtn)
        layout.addWidget(fileBtn)
        layout.addWidget(listText)
        layout.addWidget(doBtn)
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