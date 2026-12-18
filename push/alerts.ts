import type { DeviceSummary } from '../console/src/lib/types/protocol/devices';

export function alerts(device: DeviceSummary, now: number): string[] | null {
  const sample = device.latestSample;
  if (!device.online || !sample) {
    // Don't report recovery during a short gap in telemetry.
    return now - device.lastMetricTimeMs >= 180_000 ? ['Нет данных более 3 минут'] : null;
  }
  const issues: string[] = [];
  for (const volume of sample.storage) {
    if (volume.usagePercent >= 90) issues.push(volume.label + ' заполнен ≥90%');
    if (volume.kind === 'disk' && (volume.raid?.degraded ?? 0) > 0)
      issues.push(volume.label + ' RAID деградировал');
    if (volume.kind === 'btrfs') {
      if (volume.members?.some(m => m.missing)) issues.push(volume.label + ' отсутствует диск');
      if (volume.members?.some(m => m.newErrors > 0)) issues.push(volume.label + ' новые ошибки Btrfs');
      for (const drive of volume.smartHealth ?? [])
        if (drive.status === 'failed') issues.push(drive.device + ' SMART FAILED');
    }
  }
  for (const disk of sample.driveSmart ?? []) {
    if (!disk.checkedAtMs && disk.device.startsWith('Bay ')) issues.push(disk.device + ' нет SMART');
    if (disk.flaggedAttributes.length || disk.nvme?.criticalWarning)
      issues.push(disk.device + ' критический SMART');
    if (disk.reallocated) issues.push(disk.device + ' переназначенные секторы');
    if (disk.pending) issues.push(disk.device + ' нестабильные секторы');
    if (disk.offlineUncorrectable) issues.push(disk.device + ' нечитаемые секторы');
  }
  for (const disk of sample.driveTemperatures ?? [])
    if (disk.temperatureCelsius >= 50) issues.push(disk.device + ' ≥50 °C');
  return issues.sort();
}
