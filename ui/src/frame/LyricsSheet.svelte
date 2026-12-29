<!-- Cuadros para elegir otra letra y para escribirla. -->
<script lang="ts">
  import { api, app, time } from "../lib/api.svelte";
  import { change } from "../lib/lyrics.svelte";
  import { sheet } from "../lib/sheets.svelte";
  import type { LyricsOption } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Dialog from "../parts/Dialog.svelte";
  import Field from "../parts/Field.svelte";
  const t = $derived(app.player?.song);
  const close = () => { sheet.open = ""; };
  const SYNC = { none: "sin tiempos", line: "por líneas", phrase: "por frases", word: "palabra a palabra", syllable: "sílaba a sílaba" };
  let title = $state(""), artist = $state(""), busy = $state(false), found = $state.raw<LyricsOption[]>([]), text = $state(""), ready = $state(false);

  /** La misma letra subida varias veces sale una sola vez. */
  const once = (l: LyricsOption[]) => { const seen = new Set<string>(); return l.filter((o) => { const k = o.lyrics.sync + o.lyrics.lines.map((x) => x.text).join("").replace(/\s/g, ""); return !seen.has(k) && !!seen.add(k); }); };
  async function search(typed: boolean) {
    const id = t?.id;
    if (!id) return;
    busy = true;
    const r = await api<LyricsOption[]>("lyrics_options", { song: id, title: typed ? title : null, artist: typed ? artist : null });
    if (id === t?.id) [found, busy] = [once(r ?? []), false];
  }
  $effect(() => {
    if (!t) return close();
    if (sheet.open === "choose") { [title, artist, found] = [t.title, t.artists[0]?.name ?? "", []]; search(false); }
    if (sheet.open === "write") { ready = false; api<string>("lyrics_text", { song: t.id }).then((r) => ([text, ready] = [r ?? "", true])); }
  });
  const use = async (o: LyricsOption) => { if (await change("choose_lyrics", { option: o }, "Letra cambiada")) close(); };
  const write = async () => { if (await change("write_lyrics", { text }, "Letra guardada")) close(); };
</script>

{#if sheet.open === "choose"}
  <Dialog title="Elegir otra letra" onclose={close}>
    <form class="buscaletra" onsubmit={(e) => { e.preventDefault(); search(true); }}>
      <Field label="Título" bind:value={title} /><Field i="persona" label="Artista" bind:value={artist} /><Btn disabled={busy || !title.trim()}>Buscar</Btn>
    </form>
    <div class="opciones" aria-busy={busy}>
      {#each found as o (o.id)}
        <button class="opcion" onclick={() => use(o)}>
          <b class="corta">{o.title}</b><small>{o.artist}{o.duration_ms ? `, ${time(o.duration_ms)}` : ""}, {SYNC[o.lyrics.sync]}{o.id.startsWith("youtube:") ? ", de YouTube Music" : ""}{o.trusted ? "" : ". Puede no ser la misma"}</small>
          <span lang={undefined}>{o.lyrics.lines.map((l) => l.text).filter(Boolean).slice(0, 3).join(" / ")}</span>
        </button>
      {:else}<p>{busy ? "Buscando letras…" : "No aparece ninguna. Prueba con otro título o borra el artista."}</p>{/each}
    </div>
    <button class="enl" style="color:var(--suave);font-size:var(--t1);align-self:flex-start" onclick={() => (sheet.open = "write")}>Escribirla a mano</button>
  </Dialog>
{:else if sheet.open === "write"}
  <Dialog title="Escribir la letra" onclose={close}>
    <p>Pégala tal cual, una línea por verso. Si trae tiempos entre corchetes, se respetan.</p>
    <textarea bind:value={text} disabled={!ready} spellcheck="false" aria-label="Letra"></textarea>
    <div class="acc"><Btn kind="sutil" onclick={close}>Cancelar</Btn><Btn kind="pri" disabled={!ready || !text.trim()} onclick={write}>Guardar</Btn></div>
  </Dialog>
{/if}
