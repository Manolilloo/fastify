<!-- Portada, o las iniciales si no tiene o no carga. -->
<script lang="ts">
  let { src, name, lazy = true, fine = false }: { src: string | null; name: string; lazy?: boolean; /** Casi a pantalla completa: se cambia por la grande de verdad en cuanto llega. */ fine?: boolean } = $props();
  let bad = $state(""), best = $state<string | null>(null);
  $effect(() => {
    best = null;
    const more = fine && src?.replace("=w544-h544", "=w1080-h1080").replace(/^(https:\/\/i\.ytimg\.com\/vi\/[^/]+\/).*$/, "$1hq720.jpg");
    if (!more || more === src) return;
    const i = new Image();
    let on = true;
    i.src = more;
    // Si ese vídeo no tiene la grande, YouTube manda un cuadro gris diminuto.
    i.decode().then(() => { if (on && i.naturalWidth > 600) best = more; }, () => {});
    return () => { on = false; };
  });
  /** Si la imagen ha tardado en llegar, se funde; si ya estaba guardada, sale sin más. */
  const soft = (e: HTMLImageElement) => { if (e.complete) return; const t = performance.now(); e.addEventListener("load", () => { if (performance.now() - t > 90) e.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 240, easing: "ease-out" }); }, { once: true }); };
  const letters = $derived(name.replace(/\(.*/, "").trim().split(/\s+/).slice(0, 3)
    .map((w, i, a) => (a.length > 1 && i === a.length - 1 && /^\d+$/.test(w) ? w : [...w][0] ?? "")).join(""));
</script>

{#if src && bad !== src}
  <img src={best ?? src} alt="" draggable="false" decoding="async" loading={lazy ? "lazy" : "eager"} onerror={() => (bad = src)} {@attach soft} />
{:else}<span class="sinport" aria-hidden="true"><b>{letters}</b></span>{/if}
