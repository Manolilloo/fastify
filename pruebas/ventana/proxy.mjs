// Proxy local para cortar la red solo a la app. El modo se lee de un archivo: ok | un número (KB/s) | sin (no hay red).
// Uso: node proxy.mjs <archivo de modo>, y abrir la app con HTTPS_PROXY=http://127.0.0.1:9444
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { connect } from "node:net";
const open = new Set();
const mode = () => { try { return readFileSync(process.argv[2], "utf8").trim(); } catch { return "ok"; } };
const server = createServer();
server.on("connect", (req, a) => {
  const [host, port] = req.url.split(":");
  const b = connect(+port, host, () => (a.write("HTTP/1.1 200 OK\r\n\r\n"), a.pipe(b)));
  b.on("data", (d) => {
    a.write(d);
    const speed = +mode();
    if (speed) { b.pause(); setTimeout(() => b.resume(), d.length / speed); }
  });
  b.on("end", () => a.end());
  for (const s of [a, b]) { open.add(s); s.on("error", () => { a.destroy(); b.destroy(); }); s.on("close", () => open.delete(s)); }
});
let up = false;
setInterval(() => {
  if (mode() !== "sin" && !up) { up = true; server.listen(9444, "127.0.0.1"); }
  if (mode() === "sin" && up) { up = false; server.close(); for (const s of open) s.destroy(); }
}, 100);
