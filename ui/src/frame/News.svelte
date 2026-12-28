<!-- La portada de cada versión: hace de telón al reiniciar, rueda hasta el número nuevo y se aparta para enseñar los cambios como las pistas de un disco. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "../lib/api.svelte";
  import { calm, EASE, EASING } from "../lib/motion";
  import { flat, wave } from "../lib/shape.svelte";
  import { KINDS, VERSION, up, type Edition } from "../lib/updates.svelte";
  let { mode, from, editions }: { mode: "leave" | "arrive" | "read"; from: string; editions: Edition[] } = $props();
  // Al llegar, los cambios esperan a que la portada se aparte.
  // svelte-ignore state_referenced_locally
  let open = $state(mode === "read"), rolled = $state(mode !== "arrive"), swell = $state(mode === "read");
  let cover = $state<HTMLElement>()!, go = $state<HTMLButtonElement>()!;
  const seed = $derived(VERSION.split(".").reduce((a, n) => a * 7 + +n, 1));
  const digits = $derived.by(() => { const old = from.split("."); return VERSION.split(".").map((n, i) => ({ n, old: old[i] ?? n })); });
  const title = $derived(editions[0]?.title.split(" ") ?? []);
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const groups = $derived.by(() => { let n = 0; return KINDS.map(([k, t]) => ({ t, rows: editions.flatMap((e) => e.items).filter((x) => x.kind === k).map((x) => ({ ...x, n: ++n })) })).filter((g) => g.rows.length); });

  onMount(() => {
    if (mode !== "arrive") { requestAnimationFrame(() => (swell = true)); go?.focus({ preventScroll: true }); return; }
    (async () => {
      await Promise.all([document.fonts.ready, wait(700)]);
      // Que la app esté puesta detrás: así la animación no compite con el arranque.
      for (let i = 0; i < 40 && !app.ready; i++) await wait(100);
      rolled = swell = true;
      await wait(calm() ? 300 : 1350);
      const a = cover.getBoundingClientRect();
      open = true;
      await wait(0);
      const b = cover.getBoundingClientRect(), k = a.width / b.width;
      if (!calm()) cover.animate([{ transform: `translate(${a.left - b.left}px,${a.top - b.top}px) scale(${k})` }, { transform: "none" }], { duration: 850, easing: EASE });
      go?.focus({ preventScroll: true });
    })();
  });
  const leave = (_: Element) => ({ duration: calm() ? 120 : 520, easing: EASING, css: (t: number, u: number) => (calm() ? `opacity:${t}` : `translate:0 ${-u * 100}%`) });
  const raise = (_: Element) => ({ duration: mode === "leave" && !calm() ? 620 : 160, easing: EASING, css: (t: number, u: number) => (mode === "leave" && !calm() ? `translate:0 ${u * 100}%` : `opacity:${t}`) });
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape" && open) up.sheet = null;
    if (e.key === "Tab") { e.preventDefault(); go?.focus(); }
  }
</script>

<svelte:window onkeydowncapture={key} />
<div id="estreno" class={{ abierta: open, llega: mode === "arrive" }} role="dialog" aria-modal="true" aria-label="Novedades de Fastify {VERSION}" in:raise out:leave>
  <div class="cara-v">
    <div class="tapa" bind:this={cover}>
      <i class="disco-v" aria-hidden="true"></i>
      <div class="lomo" aria-label="Fastify {VERSION}">
        <span class="marca">Fastify</span>
        <span class="num" aria-hidden="true">{#each digits as d, i (i)}{#if i}<b>.</b>{/if}<span class={["rueda", { gira: d.old !== d.n && rolled }]} style:--i={i}>{#if d.old !== d.n}<i>{d.old}</i>{/if}<i>{d.n}</i></span>{/each}</span>
        <svg viewBox="0 0 100 2" preserveAspectRatio="none" aria-hidden="true"><path style:d="path('{swell ? wave(seed) : flat}')" /></svg>
      </div>
    </div>
    {#if open}
      <div class="dicho-v">
        <h2>{#each title as w, i (i)}<span style:--i={i}>{w}</span>{" "}{/each}</h2>
        <button class="b pri" bind:this={go} onclick={() => (up.sheet = null)}>{mode === "arrive" ? "A escuchar" : "Cerrar"}</button>
      </div>
    {:else}<p class="aviso-v">{mode === "leave" ? "Poniendo la versión nueva. Vuelve en un momento" : ""}</p>{/if}
  </div>
  {#if open}
    <div class="pistas">
      {#each groups as g (g.t)}
        <section><h3>{g.t}</h3><ol>{#each g.rows as r (r.n)}<li style:--i={r.n}><span>{r.n}</span><div><b>{r.title}</b><p>{r.text}</p></div></li>{/each}</ol></section>
      {/each}
    </div>
  {/if}
</div>
