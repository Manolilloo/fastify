<!-- Ventana pequeña: cuadrada, con la letra encima de la portada, o fina. La ventana de verdad encoge y se queda siempre encima. -->
<script lang="ts">
  import { api, app, artists, coverOf, duration, now, playing } from "../lib/api.svelte";
  import { softly } from "../lib/soft.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import { follow, lyric, words } from "../lib/lyrics.svelte";
  import { onframe } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { setMini, win } from "../lib/window";
  import Bi from "../parts/Bi.svelte";
  import Cover from "../parts/Cover.svelte";
  import Ic from "../parts/Ic.svelte";
  import Verse from "./Verse.svelte";
  let el = $state<HTMLElement>()!;
  const t = $derived(now()), thin = $derived(ui.mini === "thin"), src = $derived(t ? coverOf(t, true) : null);
  const verse = $derived(lyric.timed ? lyric.verses[words.line] : undefined);
  $effect(() => { app.player?.clock; return onframe((p) => { follow(p); el.style.setProperty("--av", duration() ? (p / duration()).toFixed(4) : "0"); }); });
</script>

<div id="mini" class={{ fina: thin }} bind:this={el} role="group" aria-label="Ventana pequeña" ondblclick={() => setMini("")}
  onpointerdown={(e) => { if (!e.button && !(e.target as Element).closest("button")) win("drag"); }}>
  <div class="foto"><Cover {src} name={t?.title ?? "Nada"} lazy={false} /></div>
  {#if thin}<div class="raya"><canvas {@attach softly(() => src, () => Math.max(0.5, prefs.blur), () => prefs.hue)}></canvas></div>{/if}
  <div class="abajo">
    <div class="lt" lang={verse?.lang}>{#if verse?.line.text}<Verse v={verse} />{/if}</div>
    <div class="qn"><b class="corta">{t?.title ?? "Nada sonando"}</b><span class="corta">{t ? artists(t) : "Elige algo en la app"}</span></div>
  </div>
  <div class="tr">
    <Bi i="ant" t="Anterior" onclick={() => api("previous")} />
    <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} onclick={() => api("toggle")}><Ic n={playing() ? "pausa" : "play"} /></button>
    <Bi i="sig" t="Siguiente" disabled={!app.player?.has_next} onclick={() => api("next")} />
    <Bi i="alto" t="Hacerla cuadrada" class="cr" onclick={() => setMini("square")} /><Bi i="grande" t="Volver a la app" class="cr" onclick={() => setMini("")} />
  </div>
  <div class="ctl"><Bi i="alto" t="Hacerla fina" onclick={() => setMini("thin")} /><Bi i="grande" t="Volver a la app" onclick={() => setMini("")} /></div>
  <i class="av"></i>
</div>
