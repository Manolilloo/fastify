<!-- Pantalla de música: la portada grande y la letra en tres tamaños. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { app, coverOf, lang, now } from "../lib/api.svelte";
  import { toArtist } from "../lib/actions.svelte";
  import { follow, lyric, lyricTime, seekVerse, sung, words } from "../lib/lyrics.svelte";
  import { calm, onframe, paint, Spring } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import { sheet } from "../lib/sheets.svelte";
  import { measure, setStage, stage } from "../lib/stage.svelte";
  import Btn from "../parts/Btn.svelte";
  import Cover from "../parts/Cover.svelte";
  import Verse from "./Verse.svelte";

  let { slot }: { slot: HTMLElement } = $props();
  const t = $derived(now());
  let place = $state<HTMLElement>()!, traveller = $state<HTMLElement>()!, one = $state<HTMLElement>(), all = $state<HTMLElement>()!, roll = $state<HTMLElement>()!;
  $effect(() => setStage(traveller, slot, place));
  $effect(() => { prefs.lyrics; untrack(() => requestAnimationFrame(() => measure())); });

  /* qué línea toca y cuánto se ha cantado de ella */
  $effect(() => { app.player?.clock; words.view; words.delay; return onframe((p) => {
    follow(p);
    if (!ui.music || prefs.saver || !words.view || words.view.sync === "none" || words.view.sync === "line") return;
    const v = lyric.verses[words.line], at = prefs.lyrics === "una" ? one : prefs.lyrics === "toda" ? (roll?.children[words.line] as HTMLElement) : null;
    if (!v || !at) return;
    const c = sung(v, lyricTime(p));
    for (const e of at.querySelectorAll<HTMLElement>(".pal")) {
      const a = +e.dataset.a!, f = Math.max(0, Math.min(1, (c - a) / (+e.dataset.b! - a))).toFixed(3);
      if (e.dataset.f === f) continue;
      e.dataset.f = f;
      (e.firstElementChild as HTMLElement).style.setProperty("--f", f);
      e.classList.toggle("canta", f > "0" && f < "1");
    }
  }); });
  // Una línea sin tiempos dentro se enciende entera.
  const flat = $derived(prefs.saver || words.view?.sync === "line" || words.view?.sync === "none");

  /* letra completa: rueda hasta el verso; con la rueda del ratón se mira libre un rato */
  const spring = new Spring(0, (v) => { if (roll) roll.style.transform = `translate3d(0,${-v}px,0)`; }, { resp: 0.7, eps: 0.2 });
  let ys: number[] = [], free = 0, sized = $state(0);
  $effect(() => {
    lyric.verses; prefs.lyrics; prefs.size; prefs.face; prefs.furigana; prefs.latin; sized;
    if (prefs.lyrics !== "toda" || !roll) return;
    const h = all.clientHeight;
    ys = ([...roll.children] as HTMLElement[]).map((v) => v.offsetTop + v.offsetHeight / 2 - h * 0.44);
    spring.to(lyric.timed ? (ys[Math.max(0, untrack(() => words.line))] ?? 0) : lyric.verses.length ? -h * 0.2 : 0, { now: true });
  });
  $effect(() => {
    const y = ys[Math.max(0, words.line)];
    if (prefs.lyrics === "toda" && lyric.timed && y != null && performance.now() > free) spring.to(y, { now: !ui.music });
  });
  $effect(() => { document.fonts.ready.then(() => sized++); const o = new ResizeObserver(() => sized++); o.observe(all); return () => o.disconnect(); });
  function wheel(e: WheelEvent) {
    if (!ys.length) return;
    free = performance.now() + 3500;
    spring.to(Math.max(-all.clientHeight * 0.3, Math.min(ys[ys.length - 1] + 200, spring.goal + e.deltaY)));
  }
  const why = $derived(words.busy ? "Buscando la letra…" : words.view?.instrumental ? "Instrumental" : words.view?.source ? "Esta letra no tiene tiempos. Ábrela entera para leerla." : "Sin letra todavía");
  const lack = $derived(!words.busy && !words.view?.instrumental && !words.view?.source);

  /* el verso que sale se desvanece hacia arriba mientras entra el siguiente */
  const come = (_: Element) => ({ duration: calm() ? 120 : 480, delay: calm() ? 0 : 60, css: (_: number, u: number) => (calm() ? `opacity:${1 - u}` : `opacity:${1 - u ** 3};filter:blur(${u ** 3 * 8}px);transform:translateY(${u ** 4 * 22}px)`) });
  const leave = (_: Element) => ({ duration: calm() ? 90 : 260, css: (k: number, u: number) => (calm() ? `opacity:${k}` : `opacity:${k};filter:blur(${u * 8}px);transform:translateY(${-u * 22}px)`) });
  const verse = $derived(lyric.timed ? lyric.verses[words.line] : undefined);
  const which = $derived(`${t?.id}:${verse ? words.line : lyric.timed ? "inicio" : "sin"}`);
  $effect(() => { which; paint(); });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section id="musica" class={{ ve: stage.seen }} aria-label="Pantalla de música" inert={!ui.music}>
  <div class="hueco" bind:this={place}></div>
  {#if t}
    <div class="titular">
      <h1 class={{ largo: t.title.length > 54 }} lang={lang(t.title)}>{t.title}</h1>
      <p class="de">{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</p>
    </div>
  {/if}
  <div class="dicho">
    {#if prefs.lyrics === "una" && t && stage.seen}
      {#key which}
        <div class="verso act" data-sync={flat ? "line" : "word"} lang={verse?.lang} bind:this={one} in:come out:leave>
          {#if verse?.line.text}<Verse v={verse} />
          {:else if verse}<span class="pausa" aria-hidden="true">♪</span>
          {:else}<div><h3 lang={lang(t.title)}>{t.title.length > 60 ? `${t.title.slice(0, 58)}…` : t.title}</h3><p class="aviso">{lyric.timed ? t.artists.map((a) => a.name).join(", ") : why}</p></div>{/if}
        </div>
      {/key}
    {/if}
  </div>
  <div class={["letra", { libre: !lyric.timed }]} bind:this={all} onwheel={wheel}>
    <div class="rollo" bind:this={roll}>
      {#if prefs.lyrics === "toda" && t}
        {#each lyric.verses as v, i}
          <button class={["verso", { act: i === words.line }]} data-sync={flat ? "line" : "word"} lang={v.lang} onclick={() => { free = 0; seekVerse(v); }}>
            {#if v.line.text}<Verse {v} />{:else}<span class="pausa" aria-hidden="true">♪</span>{/if}
          </button>
        {:else}
          <div class="aviso">{why}{#if lack}<br /><Btn i="lupa" onclick={() => (sheet.open = "choose")}>Buscarla</Btn> <Btn i="edita" onclick={() => (sheet.open = "write")}>Pegarla</Btn>{/if}</div>
        {/each}
      {/if}
    </div>
  </div>
</section>
<div id="viajera" aria-hidden="true" bind:this={traveller}>
  {#if t}{#key t.id}<div in:fade={{ duration: 300 }} out:fade={{ duration: 300 }}><Cover src={coverOf(t, true)} name={t.title} lazy={false} /></div>{/key}{/if}
</div>
