<!-- Avisar de un fallo o contar una idea a quien hace la app. -->
<script lang="ts">
  import { draft, mail, send, system, type Kind } from "../lib/mail.svelte";
  import type { Place } from "../lib/nav.svelte";
  import { toast } from "../lib/toast.svelte";
  import type { Problem } from "../lib/types";
  import { VERSION } from "../lib/updates.svelte";
  import Btn from "../parts/Btn.svelte";
  import Field from "../parts/Field.svelte";
  import Tabs from "../parts/Tabs.svelte";
  let { place: _ }: { place: Place } = $props();
  const KINDS: [Kind, string][] = [["fallo", "Un fallo"], ["idea", "Una idea"]], MAX = 2000;
  let busy = $state(false), wrong = $state(""), os = $state("");
  system().then((v) => (os = v));
  const ready = $derived(draft.text.trim().length >= 4);
  async function go() {
    if (busy || !ready) return;
    [busy, wrong] = [true, ""];
    try { toast(await send() === "sent" ? "Enviado. ¡Gracias!" : "Sin conexión: saldrá solo en cuanto vuelva", { icon: "aviso" }); } catch (e) { wrong = `${(e as Problem).message}.`; }
    busy = false;
  }
</script>

<div class="avisar">
  <p>{draft.kind === "fallo" ? "Cuenta qué hacías y qué ha pasado. Se intenta arreglar en la próxima versión." : "¿Qué le falta a Fastify? Cuéntalo como te salga."}</p>
  <Tabs tabs={KINDS} value={draft.kind} label="Qué quieres contar" onpick={(k) => (draft.kind = k)} />
  <textarea bind:value={draft.text} maxlength={MAX} rows="7" aria-label="Tu mensaje" placeholder={draft.kind === "fallo" ? "Al darle a… pasa que…" : "Molaría que…"} oninput={() => (wrong = "")}
    onkeydown={(e) => { if (e.key === "Enter" && e.ctrlKey) go(); }}></textarea>
  <Field i="persona" bind:value={draft.name} label="Tu nombre, si quieres" maxlength={40} />
  <p class="va">Se envía lo que has escrito, Fastify {VERSION}{os && ` y ${os}`}. Nada de tu música ni de tus listas.</p>
  {#if wrong}<p class="malo" role="alert">{wrong}</p>{/if}
  <div><Btn kind="pri" disabled={busy || !ready} onclick={go}>{busy ? "Enviando…" : "Enviar"}</Btn>{#if mail.waiting}<span role="status">{mail.waiting === 1 ? "1 mensaje espera" : `${mail.waiting} mensajes esperan`} a que haya conexión</span>{/if}</div>
</div>
