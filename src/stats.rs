use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
};

#[derive(Serialize)]
pub struct Usage {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Serialize)]
pub struct Snapshot {
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub os: Option<String>,
    pub kernel: Option<String>,
    pub arch: &'static str,
    pub cpu: Option<String>,
    pub logical_cpus: Option<usize>,
    pub physical_cores: Option<usize>,
    pub uptime_seconds: Option<u64>,
    pub cpu_usage_percent: Option<f64>,
    pub load_avg: Option<[f64; 3]>,
    pub memory: Option<Usage>,
    pub swap: Option<Usage>,
    pub root_disk: Option<Usage>,
    pub btrfs: Vec<crate::btrfs::Volume>,
    pub desktop: Option<String>,
    pub shell: Option<String>,
}

fn read(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

fn usage(total: u64, free: u64) -> Usage {
    Usage {
        used_bytes: total.saturating_sub(free),
        total_bytes: total,
    }
}

fn memory(text: &str) -> (Option<Usage>, Option<Usage>) {
    let fields: HashMap<_, _> = text
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            let mut words = value.split_whitespace();
            let n: u64 = words.next()?.parse().ok()?;
            (words.next() == Some("kB")).then_some((name, n.checked_mul(1024)?))
        })
        .collect();
    let pair = |a, b| Some(usage(*fields.get(a)?, *fields.get(b)?));
    (
        pair("MemTotal", "MemAvailable"),
        pair("SwapTotal", "SwapFree"),
    )
}

fn cpu_ticks() -> Option<(u64, u64)> {
    let stat = read("/proc/stat")?;
    let mut fields = stat.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    // Guest ticks are already included in user and nice time.
    let times: Vec<u64> = fields
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let idle = times.get(3)? + times.get(4).unwrap_or(&0);
    Some((times.iter().sum(), idle))
}

fn sample_cpu() -> Option<f64> {
    let (total, idle) = cpu_ticks()?;
    std::thread::sleep(std::time::Duration::from_millis(200));
    let (next_total, next_idle) = cpu_ticks()?;
    let elapsed = next_total.checked_sub(total)?;
    let busy = elapsed.checked_sub(next_idle.checked_sub(idle)?)?;
    (elapsed > 0).then(|| 100.0 * busy as f64 / elapsed as f64)
}

impl Snapshot {
    pub fn collect(sample: bool) -> Self {
        let cpuinfo = read("/proc/cpuinfo").unwrap_or_default();
        let cpu_fields = |record: &str| -> HashMap<String, String> {
            record
                .lines()
                .filter_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    Some((k.trim().into(), v.trim().into()))
                })
                .collect()
        };
        let records: Vec<_> = cpuinfo
            .split("\n\n")
            .map(cpu_fields)
            .filter(|r| r.contains_key("processor"))
            .collect();
        let cores: Option<HashSet<_>> = records
            .iter()
            .map(|r| Some((r.get("physical id")?, r.get("core id")?)))
            .collect();
        let (memory, swap) = memory(&read("/proc/meminfo").unwrap_or_default());
        let load_avg = read("/proc/loadavg").and_then(|s| {
            let mut n = s.split_whitespace();
            Some([
                n.next()?.parse().ok()?,
                n.next()?.parse().ok()?,
                n.next()?.parse().ok()?,
            ])
        });
        let root_disk = rustix::fs::statvfs(crate::platform::storage_path())
            .ok()
            .and_then(|s| {
                Some(usage(
                    s.f_blocks.checked_mul(s.f_frsize)?,
                    s.f_bfree.checked_mul(s.f_frsize)?,
                ))
            });
        Self {
            hostname: if crate::platform::termux() {
                crate::platform::property("ro.product.model")
                    .or_else(|| read("/proc/sys/kernel/hostname"))
            } else {
                read("/proc/sys/kernel/hostname")
            },
            user: env::var("USER").ok(),
            os: if crate::platform::termux() {
                Some(
                    crate::platform::property("ro.build.version.release").map_or_else(
                        || "Android (Termux)".to_owned(),
                        |v| format!("Android {v} (Termux)"),
                    ),
                )
            } else {
                read("/etc/os-release")
                    .or_else(|| read("/usr/lib/os-release"))
                    .and_then(|s| {
                        s.lines().find_map(|l| {
                            l.strip_prefix("PRETTY_NAME=")
                                .map(|v| v.trim_matches(['"', '\'']).into())
                        })
                    })
            },
            kernel: read("/proc/sys/kernel/osrelease"),
            arch: env::consts::ARCH,
            cpu: records
                .iter()
                .find_map(|r| r.get("model name").or_else(|| r.get("Processor")).cloned())
                .or_else(|| {
                    crate::platform::termux()
                        .then(|| crate::platform::property("ro.soc.model"))
                        .flatten()
                }),
            logical_cpus: (!records.is_empty())
                .then_some(records.len())
                .or_else(|| std::thread::available_parallelism().ok().map(|n| n.get())),
            physical_cores: cores.map(|s| s.len()).filter(|n| *n > 0),
            uptime_seconds: read("/proc/uptime").and_then(|s| s.split('.').next()?.parse().ok()),
            cpu_usage_percent: if sample { sample_cpu() } else { None },
            load_avg,
            memory,
            swap,
            root_disk,
            btrfs: crate::btrfs::collect(),
            desktop: env::var("XDG_CURRENT_DESKTOP").ok(),
            shell: env::var("SHELL").ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_uses_available_and_keeps_missing_data_unknown() {
        let (ram, swap) = memory("MemTotal: 100 kB\nMemFree: 2 kB\nMemAvailable: 40 kB");
        assert_eq!(ram.unwrap().used_bytes, 60 * 1024);
        assert!(swap.is_none());
    }
}
