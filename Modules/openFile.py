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

from PySide6.QtWidgets import (QMainWindow, QTextEdit,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout)
from PySide6.QtGui import QIcon, QAction
from pathlib import Path
import sys,os

def getFiles(path):
        for filePath in os.listdir(path):
            if filePath.endswith(".tif") or filePath.endswith(".psd") or filePath.endswith(".psb"):
                print(os.path.join(path, filePath))
        
class Example(QMainWindow):

    def __init__(self):
        super().__init__()

        self.initUI()


    def initUI(self):

        self.textEdit = QTextEdit()
        self.setCentralWidget(self.textEdit)
        self.statusBar()


        
        
        folderBtn = QPushButton("Open Folder",self)
        folderBtn.clicked.connect(self.showFolderDialog)
        
        fileBtn = QPushButton("Select File",self)
        fileBtn.clicked.connect(self.showFilesDialog)
        
        # layout
        hbox = QHBoxLayout()
        hbox.addStretch(1)
        hbox.addWidget(folderBtn)
        hbox.addWidget(fileBtn)

        vbox = QVBoxLayout()
        vbox.addStretch(1)
        vbox.addLayout(hbox)

        self.setLayout(vbox)

        self.setGeometry(300, 300, 350, 450)
        self.setWindowTitle('151500PX')
        self.show()




    def showFolderDialog(self):
        fileName = QFileDialog.getExistingDirectory(self,"/home/jana")
        getFiles(fileName)
        
        
    def showFilesDialog(self):
        fileName = QFileDialog.getOpenFileNames(self,("Open Image"), "/home/jana", ("Image Files (*.tif *.psd *.psb)"))
        print (fileName)
    
def main():

    app = QApplication(sys.argv)
    ex = Example()
    sys.exit(app.exec())


if __name__ == '__main__':
    main()