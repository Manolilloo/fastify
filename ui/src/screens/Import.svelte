<!-- Traer listas de un archivo, de Spotify o de YouTube, y elegir las canciones dudosas. -->
<script lang="ts">
  import { phone } from "../lib/device";
  import { tick } from "svelte";
  import { commas, api, app, artists, call, coverOf, cut, lang, many, sentence, time } from "../lib/api.svelte";
  import { listOf, play } from "../lib/actions.svelte";
  import { smooth } from "../lib/motion";
  import { go, type Place } from "../lib/nav.svelte";
  import { later, toast } from "../lib/toast.svelte";
  import type { Imported, Problem, Progress, Results, Review, Track } from "../lib/types";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Cover from "../parts/Cover.svelte";
  import Field from "../parts/Field.svelte";
  import Trouble from "../parts/Trouble.svelte";
  let { place }: { place: Place } = $props();
  let runs = $state.raw<Progress[]>([]), review = $state.raw<Review[]>([]), hidden = $state<number[]>([]);
  let over = $state(0), link = $state(""), wrong = $state(""), busy = $state<"" | "file" | "link">(""), pick = $state<HTMLInputElement>()!, doubts = $state<HTMLElement>(), limit = $state(20);
  let search = $state<{ item: number; q: string; busy: boolean; found: Track[] } | null>(null);

  $effect(() => {
    [app.imports, app.library];
    // Solo se pregunta por las listas que vinieron de fuera.
    Promise.all(app.lists.map((l) => api<Progress | null>("import_progress", { playlist: l.id }))).then((p) => (runs = p.filter((x): x is Progress => !!x && x.total > 0 && x.pending + x.review + x.missing > 0)));
    api<Review[]>("review").then((r) => (review = r ?? []));
  });
  const left = $derived(review.filter((r) => !hidden.includes(r.id)));
  let gone = false;
  $effect(() => { if (place.arg === "review" && doubts && !gone) { gone = true; tick().then(() => doubts!.scrollIntoView({ behavior: smooth() })); } });

  const said = (d: Imported[]) => { for (const x of d) toast(`«${cut(x.name)}»: ${many(x.total)}${x.skipped ? `, ${x.skipped} que no se pueden leer` : ""}`, { action: "Ver la lista", run: () => go("list", x.playlist, { title: x.name }) }); };
  async function file(f?: File | null) {
    over = 0;
    if (!f) return;
    busy = "file";
    const b = new Uint8Array(await f.arrayBuffer());
    let s = "";
    for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768));
    said((await api<Imported[]>("import_file", { name: f.name, data: btoa(s) })) ?? []);
    busy = "";
    pick.value = "";
  }
  async function online() {
    const t = link.trim();
    if (!t || busy) return;
    if (/youtu\.?be/.test(t) && !/list=/.test(t)) return void (wrong = "Ese enlace es de una canción, no de una lista. Pégalo en el buscador.");
    [busy, wrong] = ["link", ""];
    try {
      const x = await call<Imported>("import_link", { link: t });
      said([x]);
      link = "";
      if (x.capped) wrong = `Spotify solo enseña las 100 primeras de cada lista. Si «${cut(x.name)}» tiene más, tráela entera con el archivo de Exportify o de TuneMyMusic.`;
    } catch (e) { wrong = `${sentence((e as Problem).message)}.`; }
    busy = "";
  }
  async function accept(r: Review, t: Track) {
    hidden.push(r.id);
    if ((await api("accept_review", { item: r.id, track: t })) === undefined) hidden = hidden.filter((x) => x !== r.id);
    else toast(`Elegida «${cut(t.title)}»`);
  }
  let again = $state(0);
  async function retry(playlist: number) {
    again = playlist;
    await api("retry_import", { playlist });
    again = 0;
  }
  function dismiss(r: Review) {
    hidden.push(r.id);
    const back = () => { hidden = hidden.filter((x) => x !== r.id); };
    later(`«${cut(r.entry.wanted.title)}» descartada`, "x", () => api("dismiss_review", { item: r.id }), back);
  }
  const look = (r: Review) => { search = { item: r.id, q: `${r.entry.wanted.artists[0] ?? ""} ${r.entry.wanted.title}`.trim(), busy: false, found: [] }; find(); };
  async function find() {
    const s = search;
    if (!s?.q.trim()) return;
    s.busy = true;
    const r = await api<Results>("search", { query: s.q, kind: "songs" });
    [s.busy, s.found] = [false, r?.tracks.slice(0, 6) ?? []];
  }
</script>

