export interface FilesystemConstraintMetric {
  mountPoint: string;
  fileSystem: string;
  totalBytes: number;
  usedBytes: number;
  usagePercent: number;
}

export interface StorageCommon {
  id: string;
  label: string;
  mountPoints: string[];
  totalBytes: number;
  usedBytes: number;
  usagePercent: number;
  fullestFilesystem: FilesystemConstraintMetric | null;
}

export interface DriveTemperatureMetric {
  device: string;
  temperatureCelsius: number;
}

export type DiskStorageMetric = StorageCommon & {
  kind: 'disk';
  device: string;
  fileSystems: string[];
  raid?: RaidMetric;
};

export type FilesystemStorageMetric = StorageCommon & {
  kind: 'filesystem';
  source: string;
  fileSystem: string;
};

export interface BtrfsDeviceErrorMetric {
  read: number;
  write: number;
  flush: number;
  corruption: number;
  generation: number;
}

export interface SmartDeviceHealthMetric {
  device: string;
  status: 'pending' | 'passed' | 'failed' | 'standby' | 'unavailable';
  checkedAtMs: number | null;
}

export type BtrfsStorageMetric = StorageCommon & {
  kind: 'btrfs';
  uuid: string;
  devices: string[];
  dataProfiles: string[];
  metadataProfiles: string[];
  logicalBytes: number;
  physicalBytes: number;
  allocatedBytes: number | null;
  allocationUsedBytes: number | null;
  deviceErrors: BtrfsDeviceErrorMetric | null;
  members?: {
    id: number;
    missing: boolean | null;
    errors: BtrfsDeviceErrorMetric | null;
    newErrors: number;
  }[];
  smartHealth?: SmartDeviceHealthMetric[];
};

export interface MtdHealthMetric {
  correctedBits: number | null;
  eccFailures: number | null;
  badBlocks: number | null;
  reservedBadBlocks: number | null;
  bitflipThreshold: number | null;
}

export type UbiStorageMetric = StorageCommon & {
  kind: 'ubi';
  ubiDevice: string;
  volume: string;
  mtdDevice: string | null;
  volumeBytes: number | null;
  totalPebs: number | null;
  availablePebs: number | null;
  badPebs: number | null;
  reservedForBadPebs: number | null;
  maxEraseCount: number | null;
  readOnly: boolean | null;
  corrupted: boolean | null;
  mtdHealth: MtdHealthMetric | null;
};

export type StorageMetric =
  | DiskStorageMetric
  | FilesystemStorageMetric
  | BtrfsStorageMetric
  | UbiStorageMetric;

export interface RaidMetric {
  level: string;
  arrayState: string | null;
  raidDisks: number | null;
  degraded: number | null;
  syncAction: string | null;
  syncPercent: number | null;
  members: { partition: string; state: string | null }[];
}

export interface DriveSmartMetric {
  device: string;
  checkedAtMs: number | null;
  nvme?: {
    criticalWarning: number | null;
    percentageUsed: number | null;
    mediaErrors: number | null;
    availableSpare: number | null;
  };
  flaggedAttributes: number[];
  reallocated: number | null;
  pending: number | null;
  offlineUncorrectable: number | null;
  reportedUncorrectable: number | null;
  crcErrors: number | null;
  powerOnHours: number | null;
}
