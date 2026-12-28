import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { People } from "../src/gente.js";
import { JAM, Ronda, cleanTrack, fresh } from "../src/ronda.js";

const song = (n, ms = 200_000) => ({ id: `video${String(n).padStart(6, "0")}`, title: `Canción ${n}`, artists: [{ name: "Alguien" }], duration_ms: ms });
/** Una jam con sus aparatos de mentira: cada uno apunta lo que le llega. */
function jam(...who) {
  const j = { t: 1e12, on: new Set(), got: {}, hosts: [], kept: {} };
  const io = {
    now: () => j.t, here: () => [...j.on], host: (c) => j.hosts.push(c), save: (k, v) => { j.kept[k] = JSON.stringify(v); },
    to: (c, m) => { if (j.on.has(c)) j.got[c].push(structuredClone(m)); }, all: (m) => { for (const c of j.on) io.to(c, m); },
  };
  j.r = new Ronda(fresh(), io);
  j.in = (c) => { j.on.add(c); j.got[c] ??= []; j.r.enter({ code: c, name: `P-${c}` }); };
  j.cut = (c) => { j.on.delete(c); j.r.lost(c); };
  j.say = (c, t, m = {}) => j.r.hear(c, { t, ...m });
  j.last = (c, t) => j.got[c].findLast((m) => m.t === t);
  j.titles = () => j.r.queue.map((i) => `${i.track.title.slice(8)}${i.auto ? "*" : ""}`).join(" ");
  j.now = () => j.r.queue[j.r.at()]?.track.title.slice(8);
  j.ready = () => { for (const c of j.on) j.say(c, "ready", { uid: j.r.now.uid }); };
  j.pass = (ms) => { const end = j.t + ms; for (;;) { const d = j.r.due(); if (d === null || d > end) break; j.t = Math.max(j.t, d); if (j.r.tick()) { j.over = true; break; } } j.t = Math.max(j.t, end); };
  /** Se reinicia el servicio: solo queda lo guardado. */
  j.sleep = () => { j.r = new Ronda({ ...fresh(), ...Object.fromEntries(Object.entries(j.kept).map(([k, v]) => [k, JSON.parse(v)])) }, io); };
  who.forEach(j.in);
  return j;
}
const no = (code) => (e) => e.code === code && !!e.message;

test("una canción nueva espera a que todos la tengan, y arranca a la vez", () => {
  const j = jam("A", "B");
  j.say("A", "play", { tracks: [song(1), song(2), song(3)], start: 0 });
  assert.equal(j.titles(), "1 2* 3*");
  assert.deepEqual([j.last("B", "now").hold, j.last("B", "now").on, j.last("B", "did").what], [true, true, "play"]);
  j.t += 900; j.say("A", "ready", { uid: 1 });
  assert.equal(j.last("A", "now").hold, true);
  j.t += 700; j.say("B", "ready", { uid: 1 });
  const n = j.last("A", "now");
  assert.deepEqual([n.hold, n.ms, n.at], [false, 0, j.t]);
  j.t += 5000;
  assert.equal(j.r.position(), 5000);
});

test("si uno va lento o no puede, los demás no se quedan esperando", () => {
  const j = jam("A", "B");
  j.say("A", "play", { tracks: [song(1)], start: 0 });
  j.say("A", "ready", { uid: 1 });
  j.pass(JAM.wait - 1); assert.equal(j.r.now.hold, true);
  j.pass(1); assert.equal(j.r.now.hold, false);
  j.say("A", "play", { tracks: [song(2)], start: 0 });
  j.say("A", "ready", { uid: 2 }); j.say("B", "broken", { uid: 2 });
  assert.equal(j.r.now.hold, false, "quien no puede ponerla no cuenta");
  // Y si se va el que faltaba, tampoco.
  j.say("A", "play", { tracks: [song(3)], start: 0 }); j.say("A", "ready", { uid: 3 });
  j.cut("B"); assert.equal(j.r.now.hold, false);
});

