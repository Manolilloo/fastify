<script lang="ts">
  import { untrack } from "svelte";
  import { flip } from "svelte/animate";
  import { calm, enter } from "../lib/motion";
  import { drop, toasts, type Toast } from "../lib/toast.svelte";
  import Ic from "./Ic.svelte";

  /** Una función por aviso: si cambiara al irse otro, este volvería a entrar y a contar desde cero. */
  const lives = new Map<number, (el: HTMLElement) => () => void>();
  const live = (t: Toast) => { if (!lives.has(t.id)) lives.set(t.id, stay(t)); return lives.get(t.id)!; };
  /** Se va solo; con el ratón encima, espera. */
  const stay = (t: Toast) => (el: HTMLElement) => {
    untrack(() => enter(el, { opacity: 0, transform: "translateY(18px) scale(.96)" }, 320));
    let timer = 0;
    const count = () => { timer = window.setTimeout(() => drop(t.id), t.ms); }, stop = () => clearTimeout(timer);
    count();
    el.addEventListener("pointerenter", stop);
    el.addEventListener("pointerleave", count);
    return () => { stop(); lives.delete(t.id); };
  };
  const leave = (_: Element) => ({ duration: calm() ? 90 : 160, css: (t: number) => `opacity:${t};translate:0 ${calm() ? 0 : (1 - t) * 10}px` });
</script>

<div id="avisos" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class={["tost", "lam", { mal: t.bad }]} role="status" {@attach live(t)} out:leave animate:flip={{ duration: calm() ? 0 : 260 }}>
      <Ic n={t.icon} /><span>{t.text}</span>
      {#if t.action}<button class="b" onclick={() => drop(t.id, true)}>{t.action}</button>{/if}
    </div>
  {/each}
</div>
