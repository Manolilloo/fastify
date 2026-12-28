<!-- Cola: un cajón que sale de la barra. -->
<script lang="ts">
  import { api, app, cut, many, now } from "../lib/api.svelte";
  import { clearQueue, dropFromQueue, enqueue, playedFrom } from "../lib/actions.svelte";
  import { hands, hostName, jam, leaveJam, nameOf, title, together } from "../lib/jam.svelte";
  import { menu } from "../lib/menu.svelte";
  import { ui } from "../lib/nav.svelte";
  import type { Home, Row as R, Song } from "../lib/types";
  import { phone } from "../lib/device";
  import { pull } from "../movil/movil";
  import { cycleRepeat, fixed, toggleShuffle } from "../lib/player";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Row from "../parts/Row.svelte";
  import Rows from "../parts/Rows.svelte";
  import Seal from "../parts/Seal.svelte";
  let el = $state<HTMLElement>()!, wheel = $state<HTMLElement>()!;
  const t = $derived(now()), at = $derived(app.queue.index ?? -1);
  const next = $derived(app.queue.items.slice(at + 1).map((i) => ({ key: i.uid, t: i.song })));
  /** Las que ha puesto uno y las que siguen solas, del mismo estilo. */
  const similar = $derived(together() ? 0 : app.queue.items.slice(at + 1).filter((i) => i.auto).length), mine = $derived(next.length - similar);
  /** Caben dos filas de cinco; si no, la última cuenta los que faltan. */
  const seen = $derived(jam.now.people.length > 10 ? 9 : 10);
  const alone = $derived(new Set<R["key"]>(app.queue.items.filter((i) => i.auto).map((i) => i.uid)));
  const after = $derived([
    mine ? `${playedFrom.name && !together() ? `De «${cut(playedFrom.name)}»` : "Después"}: ${many(mine)}` : "",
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
  <header {@attach phone && pull(close)}><h2 class="corta">{together() ? title() : "Cola"}</h2>{#if next.length && hands()}<Btn kind="sutil" onclick={clearQueue}>Vaciar</Btn>{/if}<Bi i="x" t="Cerrar la cola" onclick={close} /></header>
  {#if ui.queue || late}
    {#if together()}
      <div class="junta"><div class="sellos">{#each jam.now.people.slice(0, seen) as p (p.code)}<span class={{ fuera: !p.here }}><Seal code={p.code} t={p.here ? nameOf(p.code) : `${nameOf(p.code)}, volviendo`} /></span>{/each}{#if jam.now.people.length > seen}<span class="mas-g">+{jam.now.people.length - seen}</span>{/if}</div>
        <Btn disabled={jam.busy} onclick={leaveJam}>Salir de la jam</Btn></div>
      {#if jam.now.phase === "lost"}<p class="lin" role="status">Se ha cortado. Volviendo a entrar…</p>{:else if !hands()}<p class="lin">La música la lleva {hostName()}. Tú puedes añadir.</p>{/if}
    {/if}
    {#if phone && t}
      <div class="orden"><Btn i="azar" aria-pressed={!fixed() && !!app.player?.shuffle} disabled={fixed()} onclick={toggleShuffle}>Aleatorio</Btn>
        <Btn i="rep" aria-pressed={!fixed() && app.player?.repeat !== "off"} disabled={fixed()} onclick={cycleRepeat}>{app.player?.repeat === "one" ? "Esta" : app.player?.repeat === "all" ? "Todo" : "Repetir"}</Btn></div>
    {/if}
    <div class="ahora tabla">{#if t}<Row {t} onplay={() => api("toggle")} onopen={() => (ui.music = true)} />{/if}</div>
    {#if next.length}<div class="lin"><span class="corta">{after}</span></div>{/if}
    <div class="cu" bind:this={wheel}>
      {#if wheel && next.length}
        <Rows rows={next} scroller={wheel} mark={false} dropText="Quitar de la cola" onplay={(i) => api("jump", { uid: next[i].key })} onopen={(i) => api("jump", { uid: next[i].key })}
          move={hands() ? (r, to) => api("move_in_queue", { uid: r.key, to: at + 1 + to }) : undefined} drop={hands() ? (r) => dropFromQueue(r.key as number, r.t as Song) : undefined} state={together() ? who : undefined} />
      {:else if !next.length}
        <p class="nadie">{t ? (app.queue.searching ? "Buscando música parecida para después…" : "No hay nada después de esta.") : "Aquí se ve lo que viene después. Pon una lista y se llena sola."}</p>
        {#if t && !app.queue.searching}<Btn i="play" onclick={more}>Seguir con sugerencias</Btn>{/if}
      {/if}
    </div>
  {/if}
</aside>
<!-- En una jam, quién ha puesto cada una. -->
{#snippet who(r: R)}{const by = $derived(alone.has(r.key) ? "" : jam.now.by[r.key])}{#if by}<Seal code={by} t={by === jam.now.me ? "La has puesto tú" : `La ha puesto ${nameOf(by)}`} />{/if}{/snippet}
