use std::process::Command;

use crate::smart_health::run_smart_command;
use gauges_shared::{DriveSmartMetric, DriveTemperatureMetric};

const REFRESH_MS: i64 = 5 * 60 * 1000;

pub(super) struct BayCollector {
    bays: Vec<Bay>,
}

struct Bay {
    last_attempt: Option<i64>,
    metric: DriveSmartMetric,
    temperature: Option<f32>,
}

impl BayCollector {
    pub(super) fn new(count: u8) -> Self {
        Self {
            bays: (1..=count)
                .map(|bay| Bay::empty(format!("Bay {bay}")))
                .collect(),
        }
    }

    pub(super) fn collect(
        &mut self,
        now: i64,
        temperatures: &mut Vec<DriveTemperatureMetric>,
    ) -> Vec<DriveSmartMetric> {
        // Stagger disk queries so one timeout cannot delay every bay in the same sample.
        if let Some((index, bay)) = self.bays.iter_mut().enumerate().find(|(_, b)| {
            b.last_attempt
                .is_none_or(|t| now < t || now.saturating_sub(t) >= REFRESH_MS)
        }) {
            let number = index + 1;
            let output = run_smart_command(
                Command::new("/sbin/get_hd_smartinfo")
                    .arg("-d")
                    .arg(number.to_string()),
            );
            let text = output
                .as_ref()
                .filter(|o| o.status.success())
                .and_then(|o| std::str::from_utf8(&o.stdout).ok());
            bay.update(text.unwrap_or_default(), now);
            if bay.metric.checked_at_ms.is_none() {
                tracing::warn!(number, "QNAP SMART data unavailable");
            }
        }
        for bay in &self.bays {
            if let Some(temperature_celsius) = bay.temperature {
                temperatures.push(DriveTemperatureMetric {
                    device: bay.metric.device.clone(),
                    temperature_celsius,
                });
            }
        }
        self.bays.iter().map(|b| b.metric.clone()).collect()
    }
}

impl Bay {
    fn empty(device: String) -> Self {
        Self {
            last_attempt: None,
            temperature: None,
            metric: DriveSmartMetric {
                device,
                ..DriveSmartMetric::default()
            },
        }
    }

    fn update(&mut self, text: &str, now: i64) {
        // A missing disk must not inherit the previous occupant's temperature or counters.
        *self = Self::empty(self.metric.device.clone());
        self.last_attempt = Some(now);
        for line in text.lines() {
            let mut fields = line.split_whitespace();
            let Some(id) = fields.next().and_then(|s| s.parse::<u16>().ok()) else {
                continue;
            };
            let Some(raw) = fields.nth(1).and_then(|s| s.parse::<u64>().ok()) else {
                continue;
            };
            let Some(status) = fields.nth(3) else {
                continue;
            };
            if status != "OK" {
                self.metric.flagged_attributes.push(id);
            }
            match id {
                5 => self.metric.reallocated = Some(raw),
                9 => self.metric.power_on_hours = Some(raw),
                187 => self.metric.reported_uncorrectable = Some(raw),
                194 if raw <= 125 => self.temperature = Some(raw as f32),
                197 => self.metric.pending = Some(raw),
                198 => self.metric.offline_uncorrectable = Some(raw),
                199 => self.metric.crc_errors = Some(raw),
                _ => continue,
            }
            self.metric.checked_at_ms = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_raw_values_and_clears_stale_data_after_failure() {
        let mut bay = Bay::empty("Bay 1".into());
        bay.update(
            "005 Reallocated_Sector_Ct 0 100 100 010 OK
009 Power_On_Hours 70946 020 019 000 OK
187 Uncorrectable_Errors 1 099 099 000 OK
190 Temperature_Celsius 43605426215 061 043 045 OK
194 Temperature_Celsius 43 043 057 000 OK
197 Current_Pending_Sector 2 100 100 000 WARN
198 Offline_Uncorrectable bad 100 100 000 OK",
            10,
        );
        assert_eq!(bay.temperature, Some(43.0));
        assert_eq!(bay.metric.reallocated, Some(0));
        assert_eq!(bay.metric.power_on_hours, Some(70946));
        assert_eq!(bay.metric.reported_uncorrectable, Some(1));
        assert_eq!(bay.metric.pending, Some(2));
        assert_eq!(bay.metric.flagged_attributes, [197]);
        assert_eq!(bay.metric.offline_uncorrectable, None);
        bay.update("No disk", 20);
        assert_eq!(bay.temperature, None);
        assert_eq!(bay.metric.checked_at_ms, None);
        assert_eq!(bay.metric.pending, None);
    }
}
