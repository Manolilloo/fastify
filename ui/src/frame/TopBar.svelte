<!-- Cabecera: volver, buscar y los botones de la ventana. -->
<script lang="ts">
  import { tick } from "svelte";
  import { back, getView, go, here, nav, ui, type Name } from "../lib/nav.svelte";
  import { finder } from "../lib/finder.svelte";
  import { surprise } from "../lib/actions.svelte";
  import { roll } from "../lib/motion";
  import { grab, widen, win } from "../lib/window";
  import { phone } from "../lib/device";
  import Bi from "../parts/Bi.svelte";
  import Ic from "../parts/Ic.svelte";
  let box = $state<HTMLInputElement>()!;
  /** En el móvil, las pantallas de las pestañas llevan su nombre arriba; en las demás está la flecha de volver. */
  const TITLES: Partial<Record<Name, string>> = { home: "Inicio", library: "Biblioteca", friends: "Amigos", report: "Avisar de un fallo", settings: "Ajustes" };
  /** En el móvil, la franja de detrás del título solo sale cuando algo pasa por debajo. */
  let under = $state(false);
  const look = (e: Event) => { const v = getView(); if (e.target === v) under = v.scrollTop > 6; };
  $effect(() => { if (!phone) return; here(); under = false; addEventListener("scroll", look, { capture: true, passive: true }); return () => removeEventListener("scroll", look, true); });
  $effect(() => { finder.box = box; });
  // Con la música abierta el campo no se ve: que no se quede con el teclado.
  $effect(() => { if (ui.music) box?.blur(); });
  // Al salir de la búsqueda, el campo se vacía; al volver atrás, se recupera.
  let was = "";
  $effect(() => { const n = here().name; if (n !== "search" && (was === "search" || document.activeElement !== box)) finder.q = ""; was = n; });

  async function type() {
    ui.music = false;
    if (here().name !== "search") { if (!finder.q) return; const q = finder.q; go("search"); await tick(); finder.q = q; }
    finder.typed++;
  }
  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      const had = finder.q;
      finder.q = "";
      if (here().name === "search" && !had) back();
      box.blur();
    }
    if (e.key === "Enter") { finder.enter++; if (phone) box.blur(); }
    if (e.key === "ArrowDown") { const f = getView().querySelector<HTMLElement>(".fila[tabindex='0'],.fila,.hoja .ent,.rec .p"); if (f) { e.preventDefault(); f.focus(); } }
  }
</script>

<!-- El campo de buscar: siempre arriba en el escritorio, y en su pestaña en el móvil. -->
{#snippet field()}
  <div id="busca">
    <button class="lup" tabindex="-1" aria-label="Buscar" onclick={() => { finder.enter++; box.focus(); }}><Ic n="lupa" /></button>
    <input id="buscar" type="text" enterkeyhint="search" aria-label="Buscar" placeholder={phone ? "Canción, artista o enlace" : "Busca una canción, un artista o pega un enlace"} autocomplete="off" spellcheck="false" bind:this={box} bind:value={finder.q} oninput={type} onkeydown={key} />
    <Bi i="x" t="Borrar la búsqueda" id="borra" onclick={() => { finder.q = ""; finder.typed++; box.focus(); }} />
  </div>
{/snippet}

{#if phone}
  <header id="cabeza" class={{ pasa: under }} inert={ui.music}>
    {#if here().name === "search"}{@render field()}
    {:else if TITLES[here().name]}
      {#if here().name === "settings"}<Bi i="atras" t="Atrás" id="atras" onclick={back} />{/if}
      {#key here().name + here().arg}<h1>{here().arg === "liked" ? "Me gusta" : here().name === "settings" && here().arg ? (here().hint.title ?? "Ajustes") : TITLES[here().name]}</h1>{/key}
      {#if here().name === "home"}<button id="sorpresa" class="b" onclick={(e) => { roll(e); surprise(); }}><Ic n="dado" /><span>Sorpréndeme</span></button><Bi i="ajus" t="Ajustes" onclick={() => go("settings")} />{/if}
    {:else}<Bi i="atras" t="Atrás" id="atras" onclick={back} />{/if}
  </header>
{:else}
<div id="tirar" role="presentation" onpointerdown={grab} ondblclick={widen}></div>
<header id="cabeza">
  <div id="aizq">
    <Bi i="atras" t="Atrás (Alt+←)" id="atras" disabled={!nav.canBack} onclick={back} />
    <button id="sorpresa" class="b" title="Pone una mezcla para ti, cada vez distinta" onclick={(e) => { roll(e); surprise(); }}><Ic n="dado" /><span>Sorpréndeme</span></button>
  </div>
  {@render field()}
</header>
<div id="marco">
  <button aria-label="Minimizar" onclick={() => win("minimize")}><svg viewBox="0 0 11 11"><path d="M0 5.5h11" /></svg></button>
  <button aria-label="Maximizar" onclick={() => win("maximize")}><svg viewBox="0 0 11 11"><path d="M.5.5h10v10H.5z" /></svg></button>
  <button aria-label="Cerrar" onclick={() => win("close")}><svg viewBox="0 0 11 11"><path d="m.5.5 10 10M10.5.5l-10 10" /></svg></button>
</div>
{/if}
