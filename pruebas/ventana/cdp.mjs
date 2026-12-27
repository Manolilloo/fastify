// Maneja la ventana de verdad por el puerto de depuración. Uso: node cdp.mjs <expresión JS> [captura.png]
import { writeFileSync } from "node:fs";
const [, , code, shot] = process.argv;
const page = (await (await fetch("http://127.0.0.1:9333/json")).json()).find((p) => p.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let n = 0;
const wait = new Map();
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  if (d.id) wait.get(d.id)(d.result ?? d.error);
};
const send = (method, params = {}) => new Promise((r) => (wait.set(++n, r), ws.send(JSON.stringify({ id: n, method, params }))));
const helpers = `
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const api = (cmd, args) => window.__TAURI_INTERNALS__.invoke("api", { request: args ? { cmd, args } : { cmd } });
  const click = async (t) => { const b = [...document.querySelectorAll("button")].find((x) => x.textContent.trim() === t); if (!b) throw Error("no hay botón " + t); b.click(); await sleep(400); };
  const text = () => document.querySelector("#app").innerText;`;
const r = await send("Runtime.evaluate", { expression: `(async () => { ${helpers} ${code} })()`, awaitPromise: true, returnByValue: true });
console.log(r.exceptionDetails ? "FALLO " + JSON.stringify(r.exceptionDetails.exception?.description ?? r.exceptionDetails) : typeof r.result.value === "string" ? r.result.value : JSON.stringify(r.result.value));
if (shot) writeFileSync(shot, Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
ws.close();
