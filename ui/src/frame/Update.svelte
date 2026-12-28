<!-- La pregunta de la versión nueva: ya está descargada, ¿se reinicia ahora? A su lado, la funda de la versión con su disco. Si se deja para luego, se pone sola al cerrar. -->
<script lang="ts">
  import { calm, EASING } from "../lib/motion";
  import { flat, wave } from "../lib/shape.svelte";
  import { downloaded, restart, status, up } from "../lib/updates.svelte";
  const u = $derived(up.now), ready = $derived(u?.phase === "ready"), band = wave(2);
  let box = $state<HTMLElement>();
  const title = $derived(ready ? "¿Reiniciar ahora?" : u?.phase === "manual" ? "Ha salido otra versión" : "Bajando la versión nueva");
  const text = $derived(ready ? `La ${u!.version} ya está descargada. Tarda unos segundos y tu música sigue donde estaba.` : status());
  const later = () => { up.open = false; if (ready) up.later = true; };
  const veil = (_: Element) => ({ duration: calm() ? 90 : 220, css: (t: number) => `opacity:${t}` });
  const rise = (_: Element) => ({ duration: calm() ? 90 : 420, easing: EASING, css: (t: number, u: number) => (calm() ? "" : `transform:translateY(${u * 1.75}rem) scale(${1 - u * 0.05})`) });
  // Sin foco en «Reiniciar»: quien iba a pausar con el espacio no reinicia sin querer.
  $effect(() => { if (box) { const was = document.activeElement as HTMLElement | null; box.focus({ preventScroll: true }); return () => { if (was?.isConnected) was.focus({ preventScroll: true }); }; } });
  function key(e: KeyboardEvent) {
    if (!box || e.key === " ") return;
    e.stopPropagation();
    if (e.key === "Escape") later();
    if (e.key !== "Tab") return;
    const all = [...box.querySelectorAll("button")], at = all.indexOf(document.activeElement as HTMLButtonElement);
    e.preventDefault();
    all[(at + (e.shiftKey ? -1 : 1) + all.length) % all.length].focus();
  }
</script>

<svelte:window onkeydowncapture={key} />
{#if up.open && u && !up.sheet}
  <div id="nueva" transition:veil>
    <button class="fuera" tabindex="-1" aria-label="Dejarlo para luego" onclick={later}></button>
    <div class="hoja-n" role="alertdialog" aria-modal="true" aria-labelledby="nueva-t" aria-describedby="nueva-p" tabindex="-1" bind:this={box} transition:rise>
      <div class="tapa abierta" aria-hidden="true">
        <i class="disco-v"></i>
        <div class="lomo"><span class="marca">Fastify</span><span class="num">{u.version}</span><svg viewBox="0 0 100 2" preserveAspectRatio="none"><path style:d="path('{calm() ? flat : band}')" /></svg></div>
      </div>
      <div class="pide">
        <h2 id="nueva-t">{title}</h2>
        <p id="nueva-p">{text}</p>
        {#if u.phase === "downloading"}<div class="cinta" style:--aqui={downloaded()}>{#each ["falta", "luz"] as c (c)}<svg class={c} viewBox="0 0 100 2" preserveAspectRatio="none" aria-hidden="true"><path style:d="path('{calm() ? flat : band}')" /></svg>{/each}</div>{/if}
        <footer>
          {#if ready}<button class="b pri" onclick={restart}>Reiniciar</button>{/if}
          <button class="b" onclick={later}>{ready ? "Luego" : "Cerrar"}</button>
        </footer>
        {#if ready}<small>Si lo dejas para luego, se pone sola al cerrar Fastify.</small>{/if}
      </div>
    </div>
  </div>
{/if}
