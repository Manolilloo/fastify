<!-- El texto de un verso, con su lectura encima y cómo suena debajo. -->
<script lang="ts">
  import { change, type Seg, type Verse } from "../lib/lyrics.svelte";
  import { openMenu } from "../lib/menu.svelte";
  let { v }: { v: Verse } = $props();
  function fix(e: MouseEvent, s: Seg) {
    if (!s.fix) return;
    e.preventDefault();
    e.stopPropagation();
    openMenu([{ p: `Cómo se lee ${s.text}` }, { field: "Lectura en kana", value: s.ruby.map((r) => r.reading ?? r.base).join(""), lang: "ja", icon: "edita", done: (reading) => change("fix_reading", { text: s.text, reading }, reading ? `Desde ahora ${s.text} se lee ${reading} en esta canción` : "Vuelve la lectura automática") }, { p: "Intro para guardar. Vacío, quita la corrección." }], e);
  }
</script>

{#each v.segs as s}<!-- svelte-ignore a11y_no_static_element_interactions --><span class="pal" lang={v.lang} data-a={s.a} data-b={s.b} oncontextmenu={(e) => fix(e, s)}><span class="tx">{#each s.ruby as r}{#if r.reading}<ruby>{r.base}<rt>{r.reading}</rt></ruby>{:else}{r.base}{/if}{:else}{s.text}{/each}</span>{#if s.fix}<span class="lat" lang="ja-Latn">{s.latin || "\u00a0"}</span>{/if}</span>{s.gap ? " " : ""}{/each}
{#if v.latin}<span class="lat" lang="ko-Latn">{v.latin}</span>{/if}
{#if v.line.extra}<span class="trad">{v.line.extra}</span>{/if}
