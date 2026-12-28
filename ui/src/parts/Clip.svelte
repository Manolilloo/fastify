<!-- El videoclip de la canción, mudo, encima de su portada. Si no hay o falla, no se nota: sigue la portada. -->
<script lang="ts">
  import { app, call, now, position } from "../lib/api.svelte";
  import { watchFilm } from "../lib/film";
  import { prefs } from "../lib/prefs.svelte";
  import { stage } from "../lib/stage.svelte";
  type Found = { duration_ms: number | null; synced: boolean };
  let { song, on }: { song: number; on: boolean } = $props();
  let el = $state<HTMLVideoElement>(), found = $state.raw<Found | null>(null), seen = $state(false), hidden = $state(document.hidden);
  const want = $derived(on && prefs.clip && !prefs.saver && !hidden);
  // El reproductor avisa varias veces por segundo: solo cuenta que cambie la canción o que se pare.
  const id = $derived(song), run = $derived(!!app.player?.clock.rate);
  // Primero que suene la canción: el vídeo se pide un poco después, y al pasar deprisa no se pide.
  $effect(() => {
    if (!want || found) return;
    const asked = id, t = setTimeout(() => { call<Found | null>("clip", { song: asked }).then((f) => { if (asked === id) found = f; }, () => {}); }, 900);
    return () => clearTimeout(t);
  });
  /** Al quitarlo se suelta también lo descargado: quitar solo el elemento deja un buen trozo de memoria ocupado. */
  const free = (v: HTMLVideoElement) => () => { v.removeAttribute("src"); v.load(); };
  /** Sin ir a la vez que la canción, se repite un trozo de en medio: ni cartelas del principio ni créditos. */
  const LOOP = 40;
  const from = $derived((found?.duration_ms ?? 60000) / 4000);
  const mine = () => now()?.id === song;
  function place(force = false) {
    if (!el || !found || el.readyState < 1) return;
    if (found.synced) { if (mine() && (force || Math.abs(el.currentTime - position() / 1000) > 0.5)) el.currentTime = position() / 1000; }
    else if (force || el.currentTime > from + LOOP) el.currentTime = from;
  }
  // Con el vídeo ya a la vista, el fondo y los colores salen de él.
  $effect(() => { if (el && seen) return watchFilm(el, song, () => prefs.back !== "vivo" || prefs.motion === "sutil"); });
  $effect(() => {
    if (!el) return;
    // Con el dedo moviendo el modo cine, el vídeo espera: ese medio segundo es para que el gesto vaya suelto.
    if (run && mine() && !stage.moving) { if (found?.synced) place(); el.play().catch(() => {}); } else el.pause();
  });
</script>

<svelte:document onvisibilitychange={() => (hidden = document.hidden)} />
{#if want && found}
  <!-- svelte-ignore a11y_media_has_caption -->
  <video class={["clip", { ve: seen && !stage.moving }]} src="http://clip.localhost/{id}" crossorigin="anonymous" muted playsinline disablepictureinpicture preload="auto" aria-hidden="true" tabindex="-1" bind:this={el} {@attach free}
    onloadedmetadata={() => place(true)} onplaying={() => (seen = true)} ontimeupdate={() => place()} onerror={() => { found = null; seen = false; on = false; }}></video>
{/if}
