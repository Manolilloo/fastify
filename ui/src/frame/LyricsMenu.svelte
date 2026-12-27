<!-- Opciones de la letra: ajustarla, cambiarla por otra o escribirla. -->
<script lang="ts">
  import { change, words } from "../lib/lyrics.svelte";
  import { openMenu, type Ops } from "../lib/menu.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import { sheet } from "../lib/sheets.svelte";
  import Bi from "../parts/Bi.svelte";
  import LyricsShift from "./LyricsShift.svelte";
  const ops = (): Ops => {
    const v = words.view, has = !!v?.source, ja = v?.lines.some((l) => l.reading && !/[가-힣]/.test(l.text)), ko = v?.lines.some((l) => l.reading) && !ja;
    return [
      has && v!.sync !== "none" && { part: LyricsShift },
      ja && { t: "Furigana sobre los kanji", icon: "texto", on: prefs.furigana, f: () => (prefs.furigana = !prefs.furigana), keep: ops },
      (ja || ko) && { t: "Cómo suena, en nuestras letras", icon: "l2", on: prefs.latin, f: () => (prefs.latin = !prefs.latin), keep: ops },
      has && { sep: true },
      { t: has ? "Elegir otra letra" : "Buscar la letra", icon: "lupa", f: () => (sheet.open = "choose") },
      { t: has ? "Corregir el texto" : "Pegar la letra", icon: "edita", f: () => (sheet.open = "write") },
      v?.chosen && { t: "Volver a la automática", icon: "otra", f: () => change("reset_lyrics", {}, "Vuelve la letra automática") },
      ja && { p: "Clic derecho en una palabra para corregir su lectura" },
    ];
  };
</script>

<Bi i="texto" t="Opciones de la letra" id="bLetra" onclick={(e) => openMenu(ops(), e, { up: true })} />
