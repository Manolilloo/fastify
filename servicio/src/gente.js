// Las reglas de perfiles y amigos. No sabe nada de internet: recibe una base de datos y contesta.
// Guarda el nombre, el código, la huella de la clave de cada uno, quién es amigo de quién y quién tiene una jam abierta.

/** Sin vocales ni signos que se confundan (0 y O, 1, I y L): se dicta bien y no salen palabras. */
export const ALPHABET = "23456789BCDFGHJKMNPQRSTVWXYZ";
export const LIMITS = { name: 20, friends: 300, sent: 50, received: 100, profilesPerDay: 500, profilesPerHour: 6, lookups: 20, calls: 120 };
const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;

/** Un «no» con su explicación, lista para enseñar. */
export class Nope extends Error {
  constructor(status, code, message) { super(message); this.status = status; this.code = code; }
}
const gone = () => new Nope(404, "nobody", "no hay nadie con ese código");

/** Como mucho dos signos por letra: quita los nombres que se salen de su línea. */
export function cleanName(v) {
  if (typeof v !== "string") throw new Nope(400, "name", "falta el nombre");
  const s = v.slice(0, 200).normalize("NFC").replace(/\s+/gu, " ").replace(/[\p{Cc}\p{Cs}\p{Co}\p{Cn}\u200b\u200e\u200f\u2028-\u202e\u2060-\u206f\ufeff#]/gu, "").replace(/(\p{M}{2})\p{M}+/gu, "$1").trim();
  if (!/[\p{L}\p{N}\p{Extended_Pictographic}]/u.test(s)) throw new Nope(400, "name", "escribe un nombre");
  if ([...s].length > LIMITS.name) throw new Nope(400, "name", `el nombre puede tener ${LIMITS.name} letras como mucho`);
  return s;
}
/** «K7M2P», «#k7m2p» o «Nombre#K7M2P». */
export function readCode(v) {
  if (typeof v !== "string" || v.length > 200) throw new Nope(400, "code", "falta el código");
  const cut = v.lastIndexOf("#"), code = v.slice(cut + 1).trim().toUpperCase(), name = cut > 0 ? v.slice(0, cut).trim() : "";
  if (code.length !== 5 || [...code].some((c) => !ALPHABET.includes(c))) throw new Nope(400, "code", "el código tiene 5 letras y números, como #K7M2P");
  return { code, name };
}
const plain = (s) => s.normalize("NFKD").replace(/\p{M}/gu, "").replace(/\s+/gu, " ").trim().toLowerCase();

export function randomCode() {
  for (;;) {
    // Hasta 251 cada signo sale igual de a menudo; lo que pasa de ahí se tira.
    const s = [...crypto.getRandomValues(new Uint8Array(16))].filter((b) => b < 252).slice(0, 5).map((b) => ALPHABET[b % 28]).join("");
    if (s.length === 5 && /[A-Z]/.test(s) && /\d/.test(s)) return s;
  }
}

/** Cuántas veces en una ventana de tiempo. Vive en memoria: nunca se escribe quién ha llamado. */
export class Pace {
  seen = new Map();
  constructor(max, ms) { this.max = max; this.ms = ms; }
  take(key, now) {
    if (this.seen.size > 5000) for (const [k, v] of this.seen) if (now - v.from >= this.ms) this.seen.delete(k);
    const v = this.seen.get(key);
    if (!v || now - v.from >= this.ms) return void this.seen.set(key, { from: now, n: 1 });
    if (++v.n > this.max) throw new Nope(429, "slow", "vas muy deprisa: espera un momento");
  }
}

export class People {
  /** `run(texto, ...datos)` devuelve las filas; `whole(f)` hace `f` entera o nada. */
  constructor({ run, whole, now = Date.now, code = randomCode }) {
    Object.assign(this, { run, whole, now, code });
    this.calls = new Pace(LIMITS.calls, MINUTE);
    this.lookups = new Pace(LIMITS.lookups, MINUTE);
    this.births = new Pace(LIMITS.profilesPerHour, HOUR);
    run("CREATE TABLE IF NOT EXISTS people (id INTEGER PRIMARY KEY AUTOINCREMENT, code TEXT NOT NULL UNIQUE, name TEXT NOT NULL, key TEXT NOT NULL UNIQUE, born INTEGER NOT NULL)");
    run("CREATE INDEX IF NOT EXISTS people_born ON people (born)");
    // Los códigos no se reparten dos veces, ni aunque se borre el perfil: nadie llega a un desconocido con un código viejo.
    run("CREATE TABLE IF NOT EXISTS codes (code TEXT PRIMARY KEY) WITHOUT ROWID");
    run("CREATE TABLE IF NOT EXISTS friends (a INTEGER NOT NULL, b INTEGER NOT NULL, since INTEGER NOT NULL, PRIMARY KEY (a, b)) WITHOUT ROWID");
    run("CREATE TABLE IF NOT EXISTS asks (src INTEGER NOT NULL, dst INTEGER NOT NULL, at INTEGER NOT NULL, declined INTEGER NOT NULL DEFAULT 0, withdrawn INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (src, dst)) WITHOUT ROWID");
    run("CREATE INDEX IF NOT EXISTS asks_dst ON asks (dst)");
    // Una jam por persona. El número es largo y al azar: quien no ha estado dentro no puede acertarlo.
    run("CREATE TABLE IF NOT EXISTS jams (host INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE)");
  }

  /** Única entrada: `key` es la huella de la clave de quien llama, nunca la clave. */
  call(op, key, args, from) {
    if (!Object.hasOwn(OPS, op)) throw new Nope(404, "op", "eso no existe");
    const now = this.now(), me = this.run("SELECT id, code, name FROM people WHERE key = ?", key)[0];
    this.calls.take(me ? `p${me.id}` : `d${from}`, now);
    if (op === "create") return this.create(me, key, args, from, now);
    if (!me) throw new Nope(401, "unknown", "este perfil ya no existe");
    if (op === "find" || op === "ask") this.lookups.take(me.id, now);
    return this.whole(() => OPS[op].call(this, me, args, now));
  }

  /** Repetirlo con la misma clave no crea otro: la respuesta de la primera vez pudo perderse. */
  create(me, key, args, from, now) {
    if (me) return this.state(me);
    const name = cleanName(args.name);
    this.births.take(from, now);
    if (this.run("SELECT COUNT(*) AS n FROM people WHERE born > ?", now - DAY)[0].n >= LIMITS.profilesPerDay) throw new Nope(429, "full", "hoy se han creado demasiados perfiles: prueba mañana");
    return this.whole(() => {
      for (let i = 0; i < 20; i++) {
        const code = this.code();
        if (this.run("SELECT 1 FROM codes WHERE code = ?", code).length) continue;
        this.run("INSERT INTO codes (code) VALUES (?)", code);
        this.run("INSERT INTO people (code, name, key, born) VALUES (?, ?, ?, ?)", code, name, key, now);
        return this.state(this.run("SELECT id, code, name FROM people WHERE key = ?", key)[0]);
      }
      throw new Nope(503, "codes", "no quedan códigos libres");
    });
  }

  state(me) {
    const list = (q) => this.run(q, me.id);
    return {
      me: { code: me.code, name: me.name },
      friends: list("SELECT p.code, p.name, f.since AS at, j.id IS NOT NULL AS jam FROM friends f JOIN people p ON p.id = f.b LEFT JOIN jams j ON j.host = f.b WHERE f.a = ? ORDER BY p.name COLLATE NOCASE, p.code").map((p) => ({ ...p, jam: !!p.jam })),
      received: list("SELECT p.code, p.name, s.at FROM asks s JOIN people p ON p.id = s.src WHERE s.dst = ? AND s.declined = 0 AND s.withdrawn = 0 ORDER BY s.at DESC"),
      // Quien pide no se entera de que le han dicho que no: le sigue saliendo como enviada.
      sent: list("SELECT p.code, p.name, s.at FROM asks s JOIN people p ON p.id = s.dst WHERE s.src = ? AND s.withdrawn = 0 ORDER BY s.at DESC"),
    };
  }
  // ---- jams ----
  /** A qué jam va quien llama: `id`, una en la que ya estaba; `of`, la de un amigo o la suya, que se abre si no la tiene. */
  jam(key, { id, of }, from) {
    const now = this.now(), me = this.run("SELECT id, code, name FROM people WHERE key = ?", key)[0];
    this.calls.take(me ? `p${me.id}` : `d${from}`, now);
    if (!me) throw new Nope(401, "unknown", "este perfil ya no existe");
    const who = { code: me.code, name: me.name }, over = () => new Nope(404, "over", "esa jam ya ha terminado");
    if (id !== undefined) {
      if (!this.run("SELECT 1 FROM jams WHERE id = ?", id).length) throw over();
      return { id, who, start: false, known: true };
    }
    const p = this.other({ code: of });
    if (p.id !== me.id && !this.close(me.id, p.id)) throw new Nope(403, "stranger", "solo puedes entrar en las jams de tus amigos");
    const has = this.run("SELECT id FROM jams WHERE host = ?", p.id)[0];
    if (has) return { id: has.id, who, start: p.id === me.id, known: false };
    if (p.id !== me.id) throw new Nope(404, "over", `${p.name} no tiene ninguna jam abierta`);
    const made = [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, "0")).join("");
    this.run("INSERT INTO jams (host, id) VALUES (?, ?)", me.id, made);
    return { id: made, who, start: true, known: false };
  }
  jamOver(id) { this.run("DELETE FROM jams WHERE id = ?", id); }
  /** Quien la llevaba se ha ido y ahora la lleva otra persona. */
  jamTo(id, code) {
    const p = this.run("SELECT id FROM people WHERE code = ?", code)[0];
    this.whole(() => { this.jamOver(id); if (p) this.run("INSERT OR REPLACE INTO jams (host, id) VALUES (?, ?)", p.id, id); });
  }

  /** La persona de ese código. Si se escribió también el nombre, tiene que ser el suyo. */
  other(args) {
    const { code, name } = readCode(args.code), p = this.run("SELECT id, code, name FROM people WHERE code = ?", code)[0];
    if (!p) throw gone();
    if (name && plain(name) !== plain(p.name)) throw new Nope(404, "nobody", "ese código es de otra persona: mira si está bien escrito");
    return p;
  }
  asked(src, dst) { return this.run("SELECT declined, withdrawn FROM asks WHERE src = ? AND dst = ?", src, dst)[0]; }
  close(a, b) { return this.run("SELECT 1 FROM friends WHERE a = ? AND b = ?", a, b).length > 0; }
  forget(a, b) { this.run("DELETE FROM asks WHERE (src = ? AND dst = ?) OR (src = ? AND dst = ?)", a, b, b, a); }
  count(q, id) { return this.run(q, id)[0].n; }
  join(me, p, now) {
    for (const [x, whose] of [[me.id, "tienes"], [p.id, `${p.name} tiene`]])
      if (this.count("SELECT COUNT(*) AS n FROM friends WHERE a = ?", x) >= LIMITS.friends) throw new Nope(409, "many", `ya ${whose} ${LIMITS.friends} amigos, que es el máximo`);
    this.forget(me.id, p.id);
    this.run("INSERT OR IGNORE INTO friends (a, b, since) VALUES (?, ?, ?), (?, ?, ?)", me.id, p.id, now, p.id, me.id, now);
  }
}

const OPS = {
  create() {},
  state(me) { return this.state(me); },
  rename(me, args) {
    const name = cleanName(args.name);
    if (name !== me.name) this.run("UPDATE people SET name = ? WHERE id = ?", name, me.id);
    return this.state({ ...me, name });
  },
  find(me, args) {
    const p = this.other(args), theirs = this.asked(p.id, me.id), mine = this.asked(me.id, p.id);
    const relation = p.id === me.id ? "me" : this.close(me.id, p.id) ? "friend" : theirs && !theirs.declined && !theirs.withdrawn ? "received" : mine && !mine.withdrawn ? "sent" : "none";
    return { code: p.code, name: p.name, relation };
  },
  ask(me, args, now) {
    const p = this.other(args);
    if (p.id === me.id) throw new Nope(409, "self", "ese código es el tuyo");
    if (this.close(me.id, p.id)) return this.state(me);
    const theirs = this.asked(p.id, me.id);
    // Los dos quieren: ya son amigos, aunque antes se le dijera que no.
    if (theirs && !theirs.withdrawn) { this.join(me, p, now); return this.state(me); }
    const mine = this.asked(me.id, p.id);
    if (mine && !mine.withdrawn) return this.state(me);
    if (this.count("SELECT COUNT(*) AS n FROM asks WHERE src = ? AND withdrawn = 0", me.id) >= LIMITS.sent) throw new Nope(409, "many", "tienes demasiadas solicitudes sin contestar");
    if (!mine && this.count("SELECT COUNT(*) AS n FROM asks WHERE dst = ? AND declined = 0 AND withdrawn = 0", p.id) >= LIMITS.received) throw new Nope(409, "many", `${p.name} tiene demasiadas solicitudes pendientes`);
    if (mine) this.run("UPDATE asks SET withdrawn = 0, at = ? WHERE src = ? AND dst = ?", now, me.id, p.id);
    else this.run("INSERT INTO asks (src, dst, at) VALUES (?, ?, ?)", me.id, p.id, now);
    return this.state(me);
  },
  accept(me, args, now) {
    const p = this.other(args), theirs = this.asked(p.id, me.id);
    if (this.close(me.id, p.id)) return this.state(me);
    if (!theirs || theirs.declined || theirs.withdrawn) throw new Nope(404, "late", "esa solicitud ya no está");
    this.join(me, p, now);
    return this.state(me);
  },
  /** Se recuerda el «no»: volver a pedirlo no vuelve a molestar. */
  decline(me, args) {
    const p = this.other(args);
    this.run("UPDATE asks SET declined = 1 WHERE src = ? AND dst = ?", p.id, me.id);
    return this.state(me);
  },
  cancel(me, args) {
    const p = this.other(args);
    if (this.asked(me.id, p.id)?.declined) this.run("UPDATE asks SET withdrawn = 1 WHERE src = ? AND dst = ?", me.id, p.id);
    else this.run("DELETE FROM asks WHERE src = ? AND dst = ?", me.id, p.id);
    return this.state(me);
  },
  remove(me, args) {
    const p = this.other(args);
    if (this.close(me.id, p.id)) this.run("DELETE FROM friends WHERE (a = ? AND b = ?) OR (a = ? AND b = ?)", me.id, p.id, p.id, me.id);
    return this.state(me);
  },
  erase(me) {
    this.run("DELETE FROM friends WHERE a = ?", me.id);
    this.run("DELETE FROM friends WHERE b = ?", me.id);
    this.run("DELETE FROM asks WHERE src = ? OR dst = ?", me.id, me.id);
    this.run("DELETE FROM jams WHERE host = ?", me.id);
    this.run("DELETE FROM people WHERE id = ?", me.id);
    return {};
  },
};
