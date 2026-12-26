use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Compresses one or more files/folders into a single `.zip` archive.
pub fn compress_to_zip(sources: &[PathBuf], dest_zip: &Path) -> Result<usize, String> {
    let file = File::create(dest_zip).map_err(|e| format!("تعذر إنشاء ملف ZIP: {}", e))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o755);

    let mut buffer = Vec::new();
    let mut count = 0usize;

    for src in sources {
        let parent = src.parent().unwrap_or_else(|| Path::new(""));
        if src.is_dir() {
            for entry in WalkDir::new(src).into_iter().flatten() {
                let path = entry.path();
                let rel = path
                    .strip_prefix(parent)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .replace('\\', "/");

                if path.is_file() {
                    zip.start_file(&rel, options)
                        .map_err(|e| format!("خطأ أثناء ضغط {}: {}", rel, e))?;
                    let mut f = File::open(path).map_err(|e| format!("تعذر قراءة {}: {}", rel, e))?;
                    buffer.clear();
                    f.read_to_end(&mut buffer)
                        .map_err(|e| format!("خطأ قراءة {}: {}", rel, e))?;
                    zip.write_all(&buffer)
                        .map_err(|e| format!("خطأ كتابة {}: {}", rel, e))?;
                    count += 1;
                } else if !rel.is_empty() {
                    let dir_name = if rel.ends_with('/') {
                        rel
                    } else {
                        format!("{}/", rel)
                    };
                    let _ = zip.add_directory(dir_name, options);
                }
            }
        } else if src.is_file() {
            let name = src
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "file".to_string());
            zip.start_file(&name, options)
                .map_err(|e| format!("خطأ ضغط {}: {}", name, e))?;
            let mut f = File::open(src).map_err(|e| format!("تعذر قراءة {}: {}", name, e))?;
            buffer.clear();
            f.read_to_end(&mut buffer)
                .map_err(|e| format!("خطأ قراءة {}: {}", name, e))?;
            zip.write_all(&buffer)
                .map_err(|e| format!("خطأ كتابة {}: {}", name, e))?;
            count += 1;
        }
    }

    zip.finish().map_err(|e| format!("فشل إنهاء ملف ZIP: {}", e))?;
    Ok(count)
}

/// Extracts a `.zip` archive safely into `dest_dir`.
pub fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<usize, String> {
    let file = File::open(zip_path).map_err(|e| format!("تعذر فتح الأرشيف: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("ملف ZIP غير صالح: {}", e))?;
    let mut extracted = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("خطأ قراءة عنصر داخل الأرشيف: {}", e))?;

        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("فشل إنشاء مجلد أثناء فك الضغط: {}", e))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("فشل إنشاء المجلد الأب: {}", e))?;
            }
            let mut outfile = File::create(&out_path)
                .map_err(|e| format!("فشل كتابة الملف المستخرج: {}", e))?;
            std::io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("فشل نسخ بيانات الملف المستخرج: {}", e))?;
            extracted += 1;
        }
    }

    Ok(extracted)
}

/// Lists entries inside a `.zip` archive without extracting them.
pub fn inspect_zip(zip_path: &Path) -> Result<Vec<(String, u64)>, String> {
    let file = File::open(zip_path).map_err(|e| format!("تعذر فتح الأرشيف: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("ملف ZIP غير صالح: {}", e))?;
    let mut list = Vec::new();

    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            list.push((entry.name().to_string(), entry.size()));
        }
    }
    Ok(list)
}
