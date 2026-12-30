//! Whether a touchscreen exposes a writable `double_tap_wake` sysfs toggle.

use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static PRESENT: AtomicBool = AtomicBool::new(false);

const SYSFS_SCAN_DIRS: &[(&str, Option<&str>)] = &[
    ("/sys/bus/spi/devices", None),
    ("/sys/bus/i2c/devices", None),
    ("/sys/class/input", Some("device")),
];

/// Checks whether at least one writable touchscreen `double_tap_wake` node exists.
pub fn probe() {
    PRESENT.store(!writable_nodes().is_empty(), Ordering::Relaxed);
}

pub fn present() -> bool {
    PRESENT.load(Ordering::Relaxed)
}

fn is_writable(path: &Path) -> bool {
    let Ok(cstr) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: cstr is NUL-terminated and valid for the duration of the call.
    unsafe { libc::access(cstr.as_ptr(), libc::W_OK) == 0 }
}

fn scan_dir(dir: &Path, sub: Option<&str>, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let mut candidate = entry.path();
        if let Some(sub) = sub {
            candidate.push(sub);
        }
        candidate.push("double_tap_wake");
        if candidate.is_file() && is_writable(&candidate) {
            let canonical = fs::canonicalize(&candidate).unwrap_or(candidate);
            if !out.contains(&canonical) {
                out.push(canonical);
            }
        }
    }
}

fn writable_nodes() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for &(dir, sub) in SYSFS_SCAN_DIRS {
        scan_dir(Path::new(dir), sub, &mut found);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_writable_double_tap_wake_nodes() {
        let base = std::env::temp_dir().join(format!("denial-touch-wake-{}", std::process::id()));
        let dev = base.join("spi0.0");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&dev).unwrap();
        let node = dev.join("double_tap_wake");
        fs::write(&node, "1\n").unwrap();

        let mut found = Vec::new();
        scan_dir(&base, None, &mut found);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0], fs::canonicalize(&node).unwrap());

        let _ = fs::remove_dir_all(&base);
    }
}
