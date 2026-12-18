<script lang="ts">
  import { onMount } from 'svelte';

  const api = '/api/v1/push';
  let registration: ServiceWorkerRegistration | undefined;
  let publicKey = $state('');
  let active = $state(false);
  let busy = $state(false);
  let message = $state('');

  onMount(() => {
    if (!window.isSecureContext || !('serviceWorker' in navigator)) return;
    void prepare();
  });

  async function prepare() {
    const response = await fetch(api).catch(() => null);
    if (!response?.ok || !response.headers.get('content-type')?.includes('application/json')) return;
    if (!('PushManager' in window) || !('Notification' in window)) {
      message = 'On iPhone, add Gauges to your Home Screen and open it there to enable alerts.';
      return;
    }
    registration = await navigator.serviceWorker.ready;
    active = !!await registration.pushManager.getSubscription();
    publicKey = (await response.json()).publicKey;
  }

  async function change(action: 'enable' | 'disable' | 'test') {
    if (!registration || busy) return;
    busy = true;
    message = '';
    let created: PushSubscription | undefined;
    try {
      if (action === 'enable' && await Notification.requestPermission() !== 'granted')
        throw new Error('Allow notifications in settings to receive alerts.');
      const manager = registration.pushManager;
      const sub = await manager.getSubscription() ?? (created = await manager.subscribe({
        userVisibleOnly: true, applicationServerKey: publicKey
      }));
      const response = await fetch(api, {
        method: action === 'disable' ? 'DELETE' : 'POST',
        headers: {'Content-Type':'application/json'}, body: JSON.stringify(sub)
      });
      if (!response.ok) throw new Error(response.status === 429 ? 'Wait five seconds and retry.' : 'Push service unavailable. Please retry.');
      if (action === 'disable') await sub.unsubscribe();
      active = action !== 'disable';
      message = active ? 'Test notification sent.' : 'Notifications disabled.';
    } catch (error) {
      await created?.unsubscribe().catch(() => {});
      message = error instanceof Error ? error.message : 'Check notification permissions.';
    } finally {
      busy = false;
    }
  }
</script>

{#if publicKey || message}
  <div class="alerts">
    {#if publicKey}
      <button disabled={busy} onclick={() => change(active ? 'disable' : 'enable')}>
        {active ? 'Disable alerts' : 'Enable alerts'}
      </button>
      {#if active}<button disabled={busy} onclick={() => change('test')}>Test push</button>{/if}
    {/if}
    <span role="status">{message}</span>
  </div>
{/if}

<style>
  .alerts { display: flex; flex-wrap: wrap; align-items: center; gap: .75rem; margin-bottom: 1rem; font-size: .875rem; }
  button { padding: .55rem .85rem; border: 1px solid currentColor; border-radius: .5rem; color: var(--color-accent); background: transparent; cursor: pointer; }
  button:disabled { opacity: .5; cursor: wait; }
</style>
