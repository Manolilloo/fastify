<!-- Canciones con su barra: poner, aleatorio, descargar, filtrar y ordenar. La usan lista, álbum, artista y biblioteca. -->
<script lang="ts" module>
  type Order = "own" | "title" | "artist" | "album" | "short" | "long";
  const fold = (t: string) => t.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import { artists } from "../lib/api.svelte";
  import { download, groupMenu, play, type From } from "../lib/actions.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import type { Playlist, Row } from "../lib/types";
  import Bi from "./Bi.svelte";
  import Btn from "./Btn.svelte";
  import Field from "./Field.svelte";
  import Ic from "./Ic.svelte";
  import Rows from "./Rows.svelte";

  let { rows, from, list, own = "Tu orden", search = true, num = false, move, drop, lead, between }: {
    rows: Row[]; from: From; list?: Playlist;
    /** Cómo se llama el orden en que vienen. */
    own?: string; search?: boolean; num?: boolean; move?: (row: Row, to: number) => void; drop?: (row: Row, at: number) => void;
    lead?: Snippet;
    /** Algo entre la barra y las canciones. */
    between?: Snippet;
  } = $props();
  let q = $state(""), order = $state<Order>("own"), bar = $state<HTMLElement>()!;
  const NAMES = $derived<Record<Order, string>>({ own, title: "Título", artist: "Artista", album: "Álbum", short: "Más cortas primero", long: "Más largas primero" });
  const by = (f: (r: Row) => string) => (a: Row, b: Row) => f(a).localeCompare(f(b), "es");
  const SORT: Record<Exclude<Order, "own">, (a: Row, b: Row) => number> = {
    title: by((r) => r.t.title), artist: by((r) => `${artists(r.t)} ${r.t.title}`), album: by((r) => r.t.album?.name ?? "\uffff"),
    short: (a, b) => (a.t.duration_ms ?? 0) - (b.t.duration_ms ?? 0), long: (a, b) => (b.t.duration_ms ?? 0) - (a.t.duration_ms ?? 0),
  };
  const shown = $derived.by(() => {
    const w = fold(q).split(/\s+/).filter(Boolean);
    let r = rows;
    if (w.length) r = r.filter(({ t }) => { const x = fold(`${t.title} ${artists(t)} ${t.album?.name ?? ""}`); return w.every((p) => x.includes(p)); });
    return order === "own" ? r : [...r].sort(SORT[order]);
  });
  const free = $derived(order === "own" && !q);
  const all = $derived(shown.map((r) => r.t));
  const sort = (e: Event) => openMenu((Object.keys(NAMES) as Order[]).map((k) => ({ t: NAMES[k], on: k === order, f: () => (order = k) })), e);
</script>

<div class="util" bind:this={bar}>
  <button class="toca" aria-label="Poner" onclick={() => play(all, 0, from, { whole: true })}><Ic n="play" /></button>
  <Bi i="azar" t="Poner en aleatorio" onclick={() => play(all, 0, from, { whole: true, shuffle: true })} />
  <Bi i="baja" t="Descargar todo" onclick={() => download(all)} />
  <Bi i="puntos" t="Más opciones" onclick={(e) => groupMenu(e, { ...from, list, get: async () => all })} />
  {@render lead?.()}
  {#if search}<Field label="Filtrar" bind:value={q} /><Btn i="orden" kind="sutil" onclick={sort}>{NAMES[order]}</Btn>{/if}
</div>
{@render between?.()}
<Rows rows={shown} under={bar} {from} {num} move={free ? move : undefined} {drop} />
{#if q && !shown.length}<p class="sinada">Aquí no hay nada con «{q}».</p>{/if}
