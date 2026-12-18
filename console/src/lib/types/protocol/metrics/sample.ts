import type { CpuMetric, GpuMetric, MemoryMetric, NetworkMetric } from './system';
import type { DriveSmartMetric, DriveTemperatureMetric, StorageMetric } from './storage';

export interface MetricSample {
  sampleId: string;
  capturedAtMs: number;
  cpu: CpuMetric;
  memory: MemoryMetric;
  storage: StorageMetric[];
  driveSmart?: DriveSmartMetric[];
  driveTemperatures?: DriveTemperatureMetric[];
  networks: NetworkMetric[];
  gpus: GpuMetric[];
  powerWatts: number | null;
  uptimeSeconds: number;
}
