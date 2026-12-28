<!-- El avance de la canción: una cinta con su silueta, la parte oída en color y una aguja. Está en la barra y en los mandos del modo cine. -->
<script lang="ts">
  import { api, app, duration, time } from "../lib/api.svelte";
  import { lyric, lyricTime } from "../lib/lyrics.svelte";
  import { onframe } from "../lib/motion";
  import { prefs } from "../lib/prefs.svelte";
  import { ribbon } from "../lib/shape.svelte";
  import Slider from "./Slider.svelte";
  const p = $derived(app.player), all = $derived(duration());
  let el = $state<HTMLElement>()!, sec = $state(0), hold = $state<number | null>(null), tip = $state(0);
  // El avance se pinta en el estilo; el número, una vez por segundo.
  $effect(() => { p?.clock; hold; let last = -1e9; return onframe((ms) => {
    const at = hold ?? ms;
    if (hold == null && Math.abs(at - last) < 160) return;
    last = at;
    el.style.setProperty("--av", all ? Math.min(1, at / all).toFixed(4) : "0");
    const s = Math.floor(at / 1000);
    if (s !== sec) sec = s;
  }); });
  const look = $derived(hold ?? tip), part = $derived(all ? look / all : 0);
  /** Lo que se canta en ese momento: se busca un sitio de la canción por su letra. */
  const verse = $derived.by(() => {
    if (!lyric.timed) return "";
    const t = lyricTime(look), v = lyric.verses.findLast((x) => (x.start ?? 0) <= t);
    return !v ? "" : prefs.roman === "sola" && v.latin ? v.latin : v.line.text;
  });
  const rest = $derived(prefs.left ? `−${time(Math.max(0, all - sec * 1000))}` : time(all));
</script>

{#snippet band(c: string)}<svg class={c} viewBox="0 0 100 2" preserveAspectRatio="none" aria-hidden="true"><path style:d="path('{ribbon.path}')" /></svg>{/snippet}

<div class="avance" bind:this={el} style:--mira={part}>
  <span>{time(sec * 1000)}</span>
  <Slider class="canto" label="Posición en la canción" value={hold ?? sec * 1000} max={all || 1} step={0.02} text="{time(sec * 1000)} de {time(all)}"
    onset={(v) => (hold = v)} ondone={(v) => { api("seek", { ms: Math.round(v) }).then(() => (hold = null)); }} onhover={(v) => (tip = v)}>
    <div class="cinta">{@render band("falta")}{@render band("previa")}{@render band("luz")}</div>
    <i class="aguja"></i>
    <span class="cursor"><b>{time(look)}</b>{#if verse}<em class="corta">{verse}</em>{/if}</span>
  </Slider>
  <button title={prefs.left ? "Ver lo que dura" : "Ver lo que queda"} onclick={() => (prefs.left = !prefs.left)}>{rest}</button>
</div>
