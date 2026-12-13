# file: file_dialog.py
#!/usr/bin/python


from PySide6.QtWidgets import (QMainWindow, QListWidget,QWidget,QCheckBox,QLabel,QLineEdit,QDialog,
        QFileDialog, QApplication,QPushButton,QHBoxLayout,QVBoxLayout,QMessageBox,QMenu,QProgressDialog,QScrollArea)
from PySide6.QtGui import QPixmap,QIntValidator,QIcon,QFont,QAction
from PySide6.QtCore import QTemporaryDir,QFile,Qt,QThread,Signal
from PySide6.QtNetwork import QLocalServer,QLocalSocket
import sys,os,re

import Modules.rc_resources as rc_resources
from Modules.exportSettings import resolve_destinations
from Modules.exportSettingsPanel import ExportSettingsPanel
#todo
#todo MAIN子组内的调整图层转智能对象后失效
#todo 细节图压缩后保留了过多无效内容
WINDOW_TITILE="151500PX-Export "
VERSION = " "+"Beta 2026-12-12"
ISUAC = " [UAC]"

PS_CONNECT_TEST = {
    "IS_UAC":False,
    "IS_CONNECT":False,
}

SELECT_FOLDER_PATH = ''
ROOTFILE_PATH =''
EXPORT_DIR_PATH_LIST = []
EXPORT_FILE_PATH_LIST = []

NEED_SHARPEN_ITEM_DICT = {}

EXPORT_DIR_NAME = '--EXPORT'

PATH_LIST_TEXT = ''

EXTEND_NAME= {
    "PSD":"PSD",
    "PSB":"PSB",
    "TIFF":"TIF"
}

EXTEND_NAME_STR = (EXTEND_NAME["PSB"],EXTEND_NAME["PSD"],EXTEND_NAME["TIFF"])
# todo write sharpen info to meta info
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

class CHECK(QMainWindow):

    def __init__(self):
        super().__init__()
   

  
def CONNECT_CHECK_DIALOG():
    cmd = "使用UAC模式：{}，连接PS：{}".format(PS_CONNECT_TEST["IS_UAC"],PS_CONNECT_TEST["IS_CONNECT"])
    subprocess.run(['echo', cmd], shell=True)
    
    l = QVBoxLayout()
    q = QLabel(cmd)
    q.setMinimumWidth(400)
    q.setMaximumHeight(0)
    l.addWidget(q)

    check_window = CHECK()
    font = QFont()

    check_window.setWindowIcon(QIcon(":/icon"))
    check_window.setWindowTitle(cmd)
    check_window.setCentralWidget(q)
    check_window.show()
    time.sleep(5)



appSokect = QLocalSocket()
appLocalServer = QLocalServer()

import time,ctypes,subprocess,sys

def checkConnectPs():
    global PS_CONNECT_TEST
    
    def main():   
        print("I'm an admin now.")
    print("checking...")
    
    if not ctypes.windll.shell32.IsUserAnAdmin():
            print("not an admin, restarting...") 
            
            
            
            import testWithUac as t

            PS_CONNECT_TEST["IS_CONNECT"] = t.IS_CONNECT
            
            if not t.IS_CONNECT:
                #subprocess.run(["launcher.exe", sys.executable, "Modules/testWithUac.py"])
                s = subprocess.check_output(["launcher.exe", "testWithUac.exe"])
                     
                if r"True\r\n" in str(s):
                    print("UAC Output: ",s)
                    PS_CONNECT_TEST["IS_UAC"] = True
                    PS_CONNECT_TEST["IS_CONNECT"] = True
                    
            CONNECT_CHECK_DIALOG()
            argv = sys.argv
            if r".exe" in str(argv):       
                subprocess.run(sys.argv) 
            else:
                subprocess.run([sys.executable, *sys.argv])

    else:
            main()

# class Work(QThread):
#     _signal =Signal(int)
    
#     def __init__(self):
#         super().__init__()
#     def run(self):
#         #MainWindow.compress(MainWindow)
#         self._signal.emit()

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

