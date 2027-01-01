<!-- Deslizador: progreso, volumen y ajustes. `value` va de `min` a `max`; `onset` lo recibe mientras se arrastra y `ondone` al soltar. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { buzz } from "../movil/movil";
  let { value, min = 0, max = 1, step = 0.05, label, text, class: c = "desl", up = false, onset, ondone, onhover, children }: {
    value: number; min?: number; max?: number; step?: number; label: string; text?: string; class?: string;
    /** De pie: el máximo, arriba. */
    up?: boolean;
    onset: (v: number) => void; ondone?: (v: number) => void; onhover?: (v: number) => void; children?: Snippet;
  } = $props();
  let held = $state(false), far = $state(0), notch = 0;
  const part = $derived(max > min ? Math.max(0, Math.min(1, (value - min) / (max - min))) : 0);
  const at = (e: PointerEvent) => { const q = (e.currentTarget as Element).getBoundingClientRect(); const k = up ? (q.bottom - e.clientY) / q.height : (e.clientX - q.left) / q.width; return min + Math.max(0, Math.min(1, k)) * (max - min); };
  /** Más allá de la punta cede un poco, como una goma: de -1 a 1. */
  const stretch = (e: PointerEvent) => { const q = (e.currentTarget as Element).getBoundingClientRect(), d = up ? 0 : e.clientX < q.left ? e.clientX - q.left : Math.max(0, e.clientX - q.right); return Math.sign(d) * (1 - 1 / (1 + Math.abs(d) / 60)); };
  /** En la mano se nota cada tramo, y las dos puntas. */
  function feel(v: number) {
    const n = Math.round(((v - min) / (max - min || 1)) * 24);
    if (n !== notch) buzz(n % 24 ? "tic" : "toma");
    notch = n;
  }
  let last = 0;
  const set = (v: number) => onset((last = v));
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
    if (!d || e.ctrlKey || e.altKey) return;
    e.preventDefault();
    e.stopPropagation();
    set(Math.max(min, Math.min(max, value + d * step * (max - min))));
    ondone?.(last);
  }
</script>

<div class={c} role="slider" tabindex="0" aria-orientation={up ? "vertical" : "horizontal"} aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(part * 100)} aria-valuetext={text}
  data-noarrastra data-agarra={held || undefined} style:--v={part} style:--tira={Math.abs(far).toFixed(3)} style:--hacia={Math.sign(far)}
  onpointerdown={(e) => { if (e.button) return; e.stopPropagation(); e.currentTarget.setPointerCapture(e.pointerId); held = true; const v = at(e); notch = Math.round(((v - min) / (max - min || 1)) * 24); buzz("toma"); set(v); }}
  onpointermove={(e) => { const v = at(e); if (held) { set(v); feel(v); far = stretch(e); } onhover?.(v); }}
  onlostpointercapture={(e) => { if (e.target !== e.currentTarget) return; if (held) ondone?.(last); held = false; far = 0; }} onkeydown={key}>
  {#if children}{@render children()}{:else}<i></i>{/if}
</div>