test("si no le suena a nadie, se salta", () => {
  const j = jam("A", "B");
  j.say("A", "play", { tracks: [song(1), song(2)], start: 0 });
  j.say("A", "broken", { uid: 1 }); j.say("B", "broken", { uid: 1 });
  assert.equal(j.now(), "2");
  assert.equal(j.last("A", "did").what, "broken");
});

test("al acabar una sigue la otra sin hueco, aunque avisen todos", () => {
  const j = jam("A", "B");
  j.say("A", "add", { tracks: [song(1), song(2), song(3)] });
  j.ready();
  j.t += 200_000;
  const end = j.t; j.t += 60;
  j.say("B", "ended", { uid: 1, at: end });
  assert.deepEqual([j.now(), j.r.now.hold, j.r.position()], ["2", false, 60]);
  j.t += 30; j.say("A", "ended", { uid: 1, at: j.t });
  assert.deepEqual([j.now(), j.r.position()], ["2", 90]);
  // Un aviso a mitad de canción no vale.
  j.say("A", "ended", { uid: 2, at: j.t }); assert.equal(j.now(), "2");
  // Y si no avisa nadie, se sigue igual.
  j.pass(200_000 + JAM.late + 10); assert.equal(j.now(), "3");
  j.pass(JAM.wait + 200_000 + JAM.late + 10);
  assert.deepEqual([j.now(), j.r.now.on, j.r.now.done], ["3", false, true]);
  // Parada por falta de música: lo que se añada, suena.
  j.say("B", "add", { tracks: [song(4)] });
  assert.deepEqual([j.now(), j.r.now.on], ["4", true]);
});

test("la cola: lo que pone la gente va antes que el resto de la lista", () => {
  const j = jam("A", "B");
  j.say("A", "play", { tracks: [song(1), song(2), song(3), song(4)], start: 1 });
  assert.equal(j.titles(), "2 3* 4*");
  j.say("B", "add", { tracks: [song(5)] }); j.say("B", "add", { tracks: [song(6)] }); j.say("A", "add", { tracks: [song(7)], next: true });
  assert.equal(j.titles(), "2 7 5 6 3* 4*");
  // Otra lista cambia el resto de la anterior, pero no lo que ha pedido la gente.
  j.say("A", "play", { tracks: [song(8), song(9)], start: 0 });
  assert.equal(j.titles(), "2 8 7 5 6 9*");
  const id = (n) => j.r.queue.find((i) => i.track.title === `Canción ${n}`).uid;
  j.say("B", "move", { uid: id(9), to: 2 }); assert.equal(j.titles(), "2 8 9 7 5 6");
  j.say("B", "remove", { uid: id(5) }); assert.equal(j.titles(), "2 8 9 7 6");
  j.say("B", "remove", { uid: id(8) }); assert.equal(j.now(), "9", "al quitar la que suena, sigue la de detrás");
  j.say("B", "jump", { uid: id(6) }); assert.equal(j.now(), "6");
  j.say("B", "previous", { uid: id(6) }); assert.equal(j.now(), "7");
  j.say("A", "clear"); assert.equal(j.titles(), "2 9 7");
  j.say("A", "remove", { uid: id(7) }); assert.deepEqual([j.now(), j.r.now.on], ["9", false]);
  j.say("A", "remove", { uid: id(9) }); j.say("A", "remove", { uid: id(2) });
  assert.deepEqual([j.titles(), j.r.now.uid], ["", null]);
  j.say("A", "resume"); j.say("A", "seek", { ms: 5 }); j.say("A", "next", { uid: null }); j.say("A", "previous", { uid: null });
  assert.equal(j.r.now.on, false);
});

test("si dos pulsan siguiente a la vez, se salta una", () => {
  const j = jam("A", "B");
  j.say("A", "add", { tracks: [song(1), song(2), song(3)] });
  j.say("A", "next", { uid: 1 }); j.say("B", "next", { uid: 1 });
  assert.equal(j.now(), "2");
});

