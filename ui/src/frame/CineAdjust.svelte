<!-- Personalizar el modo cine, viéndolo a la vez. -->
<script lang="ts">
  import { lyric, words } from "../lib/lyrics.svelte";
  import { closeMenu } from "../lib/menu.svelte";
  import { phone } from "../lib/device";
  import { prefs } from "../lib/prefs.svelte";
  import { beating } from "../lib/pulse.svelte";
  import { sheet } from "../lib/sheets.svelte";
  import { stage } from "../lib/stage.svelte";
  import Bi from "../parts/Bi.svelte";
  import Slider from "../parts/Slider.svelte";
  import Switch from "../parts/Switch.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import { backNow } from "../lib/prefs.svelte";
  import LyricsShift from "./LyricsShift.svelte";
  const read = $derived(lyric.verses.some((v) => v.line.reading));
  const step = (d: number) => { prefs.size = Math.max(0.6, Math.min(1.7, Math.round((prefs.size + d) * 10) / 10)); };
  const pct = (v: number) => `${Math.round(v * 100)} %`;
</script>

<div class="ajcine">
  {#if !phone}{#if prefs.mood === "cristal"}<h3>Fondo</h3>
  <div><Tabs tabs={[["vivo", "En movimiento"], ["quieto", "Quieto"], ["solido", "Color"]]} value={prefs.back} label="Fondo" onpick={(k) => (prefs.back = k)} /></div>
  {/if}
  {#if backNow() !== "solido"}
    <div><span>Desenfoque</span><Slider label="Desenfoque" value={prefs.blur} text={pct(prefs.blur)} onset={(v) => (prefs.blur = v)} /></div>
    <div><span>Oscurecer</span><Slider label="Oscurecer" value={prefs.veil} text={pct(prefs.veil)} onset={(v) => (prefs.veil = v)} /></div>
  {/if}
  <div><span>Videoclip en la tarjeta, si lo hay</span><Switch on={prefs.clip} label="Videoclip en la tarjeta" onset={(v) => (prefs.clip = v)} /></div>
  <h3>Latido con la música</h3>
  <div><Tabs tabs={[["no", "No"], ["suave", "Suave"], ["normal", "Normal"], ["fuerte", "Fuerte"]]} value={prefs.beat} label="Latido con la música" onpick={(k) => (prefs.beat = k)} /></div>
  {#if beating()}<div><span>También la luz del fondo</span><Switch on={prefs.flash} label="También la luz del fondo" onset={(v) => (prefs.flash = v)} /></div>{/if}
  {#if prefs.mood !== "cartel"}<div><span>Ondas detrás de la portada</span><Switch on={prefs.waves} label="Ondas detrás de la portada" onset={(v) => (prefs.waves = v)} /></div>{/if}
  <div><span>Encoger la portada en pausa</span><Switch on={prefs.breathe} label="Encoger la portada en pausa" onset={(v) => (prefs.breathe = v)} /></div>{/if}
  {#if phone || stage.mode !== "nada"}
    <h3>Letra</h3>
    <div><span>Tamaño</span><span class="paso"><Bi i="menos" t="Letra más pequeña" onclick={() => step(-0.1)} /><b>{pct(prefs.size)}</b><Bi i="suma" t="Letra más grande" onclick={() => step(0.1)} /></span></div>
    {#if read}<div><Tabs tabs={[["no", "Original"], ["debajo", "Las dos"], ["sola", "Romanizada"]]} value={prefs.roman} label="Escritura" onpick={(k) => (prefs.roman = k)} /></div>{/if}
    {#if !phone}<div><Tabs tabs={[["normal", "Normal"], ["ancha", "Redonda"], ["serifa", "Con remates"]]} value={prefs.face} label="Tipo de letra" onpick={(k) => (prefs.face = k)} /></div>{/if}
    {#if stage.mode === "toda" && !phone}
      <div><span>Colocada</span><Tabs tabs={[["izquierda", "Izquierda"], ["centro", "Centro"]]} value={prefs.align} label="Colocación" onpick={(k) => (prefs.align = k)} /></div>
      <div><span>Desenfoque de los otros versos</span><Slider label="Desenfoque de los otros versos" value={prefs.haze} text={pct(prefs.haze)} onset={(v) => (prefs.haze = v)} /></div>
    {/if}
    {#if prefs.roman !== "sola" && lyric.verses.some((v) => v.segs.some((s) => s.ruby.length))}<div><span>Furigana sobre los kanji</span><Switch on={prefs.furigana} label="Furigana" onset={(v) => (prefs.furigana = v)} /></div>{/if}
    {#if words.view?.sync !== "none"}<LyricsShift />{/if}
    <button class="enl" onclick={() => { closeMenu(); sheet.open = "choose"; }}>No es esta letra</button>
  {/if}
</div>
