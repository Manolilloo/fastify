<!-- Descargas: lo que baja, lo que espera, lo que ha fallado y lo que ya está. -->
<script lang="ts">
  import { api, app, artists, bytes, coverOf, lang, many, sentence } from "../lib/api.svelte";
  import { undownload } from "../lib/actions.svelte";
  import { go, type Place } from "../lib/nav.svelte";
  import { toast } from "../lib/toast.svelte";
  import type { DownloadItem, Row } from "../lib/types";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Cover from "../parts/Cover.svelte";
  import Empty from "../parts/Empty.svelte";
  import Note from "../parts/Note.svelte";
  import Rows from "../parts/Rows.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Trouble from "../parts/Trouble.svelte";
  let { place: _ }: { place: Place } = $props();
  const v = $derived(app.downloads);
  const items = $derived((v?.items ?? []).filter((d) => !app.dropping.includes(d.song.id)));
  const queued = $derived(items.filter((d) => d.state === "queued")), failed = $derived(items.filter((d) => d.state === "failed")), done = $derived(items.filter((d) => d.state === "done"));
  const got = (d: DownloadItem) => Math.max(d.bytes, app.progress[d.song.id]?.bytes ?? 0);
  // Baja de una en una: la que ya tiene algo, o la primera.
  const current = $derived(queued.find((d) => got(d) > 0) ?? queued[0]);
  const waiting = $derived(queued.filter((d) => d !== current));
  const size = $derived(current ? (current.size ?? app.progress[current.song.id]?.size ?? 0) : 0);
  const stopped = $derived(!!v && (v.paused || !!v.problem));
  const row = (l: DownloadItem[]): Row[] => l.map((d) => ({ key: d.song.id, t: d.song }));
  const by = $derived(new Map(items.map((d) => [d.song.id, d])));
  const drop = async (songs: number[] | null, n: number) => {
    const old = songs ?? queued.map((d) => d.song.id);
    await api("cancel_downloads", { songs });
    toast(n === 1 ? "Quitada de descargas" : "Cola de descargas vacía", { icon: "x", action: "Deshacer", run: () => api("download", { songs: old, force: true }) });
  };
  const full = $derived(v && v.free_bytes != null ? Math.max(1.5, (v.used_bytes / (v.used_bytes + v.free_bytes)) * 100) : 0);
</script>

{#if !v}<Skeleton n={8} />
{:else if !items.length}
  <Empty i="baja" title="Nada descargado">Lo que descargues suena sin conexión y no se borra hasta que tú quieras. En cada canción, álbum o lista está el botón.
    {#snippet actions()}<Btn onclick={() => go("library", "songs")}>Ir a la biblioteca</Btn>{/snippet}</Empty>
{:else}
  {#if app.trouble}<Trouble />{:else if v.problem && queued.length}<Note i="alerta" bad>{sentence(v.problem.message)}. Las descargas siguen solas en cuanto se pueda.</Note>{/if}
  <div class="disco">
    <div><h2>{bytes(v.used_bytes)} descargados</h2>{#if v.free_bytes != null}<p style="color:var(--suave)">Quedan {bytes(v.free_bytes)} libres en el disco</p>{/if}</div>
    {#if queued.length}<Btn i={v.paused ? "play" : "pausa"} onclick={() => api("pause_downloads", { on: !v!.paused })}>{v.paused ? "Seguir" : "Pausar"}</Btn>{/if}
    {#if full}<div class="barraD" role="img" aria-label="Lo descargado, frente a lo que queda libre"><i style="width:{full}%"></i></div>{/if}
  </div>
  {#if current}
    {const t = $derived(current.song)}
    <div class="bajando"><i class="port"><Cover src={coverOf(t)} name={t.title} /></i>
      <div style="min-width:0"><b class="corta" lang={lang(t.title)}>{t.title}</b><small>{artists(t)}, {size ? `${bytes(got(current))} de ${bytes(size)}` : stopped ? "" : "empezando"}{stopped ? `${size ? ", " : ""}en pausa` : ""}</small><div class="pr"><i style="transform:scaleX({size ? got(current) / size : 0})"></i></div></div>
      <Bi i="x" t="Cancelar" onclick={() => drop([t.id], 1)} /></div>
  {/if}
  {#if waiting.length}
    <section class="sec" style="margin-top:22px"><div class="tit"><h2>En cola</h2><Btn kind="sutil" onclick={() => drop(null, 2)}>Quitar todas</Btn></div>
      <Rows rows={row(waiting)}>{#snippet state()}{/snippet}{#snippet action(r)}<Bi i="x" t="Quitar" onclick={(e) => { e.stopPropagation(); drop([r.key as number], 1); }} />{/snippet}</Rows></section>
  {/if}
  {#if failed.length}
    <section class="sec"><div class="tit"><h2>No se han podido descargar</h2><Btn i="otra" kind="sutil" onclick={() => api("download", { songs: failed.map((d) => d.song.id), force: true })}>Reintentar todas</Btn></div>
      <Rows rows={row(failed)}>
        {#snippet sub(r)}<span style="color:var(--mal)">{sentence(by.get(r.key as number)?.error ?? "Ha fallado")}</span>{/snippet}
        {#snippet state(r)}<Btn style="height:32px;padding:0 13px;font-size:13.5px" onclick={(e) => { e.stopPropagation(); api("download", { songs: [r.key], force: true }); }}>Reintentar</Btn>{/snippet}
        {#snippet action(r)}<Bi i="x" t="Quitar" onclick={(e) => { e.stopPropagation(); drop([r.key as number], 1); }} />{/snippet}</Rows></section>
  {/if}
  {#if done.length}
    <section class="sec"><div class="tit"><h2>Descargadas</h2><span style="color:var(--suave)">{many(done.length)}</span></div>
      <Rows rows={row(done)} from={{ name: "Descargadas" }} dropText="Quitar la descarga" drop={(r) => undownload([r.t])}>{#snippet state(r)}<span style="font-size:13.5px;white-space:nowrap">{bytes(by.get(r.key as number)?.bytes ?? 0)}</span>{/snippet}</Rows></section>
  {/if}
{/if}
