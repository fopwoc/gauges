use serde::{Deserialize, Serialize};

use super::{
    CpuMetric, DriveSmartMetric, DriveTemperatureMetric, GpuMetric, MemoryMetric, NetworkMetric,
    StorageMetric,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MetricSample {
    pub sample_id: String,
    pub captured_at_ms: i64,
    pub cpu: CpuMetric,
    pub memory: MemoryMetric,
    pub storage: Vec<StorageMetric>,
    #[serde(default)]
    pub drive_temperatures: Vec<DriveTemperatureMetric>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drive_smart: Vec<DriveSmartMetric>,
    pub networks: Vec<NetworkMetric>,
    pub gpus: Vec<GpuMetric>,
    pub power_watts: Option<f64>,
    pub uptime_seconds: u64,
}
