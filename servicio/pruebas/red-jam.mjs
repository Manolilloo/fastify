// Las jams por la red, contra el servicio local (npm run local). Uso: node pruebas/red-jam.mjs
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
const BASE = process.argv[2] ?? "http://127.0.0.1:8790", wait = (ms) => new Promise((r) => setTimeout(r, ms));
if (!BASE.startsWith("http://127.0.0.1:")) throw Error("solo contra el servicio local");
async function person(name) {
  const key = randomBytes(32).toString("hex"), headers = { Authorization: `Bearer ${key}` };
  const f = async (op, args = {}) => (await fetch(`${BASE}/v1/${op}`, { method: "POST", headers, body: JSON.stringify(args) })).json();
  const me = await f("create", { name });
  if (!me.me) throw Error(me.message);
  const p = { f, code: me.me.code, got: [] };
  p.join = (q) => new Promise((ok, bad) => {
    const ws = new WebSocket(`${BASE.replace("http", "ws")}/v1/jam?${q}`, { headers });
    p.got = []; p.ws = ws; p.closed = false;
    ws.onmessage = (e) => { const m = JSON.parse(e.data); m.here = Date.now(); p.got.push(m); if (m.t === "hello" || m.t === "bye") ok(m); };
    ws.onclose = () => (p.closed = true); ws.onerror = () => bad(Error("no conecta"));
  });
  p.say = (t, m = {}) => p.ws.send(JSON.stringify({ t, ...m }));
  p.last = (t) => p.got.findLast((m) => m.t === t);
  p.until = async (t, ok = () => true) => { for (let i = 0; i < 100; i++) { const m = p.got.findLast((x) => x.t === t && ok(x)); if (m) return m; await wait(20); } throw Error(`${name} no recibe ${t}: ${JSON.stringify(p.got).slice(0, 600)}`); };
  return p;
}
const song = (n, ms = 200_000) => ({ id: `video${String(n).padStart(6, "0")}`, title: `Canción ${n}`, artists: [{ name: "Alguien" }], duration_ms: ms });
const shut = async (p) => { for (let i = 0; i < 100 && p.ws.readyState < 2; i++) await wait(20); assert.ok(p.ws.readyState >= 2, "no se cierra"); };
const [a, b, c] = [await person("Ana"), await person("Berto"), await person("Clara")];
await a.f("ask", { code: b.code }); await b.f("accept", { code: a.code });
assert.equal((await b.join(`of=${a.code}`)).error, "over");
const h = await a.join(`of=${a.code}`); assert.match(h.id, /^[0-9a-f]{32}$/);
assert.equal((await b.f("state")).friends[0].jam, true);
assert.equal((await c.join(`of=${a.code}`)).error, "stranger");
assert.equal((await c.join(`id=${h.id}`)).error, "over", "con el número solo no basta");
assert.equal((await b.join(`of=${a.code}`)).id, h.id);
await a.until("people", (m) => m.people.length === 2);
a.say("play", { tracks: [song(1), song(2, 3000), song(3)], start: 0 });
const n = await b.until("now", (m) => m.hold); assert.equal(n.uid, 1);
a.say("ready", { uid: 1 }); b.say("ready", { uid: 1 });
const [x, y] = [await a.until("now", (m) => m.on && !m.hold), await b.until("now", (m) => m.on && !m.hold)];
assert.equal(x.at, y.at); console.log("arrancan a la vez; llega con", Math.abs(x.here - y.here), "ms de diferencia");
b.say("ping", { at: 7 }); assert.equal((await b.until("pong")).at, 7);
b.say("nada"); assert.equal((await b.until("no")).error, "what");
b.ws.send("}{"); assert.equal((await b.until("no", (m) => m.error === "json")).error, "json");
b.ws.send(JSON.stringify({ t: "add", tracks: "x".repeat(140_000) })); await b.until("no", (m) => m.error === "size");
// Se corta y vuelve con el número.
b.ws.close(); await a.until("people", (m) => m.people.some((p) => !p.here));
assert.equal((await b.join(`id=${h.id}`)).id, h.id); await a.until("people", (m) => m.people.length === 2 && m.people.every((p) => p.here));
assert.equal((await b.until("queue")).items.length, 3); assert.ok((await b.until("now")).on);
// El reloj del servicio salta solo si nadie avisa de que ha acabado, y no espera más de 6 s a quien va lento.
a.say("jump", { uid: 2 }); a.say("ready", { uid: 2 });
await wait(6300); assert.equal(a.last("now").hold, false, "la alarma de los lentos");
await wait(11500); assert.equal(a.last("now").uid, 3, "la alarma del final");
// Quien la abrió se va: hereda el otro, y sus amigos la ven con su nombre.
a.say("leave"); await b.until("people", (m) => m.host === b.code); await wait(100);
assert.equal((await a.f("state")).friends[0].jam, true); await shut(a);
assert.equal((await a.join(`of=${b.code}`)).id, h.id);
b.say("kick", { code: a.code }); await a.until("bye"); await shut(a);
assert.equal((await a.join(`of=${b.code}`)).error, "out");
b.say("leave"); await wait(300);
assert.equal((await a.f("state")).friends[0].jam, false, "vacía, desaparece");
assert.equal((await b.join(`id=${h.id}`)).error, "over");
for (const p of [a, b, c]) await p.f("erase");
console.log("todo bien"); process.exit(0);
