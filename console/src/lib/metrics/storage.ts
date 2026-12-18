import type { FilesystemConstraintMetric, MetricSample, StorageMetric } from '../types';
import { usagePercent } from './format';

export interface StorageSummary {
  totalBytes: number;
  usedBytes: number;
  usagePercent: number;
  poolCount: number;
  fullest: StorageMetric;
  fullestFilesystem: FilesystemConstraintMetric | null;
}

export function summarizeStorage(storage: StorageMetric[]): StorageSummary | null {
  if (storage.length === 0) return null;
  const totalBytes = storage.reduce((sum, pool) => sum + pool.totalBytes, 0);
  const usedBytes = storage.reduce((sum, pool) => sum + pool.usedBytes, 0);
  const fullest = storage.reduce((current, pool) =>
    pool.usagePercent > current.usagePercent ? pool : current
  );
  const fullestFilesystem = storage
    .flatMap((pool) => pool.fullestFilesystem ? [pool.fullestFilesystem] : [])
    .reduce<FilesystemConstraintMetric | null>(
      (current, filesystem) =>
        current == null || filesystem.usagePercent > current.usagePercent ? filesystem : current,
      null
    );
  return {
    totalBytes,
    usedBytes,
    usagePercent: usagePercent(usedBytes, totalBytes),
    poolCount: storage.length,
    fullest,
    fullestFilesystem
  };
}

export function storageWarning(sample: MetricSample): string | null {
  for (const pool of sample.storage) {
    if (pool.kind === 'btrfs') {
      if (pool.members?.some((member) => member.missing)) return `${pool.label} · Missing Btrfs device`;
      const failed = pool.smartHealth?.find((drive) => drive.status === 'failed');
      if (failed) return `${failed.device} · SMART failed`;
      const added = pool.members?.reduce((sum, member) => sum + member.newErrors, 0) ?? 0;
      if (added > 0) return `${pool.label} · Btrfs errors +${added.toLocaleString()} since probe start`;
    }
    if (pool.kind !== 'disk' || !pool.raid) continue;
    if ((pool.raid.degraded ?? 0) > 0 || pool.raid.members.some((m) => m.state?.includes('faulty'))) {
      return `${pool.label} · RAID degraded`;
    }
  }
  for (const drive of sample.driveSmart ?? []) {
    if (drive.nvme && ((drive.nvme.criticalWarning ?? 0) > 0 || (drive.nvme.mediaErrors ?? 0) > 0 || (drive.nvme.percentageUsed ?? 0) >= 100)) {
      return `${drive.device} · Check NVMe health`;
    }
    if (drive.flaggedAttributes.length || (drive.pending ?? 0) > 0 || (drive.offlineUncorrectable ?? 0) > 0) {
      return `${drive.device} · Check SMART`;
    }
  }
  return null;
}
