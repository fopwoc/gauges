import type { DeviceIndexResponse, DeviceSummarySyncResponse } from '../console/src/lib/types/protocol/devices';
import { alerts } from './alerts';

export async function poll(hub: string, deliver: (id: string, name: string, issues: string[]) => Promise<void>) {
  const index = await fetch(hub + '/api/v1/devices/index', {signal: AbortSignal.timeout(8000)});
  if (!index.ok) throw new Error('Device index unavailable');
  const {deviceIds} = await index.json() as DeviceIndexResponse;
  const response = await fetch(hub + '/api/v1/devices/sync', {
    method: 'POST', signal: AbortSignal.timeout(8000),
    headers: {'Content-Type': 'application/json'}, body: JSON.stringify({deviceIds})
  });
  if (!response.ok) throw new Error('Device sync failed');
  const {devices, serverTimeMs} = await response.json() as DeviceSummarySyncResponse;
  for (const device of Object.values(devices)) {
    if (!device) continue;
    const issues = alerts(device, serverTimeMs);
    if (issues) await deliver(device.deviceId, device.displayName, issues);
  }
}
