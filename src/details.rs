use crate::language::tr;
use crate::{size, stats::Usage};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use walkdir::WalkDir;

pub fn processes(memory: Option<&Usage>) -> io::Result<Vec<String>> {
    let mut list = Vec::new();
    for entry in fs::read_dir("/proc")?.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
            continue;
        };
        let field = |prefix: &str| {
            status
                .lines()
                .find_map(|line| line.strip_prefix(prefix))
                .map(str::trim)
        };
        let Some(kb) =
            field("VmRSS:").and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        else {
            continue;
        };
        list.push((kb * 1024, pid, field("Name:").unwrap_or("?").to_owned()));
    }
    list.sort_unstable_by_key(|(bytes, pid, _)| (std::cmp::Reverse(*bytes), *pid));
    let mut rows = vec![
        tr(
            "RSS включает общие страницы каждого процесса.",
            "RSS includes shared pages for each process.",
        )
        .into(),
        tr(
            "     PID          RSS    % ОЗУ  Процесс",
            "     PID          RSS    % RAM  Process",
        )
        .into(),
    ];
    for (bytes, pid, name) in list {
        let pct = memory
            .filter(|m| m.total_bytes > 0)
            .map(|m| format!("{:.1}%", bytes as f64 * 100. / m.total_bytes as f64))
            .unwrap_or_else(|| "—".into());
        rows.push(format!("{pid:>8}  {:>11}  {pct:>7}  {name}", size(bytes)));
    }
    Ok(rows)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct FileTypes {
    skipped: u64,
    groups: Vec<(String, u64)>,
}

pub fn file_types(root: &Path, cancel: &AtomicBool) -> io::Result<FileTypes> {
    let dev = fs::metadata(root)?.dev();
    let mut groups = HashMap::<String, u64>::new();
    let mut seen = HashSet::new();
    let mut dirs = HashSet::new();
    let mut skipped = 0;
    let mut walk = WalkDir::new(root).follow_links(false).into_iter();
    while let Some(entry) = walk.next() {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        let Ok(entry) = entry else {
            skipped += 1;
            continue;
        };
        if entry.file_type().is_symlink() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            skipped += 1;
            continue;
        };
        if entry.file_type().is_dir() {
            if meta.dev() != dev || !dirs.insert(meta.ino()) {
                walk.skip_current_dir();
            }
        } else if meta.dev() == dev
            && meta.is_file()
            && (meta.nlink() == 1 || seen.insert(meta.ino()))
        {
            let ext = entry
                .path()
                .extension()
                .filter(|s| !s.is_empty())
                .map(|s| format!(".{}", s.to_string_lossy().to_lowercase()))
                .unwrap_or_default();
            *groups.entry(ext).or_default() += meta.blocks() * 512;
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(FileTypes { skipped, groups })
}

impl FileTypes {
    pub fn rows(&self) -> Vec<String> {
        let total: u64 = self.groups.iter().map(|(_, bytes)| bytes).sum();
        let skipped = self.skipped;
        let mut rows = vec![
            format!(
                "{}: {}. {}: {skipped}",
                tr("Учтено в файлах", "Files counted"),
                size(total),
                tr("Ошибок доступа/чтения", "Read errors")
            ),
            if crate::platform::termux() {
                tr(
                    "Доля от учтённых файлов домашнего каталога Termux.",
                    "Share of allocated file blocks in the Termux home directory.",
                )
            } else {
                tr(
                    "Доля от учтённых блоков файлов на разделе /.",
                    "Share of allocated file blocks counted on /.",
                )
            }
            .into(),
        ];
        for (ext, bytes) in &self.groups {
            let ext = if ext.is_empty() || ext == "без расширения" {
                tr("без расширения", "no extension")
            } else {
                ext
            };
            let pct = if total == 0 {
                0.
            } else {
                100. * *bytes as f64 / total as f64
            };
            rows.push(format!("{:>11}  {pct:>5.1}%  {ext}", size(*bytes)));
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_allocated_blocks_once_for_hardlinks() {
        let root = std::env::temp_dir().join(format!("nashfetch-blocks-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join("sample.TXT");
        fs::write(&file, [1u8; 8192]).unwrap();
        fs::hard_link(&file, root.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(&file, root.join("skip.png")).unwrap();
        let expected = size(fs::metadata(&file).unwrap().blocks() * 512);
        let rows = file_types(&root, &AtomicBool::new(false)).unwrap().rows();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows[2].contains(&expected) && rows[2].ends_with(".txt"));
    }
}
