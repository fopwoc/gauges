<script lang="ts">
  import type { BtrfsStorageMetric } from '#lib/types.ts';

  let { pool }: { pool: BtrfsStorageMetric } = $props();
</script>

<div class="health" aria-label={`Drive health for ${pool.label}`}>
  {#each pool.members ?? [] as member (member.id)}
    {@const counters = member.errors}
    {#if member.missing || member.newErrors || (counters && Object.values(counters).some(Boolean))}
      <div>
        <strong class:failed={member.missing || member.newErrors > 0}>
          Btrfs ID {member.id}{member.missing ? ' · missing' : ''}
        </strong>
        {#if member.newErrors > 0}
          <span class="failed">+{member.newErrors.toLocaleString()} since probe start</span>
        {/if}
        {#if counters}
          {#each Object.entries(counters) as [name, value]}
            {#if value > 0}<span>{name} {value.toLocaleString()}</span>{/if}
          {/each}
        {/if}
      </div>
    {/if}
  {/each}
  <div>
    {#each pool.smartHealth ?? [] as health (health.device)}
      <span class:failed={health.status === 'failed'} title={health.checkedAtMs == null ? 'Awaiting first check' : `Checked ${new Date(health.checkedAtMs).toLocaleString()}`}>
        SMART {health.device} · {health.status}
      </span>
    {:else}
      <span>SMART · awaiting probe</span>
    {/each}
  </div>
</div>

<style>
  .health { display: grid; gap: var(--space-xs); margin-top: var(--space-xs); color: var(--color-muted); font: var(--text-xs) var(--font-mono); }
  .health div { display: flex; flex-wrap: wrap; gap: var(--space-2xs) var(--space-sm); }
  .failed { color: var(--color-danger); font-weight: 650; }
</style>
