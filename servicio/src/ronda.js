// Las reglas de una jam: qué suena, por qué segundo va, qué viene después y quién está. No sabe nada de internet.
// Aquí no suena nada: cada uno pone la música en su ordenador y esto solo lleva la cuenta para todos.
import { Nope, Pace } from "./gente.js";

export const JAM = { people: 20, queue: 500, batch: 200, past: 20, bytes: 128 * 1024, wait: 6000, away: 60_000, empty: 180_000, late: 8000, few: 4 };

const text = (v, max) => (typeof v === "string" ? v.slice(0, max).replace(/[\p{Cc}\p{Cs}\u200b\u200e\u200f\u2028-\u202e\u2060-\u206f\ufeff]/gu, "").trim() : "");
const ref = (v) => { const name = text(v?.name, 200), id = /^[\w-]{1,80}$/.test(v?.id ?? "") ? v.id : null; return name ? { name, id } : null; };
/** Una portada de otro sitio serviría para saber desde dónde se conecta cada uno. */
const COVER = /^https:\/\/(?:(?:lh3|yt3)\.(?:googleusercontent|ggpht)\.com|i\d?\.ytimg\.com)\/[\w\-./=?&%]{1,500}$/;
export function cleanTrack(t) {
  const title = text(t?.title, 300), artists = (Array.isArray(t?.artists) ? t.artists : []).slice(0, 12).map(ref).filter(Boolean);
  if (!title || !/^[\w-]{11}$/.test(t?.id ?? "")) return null;
  const ms = t.duration_ms;
  return { id: t.id, title, artists, album: ref(t.album), duration_ms: Number.isInteger(ms) && ms > 0 && ms < 86_400_000 ? ms : null, cover: COVER.test(t.cover ?? "") ? t.cover : null, video: t.video === true };
}
const whole = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : -1);

/** Lo que se guarda entre mensaje y mensaje. */
export const fresh = () => ({
  table: { host: null, open: true, last: 0, people: [], out: [] },
  queue: [],
  // `on`: se quiere que suene. `hold`: se espera a que todos la tengan lista.
  now: { uid: null, ms: 0, at: 0, on: false, hold: false, since: 0, ready: [], broken: [], done: true },
});

export class Ronda {
  /** `io`: `now()`, `all(mensaje)`, `to(código, mensaje)`, `here()` códigos conectados, `save(parte, valor)`, `host(código)`. */
  constructor(state, io) { Object.assign(this, state, { io }); this.pace = new Pace(80, 10_000); }

  // ---- la gente ----
  person(code) { return this.table.people.find((p) => p.code === code); }
  /** Se queja si no puede pasar. */
  admit(me) {
    if (this.table.out.includes(me.code)) throw new Nope(403, "out", "te han sacado de esta jam");
    if (!this.person(me.code) && this.table.people.length >= JAM.people) throw new Nope(409, "many", `en una jam caben ${JAM.people} personas`);
  }
  enter(me) {
    this.admit(me);
    const old = this.person(me.code);
    if (old) Object.assign(old, { name: me.name, gone: null });
    else this.table.people.push({ code: me.code, name: me.name, gone: null });
    if (!this.table.host) this.table.host = me.code;
    // Lo que hubiera dicho antes de caerse ya no vale.
    this.now.ready = this.now.ready.filter((c) => c !== me.code);
    this.now.broken = this.now.broken.filter((c) => c !== me.code);
    this.io.to(me.code, { t: "queue", items: this.queue });
    this.io.to(me.code, this.clock());
    this.crowd();
    if (!old) this.did(me.code, "in");
  }
  /** Se ha cortado: se le guarda el sitio un rato. */
  lost(code) {
    const p = this.person(code);
    if (!p || this.io.here().includes(code)) return;
    p.gone = this.io.now();
    this.crowd();
    this.everyone();
  }
  leave(code, how = "out") {
    const p = this.person(code);
    if (!p) return;
    this.table.people = this.table.people.filter((x) => x !== p);
    if (this.table.host === code) {
      const heir = this.table.people.find((x) => x.gone === null) ?? this.table.people[0];
      this.table.host = heir?.code ?? null;
      if (heir) this.io.host(heir.code);
    }
    this.io.all({ t: "did", code, name: p.name, what: how, title: "", n: 0 });
    this.crowd();
    this.everyone();
  }
  crowd() {
    this.io.save("table", this.table);
    this.io.all({ t: "people", host: this.table.host, open: this.table.open, people: this.table.people.map((p) => ({ code: p.code, name: p.name, here: p.gone === null })) });
  }
  did(code, what, title = "", n = 0) { this.io.all({ t: "did", code, name: this.person(code)?.name ?? "", what, title, n }); }

