import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { ALPHABET, LIMITS, People, cleanName, randomCode, readCode } from "../src/gente.js";

function world(o = {}) {
  const db = new DatabaseSync(":memory:"), w = { t: 1e12, db };
  const run = (q, ...v) => db.prepare(q).all(...v).map((r) => ({ ...r }));
  const whole = (f) => { db.exec("BEGIN"); try { const r = f(); db.exec("COMMIT"); return r; } catch (e) { db.exec("ROLLBACK"); throw e; } };
  w.p = new People({ run, whole, now: () => w.t, ...o });
  let house = 0;
  w.new = (name) => { const key = `k${name}${house}`, s = w.p.call("create", key, { name }, `casa${house++}`); return { code: s.me.code, do: (op, args = {}) => w.p.call(op, key, args, "x"), see: () => w.p.call("state", key, {}, "x") }; };
  return w;
}
const no = (code) => (e) => e.code === code && !!e.message;
const names = (l) => l.map((x) => x.name);

test("el código: cinco signos claros, con letra y número, y sin repetirse", () => {
  const seen = new Set();
  for (let i = 0; i < 20000; i++) { const c = randomCode(); assert.match(c, /^(?=.*[A-Z])(?=.*\d)[2-9A-Z]{5}$/); assert.ok([...c].every((x) => ALPHABET.includes(x))); seen.add(c); }
  assert.ok(seen.size > 19900);
  // Si el azar repite, se prueba otro, también con los de perfiles borrados.
  const list = ["AAAA2", "AAAA2", "BBBB3", "AAAA2", "CCCC4"], w = world({ code: () => list.shift() });
  const a = w.new("Ana"), b = w.new("Berto");
  assert.deepEqual([a.code, b.code], ["AAAA2", "BBBB3"]);
  a.do("erase");
  assert.equal(w.new("Clara").code, "CCCC4");
});

test("los nombres se limpian y los imposibles no pasan", () => {
  assert.equal(cleanName("  Mano \n lilloo "), "Mano lilloo");
  assert.equal(cleanName("Ana\u202e#K7M2P"), "AnaK7M2P");
  assert.equal(cleanName("ゆき 🎧"), "ゆき 🎧");
  assert.equal(cleanName("👨‍👩‍👧"), "👨‍👩‍👧");
  assert.ok(cleanName("Z" + "\u0335".repeat(40)).length <= 3);
  assert.equal([...cleanName("ñ".repeat(20))].length, 20);
  for (const bad of ["", "   ", "\u200b\u200b", "###", "...", "a".repeat(21), 7, null, undefined, {}]) assert.throws(() => cleanName(bad), no("name"), String(bad));
});

test("el código se lee como se escriba", () => {
  for (const s of ["K7M2P", "#k7m2p", " # K7M2P ", "k7m2p "]) assert.deepEqual(readCode(s), { code: "K7M2P", name: "" });
  assert.deepEqual(readCode("Ana López #k7m2p"), { code: "K7M2P", name: "Ana López" });
  for (const bad of ["", "K7M2", "K7M2PP", "K7M2O", "Ana", "'; --", null, 5]) assert.throws(() => readCode(bad), no("code"), String(bad));
});

test("crear dos veces con la misma clave da el mismo perfil", () => {
  const w = world(), one = w.p.call("create", "k", { name: "Ana" }, "c"), two = w.p.call("create", "k", { name: "Otra" }, "c");
  assert.deepEqual(one, two);
  assert.deepEqual(one, { me: { code: one.me.code, name: "Ana" }, friends: [], received: [], sent: [] });
});

test("pedir, aceptar y dejar de ser amigos", () => {
  const w = world(), a = w.new("Ana"), b = w.new("Berto");
  assert.deepEqual(a.do("find", { code: b.code }), { code: b.code, name: "Berto", relation: "none" });
  assert.deepEqual(names(a.do("ask", { code: `berto#${b.code}` }).sent), ["Berto"]);
  a.do("ask", { code: b.code });
  assert.deepEqual(names(b.see().received), ["Ana"]);
  assert.equal(b.do("find", { code: a.code }).relation, "received");
  assert.equal(a.do("find", { code: b.code }).relation, "sent");
  assert.throws(() => a.do("accept", { code: b.code }), no("late"));
  const s = b.do("accept", { code: a.code });
  assert.deepEqual([names(s.friends), s.received, s.sent], [["Ana"], [], []]);
  assert.deepEqual([names(a.see().friends), a.see().sent], [["Berto"], []]);
  b.do("accept", { code: a.code });
  a.do("rename", { name: "Ana María" });
  assert.deepEqual(names(b.see().friends), ["Ana María"]);
  assert.deepEqual(a.do("remove", { code: b.code }).friends, []);
  assert.deepEqual(b.see().friends, []);
});

