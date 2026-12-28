// La puerta: comprueba que la petición tiene buena pinta y se la pasa a la única sala donde vive todo.
import { DurableObject } from "cloudflare:workers";
import { Nope, People } from "./gente.js";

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
  ask(op, key, args, from) {
    try { return { status: 200, body: this.people.call(op, key, args, from) }; } catch (e) {
      if (e instanceof Nope) return { status: e.status, body: { error: e.code, message: e.message } };
      throw e;
    }
  }
}

/** Una casa entera cuenta como una: en IPv6 cada aparato puede cambiar de número cuando quiera. */
const house = (ip) => (ip.includes(":") ? ip.split(":").slice(0, 4).join(":") : ip);

export default {
  async fetch(request, env) {
    try {
      const op = new URL(request.url).pathname.match(/^\/v1\/([a-z]{2,10})$/)?.[1];
      if (!op) throw new Nope(404, "op", "eso no existe");
      if (request.method !== "POST") throw new Nope(405, "method", "solo POST");
      const secret = request.headers.get("Authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1];
      if (!secret) throw new Nope(401, "key", "falta la clave del perfil");
      if (!(+(request.headers.get("Content-Length") ?? NaN) <= MAX_BODY)) throw new Nope(413, "size", "demasiado largo");
      let args;
      try { args = JSON.parse(await request.text()); } catch { /* se contesta abajo */ }
      if (!args || typeof args !== "object" || Array.isArray(args)) throw new Nope(400, "json", "no se entiende");
      // La clave no llega a guardarse ni a pasar de aquí: solo su huella.
      const hash = [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret)))].map((b) => b.toString(16).padStart(2, "0")).join("");
      const room = env.SALA.get(env.SALA.idFromName("fastify"), { locationHint: "weur" });
      const { status, body } = await room.ask(op, hash, { name: args.name, code: args.code }, house(request.headers.get("CF-Connecting-IP") ?? ""));
      return answer(status, body);
    } catch (e) {
      if (e instanceof Nope) return refuse(e);
      console.error(e?.message);
      return answer(503, { error: "down", message: "el servicio de amigos no responde: prueba en un momento" });
    }
  },
};
