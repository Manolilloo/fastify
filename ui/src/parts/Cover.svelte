<!-- Portada, o las iniciales si no tiene o no carga. -->
<script lang="ts">
  let { src, name, lazy = true }: { src: string | null; name: string; lazy?: boolean } = $props();
  let bad = $state("");
  const letters = $derived(name.replace(/\(.*/, "").trim().split(/\s+/).slice(0, 3)
    .map((w, i, a) => (a.length > 1 && i === a.length - 1 && /^\d+$/.test(w) ? w : [...w][0] ?? "")).join(""));
</script>

{#if src && bad !== src}
  <img {src} alt="" draggable="false" decoding="async" loading={lazy ? "lazy" : "eager"} onerror={() => (bad = src)} />
{:else}<span class="sinport" aria-hidden="true"><b>{letters}</b></span>{/if}
