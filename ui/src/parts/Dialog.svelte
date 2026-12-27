<!-- Cuadro para una tarea corta. Escape o pulsar fuera lo cierra. -->
<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { calm, enter } from "../lib/motion";
  import Bi from "./Bi.svelte";
  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();
  const open = (d: HTMLDialogElement) => untrack(() => { d.showModal(); enter(d, { opacity: 0, transform: "translateY(14px) scale(.98)" }); });
  /** Se va por donde vino. Mientras, ya no se puede pulsar. */
  const leave = (d: HTMLElement) => { d.style.pointerEvents = "none"; return { duration: calm() ? 80 : 170, css: (k: number, u: number) => `opacity:${k};--tela:${k};transform:${calm() ? "none" : `translateY(${u * 10}px) scale(${1 - u * 0.02})`}` }; };
</script>

<dialog class="lam cuadro" aria-label={title} {@attach open} out:leave|global onclose={onclose} oncancel={(e) => { e.preventDefault(); onclose(); }} onkeydown={(e) => e.stopPropagation()}
  onpointerdown={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="dentro">
    <header><h2>{title}</h2><Bi i="x" t="Cerrar" onclick={onclose} /></header>
    {@render children()}
  </div>
</dialog>
