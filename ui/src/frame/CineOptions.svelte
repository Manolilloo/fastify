<!-- Las opciones del modo cine: un menú pequeño encima de los mandos, que sale al acercar el ratón. -->
<script lang="ts">
  import { lyric, words } from "../lib/lyrics.svelte";
  import { menu, openMenu } from "../lib/menu.svelte";
  import { ui } from "../lib/nav.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import { stage } from "../lib/stage.svelte";
  import Bi from "../parts/Bi.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import CineAdjust from "./CineAdjust.svelte";
  let near = $state(false), timer = 0, el = $state<HTMLElement>()!, held = $state(false);
  const wait = (ms: number) => { clearTimeout(timer); timer = window.setTimeout(() => (near = false), ms); };
  // Al abrir se enseña un momento: así se sabe que está.
  $effect(() => { if (ui.music) { near = true; wait(2600); } else near = false; });
  function look(e: PointerEvent) {
    if (!ui.music || e.buttons) return;
    const bar = document.getElementById("barra")!.getBoundingClientRect().top, over = el.contains(e.target as Node);
    if (over || (e.clientY > bar - innerHeight * 0.2 && e.clientY < bar + 6)) { near = true; if (over) clearTimeout(timer); else wait(1800); } else if (near) wait(350);
  }
  const show = $derived(ui.music && (near || held || !!menu.now?.from?.closest("#opcine")));
  const read = $derived(lyric.verses.some((v) => v.line.reading));
  const none = $derived(lyric.verses.length ? "" : words.busy ? "Buscando la letra…" : words.view?.instrumental ? "Es instrumental: no tiene letra" : "Esta canción no tiene letra");
  const step = (d: number) => { prefs.size = Math.max(0.6, Math.min(1.7, Math.round((prefs.size + d) * 10) / 10)); };
</script>

<svelte:window onpointermove={look} />
<div id="opcine" class="lam" role="group" aria-label="Opciones del modo cine" data-ve={show || undefined} bind:this={el}
  onfocusin={(e) => (held = (e.target as Element).matches(":focus-visible"))} onfocusout={() => (held = false)}>
  <Tabs tabs={[["nada", "Portada", "l0"], ["una", "Un verso", "l1"], ["toda", "Letra", "l2"]]} value={stage.mode} label="Letra" onpick={(k) => (prefs.lyrics = k)} off={(k) => (k === "nada" ? "" : none || (k === "una" && !lyric.timed ? "Esta letra no tiene tiempos: solo se puede leer entera" : ""))} />
  {#if stage.mode !== "nada"}
    <s></s>
    {#if read}<Tabs tabs={[["no", "Original"], ["debajo", "Las dos"], ["sola", "Romanizada"]]} value={prefs.roman} label="Escritura" onpick={(k) => (prefs.roman = k)} /><s></s>{/if}
    <Bi i="menos" t="Letra más pequeña" onclick={() => step(-0.1)} /><Bi i="suma" t="Letra más grande" onclick={() => step(0.1)} />
  {/if}
  <s></s>
  <Bi i="orden" t="Personalizar" onclick={(e) => openMenu([{ part: CineAdjust }], e, { up: true })} />
</div>
