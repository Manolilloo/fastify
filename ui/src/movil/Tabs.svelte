<!-- Las pestañas de abajo: a todo se llega con el pulgar. -->
<script lang="ts">
  import { fr } from "../lib/friends.svelte";
  import type { Icon } from "../lib/icons";
  import { go, nav, ui, type Name } from "../lib/nav.svelte";
  import Ic from "../parts/Ic.svelte";
  const TABS = $derived<[Name, Icon, string][]>([["home", "casa", "Inicio"], ["search", "lupa", "Buscar"], ["library", "biblio", "Biblioteca"], ...(fr.on ? [["friends", "gente", "Amigos"] as [Name, Icon, string]] : []), ["settings", "ajus", "Ajustes"]]);
  const at = $derived(TABS.findIndex((t) => t[0] === nav.root)), news = $derived(fr.now.received.length);
</script>

<nav id="pestanas" aria-label="Secciones" inert={ui.music} style:--n={TABS.length} style:--k={Math.max(0, at)}>
  <i class="marca" aria-hidden="true" hidden={at < 0}></i>
  {#each TABS as [name, icon, t], i (name)}
    <button aria-current={i === at ? "page" : undefined} aria-label={name === "friends" && news ? `Amigos, ${news} por contestar` : t} onclick={() => go(name)}><Ic n={icon} /><span>{t}</span>{#if name === "friends" && news}<b aria-hidden="true">{news}</b>{/if}</button>
  {/each}
</nav>