  // ---- el reloj ----
  clock() { const n = this.now; return { t: "now", uid: n.uid, ms: Math.round(n.ms), at: n.at, on: n.on, hold: n.hold, done: n.done, time: this.io.now() }; }
  position() { const n = this.now; return n.ms + (n.on && !n.hold ? Math.max(0, this.io.now() - n.at) : 0); }
  set(change) { Object.assign(this.now, change, { at: this.io.now() }); this.io.save("now", this.now); this.io.all(this.clock()); }
  at() { return this.queue.findIndex((i) => i.uid === this.now.uid); }
  /** Pone una canción. Con `hold`, no arranca hasta que todos la tengan. */
  start(uid, { ms = 0, hold = true, on = true } = {}) {
    this.trim(uid);
    this.set({ uid, ms, on, hold, since: this.io.now(), ready: [], broken: [], done: false });
  }
  stop() { this.set({ ms: 0, on: false, hold: false, done: true, ready: [], broken: [] }); }
  /** ¿La tienen ya todos los que están? */
  everyone() {
    const n = this.now, here = this.io.here();
    if (!here.length || n.uid === null) return;
    if (here.every((c) => n.broken.includes(c))) {
      const it = this.queue[this.at()];
      this.io.all({ t: "did", code: "", name: "", what: "broken", title: it?.track.title ?? "", n: 0 });
      return this.follow();
    }
    if (n.hold && here.every((c) => n.ready.includes(c) || n.broken.includes(c))) this.set({ hold: false });
  }
  /** A la siguiente; si no hay, se queda parada al principio de la última. */
  follow(o) { const next = this.queue[this.at() + 1]; if (next) this.start(next.uid, o); else this.stop(); }

  // ---- la cola ----
  trim(uid) {
    const i = this.queue.findIndex((x) => x.uid === uid);
    if (i > JAM.past) { this.queue.splice(0, i - JAM.past); this.share(); }
  }
  share() { this.io.save("queue", this.queue); this.io.all({ t: "queue", items: this.queue }); }
  make(code, tracks, auto = false) {
    if (!Array.isArray(tracks)) throw new Nope(400, "tracks", "faltan las canciones");
    return tracks.slice(0, JAM.batch).map(cleanTrack).filter(Boolean).map((track) => ({ uid: ++this.table.last, by: code, auto, track }));
  }
  put(at, items) {
    const room = JAM.queue - this.queue.length;
    if (room <= 0) throw new Nope(409, "full", `en la cola caben ${JAM.queue} canciones`);
    items = items.slice(0, room);
    this.queue.splice(at, 0, ...items);
    this.io.save("table", this.table);
    this.share();
    return items;
  }
  /** Lo que pone alguien va siempre delante de lo que sigue solo. */
  autoAt() { const from = this.at() + 1, i = this.queue.findIndex((x, k) => k >= from && x.auto); return i < 0 ? this.queue.length : i; }

