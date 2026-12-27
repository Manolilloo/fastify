<!-- Cuadro para una tarea corta. Escape o pulsar fuera lo cierra. -->
<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { enter } from "../lib/motion";
  import Bi from "./Bi.svelte";
  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();
  const open = (d: HTMLDialogElement) => untrack(() => { d.showModal(); enter(d, { opacity: 0, transform: "translateY(14px) scale(.98)" }); });
</script>

<dialog class="lam cuadro" aria-label={title} {@attach open} onclose={onclose} onkeydown={(e) => e.stopPropagation()}
  onpointerdown={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="dentro">
    <header><h2>{title}</h2><Bi i="x" t="Cerrar" onclick={onclose} /></header>
    {@render children()}
  </div>
</dialog>
