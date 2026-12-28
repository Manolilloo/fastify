<!-- La primera vez: el nombre se escribe en el pase, y al crearlo las ruedas del código se paran en el tuyo. -->
<script lang="ts">
  import { ask, copyMe, fr, later, NAME } from "../lib/friends.svelte";
  import { calm, EASING } from "../lib/motion";
  import type { Problem } from "../lib/types";
  import Pass from "../parts/Pass.svelte";
  let name = $state(""), busy = $state(false), wrong = $state(""), done = $state(false), box = $state<HTMLInputElement>(), end = $state<HTMLButtonElement>();
  const me = $derived(fr.now.me), clean = $derived(name.replace(/\s+/g, " ").trim());
  async function make() {
    if (busy || done) return;
    if (!clean) { wrong = "Escribe un nombre."; box?.focus(); return; }
    [busy, wrong] = [true, ""];
    // Las ruedas giran un poco aunque la respuesta llegue al momento.
    const [r] = await Promise.allSettled([ask("create", { name: clean }), new Promise((ok) => setTimeout(ok, calm() ? 0 : 700))]);
    busy = false;
    if (r.status === "rejected") { wrong = `${(r.reason as Problem).message}.`; return; }
    done = true;
    passed();
  }
  // Ya no hace falta volver a preguntar, pero el pase se queda a la vista hasta que se cierre.
  const passed = () => { later(); fr.welcome = true; };
  $effect(() => { if (done) end?.focus({ preventScroll: true }); });
  const open = (d: HTMLDialogElement) => { d.showModal(); box?.focus({ preventScroll: true }); };
  const veil = (_: Element) => ({ duration: calm() ? 90 : 340, easing: EASING, css: (t: number, u: number) => `opacity:${t};--tela:${t};${calm() ? "" : `transform:translateY(${u * 1.75}rem) scale(${1 - u * 0.04})`}` });
</script>

<dialog id="bienvenida" aria-labelledby="bien-t" {@attach open} transition:veil oncancel={(e) => { e.preventDefault(); if (!busy) later(); }} onkeydown={(e) => e.stopPropagation()}>
  <div class="bien">
    <Pass name={me && done ? me.name : clean} code={done ? (me?.code ?? "") : ""} spin={busy} />
    <form onsubmit={(e) => { e.preventDefault(); make(); }}>
      {#if done}
        <h2 id="bien-t">Este es tu pase</h2>
        <p>Pásale el código a un amigo y te encontrará. Lo tienes siempre en «Amigos».</p>
        <footer><button class="b pri" type="button" bind:this={end} onclick={later}>A escuchar</button><button class="b" type="button" onclick={copyMe}>Copiar</button></footer>
      {:else}
        <h2 id="bien-t">¿Cómo te llamas?</h2>
        <p>Es el nombre que verán tus amigos. Te damos un código para que te encuentren.</p>
        <label class="campo"><input type="text" bind:this={box} bind:value={name} maxlength={NAME} placeholder="Tu nombre" aria-label="Tu nombre" aria-invalid={!!wrong} aria-describedby="bien-m" autocomplete="off" spellcheck="false" readonly={busy} oninput={() => (wrong = "")} /></label>
        <p id="bien-m" class="malo" role="alert">{wrong}</p>
        <footer><button class="b pri" type="submit" aria-disabled={busy}>{busy ? "Creándolo…" : "Crear mi perfil"}</button><button class="b" type="button" disabled={busy} onclick={later}>Ahora no</button></footer>
        <small>En internet se guardan tu nombre, tu código y tus amigos. Lo que escuchas solo pasa por ahí mientras estés en una jam, y no se queda.</small>
      {/if}
    </form>
  </div>
</dialog>
