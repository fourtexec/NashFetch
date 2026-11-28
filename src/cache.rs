use crate::details::{self, FileTypes};
use crate::language::tr;
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    updated_at: u64,
    files: FileTypes,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Snapshot {
    pub fn rows(&self) -> Vec<String> {
        let mut rows = self.files.rows();
        let age = now().saturating_sub(self.updated_at) / 60;
        rows.insert(
            0,
            match age {
                0 => tr(
                    "Снимок собран менее минуты назад",
                    "Snapshot collected less than a minute ago",
                )
                .into(),
                1..60 => format!(
                    "{}: {age} {}",
                    tr("Возраст снимка", "Snapshot age"),
                    tr("мин.", "min")
                ),
                _ => format!(
                    "{}: {} {} {} {}",
                    tr("Возраст снимка", "Snapshot age"),
                    age / 60,
                    tr("ч.", "h"),
                    age % 60,
                    tr("мин.", "min")
                ),
            },
        );
        rows
    }
}

fn directory() -> io::Result<PathBuf> {
    let base = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .ok_or_else(|| {
            io::Error::other(tr("не задан каталог кэша", "No cache directory configured"))
        })?;
    let dir = base.join("nashfetch");
    Ok(if crate::platform::termux() {
        dir.join("termux-home")
    } else {
        dir
    })
}

fn read(dir: &Path) -> io::Result<Snapshot> {
    Ok(serde_json::from_reader(std::io::BufReader::new(
        File::open(dir.join("file-types-v1.json"))?,
    ))?)
}
pub fn load() -> Option<Snapshot> {
    read(&directory().ok()?).ok()
}

fn collect(cancel: &AtomicBool) -> io::Result<Snapshot> {
    let files = details::file_types(&crate::platform::storage_path(), cancel)?;
    Ok(Snapshot {
        updated_at: now(),
        files,
    })
}

const TERMUX_MAX_AGE: u64 = 12 * 60 * 60;

pub fn warm_termux() {
    // The UI can keep showing the last complete snapshot during a refresh.
    std::thread::spawn(|| {
        let _ = refresh(&AtomicBool::new(false), false);
    });
}

pub fn refresh(cancel: &AtomicBool, force: bool) -> io::Result<Vec<String>> {
    let location = directory().and_then(|dir| {
        fs::create_dir_all(&dir)?;
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(dir.join("scan.lock"))?;
        Ok((dir, lock))
    });
    let (dir, lock) = match location {
        Ok(pair) => pair,
        Err(e) if force => return Err(e),
        Err(_) => return Ok(collect(cancel)?.rows()),
    };
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match lock.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(150))
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    if !force
        && let Ok(snapshot) = read(&dir)
        && (!crate::platform::termux()
            || now().saturating_sub(snapshot.updated_at) < TERMUX_MAX_AGE)
    {
        return Ok(snapshot.rows());
    }
    let snapshot = collect(cancel)?;
    let tmp = dir.join("file-types-v1.tmp");
    let write = (|| -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let mut out = BufWriter::new(file);
        serde_json::to_writer(&mut out, &snapshot)?;
        out.flush()?;
        fs::rename(&tmp, dir.join("file-types-v1.json"))
    })();
    let mut rows = snapshot.rows();
    if let Err(e) = write {
        let _ = fs::remove_file(tmp);
        if force {
            return Err(e);
        }
        rows.push(format!("{}: {e}", tr("Кэш не сохранён", "Cache not saved")));
    }
    Ok(rows)
}
