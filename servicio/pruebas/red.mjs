// El servicio entero por la red, contra `npm run local`. Crea perfiles de mentira y los borra.
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
const BASE = process.argv[2] ?? "http://127.0.0.1:8790";
if (!/^http:\/\/(127\.0\.0\.1|localhost):/.test(BASE)) throw Error("solo contra el servicio local");
const key = () => randomBytes(32).toString("hex");
const raw = (path, o = {}) => fetch(BASE + path, { method: "POST", ...o });
const call = async (k, op, args = {}) => { const r = await raw(`/v1/${op}`, { headers: { Authorization: `Bearer ${k}` }, body: JSON.stringify(args) }); return { s: r.status, b: await r.json() }; };
const [a, b] = [key(), key()], H = { Authorization: `Bearer ${a}` };

assert.equal((await fetch(`${BASE}/v1/state`)).status, 405);
assert.equal((await raw("/")).status, 404);
assert.equal((await raw("/v1/state", { body: "{}" })).status, 401);
assert.equal((await raw("/v1/state", { headers: { Authorization: "Bearer x' OR 1=1" }, body: "{}" })).status, 401);
assert.equal((await raw("/v1/state", { headers: H, body: "x".repeat(2000) })).status, 413);
for (const bad of ["", "{", "null", "[]", "3"]) assert.equal((await raw("/v1/state", { headers: H, body: bad })).status, 400, bad);
assert.equal((await call(a, "state")).s, 401);
assert.equal((await call(a, "create", { name: " " })).s, 400);
// La misma petición diez veces a la vez: un solo perfil.
const ten = await Promise.all(Array.from({ length: 10 }, () => call(a, "create", { name: "Ana" })));
assert.deepEqual(new Set(ten.map((r) => r.b.me?.code)).size, 1);
const A = ten[0].b.me.code, B = (await call(b, "create", { name: "José 🎧" })).b.me.code;
assert.deepEqual((await call(a, "find", { code: `jose 🎧#${B.toLowerCase()}` })).b, { code: B, name: "José 🎧", relation: "none" });
// Los dos se piden en el mismo instante.
await Promise.all([call(a, "ask", { code: B }), call(b, "ask", { code: A })]);
const [sa, sb] = [(await call(a, "state")).b, (await call(b, "state")).b];
assert.deepEqual([sa.friends.map((f) => f.code), sb.friends.map((f) => f.code), sa.sent, sb.sent, sa.received, sb.received], [[B], [A], [], [], [], []]);
const t = []; for (let i = 0; i < 30; i++) { const x = performance.now(); await call(a, "state"); t.push(performance.now() - x); }
for (const k of [a, b]) assert.deepEqual(await call(k, "erase"), { s: 200, b: {} });
assert.equal((await call(a, "state")).s, 401);
assert.equal((await call(b, "find", { code: A })).s, 401);
console.log("todo bien; una petición tarda", t.sort((x, y) => x - y)[15].toFixed(1), "ms");
