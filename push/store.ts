import { Database } from 'bun:sqlite';
import { generateVAPIDKeys, sendNotification, WebPushError, type PushSubscription } from 'web-push';

export class Subscribers {
  private db: Database;
  readonly publicKey: string;
  private vapidDetails;

  constructor(path: string, subject: string, private transport = sendNotification) {
    this.db = new Database(path, {create: true});
    this.db.exec(`
      PRAGMA foreign_keys = ON;
      CREATE TABLE IF NOT EXISTS identity (id INTEGER PRIMARY KEY, keys TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS subscriber (endpoint TEXT PRIMARY KEY, data TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS status (endpoint TEXT REFERENCES subscriber ON DELETE CASCADE,
        device TEXT, issues TEXT, PRIMARY KEY (endpoint,device));
    `);
    this.db.run('INSERT OR IGNORE INTO identity VALUES (1,?)', [JSON.stringify(generateVAPIDKeys())]);
    const row = this.db.query<{keys:string},[]>('SELECT keys FROM identity WHERE id=1').get()!;
    this.vapidDetails = {subject, ...JSON.parse(row.keys)} as {subject:string,publicKey:string,privateKey:string};
    this.publicKey = this.vapidDetails.publicKey;
  }

  remove(s: PushSubscription) {
    this.db.run('DELETE FROM subscriber WHERE endpoint=? AND data=?', [s.endpoint, JSON.stringify(s)]);
  }

  async register(s: PushSubscription) {
    const count = this.db.query<{n:number},[]>('SELECT count(*) n FROM subscriber').get()!.n;
    if (count >= 16 && !this.db.query('SELECT 1 FROM subscriber WHERE endpoint=?').get(s.endpoint)) return false;
    if (!await this.send(s, 'Gauges', 'Уведомления включены', 'test')) return false;
    this.db.run('INSERT OR REPLACE INTO subscriber VALUES (?,?)', [s.endpoint, JSON.stringify(s)]);
    return true;
  }

  private async send(s: PushSubscription, title: string, body: string, tag: string) {
    try {
      await this.transport(s, JSON.stringify({title,body:body.slice(0,500),tag}),
        {vapidDetails:this.vapidDetails, TTL:3600, timeout:10000, urgency:'high'});
      return true;
    } catch (error) {
      const code = error instanceof WebPushError ? error.statusCode : 0;
      if (code === 404 || code === 410) this.remove(s);
      console.error('Push delivery failed', code, error instanceof Error ? error.name : 'unknown');
      return false;
    }
  }

  async deliver(id: string, name: string, issues: string[]) {
    const rows = this.db.query<{data:string,issues:string|null},[string]>(`
      SELECT data,issues FROM subscriber LEFT JOIN status ON subscriber.endpoint=status.endpoint AND status.device=?
    `).all(id);
    await Promise.all(rows.map(async row => {
      const s: PushSubscription = JSON.parse(row.data);
      const next = JSON.stringify(issues);
      if (next === (row.issues ?? '[]')) return;
      const body = issues.length ? issues.join(' · ') : 'Предыдущие предупреждения сняты';
      // Commit only after acceptance so transient delivery failures retry on the next poll.
      if (await this.send(s, name, body, id))
        this.db.run('INSERT OR REPLACE INTO status SELECT endpoint,?,? FROM subscriber WHERE data=?',
          [id,next,row.data]);
    }));
  }
}
