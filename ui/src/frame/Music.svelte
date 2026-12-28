<!-- Modo cine: la portada, en grande o en una tarjeta con su disco, y la letra en tres tamaños. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { cubicInOut } from "svelte/easing";
  import { fade } from "svelte/transition";
  import { app, coverOf, lang, now } from "../lib/api.svelte";
  import { toAlbum, toArtist } from "../lib/actions.svelte";
  import { follow, langOf, lyric, lyricTime, seekVerse, sung, until, words } from "../lib/lyrics.svelte";
  import { calm, enter, ghost, onframe, paint } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { turn } from "../lib/player";
  import { prefs } from "../lib/prefs.svelte";
  import { side } from "../lib/side.svelte";
  import { measure, setStage, stage } from "../lib/stage.svelte";
  import { badge } from "../lib/sound";
  import { grab, widen } from "../lib/window";
  import Btn from "../parts/Btn.svelte";
  import Clip from "../parts/Clip.svelte";
  import Cover from "../parts/Cover.svelte";
  import Disc from "../parts/Disc.svelte";
  import CardControls from "./CardControls.svelte";
  import CineOptions from "./CineOptions.svelte";
  import Rest from "./Rest.svelte";
  import Verse from "./Verse.svelte";

  let { slot }: { slot: HTMLElement } = $props();
  const t = $derived(now()), mode = $derived(stage.mode);
  let place = $state<HTMLElement>()!, traveller = $state<HTMLElement>()!, said = $state<HTMLElement>()!, all = $state<HTMLElement>()!, roll = $state<HTMLElement>()!, head = $state<HTMLElement>(), card = $state<HTMLElement>()!;
  $effect(() => setStage(traveller, slot, place, card));
  // Al cambiar de tamaño la letra, la portada va a su sitio nuevo y lo demás entra detrás.
  /* La entrada empieza ya, sin esperar al fotograma siguiente: si no, se vería uno con la letra entera. */
  $effect(() => { mode; untrack(() => { if (stage.seen) for (const e of [head, all]) if (e?.offsetWidth) enter(e, { opacity: 0, transform: "translateY(26px)" }, 560, 90); measure(); requestAnimationFrame(() => measure()); }); });

  // La letra que se va se funde en una copia quieta y la que llega entra: al cambiar de canción nada parpadea.
  $effect.pre(() => {
    lyric.verses;
    untrack(() => {
      if (!stage.seen || mode !== "toda") return;
      if (roll?.children.length) ghost(all, 220);
      if (lyric.verses.length) enter(all, { opacity: 0, transform: "translateY(1.25rem)" }, 520, 60);
    });
  });

  /** El verso que está puesto. Se busca por su número y no con «bind:this»: mientras uno sale y otro entra, esa referencia se perdía y el verso dejaba de encenderse. Si aún no ha llegado, nada: así el que se va no se apaga. */
  const spoken = (line: number) => [...said.children].findLast((e) => (e as HTMLElement).dataset.n === String(line)) as HTMLElement | undefined;
  /* qué línea toca y cuánto se ha cantado de ella */
  $effect(() => { app.player?.clock; words.view; words.delay; mode; return onframe((p) => {
    follow(p);
    if (!ui.music || flat) return;
    const v = lyric.verses[words.line], at = mode === "una" ? spoken(words.line) : mode === "toda" ? (roll?.children[words.line] as HTMLElement) : null;
    if (!v || !at) return;
    const c = sung(v, lyricTime(p));
    for (const e of at.querySelectorAll<HTMLElement>(".pal")) {
      const a = +e.dataset.a!, f = Math.max(0, Math.min(1, (c - a) / (+e.dataset.b! - a))).toFixed(3);
      if (e.dataset.f === f) continue;
      e.dataset.f = f;
      (e.firstElementChild as HTMLElement).style.setProperty("--f", f);
      e.classList.toggle("canta", +f > 0 && +f < 1);
    }
  }); });
  // Una línea sin tiempos dentro se enciende entera.
  const flat = $derived(prefs.saver || !words.view || words.view.sync === "line" || words.view.sync === "none");

  /* letra completa: rueda hasta el verso; con la rueda del ratón se mira libre un rato */
  let ys = $state.raw<number[]>([]), y = $state(0), free = $state(false), still = $state(true), sized = $state(0), timer = 0;
  $effect(() => {
    lyric.verses; mode; prefs.size; prefs.face; prefs.furigana; prefs.roman; prefs.align; prefs.scale; sized;
    if (mode !== "toda" || !roll) return;
    const h = all.clientHeight;
    ys = ([...roll.children] as HTMLElement[]).map((v) => v.offsetTop + v.offsetHeight / 2 - h * 0.46);
    // Al medir de nuevo se coloca sin rodar.
    still = true;
    const f = requestAnimationFrame(() => requestAnimationFrame(() => (still = false)));
    return () => { cancelAnimationFrame(f); still = false; };
  });
  $effect(() => {
    if (free || mode !== "toda") return;
    y = lyric.timed ? (ys[Math.max(0, words.line)] ?? 0) : -all.clientHeight * 0.16;
  });
  $effect(() => { t?.id; release(); });
  const release = () => { clearTimeout(timer); free = false; };
  $effect(() => { document.fonts.ready.then(() => sized++); const o = new ResizeObserver(() => sized++); o.observe(all); return () => o.disconnect(); });
  function wheel(e: WheelEvent) {
    if (e.ctrlKey) { e.preventDefault(); prefs.size = Math.max(0.6, Math.min(1.7, Math.round((prefs.size - Math.sign(e.deltaY) * 0.05) * 100) / 100)); return; }
    if (!ys.length) return;
    free = true;
    y = Math.max(ys[0] - 40, Math.min(ys[ys.length - 1] + 40, y + e.deltaY));
    clearTimeout(timer);
    if (lyric.timed) timer = window.setTimeout(release, 4500);
  }

  /* el verso que sale se desvanece hacia arriba mientras entran las palabras del siguiente */
  const leave = (_: Element) => ({ duration: calm() ? 90 : 300, css: (k: number, u: number) => (calm() ? `opacity:${k}` : `opacity:${k * k};filter:blur(${u * 10}px);transform:translateY(${-u * 1.6}rem) scale(${1 - u * 0.04})`) });
  const verse = $derived(lyric.timed ? lyric.verses[words.line] : undefined);
  const which = $derived(`${t?.id}:${verse ? words.line : "inicio"}`);

  $effect(() => { which; paint(); });
  /** Al cambiar de canción la tarjeta da media vuelta y por detrás está la siguiente. La cara de dentro (portada o vídeo) y la de fuera (texto) giran a la vez. */
  const flip = (_: Element, o: { out?: boolean }) => { const d = turn.dir * (o.out ? -1 : 1); return { duration: calm() ? 140 : 880, easing: cubicInOut, css: (k: number, u: number) => (calm() ? `opacity:${k}` : `transform:perspective(calc(var(--ancha)*3.4)) rotateY(${(u * d * 180).toFixed(2)}deg)`) }; };
  const disc = $derived(mode === "nada" && prefs.art === "vinilo");
  $effect(() => { side.on; prefs.art; untrack(() => { measure(); requestAnimationFrame(() => measure()); }); });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section id="musica" class={{ ve: stage.seen }} aria-label="Modo cine" inert={!ui.music}>
  <div class="hueco" bind:this={place}></div>
  {#if t}
    {#key t.id}
      <div class="titular" bind:this={head} in:fade={{ duration: calm() ? 90 : 360, delay: 80 }} out:fade={{ duration: calm() ? 90 : 160 }}>
        <h1 class={{ largo: t.title.length > 54 }} lang={lang(t.title)}>{t.title}</h1>
        <p class="de">{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</p>
        {#if badge()}<span class="sello">{badge()}</span>{/if}
      </div>
    {/key}
  {/if}
  <div class="dicho" bind:this={said}>
    {#if mode === "una" && t && stage.seen}
      {#key which}{const n = untrack(() => words.line)}
        <div class={["verso entra", { aire: (verse?.line.text.length ?? 0) > 62 }]} data-sync={flat ? "line" : "word"} lang={verse && langOf(verse)} data-n={n} out:leave>
          {#if verse?.line.text}<Verse v={verse} />{:else}<Rest start={verse?.start ?? 0} end={verse ? until(words.line) : (lyric.verses[0]?.start ?? 0)} />{/if}
        </div>
      {/key}
    {/if}
  </div>
  <div class={["letra", { libre: !lyric.timed }]} bind:this={all} onwheel={wheel}>
    <div class={["rollo", { suelto: free, quieta: still || !stage.seen }]} style:--y={y.toFixed(1)} bind:this={roll}>
      {#if mode === "toda" && t}
        {#each lyric.verses as v, i}{const d = $derived(i - words.line)}
          <button class={["verso", { act: d === 0, ido: d < 0, lejos: Math.abs(d) > 14 }]} style="--k:{Math.max(0, Math.min(9, d + 1))};--b:{Math.min(4, Math.max(0, Math.abs(d) - 1))}" data-sync={flat ? "line" : "word"} lang={langOf(v)} onclick={() => { release(); seekVerse(v); }}>
            {#if v.line.text}<Verse {v} />{:else}<Rest start={v.start ?? 0} end={until(i)} />{/if}
          </button>
        {/each}
      {/if}
    </div>
  </div>
  {#if free && lyric.timed && mode === "toda"}<span id="alritmo" transition:fade={{ duration: 140 }}><Btn i="otra" onclick={release}>Volver al verso</Btn></span>{/if}
  <div class="tirar" role="presentation" onpointerdown={grab} ondblclick={widen}></div>
  <CineOptions />
</section>
<div id="viajera" aria-hidden="true" bind:this={traveller}>
  <div class="foto">{#if t}{#key t.id}<div class="naipe" in:flip={{}} out:flip={{ out: true }}><Cover src={coverOf(t, true)} name={t.title} lazy={false} /><Clip song={t.id} on={ui.music && !disc} /></div>{/key}{/if}</div>
</div>
<div id="ficha" role="group" aria-label="Lo que suena" inert={!ui.music} bind:this={card}>
  {#if t}
    {#key t.id}
      <div class="naipe" in:flip={{}} out:flip={{ out: true }}>
        {#if disc}<div class="cara-n" transition:fade={{ duration: calm() ? 90 : 260 }}><Disc src={coverOf(t, true)} name={t.title} full /></div>
        {:else if mode !== "una"}
          <div class="cara-n" transition:fade={{ duration: calm() ? 90 : 260 }}><i class="sombra-n"></i><div class="pie">
            <Disc src={coverOf(t)} name={t.title} />
            <div>
              <b class={{ largo: t.title.length > 34 }} lang={lang(t.title)}>{t.title}</b>
              {#if t.album && t.album.name !== t.title}<button class="enl corta" lang={lang(t.album.name)} onclick={() => toAlbum(t)}>{t.album.name}</button>{/if}
              <p class="corta">{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</p>
            </div>
          </div></div>
        {/if}
      </div>
    {/key}
    <CardControls {t} />
  {/if}
</div>
