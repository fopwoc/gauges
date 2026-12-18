<script lang="ts">
  import { formatTemperature } from '#lib/metrics.ts';
  import type { DriveSmartMetric, DriveTemperatureMetric } from '#lib/types.ts';

  let { drives, temperatures }: {
    drives: DriveSmartMetric[];
    temperatures: DriveTemperatureMetric[];
  } = $props();

  const counters = [
    ['reallocated', 'Reallocated'],
    ['pending', 'Pending'],
    ['offlineUncorrectable', 'Offline uncorrectable'],
    ['reportedUncorrectable', 'Reported errors'],
    ['crcErrors', 'CRC errors']
  ] as const;
</script>

<div class="bays" aria-label="Drive SMART attributes">
  {#each drives as drive (drive.device)}
    {@const temperature = temperatures.find((item) => item.device === drive.device)}
    <div>
      <strong>{drive.device} · SMART</strong>
      {#if drive.checkedAtMs == null}
        <span>Awaiting data</span>
      {:else}
        {#if temperature}<span>{formatTemperature(temperature.temperatureCelsius)}</span>{/if}
        {#if drive.powerOnHours != null}<span>{drive.powerOnHours.toLocaleString()} h</span>{/if}
        <span>Checked {new Date(drive.checkedAtMs).toLocaleTimeString()}</span>
        {#if drive.nvme}
          {@const health = drive.nvme}
          <span class:attention={(health.criticalWarning ?? 0) > 0}>Critical warning {health.criticalWarning ?? '—'}</span>
          <span class:attention={(health.mediaErrors ?? 0) > 0}>Media errors {health.mediaErrors ?? '—'}</span>
          <span class:attention={(health.percentageUsed ?? 0) >= 100}>Endurance used {health.percentageUsed == null ? '—' : `${health.percentageUsed}%`}</span>
          <span>Spare {health.availableSpare == null ? '—' : `${health.availableSpare}%`}</span>
        {:else}
          {#each counters as [key, label]}
            <span class:attention={(drive[key] ?? 0) > 0}>{label} {drive[key] ?? '—'}</span>
          {/each}
        {/if}
      {/if}
      {#if drive.flaggedAttributes.length}
        <span class="attention">Flagged attributes {drive.flaggedAttributes.join(', ')}</span>
      {/if}
    </div>
  {/each}
</div>

<style>
  .bays { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 20rem), 1fr)); gap: var(--space-md); margin-top: var(--space-lg); }
  .bays > div { display: flex; flex-wrap: wrap; gap: var(--space-2xs) var(--space-sm); color: var(--color-muted); font: var(--text-xs) var(--font-mono); }
  strong { color: var(--color-ink); }
  .attention { color: var(--color-danger); font-weight: 650; }
</style>
