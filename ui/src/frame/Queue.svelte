<!-- Cola: un cajón que sale de la barra. -->
<script lang="ts">
  import { api, app, cut, many, now } from "../lib/api.svelte";
  import { clearQueue, dropFromQueue, enqueue, playedFrom } from "../lib/actions.svelte";
  import { menu } from "../lib/menu.svelte";
  import { ui } from "../lib/nav.svelte";
  import type { Home, Song } from "../lib/types";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Row from "../parts/Row.svelte";
  import Rows from "../parts/Rows.svelte";
  let el = $state<HTMLElement>()!, wheel = $state<HTMLElement>()!;
  const t = $derived(now()), at = $derived(app.queue.index ?? -1);
  const next = $derived(app.queue.items.slice(at + 1).map((i) => ({ key: i.uid, t: i.song })));
  /** Las que ha puesto uno y las que siguen solas, del mismo estilo. */
  const similar = $derived(app.queue.items.slice(at + 1).filter((i) => i.auto).length), mine = $derived(next.length - similar);
  const after = $derived([
    mine ? `${playedFrom.name ? `De «${cut(playedFrom.name)}»` : "Después"}: ${many(mine)}` : "",
    similar ? `${mine ? "y luego" : "Después,"} ${similar === 1 ? "una parecida" : `${similar} parecidas`}` : "",
  ].filter(Boolean).join(", "));
  /** Al cerrarla se queda llena hasta que ha salido del todo. */
  let late = $state(false);
  $effect(() => { if (ui.queue) { late = true; return; } const t = setTimeout(() => (late = false), 240); return () => clearTimeout(t); });
  const close = () => { ui.queue = false; document.getElementById("bCola")?.focus({ preventScroll: true }); };
  const more = async () => { const h = await api<Home>("home"); if (h) enqueue(h.suggestions.slice(0, 12).map((s) => s.track), false); };
</script>

<svelte:window
  onpointerdowncapture={(e) => { if (ui.queue && !(e.target as Element).closest("#cola,#barra,#opcine,#menu,#avisos,.cuadro")) ui.queue = false; }}
  onkeydowncapture={(e) => { if (e.key === "Escape" && ui.queue && !menu.now) { e.stopImmediatePropagation(); close(); } }} />

<aside id="cola" class="lam cajon" aria-label="Cola" bind:this={el} inert={!ui.queue}>
  <header><h2>Cola</h2>{#if next.length}<Btn kind="sutil" onclick={clearQueue}>Vaciar</Btn>{/if}<Bi i="x" t="Cerrar la cola" onclick={close} /></header>
  {#if ui.queue || late}
    <div class="ahora tabla">{#if t}<Row {t} onplay={() => api("toggle")} onopen={() => (ui.music = true)} />{/if}</div>
    {#if next.length}<div class="lin"><span class="corta">{after}</span></div>{/if}
    <div class="cu" bind:this={wheel}>
      {#if wheel && next.length}
        <Rows rows={next} scroller={wheel} mark={false} dropText="Quitar de la cola" onplay={(i) => api("jump", { uid: next[i].key })} onopen={(i) => api("jump", { uid: next[i].key })}
          move={(r, to) => api("move_in_queue", { uid: r.key, to: at + 1 + to })} drop={(r) => dropFromQueue(r.key as number, r.t as Song)} />
      {:else if !next.length}
        <p class="nadie">{t ? (app.queue.searching ? "Buscando música parecida para después…" : "No hay nada después de esta.") : "Aquí se ve lo que viene después. Pon una lista y se llena sola."}</p>
        {#if t && !app.queue.searching}<Btn i="play" onclick={more}>Seguir con sugerencias</Btn>{/if}
      {/if}
    </div>
  {/if}
</aside>
