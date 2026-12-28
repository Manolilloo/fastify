<!-- Amigos: tu pase, añadir a alguien por su código, y la gente que ya tienes. -->
<script lang="ts">
  import { ask, codeIn, copyMe, fr, NAME, tell, type Found, type Person } from "../lib/friends.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { rise } from "../lib/motion";
  import type { Place } from "../lib/nav.svelte";
  import { later, toast } from "../lib/toast.svelte";
  import type { Problem } from "../lib/types";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Dialog from "../parts/Dialog.svelte";
  import Empty from "../parts/Empty.svelte";
  import Field from "../parts/Field.svelte";
  import Jam from "../parts/Jam.svelte";
  import Pass from "../parts/Pass.svelte";
  import Persona from "../parts/Persona.svelte";
  let { place: _ }: { place: Place } = $props();
  const me = $derived(fr.now.me);
  let q = $state(""), wrong = $state(""), found = $state.raw<Found | null>(null), busy = $state(false), erase = $state(false), erasing = $state(false), hidden = $state<string[]>([]);
  const friends = $derived(fr.now.friends.filter((p) => !hidden.includes(p.code)));
  if (fr.now.me) ask("refresh").catch(() => {});

  // En cuanto el código está entero, se busca solo.
  let turn = 0;
  async function look(text: string) {
    const mine = ++turn;
    try { const r = await ask<Found>("find", { code: text }); if (mine === turn) [found, wrong] = [r, ""]; } catch (e) { if (mine === turn) [found, wrong] = [null, `${(e as Problem).message}.`]; }
  }
  $effect(() => {
    const text = q.trim();
    turn++;
    [found, wrong] = [null, ""];
    if (!codeIn(text)) return;
    const timer = setTimeout(() => look(text), 220);
    return () => clearTimeout(timer);
  });
  const enter = () => { if (found) { if (found.relation === "none" || found.relation === "received") add(found); } else if (codeIn(q)) look(q.trim()); else if (q.trim()) wrong = "El código tiene 5 letras y números, como #K7M2P."; };
  async function add(p: Found) {
    if (busy) return;
    busy = true;
    if (await tell("add", { code: p.code })) {
      const now = fr.now.friends.some((f) => f.code === p.code);
      toast(now ? `${p.name} y tú ya sois amigos` : `Solicitud enviada a ${p.name}`, { icon: "gente" });
      q = "";
    }
    busy = false;
  }
  const TOLD = { me: "Eres tú", friend: "Ya sois amigos", sent: "Ya se lo has pedido", received: "Quiere añadirte", none: "" };
  function drop(p: Person) {
    hidden = [...hidden, p.code];
    const show = () => { hidden = hidden.filter((c) => c !== p.code); };
    later(`${p.name} ya no está en tus amigos`, "borra", () => { tell("remove", { code: p.code }).then(show); }, show);
  }
  const about = (p: Person) => (e: Event) => openMenu([{ t: "Copiar su código", icon: "copia", f: () => navigator.clipboard.writeText(`${p.name}#${p.code}`).then(() => toast("Copiado")) }, { sep: true }, { t: "Quitar de amigos", icon: "borra", bad: true, f: () => drop(p) }], e);
  const mine = (e: Event) => openMenu([{ p: "Cambiar tu nombre" }, { field: "Tu nombre", value: me!.name, icon: "edita", done: (v) => { if (v && v !== me!.name) tell("rename", { name: v }).then((ok) => ok && toast("Nombre cambiado")); } }, { sep: true }, { t: "Borrar mi perfil", icon: "borra", bad: true, f: () => (erase = true) }], e);
  async function wipe() { erasing = true; if (await tell("erase")) { erase = false; toast("Perfil borrado"); } erasing = false; }
</script>

{#if !me}
  <Empty i="gente" title="Añade a tus amigos">Ponte un nombre y te damos un código para que tus amigos te encuentren.
    {#snippet actions()}<Btn kind="pri" onclick={() => (fr.welcome = true)}>Crear mi perfil</Btn>{/snippet}
  </Empty>
{:else}
  <div class="circulo">
    <div class="mio"><Pass name={me.name} code={me.code}><Bi i="puntos" t="Nombre y perfil" onclick={mine} /></Pass><Btn i="copia" onclick={copyMe}>Copiar mi código</Btn></div>
    <section class="anade"><h2>Añadir a un amigo</h2>
      <Field i="persona" bind:value={q} label="Su código, como #K7M2P" maxlength={60} onenter={enter} aria-invalid={!!wrong} />
      <div class="hallado" role="status">
        {#if found}{#key found.code}<div {@attach rise}><Persona p={found} note={TOLD[found.relation] || `#${found.code}`}>{#if found.relation === "none" || found.relation === "received"}<Btn kind="pri" disabled={busy} onclick={() => add(found!)}>{found.relation === "none" ? "Añadir" : "Aceptar"}</Btn>{/if}</Persona></div>{/key}
        {:else}<p class={{ malo: wrong }}>{wrong || "Pídele su código o pásale el tuyo. Quien lo reciba tiene que aceptar."}</p>{/if}
      </div>
    </section>
  </div>
  <Jam />
  {#if fr.now.received.length}
    <section class="sec"><h2>Quieren añadirte</h2><div class="gente" role="list">{#each fr.now.received as p (p.code)}<Persona {p}><Btn kind="pri" onclick={() => tell("accept", { code: p.code }).then((ok) => ok && toast(`${p.name} y tú ya sois amigos`, { icon: "gente" }))}>Aceptar</Btn><Bi i="x" t="No, gracias" onclick={() => tell("decline", { code: p.code })} /></Persona>{/each}</div></section>
  {/if}
  <section class="sec"><h2>Tus amigos</h2>
    {#if friends.length}<div class="gente" role="list">{#each friends as p (p.code)}<Persona {p} oncontextmenu={(e) => { e.preventDefault(); about(p)(e); }}><Bi i="puntos" t="Más opciones de {p.name}" onclick={about(p)} /></Persona>{/each}</div>
    {:else}<p class="nadie">Todavía no hay nadie. Empieza por pasar tu código.</p>{/if}
  </section>
  {#if fr.now.sent.length}
    <section class="sec"><h2>Esperando respuesta</h2><div class="gente" role="list">{#each fr.now.sent as p (p.code)}<Persona {p}><Btn kind="sutil" onclick={() => tell("cancel", { code: p.code })}>Cancelar</Btn></Persona>{/each}</div></section>
  {/if}
{/if}
{#if erase && me}
  <Dialog title="¿Borrar tu perfil?" onclose={() => (erase = false)}>
    <p>Desapareces de las listas de tus amigos y pierdes el código #{me.code} para siempre. Tu música y tus listas no se tocan.</p>
    <div class="acc"><Btn onclick={() => (erase = false)}>Dejarlo</Btn><Btn kind="pri" disabled={erasing} onclick={wipe}>Borrar mi perfil</Btn></div>
  </Dialog>
{/if}
