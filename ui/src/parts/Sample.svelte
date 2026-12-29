<!-- Un estilo de letra con su nombre escrito así. Se mueve el elegido y el que se está mirando; los demás esperan a medio cantar. -->
<script lang="ts">
  import { calm } from "../lib/motion";
  import type { Look } from "../lib/looks";
  import { Ball, light, palsOf } from "../lib/sing";
  let { look, name, on, onpick }: { look: Look; name: string; on: boolean; onpick: () => void } = $props();
  let el = $state<HTMLElement>()!, near = $state(false);
  const parts = $derived(name.split("|"));
  const segs = $derived(parts.map((text, i) => { const a = parts.slice(0, i).join("").length; return { text, a, b: a + text.length }; }));
  $effect(() => {
    const pals = palsOf(el), n = name.length - parts.length + 1, step = 330, whole = parts.length * step, dot = el.querySelector<HTMLElement>(".bola");
    // Cada trozo dura lo mismo, sea largo o corto.
    const sung = (t: number) => { const i = Math.max(0, Math.min(segs.length - 1, Math.floor(t / step))), s = segs[i]; return t < 0 ? 0 : t >= whole ? n : s.a + ((s.b - s.a) * (t - i * step)) / step; };
    if (!(on || near) || calm()) { light(pals, look === "maquina" ? n - 1 : segs[Math.min(1, segs.length - 1)].a); return; }
    const em = parseFloat(getComputedStyle(el).fontSize);
    const ball = dot && new Ball(dot, pals, [...segs.map((_, i) => i * step), whole], em, 1), t0 = performance.now();
    let f = 0;
    const run = (now: number) => { const t = ((now - t0) % (whole + 1100)) - 250; light(pals, sung(t)); ball?.at(t); f = requestAnimationFrame(run); };
    f = requestAnimationFrame(run);
    return () => cancelAnimationFrame(f);
  });
</script>

<button class="prueba" data-estilo={look} aria-pressed={on} aria-label={parts.join("")} onclick={onpick} onpointerenter={() => (near = true)} onpointerleave={() => (near = false)} onfocus={() => (near = true)} onblur={() => (near = false)}>
  <span class="verso vivo" data-fill="word" bind:this={el}>{#each segs as s, i}<span class="pal" style="--i:{i}" data-a={s.a} data-b={s.b}><span class="tx" style="--n:{s.text.length}">{#if look === "ola"}{#each s.text as l, j}<span class="le" style="--l:{j}">{l}</span>{/each}{:else}{s.text}{/if}</span></span>{/each}{#if look === "pelota"}<i class="bola"></i>{/if}</span>
</button>
