use std::{fs, path::Path};

use gauges_shared::{RaidMember, RaidMetric};

use super::read_u64;

pub(super) fn collect(sys_root: &Path, proc_root: &Path, device: &str) -> Option<RaidMetric> {
    // Older QTS kernels expose /sys/block but omit /sys/class/block.
    let md = sys_root.join("block").join(device).join("md");
    let read = |key: &str| {
        fs::read_to_string(md.join(key))
            .ok()
            .map(|s| s.trim().to_owned())
    };
    let level = read("level")?;
    let mut members = fs::read_dir(&md)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let partition = entry.file_name().to_str()?.strip_prefix("dev-")?.to_owned();
            let state = fs::read_to_string(entry.path().join("state"))
                .ok()
                .map(|s| s.trim().to_owned());
            Some(RaidMember { partition, state })
        })
        .collect::<Vec<_>>();
    members.sort_by(|a, b| a.partition.cmp(&b.partition));
    let sync_action = read("sync_action");
    let sync_percent = match sync_action.as_deref() {
        None | Some("idle" | "frozen") => None,
        // QTS 4.3 reports checkpointed sync_completed while mdstat tracks live progress.
        _ => fs::read_to_string(proc_root.join("mdstat"))
            .ok()
            .and_then(|text| live_progress(&text, device))
            .or_else(|| read("sync_completed").and_then(|s| progress(&s))),
    };
    Some(RaidMetric {
        level,
        members,
        sync_action,
        sync_percent,
        array_state: read("array_state"),
        raid_disks: read_u64(md.join("raid_disks")),
        degraded: read_u64(md.join("degraded")),
    })
}

fn live_progress(text: &str, device: &str) -> Option<f32> {
    let mut lines = text.lines();
    lines.find(|line| {
        line.split_once(':')
            .is_some_and(|(name, _)| name.trim() == device)
    })?;
    lines
        .take_while(|line| line.starts_with(char::is_whitespace))
        .find_map(|line| {
            let (_, stats) = line.split_once('%')?;
            let (fraction, _) = stats.trim_start().strip_prefix('(')?.split_once(')')?;
            progress(fraction)
        })
}

fn progress(value: &str) -> Option<f32> {
    let (done, total) = value.split_once('/')?;
    let done = done.trim().parse::<u64>().ok()?;
    let total = total.trim().parse::<u64>().ok()?;
    (total > 0 && done <= total).then(|| (100.0 * done as f64 / total as f64) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_requested_array_across_multiple_sync_operations() {
        let text = "md01 : active raid1
    [==>] recovery = 22.0% (22/100)
md1 : active raid1
    1000 blocks [UU]
md0 : active raid1
    [==>] resync = 16.5% (647276416/3905449556) finish=352.3min";
        assert_eq!(live_progress(text, "md1"), None);
        assert_eq!(live_progress(text, "md01"), Some(22.0));
        assert_eq!(live_progress(text, "md0").unwrap().floor(), 16.0);
    }

    #[test]
    fn tracks_large_arrays_and_missing_members_without_assuming_health() {
        let root = tempfile::tempdir().unwrap();
        let md = root.path().join("block/md0/md");
        fs::create_dir_all(md.join("dev-sda3")).unwrap();
        for (key, value) in [
            ("level", "raid1\n"),
            ("raid_disks", "2"),
            ("degraded", "1"),
            ("sync_action", "recover"),
            ("sync_completed", "3905449556 / 7810899112\n"),
            ("dev-sda3/state", "in_sync\n"),
        ] {
            fs::write(md.join(key), value).unwrap();
        }
        let raid = collect(root.path(), root.path(), "md0").unwrap();
        assert_eq!(raid.sync_percent, Some(50.0));
        assert_eq!(raid.degraded, Some(1));
        assert_eq!(raid.members[0].partition, "sda3");
        assert_eq!(raid.members[0].state.as_deref(), Some("in_sync"));
        fs::write(md.join("sync_action"), "idle").unwrap();
        fs::write(md.join("degraded"), "unknown").unwrap();
        let raid = collect(root.path(), root.path(), "md0").unwrap();
        assert_eq!(raid.degraded, None);
        assert_eq!(raid.sync_percent, None);
        assert!(collect(root.path(), root.path(), "sda").is_none());
        for value in ["none", "0 / 0", "4 / 3", "-1 / 9"] {
            assert_eq!(progress(value), None);
        }
    }
}