def getFiles(selectPath):
        #print(path)
        global EXPORT_DIR_PATH_LIST,ROOTFILE_PATH,EXPORT_FILE_PATH_LIST
        if selectPath != '':
            for filePath in os.listdir(selectPath):
                extNameCache = filePath.upper()
                if extNameCache.endswith(EXTEND_NAME_STR):
                    rootDirName = os.path.split(selectPath)[1]
                    d = os.path.join(selectPath,rootDirName+EXPORT_DIR_NAME).replace("\\","/")
                    f = os.path.join(selectPath, filePath).replace("\\","/")
                    EXPORT_DIR_PATH_LIST.append(d)
                    EXPORT_FILE_PATH_LIST.append(f)
                  
                    print('GetFiles(exportFilePathList)',f)


def getFilesTraverse(path):
        #print(path)
        global EXPORT_DIR_PATH_LIST,ROOTFILE_PATH,EXPORT_FILE_PATH_LIST
        ROOTFILE_PATH = list(())
        if path != '' :
            for root,subDir, files in os.walk(path,topdown=False):          
                for fileName in files:
                    extNameCache = fileName.upper()
                    if extNameCache.endswith(EXTEND_NAME_STR):  
                        r = f"{SELECT_FOLDER_PATH}.{EXPORT_DIR_NAME}"
                        isHasFileDirPath = re.search(r,root)
                                        
                        # don't traverse export dir
                        if isHasFileDirPath is None: 
                            
                            print('ROOT: ',root,"FileName: ",fileName,"Is Has File Dir Path: ",isHasFileDirPath)
                            rootDirName = os.path.split(SELECT_FOLDER_PATH)[1]
                            d = root.replace(path,os.path.join(SELECT_FOLDER_PATH,rootDirName+EXPORT_DIR_NAME)).replace("\\","/")
                            f = os.path.join(root,fileName).replace("\\","/")
                            
                            EXPORT_DIR_PATH_LIST.append(d)  
                            EXPORT_FILE_PATH_LIST.append(f)
                        else:
                            print('//////',root,fileName,isHasFileDirPath,r)

def showFolderDialog(traverse:bool):
        global SELECT_FOLDER_PATH
        if traverse == True:
            SELECT_FOLDER_PATH = QFileDialog.getExistingDirectory()
            print('SelectFolder(Traverse): ',SELECT_FOLDER_PATH)
            if len(SELECT_FOLDER_PATH) > 0: getFilesTraverse(SELECT_FOLDER_PATH)
        else:
            SELECT_FOLDER_PATH = QFileDialog.getExistingDirectory()
            print('SelectFolder: ',SELECT_FOLDER_PATH)
            if len(SELECT_FOLDER_PATH) > 0: getFiles(SELECT_FOLDER_PATH)
        

def showFilesDialog():  
        # use global key to change var 
        global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST
        r = QFileDialog.getOpenFileNames(filter="Images (*.tif *.psd *.psb)")
        print("r:",r)
        exportDirPathListCache = list(map(lambda s:os.path.join(
            os.path.split(s)[0],
            os.path.split(os.path.split(s)[0])[1]+
            EXPORT_DIR_NAME),r[0]))
        exportFilePathListCache= list(r[0])

        EXPORT_DIR_PATH_LIST+=exportDirPathListCache
        EXPORT_FILE_PATH_LIST+=exportFilePathListCache
        
        print ("Export Dir Name: ",EXPORT_DIR_PATH_LIST,'Has Files: ',EXPORT_FILE_PATH_LIST)

def clearExportPathList():
    global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST
    EXPORT_DIR_PATH_LIST = []
    EXPORT_FILE_PATH_LIST = []

def DeduplicationExportPathList():
    global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST

    exportDirPathListCache= []
    exportFilePathLisCache = []

    for index,f in enumerate(EXPORT_FILE_PATH_LIST):
        if f not in exportFilePathLisCache:
            exportFilePathLisCache.append(f)
            exportDirPathListCache.append(EXPORT_DIR_PATH_LIST[index])

    # deduplication
    # exportDirPathListCache.sort(key=exportDirPathList.index)
    # exportFilePathLisCache.sort(key=exportFilePathList.index)

    EXPORT_DIR_PATH_LIST = exportDirPathListCache
    EXPORT_FILE_PATH_LIST = exportFilePathLisCache

    print("dir len: ",len(EXPORT_DIR_PATH_LIST),"file len: ",len(EXPORT_FILE_PATH_LIST))

