# Gauges protocol v1

Gauges intentionally uses ordinary JSON over HTTP. There are no WebSockets,
server commands, or bidirectional control channels.

## Authentication and device ownership

The hub is configured with a map of device ids to display names and tokens.
Every ingest request sends both:

```http
X-Gauges-Device-Id: router
Authorization: Bearer replace-with-a-long-random-token
```

The hub rejects an unknown id or a token that does not match that id. Tokens
are only accepted by the write endpoint; public read endpoints intentionally
have no authentication because the console is designed for a trusted LAN.

## Ingest

`POST /api/v1/ingest` carries the current handshake identity and one or more
buffered samples:

```json
{
  "identity": {
    "hostname": "openwrt",
    "distro": "OpenWrt",
    "distroVersion": "24.10.0",
    "kernelVersion": "6.6.73",
    "ipAddress": "192.168.1.1",
    "cpuModel": "MediaTek MT7621 ver:1 eco:3",
    "gpuTypes": []
  },
  "retentionHours": 24,
  "collectionIntervalSeconds": 10,
  "samples": [
    {
      "sampleId": "8e26e0f7-01fe-45d3-aa5c-c01ae2224d26",
      "capturedAtMs": 1786929000000,
      "cpu": { "usagePercent": 7.3, "temperatureCelsius": 51.0 },
      "memory": {
        "totalBytes": 536870912,
        "usedBytes": 168820736,
        "availableBytes": 368050176,
        "swapTotalBytes": 0,
        "swapUsedBytes": 0
      },
      "storage": [
        {
          "kind": "disk",
          "id": "disk:nvme0n1",
          "label": "nvme0n1",
          "mountPoints": ["/"],
          "totalBytes": 1000204886016,
          "usedBytes": 105294991360,
          "usagePercent": 10.53,
          "fullestFilesystem": {
            "mountPoint": "/",
            "fileSystem": "ext4",
            "totalBytes": 995907784704,
            "usedBytes": 105294991360,
            "usagePercent": 10.57
          },
          "device": "nvme0n1",
          "fileSystems": ["ext4"]
        }
      ],
      "driveTemperatures": [{ "device": "nvme0n1", "temperatureCelsius": 38.5 }],
      "networks": [],
      "gpus": [],
      "powerWatts": null,
      "uptimeSeconds": 184233
    }
  ]
}
```

Storage is reported by allocation owner rather than by mount. `disk` entries
use the whole block device capacity and retain the fullest contained filesystem
as a risk indicator. An explicitly included or broadly enabled source that has
no discoverable block owner uses the `filesystem` fallback. `btrfs` entries
carry explicit logical usable bytes, the filesystem UUID, member devices,
allocation profiles, raw member capacity, allocation counters, and read-only
device error counters when the GNU Linux ioctl backend is available. A Btrfs
root partition uses its whole top-level backing disk for the common aggregate
capacity while preserving the filesystem value in `logicalBytes`; multi-device
pools use logical capacity for the aggregate. `ubi` entries use UBIFS capacity and add UBI
eraseblock state plus backing-MTD ECC and bad-block counters when sysfs exposes
them. No storage health query resets counters or changes kernel state.

Disk entries may include `raid` for direct Linux md mounts. `level`, `arrayState`,
`raidDisks`, `degraded` (missing device count), `syncAction`, `syncPercent` (0–100)
and `members` (partition and state) come from sysfs. Live progress prefers
`/proc/mdstat` when available. Unknown counters and idle
progress are null. A resync can run with zero missing devices.

`driveSmart` is an optional list keyed by QNAP bay label or Linux whole-device name. `checkedAtMs` is null
until a readable sample is available. Missing raw attributes are null. Counters
are cumulative, including reported errors. `flaggedAttributes` contains IDs with
a non-OK QTS status or a current SMART threshold failure. NVMe drives include
an `nvme` object with critical warning bits, lifetime media errors, percentage
used and available spare. Unknown fields are null. No overall health verdict
is inferred from individual attributes.

`driveTemperatures` is an optional per-sample list of QNAP bays or whole block devices with
readable Linux `drivetemp` or NVMe hwmon sensors. Values are degrees Celsius;
missing sensors are omitted. Btrfs `deviceErrors` sums persistent read, write,
flush, corruption, and generation mismatch counters across pool members. It is
filesystem error history, not a SMART health status.

