// Cuánto tarda la app de verdad en poder usarse, y qué memoria y CPU gasta en cada estado.
// Uso: node arranque.mjs <reproductor.exe> <carpeta de datos> [veces] [canciones ya guardadas para sonar, separadas por comas]
import { spawn, execFileSync } from "node:child_process";
import { resolve } from "node:path";
const [, , exe, data, times = "5", songs] = process.argv;
const root = resolve(import.meta.dirname, "../..");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const env = {
  ...process.env, MP_HOME: root, MP_DATA: resolve(data), MP_SILENT: "1", MP_NO_UPDATE: "1", MP_NO_KEYS: "1",
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333",
};

async function connect() {
  for (;;) {
    try {
      const page = (await (await fetch("http://127.0.0.1:9333/json")).json()).find((p) => p.type === "page" && p.url.includes("tauri"));
      const ws = new WebSocket(page.webSocketDebuggerUrl);
      await new Promise((r, e) => ((ws.onopen = r), (ws.onerror = e)));
      let n = 0;
      const wait = new Map();
      ws.onmessage = (m) => {
        const d = JSON.parse(m.data);
        wait.get(d.id)?.(d.result);
      };
      return async (code) => {
        const r = await new Promise((r) => {
          wait.set(++n, r);
          ws.send(JSON.stringify({ id: n, method: "Runtime.evaluate", params: { expression: `(async () => { const api = (cmd, args) => window.__TAURI_INTERNALS__.invoke("api", { request: args ? { cmd, args } : { cmd } }); ${code} })()`, awaitPromise: true, returnByValue: true } }));
        });
        if (!r) throw Error("la página ha cambiado");
        if (r.exceptionDetails) throw Error(JSON.stringify(r.exceptionDetails.exception));
        return r.result.value;
      };
    } catch {
      await sleep(15);
    }
  }
}
const kill = (pid) => execFileSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
const measure = (pid, s) =>
  execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", resolve(root, "pruebas/medir.ps1"), "-Segundos", s, "-Id", pid]).toString().trim().split("\n").pop();

const rows = [];
for (let i = 0; i < +times; i++) {
  const t = Date.now();
  const p = spawn(exe, { env, stdio: "ignore" });
  let run;
  const first = `
    while (!performance.getEntriesByName("first-contentful-paint")[0]) await new Promise((r) => setTimeout(r, 5));
    const o = performance.timeOrigin;
    const s = performance.now(); await api("home"); const h = performance.now() - s;
    return { page: o, paint: o + performance.getEntriesByName("first-contentful-paint")[0].startTime, home: h };`;
  // La primera página puede ser la de antes de cargar la app: entonces se vuelve a mirar.
  let r;
  while (!r) {
    run = await connect();
    r = await run(first).catch(() => sleep(10));
  }
  rows.push([r.page - t, r.paint - t, r.home]);
  if (i === +times - 1) {
    if (songs) {
      await sleep(6000);
      console.log("ventana, parada:   ", measure(p.pid, 15));
      await run(`await api("play", { songs: [${songs}], start: 0 }); await new Promise((r) => setTimeout(r, 4000)); return (await api("player")).status`).then((s) => console.log("estado:", s));
      console.log("ventana, sonando:  ", measure(p.pid, 20));
      await run(`await api("pause")`);
      await sleep(2000);
      console.log("ventana, en pausa: ", measure(p.pid, 20));
      await run(`await api("resume")`);
    }
    // En la bandeja: aparte, porque cerrar la ventana corta esta conexión.
  }
  kill(p.pid);
  await sleep(1200);
}
if (songs) {
  const p = spawn(exe, { env: { ...env, MP_TRAY: "1" }, stdio: "ignore" });
  await sleep(6000);
  console.log("bandeja, parada:   ", measure(p.pid, 20));
  kill(p.pid);
}
const mid = (k) => rows.map((r) => r[k]).sort((a, b) => a - b);
["empieza la página", "se ve la app", "primera respuesta de Inicio"].forEach((n, k) => {
  const v = mid(k);
  console.log(`${n}: ${v[v.length >> 1].toFixed(0)} ms de mediana, ${v.at(-1).toFixed(0)} la peor`);
});
process.exit(0);
