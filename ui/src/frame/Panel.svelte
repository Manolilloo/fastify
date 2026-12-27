<!-- Panel lateral: una tira de iconos siempre a la vista que se asoma al acercarse. -->
<script lang="ts">
  import { app, hours, lang, many, sized } from "../lib/api.svelte";
  import { groupMenu, listGroup, newList, shownLists } from "../lib/actions.svelte";
  import type { Icon } from "../lib/icons";
  import { go, here, ui, type Name } from "../lib/nav.svelte";
  import Cover from "../parts/Cover.svelte";
  import Ic from "../parts/Ic.svelte";
  let el = $state<HTMLElement>()!, timer = 0;
  const TOP: [Name, string, Icon, string][] = [["home", "", "casa", "Inicio"], ["library", "", "biblio", "Biblioteca"], ["library", "liked", "cor", "Me gusta"]];
  const show = (v: boolean, ms: number) => { clearTimeout(timer); timer = window.setTimeout(() => (ui.panel = v), ms); };
  const seen = () => { const a = document.activeElement; return !!a && el.contains(a) && a.matches(":focus-visible"); };
  const at = (name: Name, arg: string) => here().name === name && (name !== "library" || (here().arg === "liked") === (arg === "liked"));
  function key(e: KeyboardEvent) {
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key], f = [...el.querySelectorAll<HTMLElement>("button")];
    if (d) { e.preventDefault(); f[(f.indexOf(document.activeElement as HTMLElement) + d + f.length) % f.length].focus(); }
    if (e.key === "Escape") { e.stopPropagation(); (document.activeElement as HTMLElement).blur(); show(false, 0); }
  }
</script>

{#snippet item([name, arg, icon, t]: [Name, string, Icon, string])}
  <button class="it" aria-current={at(name, arg) ? "page" : undefined} onclick={() => go(name, arg)}><span class="cu"><Ic n={icon} /></span><b class="tx corta">{t}</b></button>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav id="panel" aria-label="Secciones y listas" bind:this={el} onkeydown={key}
  onpointerenter={(e) => { if (e.pointerType !== "touch" && !document.documentElement.dataset.arrastra) show(true, 160); }} onpointerleave={() => { if (!seen()) show(false, 220); }}
  onfocusin={(e) => { if ((e.target as Element).matches(":focus-visible")) show(true, 0); }} onfocusout={() => setTimeout(() => { if (!seen() && !el.matches(":hover")) show(false, 0); }, 60)}>
  {#each TOP as x (x[3])}{@render item(x)}{/each}
  <hr />
  <div class="lista">
    {#each shownLists() as l (l.id)}
      <button class="it" data-vuela aria-current={here().name === "list" && here().arg === String(l.id) ? "page" : undefined}
        onclick={(e) => go("list", l.id, { title: l.name, cover: sized(l.cover, true) }, e.currentTarget)} oncontextmenu={(e) => { e.preventDefault(); groupMenu(e, listGroup(l)); }}>
        <span class="cu"><i class="frente"><Cover src={sized(l.cover, false)} name={l.name} /></i></span>
        <span class="tx"><b class="corta" lang={lang(l.name)}>{l.name}</b><small class="corta">{l.count ? `${many(l.count)}, ${hours(l.duration_ms)}` : "Vacía"}</small></span>
      </button>
    {/each}
    <button class="it" onclick={() => newList()}><span class="cu"><Ic n="suma" /></span><b class="tx corta">{app.lists.length ? "Lista nueva" : "Haz tu primera lista"}</b></button>
  </div>
  {@render item(["settings", "", "ajus", "Ajustes"])}
</nav>
