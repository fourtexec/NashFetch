use serde::Serialize;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

#[derive(Serialize, Default)]
pub struct Volume {
    pub mount: String,
    /// Available to an ordinary user, as reported by the kernel (statvfs).
    pub available_bytes: u64,
    /// Device-level usage includes replicas; estimated free is logical file space.
    pub device_bytes: Option<u64>,
    pub device_used_bytes: Option<u64>,
    pub estimated_free_bytes: Option<u64>,
    pub data_ratio: Option<f64>,
}

fn mounts(text: &str) -> Vec<String> {
    let mut volumes = BTreeMap::new();
    for line in text.lines() {
        let Some((fields, fs)) = line.split_once(" - ") else {
            continue;
        };
        let mut fs = fs.split_whitespace();
        if fs.next() != Some("btrfs") {
            continue;
        }
        let (Some(source), Some(mount)) = (fs.next(), fields.split_whitespace().nth(4)) else {
            continue;
        };
        // Several subvolumes commonly share one device and the same free space.
        let selected = volumes.entry(source).or_insert(mount);
        if mount.len() < selected.len() {
            *selected = mount;
        }
    }
    volumes
        .into_values()
        .map(|p| {
            p.replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\")
        })
        .collect()
}

impl Volume {
    fn apply_usage(&mut self, text: &str) {
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once(':') else {
                continue;
            };
            let first = value.split_whitespace().next().unwrap_or("");
            match key {
                "Device size" => self.device_bytes = first.parse().ok(),
                "Used" => self.device_used_bytes = first.parse().ok(),
                "Free (estimated)" => self.estimated_free_bytes = first.parse().ok(),
                "Data ratio" => self.data_ratio = first.parse().ok(),
                _ => {}
            }
        }
    }
}

pub fn collect() -> Vec<Volume> {
    let mountinfo = fs::read("/proc/self/mountinfo").unwrap_or_default();
    mounts(&String::from_utf8_lossy(&mountinfo))
        .into_iter()
        .filter_map(|mount| {
            let stats = rustix::fs::statvfs(Path::new(&mount)).ok()?;
            let mut volume = Volume {
                available_bytes: stats.f_bavail.saturating_mul(stats.f_frsize),
                mount,
                ..Default::default()
            };
            if let Ok(out) = Command::new("btrfs")
                .env("LC_ALL", "C")
                .args(["filesystem", "usage", "-b", &volume.mount])
                .output()
                && out.status.success()
            {
                volume.apply_usage(&String::from_utf8_lossy(&out.stdout));
            }
            Some(volume)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deduplicates_subvolumes_and_separates_logical_from_physical_space() {
        assert_eq!(
            mounts(
                "3 2 0:27 /@home /home rw - btrfs /dev/sda rw\n2 1 0:24 /@ / rw - btrfs /dev/sda rw\n4 1 0:22 / /games\\040disk rw - btrfs /dev/sdb rw"
            ),
            ["/", "/games disk"]
        );
        let mut v = Volume::default();
        v.apply_usage("Overall:\n Device size: 100000\n Used: 60000\n Free (estimated): 19000 (min: 16000)\n Data ratio: 2.00\nData,RAID1: Size:30000, Used:29000");
        assert_eq!(
            (
                v.device_bytes,
                v.device_used_bytes,
                v.estimated_free_bytes,
                v.data_ratio
            ),
            (Some(100000), Some(60000), Some(19000), Some(2.0))
        );
    }
}
