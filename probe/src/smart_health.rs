mod smartctl;

use std::{
    collections::{BTreeSet, HashMap},
    io::Read,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use gauges_shared::{DriveSmartMetric, SmartDeviceHealthMetric, SmartHealthStatus, StorageMetric};
use tracing::{debug, warn};

use crate::storage::block;

const HEALTH_REFRESH_MS: i64 = 30 * 60 * 1_000;
const RETRY_REFRESH_MS: i64 = 5 * 60 * 1_000;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(crate) struct SmartHealthCollector {
    attributes: HashMap<String, DriveSmartMetric>,
    cached: HashMap<String, SmartDeviceHealthMetric>,
}

impl SmartHealthCollector {
    pub(crate) fn collect(
        &mut self,
        storage: &mut [StorageMetric],
        sys_root: &Path,
        now_ms: i64,
    ) -> Vec<DriveSmartMetric> {
        let drives = storage
            .iter()
            .filter_map(|metric| match metric {
                StorageMetric::Btrfs { devices, .. } => Some(devices),
                _ => None,
            })
            .flatten()
            .filter_map(|device| block::whole_device_name(device, sys_root))
            .collect::<BTreeSet<_>>();

        self.cached.retain(|d, _| drives.contains(d));
        self.attributes.retain(|d, _| drives.contains(d));
        if let Some(device) = drives
            .iter()
            .filter(|d| self.is_due(d, now_ms))
            .min_by_key(|d| self.cached.get(*d).and_then(|health| health.checked_at_ms))
        {
            let (status, attributes) = smartctl::read(device, now_ms);
            if let Some(metric) = attributes {
                self.attributes.insert(device.clone(), metric);
            } else {
                self.attributes.remove(device);
            }
            if status == SmartHealthStatus::Failed {
                warn!(device, "SMART reports drive health failure");
            } else if status == SmartHealthStatus::Unavailable {
                debug!(device, "SMART health is unavailable");
            }
            self.cached.insert(
                device.clone(),
                SmartDeviceHealthMetric {
                    device: device.clone(),
                    status,
                    checked_at_ms: Some(now_ms),
                },
            );
        }

        for metric in storage {
            if let StorageMetric::Btrfs {
                devices,
                smart_health,
                ..
            } = metric
            {
                *smart_health = devices
                    .iter()
                    .filter_map(|device| block::whole_device_name(device, sys_root))
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(|device| {
                        self.cached
                            .get(&device)
                            .cloned()
                            .unwrap_or(SmartDeviceHealthMetric {
                                device,
                                status: SmartHealthStatus::Pending,
                                checked_at_ms: None,
                            })
                    })
                    .collect();
            }
        }
        drives
            .iter()
            .filter_map(|d| self.attributes.get(d).cloned())
            .collect()
    }

    fn is_due(&self, device: &str, now_ms: i64) -> bool {
        self.cached.get(device).is_none_or(|health| {
            let interval = match health.status {
                SmartHealthStatus::Passed | SmartHealthStatus::Failed => HEALTH_REFRESH_MS,
                SmartHealthStatus::Pending
                | SmartHealthStatus::Standby
                | SmartHealthStatus::Unavailable => RETRY_REFRESH_MS,
            };
            health.checked_at_ms.is_none_or(|checked_at_ms| {
                now_ms < checked_at_ms || now_ms.saturating_sub(checked_at_ms) >= interval
            })
        })
    }
}

pub(crate) fn run_smart_command(command: &mut Command) -> Option<std::process::Output> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // A JSON attribute table can exceed the pipe capacity before the child exits.
    let pipe = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.take(256 * 1024).read_to_end(&mut bytes).map(|_| bytes)
    });
    let deadline = Instant::now() + COMMAND_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
        }
    }
    let mut output = child.wait_with_output().ok()?;
    output.stdout = reader.join().ok()?.ok()?;
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refreshes_success_less_often_than_unavailable_health() {
        let mut collector = SmartHealthCollector::default();
        collector.cached.insert(
            "sda".into(),
            SmartDeviceHealthMetric {
                device: "sda".into(),
                status: SmartHealthStatus::Passed,
                checked_at_ms: Some(1_000),
            },
        );
        collector.cached.insert(
            "sdb".into(),
            SmartDeviceHealthMetric {
                device: "sdb".into(),
                status: SmartHealthStatus::Unavailable,
                checked_at_ms: Some(1_000),
            },
        );
        assert!(!collector.is_due("sda", 1_000 + RETRY_REFRESH_MS));
        assert!(collector.is_due("sdb", 1_000 + RETRY_REFRESH_MS));
        assert!(collector.is_due("sda", 1_000 + HEALTH_REFRESH_MS));
    }
}
