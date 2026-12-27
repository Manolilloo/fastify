<script lang="ts">
  import { api, app, position, time } from "./lib.svelte";

  type Word = { text: string; start_ms: number; end_ms: number };
  type Piece = { text: string; latin: string; ruby: { base: string; reading: string | null }[]; corrected: boolean };
  type Line = { start_ms: number | null; text: string; words: Word[]; extra: string | null; reading: { pieces: Piece[]; latin: string } | null };
  type View = { song: number; source: string | null; sync: string; language: string | null; instrumental: boolean; lines: Line[]; offset_ms: number; chosen: boolean };
  type Option = { id: string; title: string; artist: string; duration_ms: number | null; trusted: boolean; lyrics: { sync: string } };

  let view = $state<View | null>(null);
  let delay = $state(0);
  let options = $state<Option[]>([]);
  /** Lo que se busca en «Otra letra». */
  let ask = $state<{ title: string; artist: string; busy: boolean } | null>(null);
  let edit = $state<string | null>(null);
  let now = $state(0);
  let box = $state<HTMLElement>();
  const song = $derived(app.player?.song?.id);
  const device = $derived(app.player?.device ?? null);
  const current = $derived(view ? view.lines.findLastIndex((l) => l.start_ms !== null && l.start_ms <= now) : -1);

  $effect(() => {
    app.lyrics;
    [view, options, edit, ask] = [null, [], null, null];
    const id = song;
    if (id) api<View>("lyrics", { song: id }).then((v) => id === song && (view = v ?? null));
  });
  $effect(() => {
    api<number>("device_delay", { device }).then((d) => (delay = d ?? 0));
  });
  // Se mira el reloj en cada fotograma solo mientras suena.
  $effect(() => {
    let id = 0;
    const tick = () => {
      now = position() - (view?.offset_ms ?? 0) - delay;
      if (app.player?.clock.rate) id = requestAnimationFrame(tick);
    };
    tick();
    return () => cancelAnimationFrame(id);
  });
  $effect(() => {
    box?.children[current]?.scrollIntoView({ block: "center" });
  });

  const change = async (cmd: string, args: Record<string, unknown> = {}) => {
    const v = await api<View>(cmd, { song, ...args });
    if (v) [view, options, edit, ask] = [v, [], null, null];
  };
  /** Sin nada escrito, lo que encuentra sola; escrito, justo eso. */
  async function search(typed: boolean) {
    const s = app.player?.song;
    if (!s) return;
    ask ??= { title: s.title, artist: s.artists[0]?.name ?? "", busy: false };
    ask.busy = true;
    const r = await api<Option[]>("lyrics_options", { song: s.id, title: typed ? ask.title : null, artist: typed ? ask.artist : null });
    if (s.id !== song || !ask) return;
    [options, ask.busy] = [r ?? [], false];
  }
  const offset = async (ms: number) => {
    if (view && (await api("lyrics_offset", { song, ms })) !== undefined) view.offset_ms = ms;
  };
  async function fix(p: Piece) {
    const reading = prompt(`Cómo se lee «${p.text}» (en kana si es japonés; vacío quita la corrección)`, "");
    if (reading !== null) change("fix_reading", { text: p.text, reading });
  }
</script>

{#if view}
  <p>
    Fuente: {view.source ?? "no hay letra"} · tiempos: {view.sync} · idioma: {view.language ?? "?"} {view.instrumental ? "· instrumental" : ""}
    {view.chosen ? "· elegida por ti" : ""}<br />
    Desfase de la canción: <button onclick={() => offset(view!.offset_ms - 100)}>−</button> {view.offset_ms} ms
    <button onclick={() => offset(view!.offset_ms + 100)}>+</button>
    · Retraso del dispositivo:
    <input type="number" step="10" value={delay} style="width: 70px" aria-label="Retraso del dispositivo"
      onchange={(e) => { delay = +e.currentTarget.value; api("set_device_delay", { device, ms: delay }); }} /> ms
    · <button onclick={() => search(false)}>Otra letra</button>
    <button onclick={async () => (edit = (await api<string>("lyrics_text", { song })) ?? "")}>Escribir a mano</button>
    <button onclick={() => change("reset_lyrics")}>Volver a la automática</button>
  </p>
  {#if ask}
    <form onsubmit={(e) => { e.preventDefault(); search(true); }}>
      <input bind:value={ask.title} size="30" aria-label="Título" placeholder="Título" />
      <input bind:value={ask.artist} size="24" aria-label="Artista" placeholder="Artista (vacío, cualquiera)" />
      <button disabled={ask.busy || !ask.title.trim()}>Buscar letra</button>
      <button type="button" onclick={() => ([ask, options] = [null, []])}>Cerrar</button>
      {ask.busy ? "Buscando…" : options.length ? `${options.length} encontradas` : "Ninguna"}
    </form>
  {/if}
  {#each options as o}
    <div><button onclick={() => change("choose_lyrics", { option: o })}>Usar</button>
      {o.title} — {o.artist} · {time(o.duration_ms)} · {o.lyrics.sync} {o.trusted ? "" : "· dudosa"}</div>
  {/each}
  {#if edit !== null}
    <textarea bind:value={edit} rows="16" style="width: 100%" aria-label="Letra"></textarea>
    <button onclick={() => change("write_lyrics", { text: edit })}>Guardar</button> <button onclick={() => (edit = null)}>Cancelar</button>
  {/if}
  <div bind:this={box}>
    {#each view.lines as l, i}
      <div class={["lyric", { now: i === current }]}>
        {#if l.start_ms !== null}<button onclick={() => api("seek", { ms: Math.max(0, l.start_ms! + view!.offset_ms) })}>{time(l.start_ms)}</button>{/if}
        {#if l.words.length && i === current}
          {#each l.words as w}<span class={{ past: now >= w.start_ms }}>{w.text}</span>{/each}
        {:else if l.reading}
          {#each l.reading.pieces as p}<span title="Corregir lectura" role="button" tabindex="-1" onclick={() => fix(p)} onkeydown={null}
              >{#each p.ruby as r}{#if r.reading}<ruby>{r.base}<rt>{r.reading}</rt></ruby>{:else}{r.base}{/if}{:else}{p.text}{/each}</span>{/each}
        {:else}{l.text}{/if}
        {#if l.reading}<div class="latin">{l.reading.latin}</div>{/if}
        {#if l.extra}<div class="extra">{l.extra}</div>{/if}
      </div>
    {/each}
  </div>
{:else}{song ? "Buscando la letra…" : "No suena nada"}{/if}
