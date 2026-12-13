//! File discovery, recursive traversal, deduplication, and ZIP export for JPGs.

use crate::settings::EXPORT_DIR_SUFFIX;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Debug, Clone)]
pub struct ExportItem {
    pub source_path: PathBuf,
    pub source_export_dir: PathBuf,
    pub sharpen_override: Option<i32>,
    pub status_prefix: String,
    pub tooltip: String,
}

impl ExportItem {
    pub fn new(source_path: PathBuf, source_export_dir: PathBuf) -> Self {
        Self {
            source_path,
            source_export_dir,
            sharpen_override: None,
            status_prefix: String::new(),
            tooltip: String::new(),
        }
    }

    #[allow(dead_code)]
    pub fn display_text(&self) -> String {
        let sharpen_marks = "▲".repeat(self.sharpen_override.unwrap_or(0).max(0) as usize);
        let path_str = self.source_path.to_string_lossy().replace('\\', "/");
        if self.status_prefix.is_empty() {
            format!("{path_str}{sharpen_marks}")
        } else {
            format!("{} {path_str}{sharpen_marks}", self.status_prefix)
        }
    }
}

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| matches!(ext.to_ascii_uppercase().as_str(), "PSD" | "PSB" | "TIF" | "TIFF"))
        .unwrap_or(false)
}

pub fn default_export_dir_for_file(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or_else(|| Path::new("."));
    let parent_name = parent
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("export");
    parent.join(format!("{parent_name}{EXPORT_DIR_SUFFIX}"))
}

pub fn collect_folder(folder: &Path, traverse: bool) -> Vec<ExportItem> {
    let mut items = Vec::new();
    let root_name = folder
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("export");
    let export_root = folder.join(format!("{root_name}{EXPORT_DIR_SUFFIX}"));

    if !traverse {
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && is_supported_image(&p) {
                    items.push(ExportItem::new(p, export_root.clone()));
                }
            }
        }
        items.sort_by(|a, b| a.source_path.cmp(&b.source_path));
        return items;
    }

    fn walk(dir: &Path, root: &Path, export_root: &Path, out: &mut Vec<ExportItem>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.ends_with(EXPORT_DIR_SUFFIX) {
                    continue;
                }
                walk(&p, root, export_root, out);
            } else if p.is_file() && is_supported_image(&p) {
                let rel_parent = p
                    .parent()
                    .and_then(|parent| parent.strip_prefix(root).ok())
                    .unwrap_or_else(|| Path::new(""));
                let dest = if rel_parent.as_os_str().is_empty() {
                    export_root.to_path_buf()
                } else {
                    export_root.join(rel_parent)
                };
                out.push(ExportItem::new(p, dest));
            }
        }
    }

    walk(folder, folder, &export_root, &mut items);
    items
}

pub fn collect_dropped(paths: &[PathBuf], traverse: bool) -> Vec<ExportItem> {
    let mut items = Vec::new();
    for p in paths {
        if p.is_file() && is_supported_image(p) {
            items.push(ExportItem::new(p.clone(), default_export_dir_for_file(p)));
        } else if p.is_dir() {
            items.extend(collect_folder(p, traverse));
        }
    }
    deduplicate(items)
}

pub fn deduplicate(items: Vec<ExportItem>) -> Vec<ExportItem> {
    let mut seen = HashSet::new();
    let mut result = Vec::with_capacity(items.len());
    for item in items {
        let key = item.source_path.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            result.push(item);
        }
    }
    result
}

pub fn check_duplicate_outputs(items: &[ExportItem], output_dirs: &[PathBuf]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for (item, dir) in items.iter().zip(output_dirs.iter()) {
        let stem = item
            .source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let target = dir.join(stem).to_string_lossy().to_lowercase();
        if !seen.insert(target) {
            return Err("本批次存在同名输出，请分别导出或调整输出文件夹。".to_string());
        }
    }
    Ok(())
}

pub fn export_jpgs_to_zip(jpg_paths: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    let first = match jpg_paths.iter().find(|p| p.is_file()) {
        Some(p) => p,
        None => return Ok(None),
    };
    let parent_dir = first
        .parent()
        .and_then(Path::parent)
        .or_else(|| first.parent())
        .unwrap_or_else(|| Path::new("."));
    let dir_name = parent_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("export");
    let zip_path = parent_dir.join(format!("{dir_name}--JPG.zip"));
    let file = File::create(&zip_path).map_err(|e| format!("无法创建 ZIP：{}", e))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for path in jpg_paths {
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image.jpg");
        writer
            .start_file(name, options)
            .map_err(|e| format!("写入 ZIP 条目失败：{}", e))?;
        let mut src = File::open(path).map_err(|e| format!("打开 JPG 失败：{}", e))?;
        io::copy(&mut src, &mut writer).map_err(|e| format!("压缩 JPG 失败：{}", e))?;
    }
    writer
        .finish()
        .map_err(|e| format!("完成 ZIP 失败：{}", e))?;
    Ok(Some(zip_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn traverse_skips_export_dirs_and_deduplicates() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let sub = root.join("sub");
        let export_dir = root.join("root--EXPORT");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir_all(&export_dir).unwrap();
        fs::write(root.join("a.psd"), b"").unwrap();
        fs::write(sub.join("b.psb"), b"").unwrap();
        fs::write(sub.join("c.tif"), b"").unwrap();
        fs::write(sub.join("ignore.png"), b"").unwrap();
        fs::write(export_dir.join("old.psd"), b"").unwrap();

        let flat = collect_folder(root, false);
        assert_eq!(flat.len(), 1);

        let deep = collect_folder(root, true);
        assert_eq!(deep.len(), 3);
        assert!(!deep.iter().any(|it| it.source_path.ends_with("old.psd")));

        let dup_dirs = vec![root.join("out"), root.join("out")];
        let dup_items = vec![
            ExportItem::new(root.join("a.psd"), root.join("out")),
            ExportItem::new(sub.join("a.psb"), root.join("out")),
        ];
        assert!(check_duplicate_outputs(&dup_items, &dup_dirs).is_err());
    }

    #[test]
    fn zip_export_creates_archive() {
        let dir = TempDir::new().unwrap();
        let export_dir = dir.path().join("batch--EXPORT");
        fs::create_dir_all(&export_dir).unwrap();
        let jpg = export_dir.join("item1.jpg");
        fs::write(&jpg, b"fake-jpeg-bytes").unwrap();
        let zip_path = export_jpgs_to_zip(&[jpg]).unwrap().unwrap();
        assert!(zip_path.is_file());
        assert!(zip_path.file_name().unwrap().to_string_lossy().ends_with("--JPG.zip"));
    }
}
