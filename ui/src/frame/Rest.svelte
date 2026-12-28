<!-- Donde nadie canta: tres puntos y una sola ola, que dura lo que dura la melodía. Sube el primero, luego el segundo y luego el tercero. -->
<script lang="ts">
  import { app } from "../lib/api.svelte";
  import { lyricTime, words } from "../lib/lyrics.svelte";
  import { calm } from "../lib/motion";
  let { start, end }: { start: number; end: number } = $props();
  let el = $state<HTMLElement>()!;
  /** Cada punto empieza cuando el anterior está arriba. */
  const wave = (i: number): Keyframe[] => {
    const at = i * 0.28, up = { opacity: 1, transform: calm() ? "none" : "translateY(-.38em) scale(1.3)" }, off = { opacity: 0.38, transform: "none" }, done = { opacity: 0.9, transform: "none" };
    return [{ ...off, offset: 0 }, { ...off, offset: at, easing: "ease-in-out" }, { ...up, offset: at + 0.21, easing: "ease-in-out" }, { ...done, offset: Math.min(1, at + 0.44) }, { ...done, offset: 1 }];
  };
  let dots: Animation[] = [];
  $effect(() => {
    const duration = Math.max(600, end - start);
    dots = [...el.children].map((d, i) => d.animate(wave(i), { duration, fill: "both" }));
    return () => { for (const a of dots) a.cancel(); };
  });
  // Con cada aviso del reproductor se vuelve a poner en hora: sigue a los saltos y se para con la pausa.
  $effect(() => {
    const run = !!app.player?.clock.rate, at = lyricTime() - start;
    end;
    for (const a of dots) { if (Math.abs((a.currentTime as number) - at) > 60) a.currentTime = at; if (run) { if (at < end - start) a.play(); } else a.pause(); }
  });
</script>

<span class="pausa" aria-hidden="true" bind:this={el}><i></i><i></i><i></i></span>