test("pausa, seguir y saltar cuentan igual para todos", () => {
  const j = jam("A", "B");
  j.say("A", "add", { tracks: [song(1)] }); j.ready();
  j.t += 30_000; j.say("B", "pause");
  assert.deepEqual([j.last("A", "now").on, j.last("A", "now").ms], [false, 30_000]);
  j.t += 99_000; assert.equal(j.r.position(), 30_000);
  j.say("A", "resume"); j.t += 1000; assert.equal(j.r.position(), 31_000);
  j.say("B", "seek", { ms: 100_000 }); j.t += 10; assert.equal(j.r.position(), 100_010);
  assert.equal(j.r.now.on, true);
});

test("quien llega a mitad se entera de todo", () => {
  const j = jam("A");
  j.say("A", "add", { tracks: [song(1), song(2)] }); j.ready();
  j.t += 42_000; j.in("B");
  const n = j.last("B", "now");
  assert.equal(n.ms + n.time - n.at, 42_000);
  assert.deepEqual([j.last("B", "queue").items.length, n.hold, j.last("B", "people").people.length, j.last("A", "did").what], [2, false, 2, "in"]);
});

test("cerrada: los demás proponen y quitan lo suyo, pero no mandan", () => {
  const j = jam("A", "B");
  j.say("A", "add", { tracks: [song(1), song(2)] });
  assert.throws(() => j.say("B", "open", { on: false }), no("host"));
  j.say("A", "open", { on: false });
  for (const [t, m] of [["pause"], ["seek", { ms: 1 }], ["next", { uid: 1 }], ["jump", { uid: 2 }], ["remove", { uid: 2 }], ["clear"], ["move", { uid: 2, to: 0 }]]) assert.throws(() => j.say("B", t, m), no("closed"));
  j.say("B", "play", { tracks: [song(7), song(8)], start: 1 });
  assert.deepEqual([j.titles(), j.now(), j.last("A", "did").what], ["1 2 8", "1", "add"]);
  j.say("B", "remove", { uid: j.r.queue[2].uid }); assert.equal(j.titles(), "1 2");
  j.say("A", "pause"); assert.equal(j.r.now.on, false);
});

test("entrar y salir: hereda quien queda, y vacía se acaba", () => {
  const j = jam("A", "B", "C");
  j.say("A", "leave"); j.on.delete("A");
  assert.deepEqual([j.r.table.host, j.hosts], ["B", ["B"]]);
  j.cut("B"); assert.equal(j.last("C", "people").people.find((p) => p.code === "B").here, false);
  j.pass(JAM.away - 10); j.in("B"); j.pass(JAM.away * 3);
  assert.equal(j.r.table.people.length, 2, "volvió a tiempo");
  j.cut("B"); j.pass(JAM.away + 10);
  assert.deepEqual([j.r.table.people.map((p) => p.code), j.r.table.host], [["C"], "C"]);
  j.cut("C"); j.pass(JAM.empty - 10); assert.ok(!j.over);
  j.pass(20); assert.ok(j.over);
  const k = jam("A"); k.say("A", "leave"); assert.equal(k.r.tick(), true);
});

test("sacar a alguien es para siempre", () => {
  const j = jam("A", "B", "C");
  assert.throws(() => j.say("B", "kick", { code: "C" }), no("host"));
  j.say("A", "kick", { code: "A" }); assert.equal(j.r.table.people.length, 3);
  j.say("A", "kick", { code: "B" }); j.on.delete("B");
  assert.equal(j.last("B", "bye").error, "out");
  assert.throws(() => j.in("B"), no("out"));
});

test("si se reinicia el servicio, la jam sigue por donde iba", () => {
  const j = jam("A", "B");
  j.say("A", "add", { tracks: [song(1), song(2)] }); j.ready();
  j.t += 10_000; j.sleep();
  assert.deepEqual([j.now(), j.r.position(), j.titles(), j.r.table.host], ["1", 10_000, "1 2", "A"]);
  // Se han cortado todos sin avisar: hay tiempo para volver.
  j.on.clear(); assert.equal(j.r.tick(), false);
  j.t += 5000; j.in("A"); assert.equal(j.r.position(), 15_000);
});

