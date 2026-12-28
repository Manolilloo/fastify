// La puerta: comprueba que la petición tiene buena pinta y se la pasa a la única sala donde vive todo.
import { DurableObject } from "cloudflare:workers";
import { Nope, People } from "./gente.js";
import { JAM, Ronda, fresh } from "./ronda.js";

const MAX_BODY = 1024;
const answer = (status, body) => Response.json(body, { status, headers: { "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" } });
const refuse = (e) => answer(e.status, { error: e.code, message: e.message });

/** Una sola: así dos personas nunca se llevan el mismo código. */
export class Sala extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    const run = (q, ...v) => ctx.storage.sql.exec(q, ...v).toArray();
    this.people = new People({ run, whole: (f) => ctx.storage.transactionSync(f) });
  }
  ask(op, key, args, from) { return told(() => this.people.call(op, key, args, from)); }
  jam(key, args, from) { return told(() => this.people.jam(key, args, from)); }
  jamOver(id) { this.people.jamOver(id); }
  jamTo(id, code) { this.people.jamTo(id, code); }
}
/** Un «no» no viaja como excepción: se contesta. */
const told = (f) => {
  try { return { status: 200, body: f() }; } catch (e) {
    if (e instanceof Nope) return { status: e.status, body: { error: e.code, message: e.message } };
    throw e;
  }
};
const hall = (env) => env.SALA.get(env.SALA.idFromName("fastify"), { locationHint: "weur" });

/** Una por jam. Entre mensaje y mensaje duerme sin cortar a nadie, y al vaciarse se borra entera. */
export class Jam extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    const sql = ctx.storage.sql;
    sql.exec("CREATE TABLE IF NOT EXISTS bits (k TEXT PRIMARY KEY, v TEXT NOT NULL) WITHOUT ROWID");
    const kept = Object.fromEntries(sql.exec("SELECT k, v FROM bits").toArray().map((r) => [r.k, JSON.parse(r.v)]));
    this.id = kept.id;
    this.put = (k, v) => sql.exec("INSERT OR REPLACE INTO bits (k, v) VALUES (?, ?)", k, JSON.stringify(v));
    this.closing = new Set();
    const live = () => ctx.getWebSockets().filter((w) => w.readyState === 1 && !this.closing.has(w));
    const send = (w, s) => { try { w.send(s); } catch { /* se está yendo: ya llegará su aviso */ } };
    this.ronda = new Ronda({ ...fresh(), table: kept.table ?? fresh().table, queue: kept.queue ?? [], now: kept.now ?? fresh().now }, {
      now: Date.now,
      all: (m) => { const s = JSON.stringify(m); live().forEach((w) => send(w, s)); },
      to: (code, m) => { const s = JSON.stringify(m); ctx.getWebSockets(code).filter((w) => live().includes(w)).forEach((w) => send(w, s)); },
      here: () => [...new Set(live().flatMap((w) => ctx.getTags(w)))],
      save: this.put,
      host: (code) => ctx.waitUntil(hall(env).jamTo(this.id, code)),
    });
  }
  /** Después de cada cosa: apunta cuándo volver a mirar. */
  async rest() {
    const t = this.ronda.due(), set = await this.ctx.storage.getAlarm();
    if (t === null) { if (set !== null) await this.ctx.storage.deleteAlarm(); } else if (set !== t) await this.ctx.storage.setAlarm(Math.max(t, Date.now() + 50));
  }
  async over() {
    const id = this.id;
    for (const w of this.ctx.getWebSockets()) try { w.close(1000, "fin"); } catch { /* ya estaba cerrada */ }
    if (id) await hall(this.env).jamOver(id);
    await this.ctx.storage.deleteAlarm();
    await this.ctx.storage.deleteAll();
  }
  async fetch(request) {
    const { id, who, start, known } = JSON.parse(decodeURIComponent(request.headers.get("X-Quien")));
    const [mine, theirs] = Object.values(new WebSocketPair());
    const no = async (e, message) => { theirs.accept(); theirs.send(JSON.stringify({ t: "bye", error: e, message })); theirs.close(1000, "no"); return new Response(null, { status: 101, webSocket: mine }); };
    const empty = !this.ronda.table.people.length;
    // Alguien apuntado en la lista de jams, pero que ya no existe.
    if (empty && !start) { this.ctx.waitUntil(hall(this.env).jamOver(id)); return no("over", "esa jam ya ha terminado"); }
    if (known && !this.ronda.person(who.code)) return no("over", "ya no estás en esa jam");
    try { this.ronda.admit(who); } catch (e) { if (e instanceof Nope) return no(e.code, e.message); throw e; }
    if (this.id !== id) { this.id = id; this.put("id", id); }
    for (const w of this.ctx.getWebSockets(who.code)) { this.closing.add(w); try { w.close(4001, "otra"); } catch { /* ya estaba cerrada */ } }
    this.ctx.acceptWebSocket(theirs, [who.code]);
    theirs.send(JSON.stringify({ t: "hello", id, me: who.code, time: Date.now() }));
    this.ronda.enter(who);
    await this.rest();
    return new Response(null, { status: 101, webSocket: mine });
  }
  async webSocketMessage(ws, data) {
    const [code] = this.ctx.getTags(ws);
    if (this.closing.has(ws)) return;
    try {
      let m;
      if (typeof data !== "string" || data.length > JAM.bytes) throw new Nope(413, "size", "son demasiadas canciones a la vez");
      try { m = JSON.parse(data); } catch { /* se contesta abajo */ }
      if (!m || typeof m !== "object" || typeof m.t !== "string") throw new Nope(400, "json", "no se entiende");
      if (m.t === "leave") this.closing.add(ws);
      this.ronda.hear(code, m);
      if (m.t === "leave") ws.close(1000, "adiós");
      if (m.t === "kick") for (const w of this.ctx.getWebSockets(String(m.code))) { this.closing.add(w); w.close(1000, "fuera"); }
    } catch (e) {
      if (!(e instanceof Nope)) throw e;
      ws.send(JSON.stringify({ t: "no", error: e.code, message: e.message }));
    }
    if (!this.ronda.table.people.length) return this.over();
    if (!/^\{"t":"ping"/.test(data)) await this.rest();
  }
  async webSocketClose(ws, code) {
    const [who] = this.ctx.getTags(ws);
    const left = this.closing.has(ws);
    this.closing.add(ws);
    try { ws.close(code === 1005 || code === 1006 ? 1000 : code); } catch { /* ya estaba cerrada */ }
    if (!left) this.ronda.lost(who);
    if (!this.ronda.table.people.length) return this.over();
    await this.rest();
  }
  async webSocketError(ws) { await this.webSocketClose(ws, 1000); }
  async alarm() { if (this.ronda.tick()) return this.over(); await this.rest(); }
}

