import { expect, test } from 'bun:test';
import { generateRequestDetails, generateVAPIDKeys, type PushSubscription } from 'web-push';
import { Subscribers } from './store';
import { subscription } from './subscription';
import { alerts } from './alerts';

const example = {
  endpoint:'https://web.push.apple.com/example',
  keys:{auth:Buffer.alloc(16).toString('base64url'),p256dh:generateVAPIDKeys().publicKey}
};

test('restrict subscriptions to browser push providers', () => {
  expect(subscription(example)).toEqual(example);
  for (const endpoint of ['https://localhost/a','http://web.push.apple.com/a','https://web.push.apple.com@localhost/a','https://web.push.apple.com:2020/a'])
    expect(subscription({...example,endpoint})).toBeNull();
});

test('encrypt, send changes once per subscriber and device, then resolve', async () => {
  let sent = 0;
  const store = new Subscribers(':memory:','https://example.org', async (s:PushSubscription,payload,options) => {
    const req = generateRequestDetails(s,payload ?? "",options);
    expect(req.headers['Content-Encoding']).toBe('aes128gcm');
    sent++;
    return {statusCode:201,headers:{},body:''};
  });
  expect(await store.register(example)).toBeTrue();
  for (const device of ['server','nas']) {
    await store.deliver(device,device,[]);
    await store.deliver(device,device,['SMART']);
    await store.deliver(device,device,['SMART']);
    await store.deliver(device,device,[]);
  }
  expect(sent).toBe(5);
  store.remove(example);
  await store.deliver('nas','nas',['SMART']);
  expect(sent).toBe(5);
});

test('ignore short disconnects, catch degraded mirrors and disk heat', () => {
  const d = {online:false,lastMetricTimeMs:1000,latestSample:{
    storage:[{kind:'disk',label:'md0',raid:{degraded:1}}],
    driveTemperatures:[{device:'Bay 1',temperatureCelsius:50}]
  }} as Parameters<typeof alerts>[0];
  expect(alerts(d,100_000)).toBeNull();
  expect(alerts(d,181_000)).toHaveLength(1);
  d.online=true;
  expect(alerts(d,181_000)).toHaveLength(2);
});
