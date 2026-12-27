<!-- Una lista que no es tuya: una mezcla de Inicio o una lista pública de YouTube. Se puede oír sin guardarla. -->
<script lang="ts">
  import { tick } from "svelte";
  import { app, api, call, cut, hours, keyOf, many, sentence, sized } from "../lib/api.svelte";
  import { newList } from "../lib/actions.svelte";
  import { go, settle, type Place } from "../lib/nav.svelte";
  import { toast } from "../lib/toast.svelte";
  import type { Imported, Item, Outside, Problem } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Empty from "../parts/Empty.svelte";
  import Header from "../parts/Header.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Songs from "../parts/Songs.svelte";
  import Trouble from "../parts/Trouble.svelte";
  let { place }: { place: Place } = $props();
  // svelte-ignore state_referenced_locally
  const o = place.hint.item as Outside, mix = !!o.tracks;
  // svelte-ignore state_referenced_locally
  let d = $state.raw((place.data ?? (mix ? { tracks: o.tracks, saved: null } : undefined)) as { tracks: Item[]; saved: number | null; unavailable?: number; cover?: string | null } | undefined);
  let bad = $state("");
  async function load() {
    bad = "";
    try { d = place.data = await call<NonNullable<typeof d>>("online_playlist", { link: place.arg }); } catch (e) { bad = (e as Problem).message; }
    await tick();
    settle();
  }
  $effect(() => { app.retry; if (!d) load(); });
  const rows = $derived((d?.tracks ?? []).map((t, i) => ({ key: `${i}${keyOf(t)}`, t })));
  async function keep() {
    if (mix) return void newList(o.title, d!.tracks);
    const r = await api<Imported>("import_link", { link: place.arg });
    if (r) { toast(`«${cut(r.name)}» guardada con ${many(r.total)}`); go("list", r.playlist, { title: r.name }); }
  }
</script>

<Header title={o.title} cover={o.cover ?? sized(d?.cover ?? null, true)} covers={o.covers} kind="list">
  {#snippet meta()}<span>{o.by}</span>{#if d}<span>{many(d.tracks.length)}</span><span>{hours(d.tracks.reduce((n, t) => n + (t.duration_ms ?? 0), 0))}</span>{#if d.unavailable}<span>{many(d.unavailable, "ya no está", "ya no están")}</span>{/if}{/if}{/snippet}
</Header>
{#if d}
  <Songs {rows} from={{ name: o.title }} own={mix ? "Su orden" : "Como en YouTube"}>
    {#snippet lead()}{#if d!.saved}<Btn i="biblio" kind="sutil" onclick={() => go("list", d!.saved!, { title: o.title })}>Ya es tuya</Btn>{:else}<Btn i="suma" kind="sutil" onclick={keep}>Guardar como lista</Btn>{/if}{/snippet}
    {#snippet between()}<Trouble />{/snippet}
  </Songs>
{:else if bad}
  <Trouble />
  <Empty title="No se ha podido abrir">{sentence(bad)}.{#snippet actions()}<Btn i="otra" onclick={load}>Reintentar</Btn>{/snippet}</Empty>
{:else}<div style="margin-top:1.25rem"><Skeleton n={8} /></div>{/if}