{#snippet option(r: Review, t: Track, why: string)}
  <div class="cand" role="group">
    <button class="port" aria-label="Escuchar {t.title}" title="Escuchar" onclick={() => play([t], 0, { name: "Revisar" })}><Cover src={coverOf(t)} name={t.title} /></button>
    <button class="elige" onclick={() => accept(r, t)}><b class="corta" lang={lang(t.title)}>{t.title}</b><small class="corta">{commas(artists(t), time(t.duration_ms))}</small><small class="corta">{why || (t.album?.name ?? "")}</small></button>
    <Bi i="ok" t="Es esta" onclick={() => accept(r, t)} />
  </div>
{/snippet}

<Trouble />
<h2 style="font-size:30px;letter-spacing:-.03em;margin-top:4px">Traer mis listas</h2>
<div class="vias">
  <div class={["via", "soltar", { sobre: over > 0 }]} role="group" aria-label="Soltar un archivo" ondragenter={(e) => { e.preventDefault(); over++; }} ondragleave={() => over--} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); file(e.dataTransfer?.files[0]); }}>
    <h2>Un archivo</h2><p>{phone ? "Elige" : "Suelta aquí"} el CSV de tus listas de Spotify (lo sacan Exportify y TuneMyMusic), una lista M3U o un texto con una canción por línea. Cada lista llega con su nombre y su orden.</p>
    <input type="file" accept=".csv,.json,.m3u,.m3u8,.txt" hidden bind:this={pick} onchange={() => file(pick.files?.[0])} />
    <Btn i="carpeta" kind="pri" disabled={!!busy} onclick={() => pick.click()}>{busy === "file" ? "Leyéndolo…" : "Elegir archivo"}</Btn>
  </div>
  <div class="via">
    <h2>Un enlace</h2><p>Pega el enlace de una lista de Spotify, de YouTube o de YouTube Music. Tiene que ser pública. De Spotify llegan los nombres y cada canción se busca sola.</p>
    <div class="enlace"><Field i="enlace" label="https://open.spotify.com/playlist/…" bind:value={link} onenter={online} oninput={() => (wrong = "")} /><Btn disabled={!link.trim() || !!busy} onclick={online}>{busy === "link" ? "Trayéndola…" : "Traer"}</Btn></div>
    <p role="alert" class="malo">{wrong}</p>
  </div>
</div>
{#each runs as m (m.playlist)}
  <section class="marcha">
    <div class="tit"><h2 lang={lang(m.name)}>{listOf(m.playlist)?.name ?? m.name}</h2><span>{#if m.pending}<Btn kind="sutil" onclick={() => api("cancel_import", { playlist: m.playlist })}>Parar</Btn>{:else}<Btn i="otra" disabled={again === m.playlist} onclick={() => retry(m.playlist)}>{again === m.playlist ? "Buscando…" : "Buscar otra vez las que faltan"}</Btn>{/if}<Btn onclick={() => go("list", m.playlist, { title: m.name })}>Ver la lista</Btn></span></div>
    <p style="color:var(--suave)">{m.pending ? `Buscando las canciones. ${m.pending === 1 ? "Queda una" : `Quedan ${m.pending}`}; puedes seguir a lo tuyo.` : "Terminado. Falta lo que tienes que elegir tú."}</p>
    <div class="barraD"><i style="width:{(m.added / m.total) * 100}%"></i><i style="width:{(m.review / m.total) * 100}%;background:var(--aviso)"></i><i style="width:{(m.missing / m.total) * 100}%;background:var(--mal)"></i></div>
    <div class="cifras"><span><b>{m.added}</b> encontradas</span><span><b>{m.review}</b> por revisar</span><span><b>{m.missing}</b> sin rastro</span></div>
  </section>
{/each}
{#if left.length}
  <section class="sec" bind:this={doubts} style="scroll-margin-top:80px">
    <div class="tit"><h2>¿Cuál es?</h2><span style="color:var(--suave)">Ninguna coincide del todo. Elige tú.</span></div>
    {#each left.slice(0, limit) as r (r.id)}
      {const w = $derived(r.entry.wanted)}
      <div class="duda">
        <p><b lang={lang(w.title)}>{w.title}</b><span>{w.artists.join(", ")}{w.duration_ms ? `, ${time(w.duration_ms)}` : ""}. De «{r.playlist_name}»</span></p>
        <div class="cands">{#each r.candidates.slice(0, 4) as c}{@render option(r, c.track, c.reasons.join(", "))}{:else}<p style="color:var(--suave)">No ha aparecido nada parecido.</p>{/each}</div>
        {#if search?.item === r.id}
          <div class="enlace" style="margin:12px 0"><Field label="Buscar otra" bind:value={search.q} onenter={find} /><Btn disabled={search.busy} onclick={find}>{search.busy ? "Buscando…" : "Buscar"}</Btn></div>
          <div class="cands">{#each search.found as t}{@render option(r, t, "")}{/each}</div>
        {/if}
        <div style="display:flex">{#if search?.item !== r.id}<Btn i="lupa" kind="sutil" onclick={() => look(r)}>Buscarla yo</Btn>{/if}<Btn kind="sutil" onclick={() => dismiss(r)}>No es ninguna</Btn></div>
      </div>
    {/each}
    {#if left.length > limit}<Btn onclick={() => (limit += 20)}>Ver más ({left.length - limit})</Btn>{/if}
  </section>
{/if}
