<!-- Selector: la marca se desliza hasta la opción elegida. Con icono si se le da. -->
<script lang="ts" generics="K extends string">
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { tabs, value, label, onpick, off }: { tabs: [K, string, Icon?][]; value: K; label: string; onpick: (k: K) => void;
    /** Por qué una opción no se puede elegir ahora: sale al pasar el ratón. */
    off?: (k: K) => string } = $props();
  let box = $state<HTMLElement>()!, x = $state(0), w = $state(0), ready = $state(false);
  function look() {
    const b = box.querySelector<HTMLElement>("[aria-pressed=true]");
    if (b) [x, w] = [b.offsetLeft, b.offsetWidth]; else w = 0;
  }
  $effect(() => {
    value; tabs;
    look();
    const o = new ResizeObserver(look), f = requestAnimationFrame(() => (ready = true));
    for (const b of box.querySelectorAll("button")) o.observe(b);
    return () => { o.disconnect(); cancelAnimationFrame(f); };
  });
</script>

<div class="tabs" role="group" aria-label={label} bind:this={box}>
  <i aria-hidden="true" style="translate:{x}px;width:{w}px;{ready ? '' : 'transition:none'}"></i>
  {#each tabs as [k, t, icon] (k)}{const no = $derived(off?.(k))}
    <button aria-pressed={k === value} aria-disabled={!!no} aria-label={t} title={no || (icon ? t : undefined)} onclick={() => { if (!no) onpick(k); }}>{#if icon}<Ic n={icon} />{/if}<span>{t}</span></button>{/each}
</div>