test("si los dos se piden, ya son amigos", () => {
  const w = world(), a = w.new("Ana"), b = w.new("Berto");
  a.do("ask", { code: b.code });
  assert.deepEqual(names(b.do("ask", { code: a.code }).friends), ["Ana"]);
  assert.equal(w.db.prepare("SELECT COUNT(*) AS n FROM asks").get().n, 0);
});

test("un «no» no se cuenta, y repetir o cancelar no vuelve a molestar", () => {
  const w = world(), a = w.new("Ana"), b = w.new("Berto");
  a.do("ask", { code: b.code });
  assert.deepEqual(b.do("decline", { code: a.code }).received, []);
  assert.deepEqual(names(a.see().sent), ["Berto"]);
  assert.equal(a.do("find", { code: b.code }).relation, "sent");
  a.do("ask", { code: b.code });
  assert.deepEqual(a.do("cancel", { code: b.code }).sent, []);
  a.do("ask", { code: b.code });
  assert.deepEqual(b.see().received, []);
  assert.throws(() => b.do("accept", { code: a.code }), no("late"));
  // Quien dijo que no puede cambiar de idea.
  assert.equal(b.do("find", { code: a.code }).relation, "none");
  assert.deepEqual(names(b.do("ask", { code: a.code }).friends), ["Ana"]);
});

test("cancelar una solicitud sin contestar la quita del todo", () => {
  const w = world(), a = w.new("Ana"), b = w.new("Berto");
  a.do("ask", { code: b.code });
  a.do("cancel", { code: b.code });
  assert.deepEqual(b.see().received, []);
  a.do("ask", { code: b.code });
  assert.equal(b.see().received.length, 1);
});

test("nombre y código tienen que ser de la misma persona", () => {
  const w = world(), a = w.new("Ana"), b = w.new("José Núñez");
  assert.equal(a.do("find", { code: `jose  nunez#${b.code}` }).name, "José Núñez");
  assert.throws(() => a.do("find", { code: `Pepe#${b.code}` }), no("nobody"));
  assert.throws(() => a.do("find", { code: "ZZZZ9" }), no("nobody"));
  assert.throws(() => a.do("ask", { code: a.code }), no("self"));
  assert.equal(a.do("find", { code: a.code }).relation, "me");
});

test("borrar el perfil no deja rastro, salvo el código gastado", () => {
  const w = world(), a = w.new("Ana"), b = w.new("Berto"), c = w.new("Clara");
  a.do("ask", { code: b.code }); b.do("accept", { code: a.code });
  c.do("ask", { code: a.code }); a.do("find", { code: c.code });
  assert.deepEqual(a.do("erase"), {});
  assert.throws(() => a.see(), no("unknown"));
  assert.deepEqual([b.see().friends, c.see().sent], [[], []]);
  for (const t of ["friends", "asks"]) assert.equal(w.db.prepare(`SELECT COUNT(*) AS n FROM ${t}`).get().n, 0);
  assert.throws(() => b.do("find", { code: a.code }), no("nobody"));
});

test("sin perfil, o con una orden inventada, no se pasa", () => {
  const w = world();
  for (const op of ["state", "find", "ask", "erase"]) assert.throws(() => w.p.call(op, "nadie", { code: "K7M2P" }, "x"), no("unknown"));
  for (const op of ["constructor", "toString", "__proto__", "call"]) assert.throws(() => w.p.call(op, "k", {}, "x"), no("op"));
});

test("los límites frenan y luego sueltan", () => {
  const w = world(), a = w.new("Ana"), b = w.new("Berto");
  for (let i = 0; i < LIMITS.lookups; i++) a.do("find", { code: b.code });
  assert.throws(() => a.do("find", { code: b.code }), no("slow"));
  a.see();
  w.t += 60_000;
  a.do("find", { code: b.code });
  for (let i = 0; i < LIMITS.profilesPerHour; i++) w.p.call("create", `z${i}`, { name: "Z" }, "misma casa");
  assert.throws(() => w.p.call("create", "z99", { name: "Z" }, "misma casa"), no("slow"));
  assert.throws(() => { for (let i = 0; i <= LIMITS.calls; i++) a.see(); }, no("slow"));
});

test("hay un tope de solicitudes y de amigos, y al pasarse no queda nada a medias", () => {
  const w = world(), a = w.new("Ana"), many = Array.from({ length: LIMITS.sent + 1 }, (_, i) => w.new(`N${i}`));
  many.slice(0, -1).forEach((m) => { w.t += 60_000; a.do("ask", { code: m.code }); });
  w.t += 60_000;
  assert.throws(() => a.do("ask", { code: many.at(-1).code }), no("many"));
  const id = w.db.prepare("SELECT id FROM people WHERE code = ?").get(a.code).id;
  for (let i = 0; i < LIMITS.friends; i++) w.db.prepare("INSERT INTO friends VALUES (?, ?, 0)").run(id, 10000 + i);
  assert.throws(() => many[0].do("accept", { code: a.code }), no("many"));
  assert.equal(many[0].see().received.length, 1);
});
