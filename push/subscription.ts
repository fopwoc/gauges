import type { PushSubscription } from 'web-push';

// The LAN has no login. Never let a browser choose an arbitrary HTTP destination.
const providers = new Set(['web.push.apple.com', 'fcm.googleapis.com', 'updates.push.services.mozilla.com']);

export function subscription(value: unknown): PushSubscription | null {
  const s = value as Partial<PushSubscription> | null;
  if (typeof s?.endpoint !== 'string' || typeof s.keys?.auth !== 'string' ||
      typeof s.keys.p256dh !== 'string' || !URL.canParse(s.endpoint)) return null;
  const url = new URL(s.endpoint);
  if (url.protocol !== 'https:' || !providers.has(url.hostname) || url.port ||
      url.username || url.password || url.hash || !/^\/[A-Za-z0-9_:/=-]+$/.test(url.pathname) ||
      !/^[\w-]{22}$/.test(s.keys.auth) || !/^[\w-]{87}$/.test(s.keys.p256dh)) return null;
  return {endpoint: url.href, keys: {auth: s.keys.auth, p256dh: s.keys.p256dh}};
}
