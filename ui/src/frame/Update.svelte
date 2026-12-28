<!-- Aviso de versión nueva: encima de la barra, a la derecha. La cuenta atrás es una cinta que se consume, como la de la canción. -->
<script lang="ts">
  import { calm, EASING } from "../lib/motion";
  import { flat, wave } from "../lib/shape.svelte";
  import { COUNT, counting, downloaded, restart, status, up } from "../lib/updates.svelte";
  const u = $derived(up.now), ready = $derived(u?.phase === "ready"), band = wave(2);
  const slide = (_: Element) => ({ duration: calm() ? 90 : 380, easing: EASING, css: (t: number) => `opacity:${t};translate:0 ${calm() ? 0 : (1 - t) * 1.5}rem` });
  const text = $derived(!u ? "" : !ready ? status() : counting() ? `Se reinicia en ${Math.ceil(up.left)} s, y tu música sigue donde estaba.` : "Se pondrá sola cuando cierres Fastify.");
  const part = $derived(ready ? up.left / COUNT : downloaded());
</script>

{#if up.open && u && !up.sheet}
  <section id="nueva" class="lam" role="status" transition:slide>
    <b class="num">{u.version}</b>
    <h3>{ready ? "Hay un Fastify nuevo" : u.phase === "manual" ? "Ha salido otra versión" : "Bajando la versión nueva"}</h3>
    <p>{text}</p>
    {#if u.phase !== "manual"}
      <div class="cinta" style:--aqui={part}>{#each ["falta", "luz"] as c (c)}<svg class={c} viewBox="0 0 100 2" preserveAspectRatio="none" aria-hidden="true"><path style:d="path('{calm() ? flat : band}')" /></svg>{/each}</div>
    {/if}
    <footer>
      <button class="b sutil" onclick={() => { up.open = false; if (ready) up.later = true; }}>{ready ? "Al cerrar Fastify" : "Ocultar"}</button>
      {#if ready}<button class="b pri" onclick={restart}>Reiniciar ahora</button>{/if}
    </footer>
  </section>
{/if}