def updateSharpenList():
    for i in range(len(EXPORT_FILE_PATH_LIST)):
        NEED_SHARPEN_ITEM_DICT[i] = None
        


class MainWindow(QMainWindow):
    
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
                rootDirName = os.path.split(os.path.split(p)[0])[1]
                exportDirPathCache =os.path.join(
                    os.path.split(p)[0],
                   rootDirName+EXPORT_DIR_NAME)
                exportFilePathCache= p
                extNameCache = p.upper()

                if extNameCache.endswith(EXTEND_NAME_STR):

                    print(extNameCache[0])
                    EXPORT_DIR_PATH_LIST.append(exportDirPathCache)
                    EXPORT_FILE_PATH_LIST.append(exportFilePathCache)
                    
                    print("is file:",p,exportDirPathCache)
            elif os.path.isdir(p):
                print("is dir:",p)
                getFiles(p)
                      
        self.listPsdRfresh()
    
    def listPsdRfresh(self):
        global NEED_SHARPEN_ITEM_DICT
        previous = {path: NEED_SHARPEN_ITEM_DICT.get(i)
                    for i, path in enumerate(getattr(self, "_listed_paths", []))}
        NEED_SHARPEN_ITEM_DICT = {i: previous.get(path)
                                  for i, path in enumerate(EXPORT_FILE_PATH_LIST)}
        self._listed_paths = list(EXPORT_FILE_PATH_LIST)
        self.listPsd.setEnabled(True)
        self.listPsd.clear()
        self.listPsd.addItems([path + SHARPEN_LEVEL_ICON[1] * (NEED_SHARPEN_ITEM_DICT[i] or 0)
                               for i, path in enumerate(EXPORT_FILE_PATH_LIST)])
        
    def compress(self):
            if not EXPORT_FILE_PATH_LIST:
                QMessageBox.information(self, "导出", "请先选择要导出的文件。")
                return
            try:
                settings = self.exportSettings.values()
                output_paths = resolve_destinations(EXPORT_DIR_PATH_LIST, settings)
                targets = [os.path.normcase(os.path.abspath(os.path.join(path, os.path.splitext(os.path.basename(source))[0])))
                           for source, path in zip(EXPORT_FILE_PATH_LIST, output_paths)]
                if len(targets) != len(set(targets)):
                    raise ValueError("本批次存在同名输出，请分别导出或调整输出文件夹。")
            except ValueError as error:
                QMessageBox.warning(self, "检查导出设置", str(error))
                return
            self.exportSettings.persist()
            try:
                self._export_files(output_paths, settings)
            except Exception as error:
                QMessageBox.warning(self, "导出失败", str(error))
            finally:
                self.setEnabled(True)
                self.listPsd.setEnabled(True)

    def _export_files(self, output_paths, settings):
            import Modules.convertTo as convertTo
            preflight = getattr(convertTo, "preflight_photoshop", None)
            if callable(preflight):
                preflight()

            self.setEnabled(False)

            self.listPsd.setEnabled(False)

            global EXPORT_DIR_PATH_LIST,EXPORT_FILE_PATH_LIST

            createFolder(output_paths)

            print("File Name Lists: ",EXPORT_FILE_PATH_LIST)
            
    
            listLength = len(EXPORT_FILE_PATH_LIST)

            compressSuccessTextIcon = "✅ "
            compressAnyoneSuccessTextIcon = "🟨 "
            compressMainLayerTextIcon = "🟩 "
            compressFaileTextIcon = "⛔ "

            skipped = []
            boundary_errors = []
            connection_error = ""
            unexpected_errors = []
            
            for i in range(listLength):

                # i don't know why need to write 2 events
                QApplication.processEvents()
                
    
                c = convertTo.exportFile(isSRGB=self.isSRGB.isChecked(),
                isCloseFile=self.isCloseFileBtn.isChecked(),
                filePath=EXPORT_FILE_PATH_LIST[i],
                exportPath=output_paths[i],
                isSaveJPG=self.isSaveJpg.isChecked(),
                isSaveTIFF=self.isSaveTiff.isChecked(),
                cropBaseSize=int(self.clipWidthText.text()),
                paddingSize=int(self.paddingText.text()),
                isAnyoneSets=self.isAnyoneFirstSets.isChecked(),
                isCompress=self.isCompressBtn.isChecked(),
                sharpenLevel=(settings["sharpen"] if NEED_SHARPEN_ITEM_DICT.get(i) is None
                              else NEED_SHARPEN_ITEM_DICT[i]),
                isCompressSoureImageToMinSize=self.isCompressSourceToMini.isChecked(),
                exportSettings=settings
                )

                
                
                if c[1].get("CONNECTION_ERROR"):
                    reason = c[1].get("MESSAGE", "无法连接 Photoshop")
                    self.listPsd.item(i).setText("⛔ 连接失败 " + self.listPsd.item(i).text())
                    self.listPsd.item(i).setToolTip(reason)
                    connection_error = reason
                    QApplication.processEvents()
                    break
                elif c[1].get("SKIPPED_ENLARGEMENT"):
                    reason = c[1]["MESSAGE"]
                    self.listPsd.item(i).setText("⏭ 已跳过（需要放大） " + self.listPsd.item(i).text())
                    self.listPsd.item(i).setToolTip(reason)
                    skipped.append(EXPORT_FILE_PATH_LIST[i] + "\n" + reason)
                elif c[1].get("SKIPPED_BOUNDARY"):
                    reason = c[1]["MESSAGE"]
                    self.listPsd.item(i).setText("⏭ 已跳过（边界检查失败） " + self.listPsd.item(i).text())
                    self.listPsd.item(i).setToolTip(reason)
                    boundary_errors.append(EXPORT_FILE_PATH_LIST[i] + "\n" + reason)
                elif c[0] == True:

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
                    reason = c[1].get("MESSAGE", "") if isinstance(c[1], dict) else ""
                    self.listPsd.item(i).setText('❓ '+self.listPsd.item(i).text())
                    if reason:
                        self.listPsd.item(i).setToolTip(reason)
                        unexpected_errors.append(EXPORT_FILE_PATH_LIST[i] + "\n" + reason)
                QApplication.processEvents()

            if connection_error:
                self.setEnabled(True)
                self.listPsd.setEnabled(True)
                QMessageBox.warning(self, "无法连接 Photoshop", connection_error)
                return
              
            if self.isCompressJpg2zip.isChecked() and not self.isAnyoneFirstSets.isChecked():
                print(self.isCompressJpg2zip.isChecked(),SELECT_FOLDER_PATH)
                convertTo.exportJpg2Zip()

            
            # open export folder
            if output_paths and settings["open_folder"]: os.startfile(output_paths[0])

            clearExportPathList()
            self.setEnabled(True)
            if skipped:
                notice = QMessageBox(self)
                notice.setWindowTitle("已跳过需要放大的文件")
                notice.setIcon(QMessageBox.Information)
                notice.setText("{} 个文件需要放大，已跳过且未导出。".format(len(skipped)))
                notice.setInformativeText("点击“显示详细信息”查看文件和尺寸。")
                notice.setDetailedText("\n\n".join(skipped))
                notice.exec()
            if boundary_errors:
                notice = QMessageBox(self)
                notice.setWindowTitle("边界检查失败")
                notice.setIcon(QMessageBox.Warning)
                notice.setText("{} 个文件无法确认 MAIN 的可见内容，已跳过且未导出。".format(len(boundary_errors)))
                notice.setInformativeText("点击“显示详细信息”查看文件和原因。")
                notice.setDetailedText("\n\n".join(boundary_errors))
                notice.exec()
            if unexpected_errors:
                notice = QMessageBox(self)
                notice.setWindowTitle("部分文件导出异常")
                notice.setIcon(QMessageBox.Warning)
                notice.setText("{} 个文件导出过程中发生错误。".format(len(unexpected_errors)))
                notice.setInformativeText("点击“显示详细信息”查看具体错误原因。")
                notice.setDetailedText("\n\n".join(unexpected_errors))
                notice.exec()

    def __init__(self):
        super().__init__()
        
        self.setAcceptDrops(True)
        
        isRunWithUAC = ctypes.windll.shell32.IsUserAnAdmin()
        if isRunWithUAC:
            self.setWindowTitle(WINDOW_TITILE+VERSION+ISUAC)
        else:
            self.setWindowTitle(WINDOW_TITILE+VERSION)
        
        folderBtn = QPushButton("📂 选取文件夹")
        isTraverseBtn = QCheckBox("⚠️包含子文件夹")
        self.isTraverseBtn = isTraverseBtn
        
        tipBtn = QPushButton("📘 说明")
        tipBtn.setMaximumWidth(50)
        

        def insertAtn():
            import Modules.psActionScript as psActionScript
            dir = QTemporaryDir()
            if dir.isValid():
                p = os.path.join(dir.path(),'20230221.atn')
                print(p)
                QFile.copy(":/atn",p)
                try:
                    psActionScript.loadAtnFile(p)
                except Exception as error:
                    QMessageBox.warning(self, "导入PS动作失败", str(error))
                else:
                    QMessageBox.information(self, "导入PS动作", "已导入初始化 MAIN 动作到 Photoshop。")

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
        

        self.isAnyoneFirstSets = QCheckBox("批量初始化")
        

        def openTip():
            dlg = QDialog()
            dlg.setWindowIcon(QIcon(":/icon"))
            scrollArea = QScrollArea()
            scrollArea.setMinimumSize(1600,800)
            
            labelImg = QLabel()
            labelImg.setPixmap(QPixmap(":/tip"))
            labelImg.setMinimumSize(500,500)
            labelImg.setAutoFillBackground(True)
            scrollArea.setWidget(labelImg)
            l = QVBoxLayout()
            l.addWidget(scrollArea)
            
            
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
        
        
        

        
        def FolderBtn():
            clearExportPathList()
            print("Traverse:",isTraverseBtn.isChecked())
            showFolderDialog(isTraverseBtn.isChecked())
            self.listPsdRfresh()
            # output log
            print("LogsWindow:",self.listPsd.height(),len(EXPORT_DIR_PATH_LIST))
        
        # get more files
        def GetMoreFileBtn():
            showFilesDialog()
            DeduplicationExportPathList()
            self.listPsdRfresh()
        def FileBtn():        
            clearExportPathList()
            showFilesDialog()
            self.listPsdRfresh()
            
        folderBtn.clicked.connect(FolderBtn)
        
        
        getMoreFileBtn = QPushButton()
        getMoreFileBtn.setIcon(QIcon(":/add_2"))
        getMoreFileBtn.setToolTip("添加更多文件")
 
            
        getMoreFileBtn.clicked.connect(GetMoreFileBtn)
        getMoreFileBtn.setMaximumWidth(24)
        getFileBtn = QPushButton("🅿️ 选PSB/PSD/TIFF文件")
        getFileBtn.clicked.connect(FileBtn)
        
        



        def delItems():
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
            
            self.listPsdRfresh()
        
        def addSharpenLv():
            itemIndexs = self.listPsd.selectedIndexes()
            for index in itemIndexs:
                i = index.row()
                l = NEED_SHARPEN_ITEM_DICT[i]
                if l is None: l = self.exportSettings.sharpen.value()
                if l<3 : 
                    NEED_SHARPEN_ITEM_DICT[i] = l+1
                    self.listPsd.item(i).setText(EXPORT_FILE_PATH_LIST[i]+SHARPEN_LEVEL_ICON[1]*(l+1))
                
            print(NEED_SHARPEN_ITEM_DICT)
        
                
        def delSharpenLv():
            itemIndexs = self.listPsd.selectedIndexes()
            for index in itemIndexs:
                i = index.row()
                l = NEED_SHARPEN_ITEM_DICT[i]
                if l is None: l = self.exportSettings.sharpen.value()
                if l>0 : 
                    NEED_SHARPEN_ITEM_DICT[i] = l-1
                    self.listPsd.item(i).setText(EXPORT_FILE_PATH_LIST[i]+SHARPEN_LEVEL_ICON[1]*(l-1))
            print(NEED_SHARPEN_ITEM_DICT)
        def contextMenuEvent(position):
            font =QFont()
            font.setPixelSize(12)
            context = QMenu()
            context.setFont(font)
    
            d = QAction("删除路径")
            d.setIconText("'🗑️")
            e = QAction("⬆️附加1层高反差")
   
            t = QAction("⬇️减去1层高反差")
            e.triggered.connect(addSharpenLv)
            d.triggered.connect(delItems)
            t.triggered.connect(delSharpenLv)
            
            context.addAction(d)
            context.addAction(e)
            context.addAction(t)
            context.exec(self.listPsd.mapToGlobal(position))

        self.listPsd = QListWidget()
        self.listPsd.setSelectionMode(QListWidget.ExtendedSelection)
        self.listPsd.setContextMenuPolicy(Qt.CustomContextMenu)
        self.listPsd.customContextMenuRequested.connect(contextMenuEvent)

        
        
        clipOnlyInt = QIntValidator(1500,10000)

        clipWidthLabel = QLabel('输出宽高')
        self.clipWidthText = QLineEdit('1500')
        self.clipWidthText.setValidator(clipOnlyInt)
        self.clipWidthText.setToolTip("范围：1500-10000（默认：1500）")

        paddingOnlyInt = QIntValidator(0,200)
        self.paddingTextLabel = QLabel('内边距')
        self.paddingText = QLineEdit('10')
        self.paddingText.setToolTip("范围：0-200（默认：10）")
        self.paddingText.setValidator(paddingOnlyInt)
        
        clipWidth_height = QHBoxLayout()
        clipWidth_height.addWidget(clipWidthLabel)
        clipWidth_height.addWidget(self.clipWidthText)
        
        paddingNum =QHBoxLayout()
        paddingNum.addWidget(self.paddingTextLabel)
        paddingNum.addWidget(self.paddingText)
        
        
        self.isSRGB = QCheckBox("转换成sRGB配置")
        self.isSRGB.setChecked(True)
        
        isSharpen = QCheckBox("锐化TIFF")
        isSharpen.setChecked(False)
  
        self.isCompressBtn = QCheckBox("压缩(不包括SIZE)")
        self.isCompressBtn.setChecked(True)
        isCompressBtnTooTipStr = """
        "❗ 不压缩可能会因为源文件过大无法裁剪。\n
        对于被识别为尺寸图的文件，默认不压缩。\n
        并且自动转换MAIN组下的部分图层为智能对象。\n
        需要稍微注意下原始像素大小。\n
        【添加不压缩MAIN标记】说明：\n
        标记后MAIN子图层会自动转为智能对象，并且可能导致组内的调整图层效果出错\n
        【请确定仅给--拼的组合图--标记】
        """
        self.isCompressBtn.setToolTip(isCompressBtnTooTipStr)
        
        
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
                self.isCompressSourceToMini.setDisabled(True)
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
                self.isCompressSourceToMini.setDisabled(False)
                self.isSaveJpg.setDisabled(False)
                self.isSaveTiff.setDisabled(False)
                self.clipWidthText.setDisabled(False)
                self.paddingText.setDisabled(False)
                compressBtn.setText(compressText)
            if self.isAnyoneFirstSets.isChecked():
                gray()
            else: 
                default()
            

        
        switchJustInitMainSetsBtnText1 = "😶 宽容模式"
        switchJustInitMainSetsBtnText2 = "📦 正常模式"
        switchJustInitMainTooltip = "除非必要，不要使用该模式，以后会移除该功能"
        
        def switchJustInitMainSets():
            if not self.isAnyoneFirstSets.isChecked():
                    self.isAnyoneFirstSets.setChecked(True)
                    switchJustInitMainSetsBtn.setText(switchJustInitMainSetsBtnText1)
            else:
                    self.isAnyoneFirstSets.setChecked(False)
                    switchJustInitMainSetsBtn.setText(switchJustInitMainSetsBtnText2)
                    
        self.isAnyoneFirstSets.toggled.connect(justInitMainSets)
        
        switchJustInitMainSetsBtn = QPushButton(switchJustInitMainSetsBtnText2)
        switchJustInitMainSetsBtn.setToolTip(switchJustInitMainTooltip)
        switchJustInitMainSetsBtn.clicked.connect(switchJustInitMainSets)
        # add ui
        
        #layout1.addWidget(switchJustInitMainSetsBtn)
        
        self.isCloseFileBtn = QCheckBox("自动关闭文档")
        self.isCloseFileBtn.setChecked(True)

        def testBtn():
            self.exportSettings.test_photoshop_connection(show_dialog=True)
        
        self.testBtn = QPushButton("测试 PS 连接")
        self.testBtn.setToolTip("只读检测 Photoshop COM 连通性与权限状态，不会关闭或重启 Photoshop。")
        self.testBtn.clicked.connect(testBtn)
        
        settingVbox = QVBoxLayout()
       # change switchJustInitMain... ui
        settingVbox.addWidget(switchJustInitMainSetsBtn)
        settingVbox.addWidget(self.isCloseFileBtn)
        settingVbox.addWidget(self.testBtn)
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
        
            
        
        layout = QVBoxLayout()
        layout.addLayout(layout1)
        layout.addWidget(folderBtn)
        
        fileLayout = QHBoxLayout()
        fileLayout.addWidget(getFileBtn)
        fileLayout.addWidget(getMoreFileBtn)
        layout.addLayout(fileLayout)
        layout.addWidget(self.listPsd)
        
        self.isCompressJpg2zip = QCheckBox("💼 压缩JPG为ZIP")
        self.isCompressJpg2zip.setChecked(False)
        self.isCompressSourceToMini = QCheckBox("缩小原图尺寸")
        self.isCompressSourceToMini.setToolTip("只在必要时启用，就算开启也【只压缩主体像素长宽都大于1500px】的图")
        self.isCompressJpg2zip.setChecked(False)
    
        
        
        
        
        saveLabel = QLabel("导出格式")
        saveLabel.setFixedWidth(50)
        self.isSaveJpg = QCheckBox("JPG")
        self.isSaveJpg.setChecked(True)
        self.isSaveJpg.setFixedWidth(40)
        self.isSaveTiff = QCheckBox("TIFF")
        self.isSaveTiff.setChecked(True)
        self.isSaveTiff.setFixedWidth(50)
        
        self.exportSettings = ExportSettingsPanel(self)
        settingsScroll = QScrollArea()
        settingsScroll.setWidgetResizable(True)
        settingsScroll.setWidget(self.exportSettings)
        settingsScroll.setMinimumWidth(460)
        settingsScroll.setMinimumHeight(400)
        settingsScroll.setFrameShape(QScrollArea.NoFrame)
        layout.addWidget(compressBtn)
        columns = QHBoxLayout()
        columns.addLayout(layout, 1)
        columns.addWidget(settingsScroll, 1)

        widget = QWidget()
        widget.setLayout(columns)
        self.setCentralWidget(widget)

    def closeEvent(self, event):
        self.exportSettings.persist()
        super().closeEvent(event)




app = QApplication(sys.argv)

def openFile():

    window = MainWindow()
    font = QFont()

    serverName = "151500px-export-server"
        
    appSokect.connectToServer(serverName)
    
    if appSokect.waitForConnected(500):
            print("151500px-export app is running")
            
    else:
        
        appLocalServer.listen(serverName)

        font.setPixelSize(12)
        window.setFont(font)
        window.setWindowIcon(QIcon(":/icon"))
        window.resize(980,720)
        window.show()

        app.exec()

openFile()
# try:
#     openFile()
# except:
#     print("someting has wrrong")
#     pass