  // ---- lo que pide cada uno ----
  hear(code, m) {
    if (!this.person(code)) throw new Nope(403, "out", "ya no estás en esta jam");
    this.pace.take(code, this.io.now());
    if (m.t === "ping") return this.io.to(code, { t: "pong", at: m.at, time: this.io.now() });
    if (!Object.hasOwn(SAY, m.t)) throw new Nope(400, "what", "no se entiende");
    const mine = code === this.table.host;
    if (HOST.has(m.t) && !mine) throw new Nope(403, "host", "eso solo lo puede hacer quien lleva la jam");
    if (HANDS.has(m.t) && !mine && !this.table.open) {
      // Tocar una canción, si no llevas tú la música, es proponerla.
      if (m.t === "play") return SAY.add.call(this, code, { tracks: [m.tracks?.[Math.max(0, whole(m.start))]], next: false });
      const own = m.t === "remove" && this.queue.some((i) => i.uid === m.uid && i.by === code && i.uid !== this.now.uid);
      if (!own) throw new Nope(403, "closed", `aquí la música la lleva ${this.person(this.table.host)?.name ?? "otra persona"}`);
    }
    SAY[m.t].call(this, code, m);
  }

  // ---- lo que pasa solo ----
  /** Cuándo hay que volver a mirar, o `null`. */
  due() {
    const n = this.now, t = [], here = this.io.here().length > 0;
    if (!here) t.push(Math.max(0, ...this.table.people.map((p) => p.gone ?? 0)) + JAM.empty);
    for (const p of this.table.people) if (here && p.gone !== null) t.push(p.gone + JAM.away);
    if (here && n.hold && n.on) t.push(n.since + JAM.wait);
    const long = this.queue[this.at()]?.track.duration_ms;
    if (here && n.on && !n.hold && long) t.push(n.at + Math.max(0, long - n.ms) + JAM.late);
    return t.length ? Math.min(...t) : null;
  }
  /** Devuelve si la jam se ha acabado. */
  tick() {
    const now = this.io.now(), n = this.now;
    if (!this.table.people.length) return true;
    if (!this.io.here().length) {
      // Al poner al día el servicio se cortan todos a la vez, sin aviso: se cuenta desde ahora.
      const mute = this.table.people.filter((p) => p.gone === null);
      for (const p of mute) p.gone = now;
      if (mute.length) this.io.save("table", this.table);
      return now >= this.due();
    }
    for (const p of this.table.people.filter((x) => x.gone !== null && now >= x.gone + JAM.away)) this.leave(p.code);
    // Alguien va lento: los demás no esperan más, y ya se pondrá a la par.
    if (n.hold && n.on && now >= n.since + JAM.wait) this.set({ hold: false });
    // Nadie ha avisado de que terminara.
    const long = this.queue[this.at()]?.track.duration_ms;
    if (n.on && !n.hold && long && this.position() >= long + JAM.late) this.follow();
    return false;
  }
}

