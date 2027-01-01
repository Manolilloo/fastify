<!-- Modo cine: la portada, en grande o en una tarjeta con su disco, y la letra en tres tamaños. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { cubicInOut } from "svelte/easing";
  import { fade } from "svelte/transition";
  import { app, artists, coverOf, lang, now } from "../lib/api.svelte";
  import { toAlbum, toArtist } from "../lib/actions.svelte";
  import { follow, langOf, lyric, lyricTime, seekVerse, sung, until, words } from "../lib/lyrics.svelte";
  import { calm, enter, ghost, onframe, paint } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { Ball, light, palsOf, starts, type Pal } from "../lib/sing";
  import { turn } from "../lib/player";
  import { beat, beating, force, throb, waving } from "../lib/pulse.svelte";
  import { tiltCine, tilts } from "../lib/tilt";
  import { turnDisc } from "../lib/deck.svelte";
  import type { Entry } from "../lib/looks";
  import { prefs } from "../lib/prefs.svelte";
  import { side } from "../lib/side.svelte";
  import { measure, setStage, stage } from "../lib/stage.svelte";
  import { badge } from "../lib/sound";
  import { grab, widen } from "../lib/window";
  import Btn from "../parts/Btn.svelte";
  import Clip from "../parts/Clip.svelte";
  import Cover from "../parts/Cover.svelte";
  import Arm from "../parts/Arm.svelte";
  import Disc from "../parts/Disc.svelte";
  import Poster from "../parts/Poster.svelte";
  import Turntable from "../parts/Turntable.svelte";
  import Wall from "../parts/Wall.svelte";
  import Waves from "../parts/Waves.svelte";
  import { phone } from "../lib/device";
  import PhoneCine from "../movil/Cine.svelte";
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
    lyric.edition;
    untrack(() => {
      if (!stage.seen || mode !== "toda") return;
      if (roll?.children.length) ghost(all, 220);
      if (lyric.verses.length) enter(all, { opacity: 0, transform: "translateY(1.25rem)" }, 520, 60);
    });
  });

  /** El verso que está puesto. Se busca por su número y no con «bind:this»: mientras uno sale y otro entra, esa referencia se perdía y el verso dejaba de encenderse. Si aún no ha llegado, nada: así el que se va no se apaga. */
  const spoken = (line: number) => [...said.children].findLast((e) => (e as HTMLElement).dataset.n === String(line)) as HTMLElement | undefined;
  /* qué línea toca y cuánto se ha cantado de ella */
  $effect(() => { app.player?.clock; words.view; words.delay; mode; prefs.roman; prefs.look; prefs.size; prefs.bounce; sized; live = null; return onframe((p) => {
    follow(p);
    if (!ui.music || !fill) return;
    const v = lyric.verses[words.line], at = mode === "una" ? spoken(words.line) : mode === "toda" ? (roll?.children[words.line] as HTMLElement) : null;
    if (!v || !at) return;
    // Las palabras se buscan una vez por verso, no en cada fotograma.
    if (live?.at !== at || !live.pals[0]?.el.isConnected) {
      live = { at, pals: palsOf(at), ball: null };
      // Cada palabra se mueve al paso de la canción: si la siguiente viene pegada, sube y baja más deprisa.
      const when = starts(live.pals, v.line.words);
      live.pals.forEach((p, i) => p.el.style.setProperty("--t", Math.max(0.35, Math.min(0.8, (when[i + 1] - when[i]) / 520)).toFixed(2)));
    }
    // La pelota la pone Svelte un instante después de cambiar de verso: se espera a que esté.
    if (!live.ball && prefs.look === "pelota" && !calm()) {
      const dot = at.querySelector<HTMLElement>(".bola");
      if (dot) live.ball = new Ball(dot, live.pals, starts(live.pals, v.line.words), parseFloat(getComputedStyle(at).fontSize), prefs.bounce);
    }
    const now = lyricTime(p);
    light(live.pals, sung(v, now + (live.ball ? 0 : AHEAD)), fill === "soft" ? 2 : 0);
    live.ball?.at(now);
  }); });
  // Lo que tarda en verse que una palabra se mueve: empieza antes para que el golpe caiga con la voz. La pelota ya cae a su hora.
  const AHEAD = 70;
  let live: { at: HTMLElement; pals: Pal[]; ball: Ball | null } | null = null;
  // Una línea sin tiempos dentro se enciende entera.
  const fill = $derived(lyric.fill);

  /* letra completa: rueda hasta el verso; con la rueda del ratón se mira libre un rato */
  let ys = $state.raw<number[]>([]), y = $state(0), free = $state(false), still = $state(true), sized = $state(0), timer = 0;
  $effect(() => {
    lyric.verses; mode; prefs.size; prefs.face; prefs.furigana; prefs.roman; prefs.align; prefs.scale; prefs.look; prefs.follow; sized;
    if (mode !== "toda" || !roll) return;
    const h = all.clientHeight;
    ys = ([...roll.children] as HTMLElement[]).map((v) => v.offsetTop + v.offsetHeight / 2 - h * (phone ? 0.46 : 0.5));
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
  /** En el móvil el sitio es el que es: un verso largo encoge lo justo para no pisar la portada ni el título. */
  const fit = (e: HTMLElement) => {
    if (!phone || !said) return;
    const room = said.clientHeight, size = parseFloat(getComputedStyle(e).fontSize);
    for (let k = 1; e.offsetHeight > room && k > 0.5; k -= 0.06) e.style.fontSize = `${(size * k).toFixed(1)}px`;
  };
  const release = () => { clearTimeout(timer); if (phone && roll) settleRoll(); free = false; };
  $effect(() => { document.fonts.ready.then(() => sized++); const o = new ResizeObserver(() => sized++); o.observe(all); o.observe(roll); return () => o.disconnect(); });
  function wheel(e: WheelEvent) {
    // Al agrandarla, el verso que suena se queda en el centro, aunque se estuviera mirando otro.
    if (e.ctrlKey) { e.preventDefault(); if (free && lyric.timed) release(); prefs.size = Math.max(0.6, Math.min(1.7, Math.round((prefs.size - Math.sign(e.deltaY) * 0.05) * 100) / 100)); return; }
    if (!ys.length) return;
    free = true;
    y = Math.max(ys[0] - 40, Math.min(ys[ys.length - 1] + 40, y + e.deltaY));
    clearTimeout(timer);
    if (lyric.timed) timer = window.setTimeout(release, 4500);
  }

  /* Con el dedo se mueve el rollo entero, que es una sola capa: mover cada verso por su cuenta iría a tirones. Al volver, los versos cuentan ya con lo rodado. */
  function finger(e: PointerEvent) {
    if (!phone || !ys.length) return;
    clearTimeout(timer);
    cancelAnimationFrame(glide);
    const y0 = e.clientY, d0 = rolled;
    let moved = false, vel = 0, at = e.timeStamp, was = y0;
    const go = (e: PointerEvent) => {
      if (!moved && Math.abs(e.clientY - y0) < 8) return;
      if (!moved) { moved = free = true; all.setPointerCapture(e.pointerId); }
      vel = vel * 0.5 + ((was - e.clientY) / Math.max(1, e.timeStamp - at)) * 0.5;
      [was, at] = [e.clientY, e.timeStamp];
      shove(d0 + y0 - e.clientY);
    };
    const end = () => {
      all.removeEventListener("pointermove", go);
      if (moved) {
        // El toque que acaba un arrastre no es para el verso de debajo.
        const no = (c: Event) => c.stopPropagation();
        addEventListener("click", no, { capture: true, once: true });
        setTimeout(() => removeEventListener("click", no, true));
        let t = performance.now();
        const run = (n: number) => { const dt = Math.min(32, n - t); t = n; vel *= 0.997 ** dt; if (shove(rolled + vel * dt) && Math.abs(vel) > 0.02) glide = requestAnimationFrame(run); };
        glide = requestAnimationFrame(run);
      }
      if (free && lyric.timed) timer = window.setTimeout(release, 4500);
    };
    all.addEventListener("pointermove", go);
    addEventListener("pointerup", end, { once: true });
    addEventListener("pointercancel", end, { once: true });
  }
  let rolled = 0, glide = 0;
  /** Falso si ya no hay más letra por ese lado. */
  function shove(d: number) {
    const to = Math.max(ys[0] - 40 - y, Math.min(ys[ys.length - 1] + 40 - y, d));
    rolled = to;
    roll.style.transform = `translate3d(0,${-to}px,0)`;
    return to === d;
  }
  /** El rollo vuelve a su sitio a la vez que los versos ruedan hasta el que toca. */
  function settleRoll() {
    cancelAnimationFrame(glide);
    if (!rolled) return;
    roll.animate([{ transform: `translate3d(0,${-rolled}px,0)` }, { transform: "none" }], { duration: calm() ? 0 : 620, easing: "cubic-bezier(.22,1,.3,1)" });
    roll.style.transform = "";
    rolled = 0;
  }

  /* el verso que sale se desvanece hacia arriba mientras entran las palabras del siguiente */
  const OUT: Record<Entry, (u: number) => string> = {
    palabra: (u) => `transform:translateY(${-u * 1.6}rem) scale(${1 - u * 0.04})`, sube: (u) => `transform:translateY(${-u * 3}rem) rotate(${-u * 1.5}deg)`, caida: (u) => `transform:translateY(${u * u * 5}rem) rotate(${u * 2}deg)`,
    zoom: (u) => `transform:scale(${1 + u * 0.35})`, giro: (u) => `transform-origin:50% 0;transform:perspective(40rem) rotateX(${u * 80}deg)`, cruce: (u) => `transform:translateX(${-u * 5}rem)`, niebla: (u) => `transform:scale(${1 + u * 0.05})`,
  };
  const leave = (_: Element) => ({ duration: calm() ? 90 : ["zoom", "giro", "cruce", "niebla"].includes(prefs.entry) ? 190 : 300, css: (k: number, u: number) => (calm() ? `opacity:${k}` : `opacity:${k * k};${phone ? "" : `filter:blur(${u * (prefs.entry === "niebla" ? 18 : 8)}px);`}${OUT[prefs.entry](u)}`) });
  const verse = $derived(lyric.timed ? lyric.verses[words.line] : undefined);
  const which = $derived(`${t?.id}:${verse ? words.line : "inicio"}`);

  $effect(() => { which; paint(); });
  const disc = $derived(mode === "nada" && prefs.art === "vinilo");
  /** El ambiente Muro: la pared va siempre, y con la tarjeta, además, el título en grande. */
  const wall = $derived(prefs.mood === "cartel"), poster = $derived(wall && !disc && (!phone || mode !== "toda"));
  /** Un disco se cambia: sale por un lado y entra el otro. Lo demás, al cambiar de canción, es una tarjeta que da media vuelta y por detrás está la siguiente. La cara de dentro (portada o vídeo) y la de fuera (texto) giran a la vez. */
  const flip = (_: Element, o: { out?: boolean }) => { const d = turn.dir * (o.out ? -1 : 1); return { duration: calm() ? 140 : phone ? 620 : disc ? 980 : 880, easing: cubicInOut, css: (k: number, u: number) => (calm() ? `opacity:${k}` : disc ? `transform:translateX(${(u * d * 165).toFixed(2)}%) rotate(${(u * d * 50).toFixed(1)}deg);opacity:${Math.min(1, k * 3).toFixed(2)}` : `transform:perspective(calc(var(--ancha)*3.4)) rotateY(${(u * d * 180).toFixed(2)}deg)`) }; };
  /** Con los bajos, la portada empuja. En la barra es muy pequeña y se mueve algo más. */
  const push = () => beat("transform", (k) => `scale(${(1 + k * (ui.music ? 0.05 : 0.07) * force()).toFixed(4)})`), halo = () => beat("opacity", (k) => (prefs.flash ? Math.min(1, 0.3 + k * 0.6 * force()) : 0.5).toFixed(3));
  // En el móvil solo late lo que se ve grande: con la letra entera, la portada es una miniatura y cada golpe rehacía la pantalla para nada.
  const beats = () => beating() && (!phone || (ui.music && !stage.moving && mode !== "toda")), face = () => beats() && (!phone || disc), lit = () => beating() && ui.music && (!phone || (!stage.moving && mode !== "toda"));
  $effect(() => { if (stage.seen && tilts()) return tiltCine(card, traveller); });
  $effect(() => { side.on; prefs.art; prefs.mood; untrack(() => { measure(); requestAnimationFrame(() => measure()); }); });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section id="musica" data-estilo={prefs.look} class={{ ve: stage.seen }} aria-label="Modo cine" inert={!phone && !ui.music} aria-hidden={(phone && !ui.music) || undefined}>
  {#if wall && stage.seen && t && !(phone && mode === "toda")}<Wall />{/if}
  {#if waving()}<Waves />{/if}
  <div class="hueco" bind:this={place}><i class="halo" aria-hidden="true" {@attach throb("opacity", halo, lit)}></i>
    {#if poster && t && !phone && stage.seen}{#key `${t.id} ${mode}`}<Poster {t} />{/key}{/if}
  </div>
  {#if t && !phone}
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
        <div class={["verso entra vivo", { aire: (verse?.line.text.length ?? 0) > 62 }]} data-fill={fill} lang={verse && langOf(verse)} data-n={n} out:leave {@attach fit}>
          {#if verse?.line.text}<Verse v={verse} />{@render ball()}{:else}<Rest start={verse?.start ?? 0} end={verse ? until(words.line) : (lyric.verses[0]?.start ?? 0)} />{/if}
        </div>
      {/key}
    {/if}
  </div>
  <div class={["letra", { libre: !lyric.timed }]} bind:this={all} onwheel={wheel} onpointerdown={finger} role="presentation">
    <div class={["rollo", { suelto: free, quieta: still || !stage.seen }]} style:--y={y.toFixed(1)} bind:this={roll}>
      {#if mode === "toda" && t}
        {#each lyric.verses as v, i}{const d = $derived(i - words.line)}
          <button class={["verso", { act: d === 0, vivo: d === 0, ido: d < 0, lejos: Math.abs(d) > (phone ? 7 : 14) }]} style="--k:{Math.max(0, Math.min(9, d + 1))};--b:{Math.min(4, Math.abs(d))};--d:{Math.max(-5, Math.min(5, d))}" data-fill={fill} lang={langOf(v)} onclick={() => { release(); seekVerse(v); }}>
            {#if v.line.text}<Verse {v} />{#if d === 0}{@render ball()}{/if}{:else}<Rest start={v.start ?? 0} end={until(i)} on={d === 0} />{/if}
          </button>
        {/each}
      {/if}
    </div>
  </div>
  {#if free && lyric.timed && mode === "toda"}<span id="alritmo" transition:fade={{ duration: 140 }}><Btn i="otra" onclick={release}>Volver al verso</Btn></span>{/if}
  {#if phone}<PhoneCine />{:else}
    <div class="tirar" role="presentation" onpointerdown={grab} ondblclick={widen}></div>
    <CineOptions />
  {/if}
</section>
{#snippet ball()}{#if fill && prefs.look === "pelota"}<i class="bola"></i>{/if}{/snippet}
<div id="viajera" aria-hidden="true" bind:this={traveller}>
  <div class="foto" {@attach throb("transform", push, beats)}>{#if t}{#key t.id}<div class="naipe" in:flip={{}} out:flip={{ out: true }}><Cover src={coverOf(t, true)} name={t.title} lazy={false} fine={phone || (poster && ui.music)} /><Clip song={t.id} on={(phone ? stage.seen : ui.music) && !disc} /></div>{/key}{/if}</div>
</div>
<div id="ficha" role="group" aria-label="Lo que suena" inert={!ui.music} bind:this={card}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="cuerpo" {@attach throb("transform", push, face)} onpointerdown={(e) => { if (disc && !(e.target as Element).closest(".bajo,.corazon,.mandovol")) turnDisc(e, e.currentTarget as HTMLElement); }}>
  {#if t}
    {#key t.id}
      <div class="naipe" in:flip={{}} out:flip={{ out: true }}>
        {#if disc}<div class="cara-n" transition:fade={{ duration: calm() ? 90 : 260 }}><Turntable src={coverOf(t, true)} name={t.title} who={artists(t)} /></div>
        {:else if !poster && mode !== "una" && !phone}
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
    {#if disc}<Arm />{:else if !phone}<span class="reflejo" aria-hidden="true"><i></i></span>{/if}
    {#if !phone}<CardControls {t} />{/if}
  {/if}
  </div>
</div>
