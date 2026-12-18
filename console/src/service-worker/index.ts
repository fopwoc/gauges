/// <reference lib="webworker" />
export {};
const worker = self as unknown as ServiceWorkerGlobalScope;

worker.addEventListener('push', event => {
  const {title,body,tag} = event.data?.json() ?? {};
  event.waitUntil(worker.registration.showNotification(title || 'Gauges', {
    body, tag, icon: '/icon-192.png'
  }));
});

worker.addEventListener('notificationclick', event => {
  event.notification.close();
  event.waitUntil((async () => {
    const windows = await worker.clients.matchAll({type:'window', includeUncontrolled:true});
    if (windows.length) await windows[0].focus();
    else await worker.clients.openWindow('/');
  })());
});
