use std::{collections::HashMap, fs, path::Path};

use gauges_shared::{BtrfsDeviceErrorMetric as Errors, BtrfsMember, StorageMetric};

use super::read_bool;

pub(super) fn members(root: &Path) -> Vec<BtrfsMember> {
    let Ok(entries) = fs::read_dir(root.join("devinfo")) else {
        return Vec::new();
    };
    let mut members = entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let path = entry.path();
            Some(BtrfsMember {
                id,
                missing: read_bool(path.join("missing")),
                errors: fs::read_to_string(path.join("error_stats"))
                    .ok()
                    .and_then(|s| parse(&s)),
                new_errors: 0,
            })
        })
        .collect::<Vec<_>>();
    members.sort_by_key(|m| m.id);
    members
}

fn parse(text: &str) -> Option<Errors> {
    let values: HashMap<_, _> = text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            Some((fields.next()?, fields.next()?.parse::<u64>().ok()?))
        })
        .collect();
    Some(Errors {
        read: *values.get("read_errs")?,
        write: *values.get("write_errs")?,
        flush: *values.get("flush_errs")?,
        corruption: *values.get("corruption_errs")?,
        generation: *values.get("generation_errs")?,
    })
}

pub(super) fn sum(members: &[BtrfsMember]) -> Option<Errors> {
    let mut total = Errors::default();
    for member in members {
        let e = member.errors.as_ref()?;
        total.read = total.read.saturating_add(e.read);
        total.write = total.write.saturating_add(e.write);
        total.flush = total.flush.saturating_add(e.flush);
        total.corruption = total.corruption.saturating_add(e.corruption);
        total.generation = total.generation.saturating_add(e.generation);
    }
    (!members.is_empty()).then_some(total)
}

#[derive(Default)]
pub(super) struct ErrorTracker {
    // Device IDs are local to a filesystem. A reset starts a fresh baseline.
    counters: HashMap<(String, u64), (u64, u64)>,
}

impl ErrorTracker {
    pub(super) fn observe(&mut self, storage: &mut [StorageMetric]) {
        for pool in storage {
            if let StorageMetric::Btrfs { uuid, members, .. } = pool {
                for member in members {
                    if let Some(errors) = &member.errors {
                        member.new_errors = self.delta(uuid, member.id, errors.total());
                    }
                }
            }
        }
    }

    fn delta(&mut self, uuid: &str, id: u64, total: u64) -> u64 {
        let (previous, added) = self
            .counters
            .entry((uuid.to_owned(), id))
            .or_insert((total, 0));
        if total < *previous {
            *added = 0;
        } else {
            *added = added.saturating_add(total - *previous);
        }
        *previous = total;
        *added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_degraded_pool_without_turning_missing_stats_into_zero() {
        let root = tempfile::tempdir().unwrap();
        let dev = root.path().join("devinfo/1");
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("missing"), "0\n").unwrap();
        fs::write(
            dev.join("error_stats"),
            "write_errs 0\nread_errs 2292\nflush_errs 0\ncorruption_errs 1229\ngeneration_errs 0\n",
        )
        .unwrap();
        assert_eq!(sum(&members(root.path())).unwrap().total(), 3521);
        let other = root.path().join("devinfo/2");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("missing"), "1\n").unwrap();
        fs::write(other.join("error_stats"), "read_errs 0\n").unwrap();
        let result = members(root.path());
        assert_eq!(result[1].missing, Some(true));
        assert_eq!(sum(&result), None);
    }

    #[test]
    fn distinguishes_existing_errors_from_growth_and_reset() {
        let mut tracker = ErrorTracker::default();
        assert_eq!(tracker.delta("bulk", 1, 3521), 0);
        assert_eq!(tracker.delta("bulk", 1, 3523), 2);
        assert_eq!(tracker.delta("data", 1, 4), 0);
        assert_eq!(tracker.delta("bulk", 1, 3523), 2);
        assert_eq!(tracker.delta("bulk", 1, 0), 0);
        assert_eq!(tracker.delta("bulk", 1, 1), 1);
    }
}
