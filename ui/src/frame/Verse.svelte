<!-- El texto de un verso: con su lectura encima y cómo suena debajo, o solo cómo suena. `--i` escalona su entrada. -->
<script lang="ts">
  import { change, latinOnly, type Seg, type Verse } from "../lib/lyrics.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { prefs } from "../lib/prefs.svelte";
  let { v }: { v: Verse } = $props();
  const alone = $derived(prefs.roman === "sola" ? latinOnly(v) : null);
  function fix(e: MouseEvent, s: Seg) {
    if (!s.fix) return;
    e.preventDefault();
    e.stopPropagation();
    openMenu([{ p: `Cómo se lee ${s.text}` }, { field: "Lectura en kana", value: s.ruby.map((r) => r.reading ?? r.base).join(""), lang: "ja", icon: "edita", done: (reading) => change("fix_reading", { text: s.text, reading }, reading ? `Desde ahora ${s.text} se lee ${reading} en esta canción` : "Vuelve la lectura automática") }, { p: "Intro para guardar. Vacío, quita la corrección." }], e);
  }
</script>

{#if alone}{#each alone as s, i}<span class="pal" style="--i:{i}" data-a={s.a} data-b={s.b}><span class="tx" style="--n:{s.latin.length}">{@render text(s.latin)}</span></span>{" "}{/each}
{:else}
  {#each v.segs as s, i}<!-- svelte-ignore a11y_no_static_element_interactions --><span class="pal" style="--i:{i}" lang={v.lang} data-a={s.a} data-b={s.b} oncontextmenu={(e) => fix(e, s)}><span class="tx" style="--n:{s.text.length}">{#each s.ruby as r}{#if r.reading}<ruby>{r.base}<rt>{r.reading}</rt></ruby>{:else}{r.base}{/if}{:else}{@render text(s.text)}{/each}</span>{#if s.fix}<span class="lat" lang="ja-Latn">{s.latin || "\u00a0"}</span>{/if}</span>{s.gap ? " " : ""}{/each}
  {#if v.latin}<span class="lat" lang="ko-Latn">{v.latin}</span>{/if}
{/if}
<!-- La ola mueve cada letra por su cuenta. Las que llevan su lectura encima van enteras. -->
{#snippet text(t: string)}{#if prefs.look === "ola"}{#each t as l, i}<span class="le" style="--l:{i}">{l}</span>{/each}{:else}{t}{/if}{/snippet}
{#if v.line.extra}<span class="trad">{v.line.extra}</span>{/if}