/** Una casa entera cuenta como una: en IPv6 cada aparato puede cambiar de número cuando quiera. */
const house = (ip) => (ip.includes(":") ? ip.split(":").slice(0, 4).join(":") : ip);

/** La clave no llega a guardarse ni a pasar de aquí: solo su huella. */
const print = async (secret) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret)))].map((b) => b.toString(16).padStart(2, "0")).join("");

async function join(env, secret, q, from) {
  const id = q.get("id") ?? undefined;
  if (id !== undefined && !/^[0-9a-f]{32}$/.test(id)) throw new Nope(400, "id", "no se entiende");
  const { status, body } = await hall(env).jam(await print(secret), { id, of: q.get("of") }, from);
  if (status !== 200) {
    // Por aquí solo se habla con mensajes: el «no» también.
    const [mine, theirs] = Object.values(new WebSocketPair());
    theirs.accept();
    theirs.send(JSON.stringify({ t: "bye", error: body.error, message: body.message }));
    theirs.close(1000, "no");
    return new Response(null, { status: 101, webSocket: mine });
  }
  return env.JAM.get(env.JAM.idFromName(body.id), { locationHint: "weur" }).fetch("https://jam/", { headers: { Upgrade: "websocket", "X-Quien": encodeURIComponent(JSON.stringify(body)) } });
}

export default {
  async fetch(request, env) {
    try {
      const url = new URL(request.url), op = url.pathname.match(/^\/v1\/([a-z]{2,10})$/)?.[1];
      if (!op) throw new Nope(404, "op", "eso no existe");
      const jam = op === "jam" && request.headers.get("Upgrade") === "websocket";
      if (!jam && request.method !== "POST") throw new Nope(405, "method", "solo POST");
      const secret = request.headers.get("Authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1];
      if (!secret) throw new Nope(401, "key", "falta la clave del perfil");
      if (jam) return await join(env, secret, url.searchParams, house(request.headers.get("CF-Connecting-IP") ?? ""));
      if (!(+(request.headers.get("Content-Length") ?? NaN) <= MAX_BODY)) throw new Nope(413, "size", "demasiado largo");
      let args;
      try { args = JSON.parse(await request.text()); } catch { /* se contesta abajo */ }
      if (!args || typeof args !== "object" || Array.isArray(args)) throw new Nope(400, "json", "no se entiende");
      const { status, body } = await hall(env).ask(op, await print(secret), { name: args.name, code: args.code }, house(request.headers.get("CF-Connecting-IP") ?? ""));
      return answer(status, body);
    } catch (e) {
      if (e instanceof Nope) return refuse(e);
      console.error(e?.message);
      return answer(503, { error: "down", message: "el servicio de amigos no responde: prueba en un momento" });
    }
  },
};
