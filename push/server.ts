import { Subscribers } from './store';
import { subscription } from './subscription';
import { poll } from './monitor';

const origin = new URL(Bun.env.ORIGIN!).origin;
const hub = Bun.env.HUB_URL ?? 'http://hub:8080';
const subscribers = new Subscribers('/data/push.db', origin);
const files = new Map<string,Bun.BunFile>();
for await (const name of new Bun.Glob('**/*').scan('/console'))
  files.set('/'+name, Bun.file('/console/'+name));

let nextTest = 0;
Bun.serve({
  port: 8081, maxRequestBodySize: 4096,
  async fetch(request) {
    const path = new URL(request.url).pathname;
    if (path === '/api/v1/push') {
      if (request.method === 'GET') return Response.json({publicKey:subscribers.publicKey}, {headers:{'Cache-Control':'no-store'}});
      if (request.headers.get('origin') !== origin || request.headers.get('content-type') !== 'application/json')
        return new Response(null,{status:403});
      const s = subscription(await request.json().catch(() => null));
      if (!s) return new Response(null,{status:400});
      if (request.method === 'DELETE') subscribers.remove(s);
      else if (request.method === 'POST') {
        if (Date.now() < nextTest) return new Response(null,{status:429});
        nextTest = Date.now()+5000;
        if (!await subscribers.register(s)) return new Response(null,{status:502});
      } else return new Response(null,{status:405});
      return new Response(null,{status:204});
    }
    const file = files.get(path === '/' ? '/index.html' : path);
    if (!file) return new Response(null,{status:404});
    return new Response(file,{headers:{'Cache-Control':path.startsWith('/_app/immutable/') ?
      'public,max-age=31536000,immutable' : 'no-cache'}});
  }
});

while (true) {
  try {
    await poll(hub, subscribers.deliver.bind(subscribers));
  } catch (error) {
    console.error('Gauges monitoring failed', error instanceof Error ? error.message : 'unknown');
  }
  await Bun.sleep(60_000);
}