test("lo raro no pasa: fichas, tamaños y prisas", () => {
  assert.equal(cleanTrack({ id: "x", title: "a" }), null);
  assert.equal(cleanTrack({ id: "video000001", title: "\u202e\u0000 " }), null);
  assert.equal(cleanTrack(null), null);
  const t = cleanTrack({ ...song(1), cover: "https://malo.example/x.png", duration_ms: -5, artists: "x", extra: 1 });
  assert.deepEqual([t.cover, t.duration_ms, t.artists, "extra" in t], [null, null, [], false]);
  for (const c of ["https://lh3.googleusercontent.com/abc-_=w544-h544-l90-rj", "https://i.ytimg.com/vi/video000001/hqdefault.jpg?sqp=a%3D"]) assert.equal(cleanTrack({ ...song(1), cover: c }).cover, c);
  for (const c of ["https://lh3.googleusercontent.com.malo.es/a", "http://i.ytimg.com/vi/a", "https://i.ytimg.com@malo.es/a"]) assert.equal(cleanTrack({ ...song(1), cover: c }).cover, null);
  const j = jam("A", "B");
  for (const m of [{ t: "nada" }, { t: "constructor" }, { t: "__proto__" }]) assert.throws(() => j.r.hear("A", m), no("what"));
  assert.throws(() => j.say("A", "add", { tracks: [{}] }), no("tracks"));
  assert.throws(() => j.say("A", "add", {}), no("tracks"));
  assert.throws(() => j.say("Z", "pause"), no("out"));
  j.say("A", "add", { tracks: Array.from({ length: 900 }, (_, i) => song(i)) }); assert.equal(j.r.queue.length, JAM.batch);
  j.say("A", "add", { tracks: Array.from({ length: 200 }, (_, i) => song(i)) }); j.say("A", "add", { tracks: Array.from({ length: 200 }, (_, i) => song(i)) });
  assert.equal(j.r.queue.length, JAM.queue); assert.throws(() => j.say("B", "add", { tracks: [song(1)] }), no("full"));
  j.t += 60_000;
  assert.throws(() => { for (let i = 0; i < 200; i++) j.say("B", "seek", { ms: i }); }, no("slow"));
  const k = jam(...Array.from({ length: JAM.people }, (_, i) => `N${i}`)); assert.throws(() => k.in("X"), no("many"));
});

test("a qué jam va cada uno: solo las de los amigos", () => {
  const db = new DatabaseSync(":memory:"), run = (q, ...v) => db.prepare(q).all(...v).map((r) => ({ ...r }));
  const p = new People({ run, whole: (f) => f() }), who = (n) => ({ key: n, code: p.call("create", n, { name: n }, n).me.code });
  const [a, b, c] = ["Ana", "Berto", "Clara"].map(who), see = (x) => p.call("state", x.key, {}, "x").friends.map((f) => [f.name, f.jam]);
  p.call("ask", a.key, { code: b.code }, "x"); p.call("accept", b.key, { code: a.code }, "x");
  assert.throws(() => p.jam(b.key, { of: a.code }, "x"), no("over"));
  const j = p.jam(a.key, { of: a.code }, "x");
  assert.match(j.id, /^[0-9a-f]{32}$/);
  assert.deepEqual([j.start, p.jam(a.key, { of: a.code }, "x").id, p.jam(b.key, { of: a.code }, "x").id], [true, j.id, j.id]);
  assert.deepEqual([see(b), see(a)], [[["Ana", true]], [["Berto", false]]]);
  assert.throws(() => p.jam(c.key, { of: a.code }, "x"), no("stranger"));
  assert.throws(() => p.jam("nadie", { of: a.code }, "x"), no("unknown"));
  p.jamTo(j.id, b.code); assert.deepEqual([see(b), see(a)], [[["Ana", false]], [["Berto", true]]]);
  assert.equal(p.jam(a.key, { id: j.id }, "x").known, true);
  p.jamOver(j.id); assert.throws(() => p.jam(a.key, { id: j.id }, "x"), no("over"));
  p.jam(a.key, { of: a.code }, "x"); p.call("erase", a.key, {}, "x"); assert.equal(run("SELECT * FROM jams").length, 0);
});
