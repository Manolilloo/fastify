<!-- Personalizar el modo cine, viéndolo a la vez. -->
<script lang="ts">
  import { lyric, words } from "../lib/lyrics.svelte";
  import { closeMenu } from "../lib/menu.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import { sheet } from "../lib/sheets.svelte";
  import { stage } from "../lib/stage.svelte";
  import Slider from "../parts/Slider.svelte";
  import Switch from "../parts/Switch.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import LyricsShift from "./LyricsShift.svelte";
  const pct = (v: number) => `${Math.round(v * 100)} %`;
</script>

<div class="ajcine">
  <h3>Fondo</h3>
  <div><Tabs tabs={[["vivo", "En movimiento"], ["quieto", "Quieto"], ["solido", "Color"]]} value={prefs.back} label="Fondo" onpick={(k) => (prefs.back = k)} /></div>
  {#if prefs.back !== "solido"}
    <div><span>Desenfoque</span><Slider label="Desenfoque" value={prefs.blur} text={pct(prefs.blur)} onset={(v) => (prefs.blur = v)} /></div>
    <div><span>Oscurecer</span><Slider label="Oscurecer" value={prefs.veil} text={pct(prefs.veil)} onset={(v) => (prefs.veil = v)} /></div>
  {/if}
  <div><span>Encoger la portada en pausa</span><Switch on={prefs.breathe} label="Encoger la portada en pausa" onset={(v) => (prefs.breathe = v)} /></div>
  {#if stage.mode !== "nada"}
    <h3>Letra</h3>
    <div><Tabs tabs={[["normal", "Normal"], ["ancha", "Redonda"], ["serifa", "Con remates"]]} value={prefs.face} label="Tipo de letra" onpick={(k) => (prefs.face = k)} /></div>
    {#if stage.mode === "toda"}
      <div><span>Colocada</span><Tabs tabs={[["izquierda", "Izquierda"], ["centro", "Centro"]]} value={prefs.align} label="Colocación" onpick={(k) => (prefs.align = k)} /></div>
      <div><span>Difuminar los versos lejanos</span><Switch on={prefs.soft} label="Difuminar los versos lejanos" onset={(v) => (prefs.soft = v)} /></div>
    {/if}
    {#if prefs.roman !== "sola" && lyric.verses.some((v) => v.segs.some((s) => s.ruby.length))}<div><span>Furigana sobre los kanji</span><Switch on={prefs.furigana} label="Furigana" onset={(v) => (prefs.furigana = v)} /></div>{/if}
    {#if words.view?.sync !== "none"}<LyricsShift />{/if}
    <button class="enl" onclick={() => { closeMenu(); sheet.open = "choose"; }}>No es esta letra</button>
  {/if}
</div>
