use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub fn termux() -> bool {
    cfg!(target_os = "android")
        || env::var_os("TERMUX_VERSION").is_some()
        || env::var_os("PREFIX").is_some_and(|p| Path::new(&p).ends_with("com.termux/files/usr"))
}

pub fn storage_path() -> PathBuf {
    if termux() {
        env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data"))
    } else {
        PathBuf::from("/")
    }
}

pub fn property(key: &str) -> Option<String> {
    let out = Command::new("/system/bin/getprop").arg(key).output().ok()?;
    let value = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !value.is_empty()).then_some(value)
}

pub fn daily_update() {
    use std::{fs, process::Stdio, time::Duration};
    let Some(home) = env::var_os("HOME") else {
        return;
    };
    let share = PathBuf::from(home).join(".local/share/nashfetch");
    let script = share.join("update.sh");
    if !script.is_file() || env::var_os("NASHFETCH_NO_AUTOUPDATE").is_some() {
        return;
    }
    let elapsed = fs::metadata(share.join("last-check"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|m| m.elapsed().ok());
    if elapsed.is_some_and(|age| age < Duration::from_secs(86400)) {
        return;
    }
    // Wait on a background thread so a long-lived dashboard does not leave a zombie.
    std::thread::spawn(move || {
        let _ = Command::new("sh")
            .arg(script)
            .arg("--daily")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}
