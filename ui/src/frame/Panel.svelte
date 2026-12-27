<!-- Panel lateral: una tira de iconos que se abre al acercarse. Se puede fijar o esconder. -->
<script lang="ts">
  import { app, hours, lang, many, sized } from "../lib/api.svelte";
  import { groupMenu, listGroup, newList, shownLists } from "../lib/actions.svelte";
  import type { Icon } from "../lib/icons";
  import { go, here, type Name } from "../lib/nav.svelte";
  import { panel } from "../lib/panel.svelte";
  import Btn from "../parts/Btn.svelte";
  import Cover from "../parts/Cover.svelte";
  import Ic from "../parts/Ic.svelte";
  let el = $state<HTMLElement>()!;
  const TOP: [Name, Icon, string][] = [["home", "casa", "Inicio"], ["search", "lupa", "Buscar"], ["library", "biblio", "Biblioteca"]];
  const END: [Name, Icon, string][] = [["downloads", "baja", "Descargas"], ["settings", "ajus", "Ajustes"]];
  const waiting = $derived(app.downloads?.items.filter((d) => d.state === "queued").length || "");
  const seen = () => { const a = document.activeElement; return !!a && el.contains(a) && a.matches(":focus-visible"); };
  function key(e: KeyboardEvent) {
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key], f = [...el.querySelectorAll<HTMLElement>("button")];
    if (d) { e.preventDefault(); f[(f.indexOf(document.activeElement as HTMLElement) + d + f.length) % f.length].focus(); }
    if (e.key === "Escape") { e.stopPropagation(); (document.activeElement as HTMLElement).blur(); panel.close(0); }
  }
</script>

{#snippet item([name, icon, t]: [Name, Icon, string])}
  <button class="it" aria-current={here().name === name ? "page" : undefined} onclick={() => go(name)}>
    <span class="cu"><Ic n={icon} />{#if name === "downloads"}<i class="cuenta" style="font-style:normal">{waiting}</i>{/if}</span><span class="tx corta"><b>{t}</b></span>
  </button>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav id="panel" aria-label="Secciones y listas" bind:this={el} onkeydown={key}
  onpointerenter={(e) => { if (e.pointerType !== "touch" && !document.documentElement.dataset.arrastra) panel.open(130); }} onpointerleave={() => { if (!seen()) panel.close(240); }}
  onfocusin={(e) => { if ((e.target as Element).matches(":focus-visible")) panel.open(0); }} onfocusout={() => setTimeout(() => { if (!seen() && !el.matches(":hover")) panel.close(0); }, 60)}>
  <div class="sec">{#each TOP as x}{@render item(x)}{/each}</div>
  <div class="lista">
    {#each shownLists() as l (l.id)}
      <button class="it" aria-current={here().name === "list" && here().arg === String(l.id) ? "page" : undefined}
        onclick={(e) => go("list", l.id, { title: l.name, cover: sized(l.cover, true) }, e.currentTarget)} oncontextmenu={(e) => { e.preventDefault(); groupMenu(e, listGroup(l)); }}>
        <span class="cu"><Cover src={sized(l.cover, false)} name={l.name} /></span>
        <span class="tx"><b class="corta" lang={lang(l.name)}>{l.name}</b><small class="corta">{l.count ? `${many(l.count)}, ${hours(l.duration_ms)}` : "Vacía"}</small></span>
      </button>
    {/each}
    <button class="it" onclick={() => newList()}><span class="cu"><Ic n="suma" /></span><span class="tx"><b>Lista nueva</b></span></button>
  </div>
  <div class="sec">{#each END as x}{@render item(x)}{/each}</div>
  <div class="pie">
    <Btn i="fija" kind="sutil" data-fija onclick={() => panel.pin("fijo")}>{panel.base === "fijo" ? "Soltar" : "Fijar"}</Btn>
    <Btn i="oculta" kind="sutil" onclick={() => panel.pin("oculto")}>{panel.base === "oculto" ? "Dejar a la vista" : "Esconder"}</Btn>
  </div>
</nav>
