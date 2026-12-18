use std::{fs, path::Path, process::Command, time::UNIX_EPOCH};

use gauges_shared::{DriveSmartMetric, NvmeHealth, SmartHealthStatus as Status};
use serde_json::Value;

use super::run_smart_command;

type Reading = (Status, Option<DriveSmartMetric>);

pub(super) fn read(device: &str, now: i64) -> Reading {
    let report = Path::new("/run/gauges-smart").join(format!("{device}.json"));
    if let Some(reading) = cached_report(&report, device, now) {
        return reading;
    }
    let Some(output) = run_smart_command(
        Command::new("smartctl")
            .args([
                "--json=c",
                "--health",
                "--attributes",
                "--nocheck=standby,3",
            ])
            .arg(format!("/dev/{device}")),
    ) else {
        return (Status::Unavailable, None);
    };
    parse(device, now, &output.stdout, output.status.code())
}

fn cached_report(path: &Path, device: &str, now: i64) -> Option<Reading> {
    let file = fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    let time = i64::try_from(
        meta.modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis(),
    )
    .ok()?;
    if !(0..=45 * 60 * 1000).contains(&(now - time)) || meta.len() > 256 * 1024 {
        return None;
    }
    let data = std::io::read_to_string(file).ok()?;
    Some(parse(device, time, data.as_bytes(), None))
}

fn parse(device: &str, time: i64, bytes: &[u8], code: Option<i32>) -> Reading {
    let json: Value = serde_json::from_slice(bytes).unwrap_or_default();
    let code = code.or_else(|| {
        json.pointer("/smartctl/exit_status")?
            .as_i64()?
            .try_into()
            .ok()
    });
    let status = match json
        .pointer("/smart_status/passed")
        .and_then(Value::as_bool)
    {
        Some(false) => Status::Failed,
        _ if code.is_some_and(|c| c & 8 != 0) => Status::Failed,
        Some(true) => Status::Passed,
        None if code == Some(3) => Status::Standby,
        None => Status::Unavailable,
    };
    let mut attrs = DriveSmartMetric {
        device: device.into(),
        checked_at_ms: Some(time),
        power_on_hours: json.pointer("/power_on_time/hours").and_then(Value::as_u64),
        ..Default::default()
    };
    if let Some(log) = json
        .get("nvme_smart_health_information_log")
        .filter(|v| v.is_object())
    {
        attrs.nvme = Some(NvmeHealth {
            critical_warning: log["critical_warning"].as_u64(),
            percentage_used: log["percentage_used"].as_u64(),
            media_errors: log["media_errors"].as_u64(),
            available_spare: log["available_spare"].as_u64(),
        });
    } else if let Some(rows) = json
        .pointer("/ata_smart_attributes/table")
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty())
    {
        for row in rows {
            let Some(id) = row["id"].as_u64().and_then(|n| u16::try_from(n).ok()) else {
                continue;
            };
            if row["when_failed"].as_str() == Some("now") {
                attrs.flagged_attributes.push(id);
            }
            let raw = row["raw"]["value"].as_u64();
            match id {
                5 => attrs.reallocated = raw,
                9 => attrs.power_on_hours = attrs.power_on_hours.or(raw),
                187 => attrs.reported_uncorrectable = raw,
                197 => attrs.pending = raw,
                198 => attrs.offline_uncorrectable = raw,
                199 => attrs.crc_errors = raw,
                _ => {}
            }
        }
    } else {
        return (status, None);
    }
    (status, Some(attrs))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_standby_failure_and_inaccessible_disks() {
        for (code, status) in [
            (2, Status::Unavailable),
            (3, Status::Standby),
            (8, Status::Failed),
        ] {
            assert_eq!(parse("sda", 1, b"{}", Some(code)), (status, None));
        }
    }
    #[test]
    fn reads_ata_even_when_smartctl_reports_historical_errors() {
        let (status,attrs)=parse("sda",1,br#"{"smart_status":{"passed":true},"ata_smart_attributes":{"table":[{"id":197,"raw":{"value":3},"when_failed":"now"},{"id":5,"raw":{"value":0}}]}}"#,Some(64));
        assert_eq!(status, Status::Passed);
        let attrs = attrs.unwrap();
        assert_eq!(attrs.pending, Some(3));
        assert_eq!(attrs.reallocated, Some(0));
        assert_eq!(attrs.flagged_attributes, [197]);
        assert_eq!(attrs.crc_errors, None);
    }
    #[test]
    fn reads_nvme_report_and_rejects_stale_cache() {
        let f = tempfile::NamedTempFile::new().unwrap();
        fs::write(f.path(),br#"{"smartctl":{"exit_status":8},"nvme_smart_health_information_log":{"percentage_used":103,"media_errors":2,"critical_warning":4}}"#).unwrap();
        let now = UNIX_EPOCH.elapsed().unwrap().as_millis() as i64;
        let (status, metrics) = cached_report(f.path(), "nvme0n1", now).unwrap();
        assert_eq!(status, Status::Failed);
        assert_eq!(metrics.unwrap().nvme.unwrap().percentage_used, Some(103));
        assert!(cached_report(f.path(), "nvme0n1", now + 3600000).is_none());
    }
}
