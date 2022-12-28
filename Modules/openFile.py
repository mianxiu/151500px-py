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

from PySide6.QtWidgets import (QMainWindow, QTextEdit,QWidget,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout)
from PySide6.QtGui import QPalette,QColor
from pathlib import Path
import sys,os

def getFiles(path):
        for filePath in os.listdir(path):
            if filePath.endswith(".tif") or filePath.endswith(".psd") or filePath.endswith(".psb"):
                print(os.path.join(path, filePath))
        

def showFolderDialog():
        fileName = QFileDialog.getExistingDirectory()
        getFiles(fileName)
        
        
def showFilesDialog():
        fileName = QFileDialog.getOpenFileNames(filter="Images (*.tif *.psd *.psb)")
        print (fileName)
        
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
        folderBtn.clicked.connect(showFolderDialog)
        
        fileBtn = QPushButton("Select PSB/PSD/TIFF")
        fileBtn.clicked.connect(showFilesDialog)

        layout = QVBoxLayout()
        layout.addWidget(folderBtn)
        layout.addWidget(fileBtn)
        layout.addWidget(Color('red'))
        layout.addWidget(Color('green'))
        layout.addWidget(Color('blue'))

        widget = QWidget()
        widget.setLayout(layout)
        self.setCentralWidget(widget)



  
app = QApplication(sys.argv)

window = MainWindow()
window.show()

app.exec_()