const HOST = new Set(["open", "kick"]);
const HANDS = new Set(["play", "pause", "resume", "seek", "next", "previous", "jump", "remove", "move", "clear"]);
const SAY = {
  play(code, m) {
    const at = Math.max(0, whole(m.start)), [first] = this.make(code, [m.tracks?.[at]]);
    if (!first) throw new Nope(400, "tracks", "esa canción no se puede compartir");
    // Primero la elegida, luego lo que ya había puesto la gente y al final el resto de la lista.
    const rest = this.make(code, (m.tracks ?? []).slice(at + 1), true);
    const cut = this.at() + 1;
    this.queue = [...this.queue.slice(0, cut), first, ...this.queue.slice(cut).filter((i) => !i.auto), ...rest].slice(0, JAM.queue);
    this.io.save("table", this.table);
    this.share();
    // Al abrir la jam se trae lo que ya sonaba, por donde iba.
    this.start(first.uid, { ms: Math.max(0, whole(m.ms)), on: m.on !== false });
    this.did(code, "play", first.track.title);
  },
  add(code, m) {
    const auto = m.auto === true;
    if (auto && (code !== this.table.host || this.queue.length - this.at() - 1 >= JAM.few)) return;
    const items = this.make(code, m.tracks, auto);
    if (!items.length) throw new Nope(400, "tracks", "esas canciones no se pueden compartir");
    const put = this.put(auto ? this.queue.length : m.next === true ? this.at() + 1 : this.autoAt(), items);
    if (!auto) this.did(code, m.next === true ? "next" : "add", put[0].track.title, put.length);
    // Estaba parada por falta de música: sigue con esto.
    if (this.now.done) this.start(put[0].uid);
  },
  pause(code) { if (!this.now.on) return; this.set({ ms: this.position(), on: false, hold: false }); this.did(code, "pause"); },
  resume(code) {
    if (this.now.on || this.now.uid === null) return;
    // Si se había acabado, nadie la tiene ya abierta.
    if (this.now.done) this.start(this.now.uid); else this.set({ on: true });
    this.did(code, "resume");
  },
  seek(code, m) { if (whole(m.ms) < 0 || this.now.uid === null) return; this.set({ ms: m.ms, done: false }); },
  /** Llevan la canción que se quiere dejar: si dos pulsan a la vez, se salta una sola. */
  next(code, m) { if (m.uid !== this.now.uid || !this.queue[this.at() + 1]) return; this.did(code, "skip", this.queue[this.at()].track.title); this.follow(); },
  previous(code, m) { if (m.uid !== this.now.uid || this.now.uid === null) return; this.start(this.queue[Math.max(0, this.at() - 1)].uid); this.did(code, "previous"); },
  jump(code, m) { const it = this.queue.find((i) => i.uid === m.uid); if (!it) return; this.start(it.uid); this.did(code, "play", it.track.title); },
  remove(code, m) {
    const i = this.queue.findIndex((x) => x.uid === m.uid);
    if (i < 0) return;
    const [it] = this.queue.splice(i, 1), next = this.queue[i];
    this.share();
    if (it.uid === this.now.uid) { if (next) this.start(next.uid, { on: this.now.on }); else if (this.queue[i - 1]) { this.now.uid = this.queue[i - 1].uid; this.stop(); } else { this.now.uid = null; this.stop(); } }
    this.did(code, "remove", it.track.title);
  },
  move(code, m) {
    const i = this.queue.findIndex((x) => x.uid === m.uid);
    if (i < 0 || whole(m.to) < 0) return;
    const [it] = this.queue.splice(i, 1);
    it.auto = false;
    this.queue.splice(Math.min(m.to, this.queue.length), 0, it);
    this.share();
  },
  clear(code) { this.queue.splice(this.at() + 1); this.share(); this.did(code, "clear"); },
  ready(code, m) { const n = this.now; if (m.uid !== n.uid || n.ready.includes(code)) return; n.ready.push(code); this.io.save("now", n); this.everyone(); },
  broken(code, m) { const n = this.now; if (m.uid !== n.uid || n.broken.includes(code)) return; n.broken.push(code); this.io.save("now", n); this.everyone(); },
  /** A alguien se le ha acabado. `at`: cuándo, según este reloj. Desde ahí cuenta la siguiente. */
  ended(code, m) {
    const n = this.now, long = this.queue[this.at()]?.track.duration_ms;
    if (m.uid !== n.uid || !n.on || n.hold || (long && this.position() < long - JAM.late)) return;
    const now = this.io.now(), lag = Number.isFinite(m.at) ? Math.min(3000, Math.max(0, now - m.at)) : 0;
    this.follow({ ms: lag, hold: false });
  },
  leave(code) { this.leave(code); },
  open(code, m) { this.table.open = m.on === true; this.crowd(); },
  kick(code, m) { if (m.code === code || !this.person(m.code)) return; this.table.out.push(m.code); this.io.to(m.code, { t: "bye", error: "out", message: "te han sacado de esta jam" }); this.leave(m.code, "kick"); },
};
