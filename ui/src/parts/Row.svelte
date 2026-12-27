<!-- Fila de canción: la misma en listas, cola, búsqueda, biblioteca y descargas. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import { api, app, artists, coverOf, downloadOf, hasFile, isLiked, isSong, lang, now, offline, same, time } from "../lib/api.svelte";
  import { songMenu, toAlbum, toArtist, type Context } from "../lib/actions.svelte";
  import type { Item } from "../lib/types";
  import Bi from "./Bi.svelte";
  import Cover from "./Cover.svelte";
  import Ic from "./Ic.svelte";
  import Meter from "./Meter.svelte";

  let { t, onplay, ctx = {}, num = 0, grip = false, mark = true, sub, state: st, action, el = $bindable(), ...rest }: {
    t: Item; onplay: () => void; ctx?: Context; num?: number; grip?: boolean;
    /** Falso en la cola: ahí la que suena va aparte. */
    mark?: boolean; sub?: Snippet; state?: Snippet; action?: Snippet; el?: HTMLElement;
  } & HTMLAttributes<HTMLDivElement> = $props();
  const on = $derived(mark && same(now(), t));
  const d = $derived(downloadOf(t));
  const off = $derived((isSong(t) && t.unavailable) || (offline() && !hasFile(t)));
  const links = $derived(t.artists.map((a, i) => ({ a, sep: i ? ", " : "" })));
  const to = (f: () => void) => (e: Event) => { e.stopPropagation(); f(); };
  const menu = (e: Event) => { e.preventDefault(); e.stopPropagation(); songMenu(t, e, { play: onplay, ...ctx }, e.type === "contextmenu" ? el : undefined); };
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class={["fila", { suena: on, connum: num, nodisp: off }]} role="button" tabindex="-1" bind:this={el}
  onclick={() => (on && app.player?.song ? api("toggle") : onplay())} oncontextmenu={menu} {...rest}>
  {#if grip}<span class="asa" aria-hidden="true"><Ic n="asa" /></span>{/if}
  <i class="port">
    {#if !num}<Cover src={coverOf(t)} name={t.title} />{/if}
    <span class="num">{#if on}<Meter />{:else if num}{num}{:else}<Ic n="play" />{/if}</span>
  </i>
  <div style="min-width:0">
    <b class="corta" lang={lang(t.title)}>{t.title}</b>
    <small class="corta">
      {#if sub}{@render sub()}{:else}{#if t.video}Vídeo, {/if}{#each links as { a, sep }}{sep}<span class="enl" role="link" tabindex="-1" lang={lang(a.name)} onclick={to(() => toArtist(a))}>{a.name}</span>{:else}{artists(t)}{/each}{/if}
    </small>
  </div>
  <span class="al corta">{#if t.album}<span class="enl" role="link" tabindex="-1" lang={lang(t.album.name)} onclick={(e) => { e.stopPropagation(); toAlbum(t, e.currentTarget); }}>{t.album.name}</span>{/if}</span>
  <span class="est">
    {#if st}{@render st()}{:else}
      {#if isLiked(t)}<span class="cor" title="Me gusta"><Ic n="cor" /></span>{/if}
      {#if d?.state === "failed"}<span title={d.error ?? "No se ha podido descargar"} style="color:var(--mal)"><Ic n="alerta" /></span>
      {:else if d?.state === "queued"}<span title="En la cola de descargas"><Ic n="reloj" /></span>
      {:else if d || (isSong(t) && t.offline)}<span title="Descargada"><Ic n="baja" /></span>{/if}
    {/if}
  </span>
  <span class="dur">{time(t.duration_ms)}</span>
  {#if action}{@render action()}{:else}<Bi i="puntos" t="Más opciones" tabindex={-1} onclick={menu} />{/if}
</div>