Btrfs `members` optionally lists each filesystem-local device ID, its
`missing` flag, persistent `errors` and `newErrors` observed since the first
readable sample or counter reset. A missing sysfs field stays unknown. The
pool-level `deviceErrors` uses the full set of readable counters or falls back
to the existing ioctl summary.

Btrfs entries may also include `smartHealth`, a per-whole-drive list of
`{device, status, checkedAtMs}`. Status is `pending`, `passed`, `failed`,
`standby`, or `unavailable`; `checkedAtMs` is null while pending. The probe
caches the most recent SMART check rather than
querying drives at every sample; older entries without this field are valid.

`cpuModel` and `gpuTypes` are stable hardware names discovered when the probe starts. NVIDIA
entries use the NVML model name when available; DRM devices use a readable
vendor/driver type such as `AMD (amdgpu)`. Utilization, temperature, and VRAM
remain per-sample fields rather than handshake data.

`retentionHours` is the probe's positive whole-number `retention_hours`
setting. The same value limits the probe's offline outbox and tells the hub how
much history to retain for this machine. Every ingest refreshes the stored
value, so changing the probe configuration changes that machine independently.

`collectionIntervalSeconds` is the probe's positive whole-number
`collection_interval_seconds` setting. It describes expected sample spacing;
it is not the console polling interval. The hub refreshes this value on every
ingest and returns it with summary and history data.

The response acknowledges sample ids only after the central transaction has
committed:

```json
{
  "acceptedSampleIds": ["8e26e0f7-01fe-45d3-aa5c-c01ae2224d26"],
  "serverTimeMs": 1786929000123
}
```

`(device id, sample id)` is unique, so replaying a batch after an ambiguous
network failure is safe. The probe deletes only acknowledged local rows.

## Time

Each sample contains the probe's Unix timestamp. The hub stores that timestamp
unchanged and separately records its own receipt time. It does not estimate or
correct clock skew. Each machine's retention is evaluated against hub receipt
time using its probe-supplied hour count, while charts and online state use the
original capture time.

## Read API and polling

- `GET /health` reports hub liveness.
- `GET /api/v1/devices/index` returns the sorted configured device ids, their
  total/online/offline counts, newest probe-local metric timestamp, and a
  revision fingerprint. It reads only compact device status metadata, not
  retained samples, so the console can draw the complete card directory and
  fleet counters cheaply.
- `POST /api/v1/devices/sync` accepts `{"deviceIds":["router","nas"]}` and
  returns a map from each requested configured id to its current summary. The
  value is `null` until that device completes its first authenticated ingest.
- `POST /api/v1/history/sync` accepts a `machines` map. Each key is a device id;
  each value is either `null` for the full retained history or the last
  probe-local metric timestamp already known by the console.

For example, an incremental history request can mix first loads and deltas:

```json
{
  "machines": {
    "router": 1786929000000,
    "nas": null
  }
}
```

The response preserves the same map shape. Each machine contains its
`retentionHours`, `collectionIntervalSeconds`, ascending samples, and
`nextMetricTimeMs`, the greatest probe `capturedAtMs` returned (or the supplied
timestamp when no newer row exists).

The history timestamp boundary is exclusive: only samples with a greater probe
timestamp are returned. With this deliberately simple timestamp cursor, two
samples from one probe captured in the same millisecond are not distinguishable
after the first sync, and a clock moving backward can hide updates while a card
remains subscribed. Evicting and later resubscribing the card performs a fresh
full sync. Probe clocks are not normalized or aligned between machines.

Both batch endpoints accept up to the current hard limit of 1,000 machines.
Unknown ids are ignored. The console requests summaries only for the
viewport plus its overscan window, requests histories only for expanded members
of that set, and discards both data and cursors after a machine leaves it.
Console polling is independent of probe collection. One machine may return
several new samples in a delta while another returns none; an empty delta does
not mean that the machine is offline and does not create a chart gap. Liveness
compares the latest probe timestamp with current time using a grace of at least
twice the machine's advertised collection interval. Chart gaps use the
advertised interval against adjacent probe timestamps. Neither calculation
attempts clock-skew correction.
There is no separate hub or console history-duration cap. A very large probe
retention value therefore produces a proportionally large database and initial
history response; selecting a practical number of hours is the operator's
responsibility.

Unknown JSON fields are ignored for forward compatibility within protocol v1.
The embedded redb schemas are deliberately destructive: a schema version
change drops old metrics rather than migrating them.
