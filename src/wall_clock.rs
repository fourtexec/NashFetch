pub fn local() -> String {
    let mut result = std::mem::MaybeUninit::<libc::tm>::uninit();
    // localtime_r initializes the caller-owned structure on success.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        if libc::localtime_r(&now, result.as_mut_ptr()).is_null() {
            return "--:--:--".into();
        }
        let t = result.assume_init();
        format!("{:02}:{:02}:{:02}", t.tm_hour, t.tm_min, t.tm_sec)
    }
}
