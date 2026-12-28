<!-- Lista de canciones de cualquier largo: solo existen las filas que se ven.
     Se reordena arrastrando el asa o con Alt+↑ y Alt+↓; Supr quita. -->
<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { play, type Context, type From } from "../lib/actions.svelte";
  import { getView } from "../lib/nav.svelte";
  import { phone } from "../lib/device";
  import { onlost } from "../lib/motion";
  import { buzz } from "../movil/movil";
  import { prefs } from "../lib/prefs.svelte";
  import type { Row as R } from "../lib/types";
  import Row from "./Row.svelte";

  let { rows, from, onplay, onopen, move, drop, dropText = "Quitar de esta lista", num = false, mark = true, scroller, under, sub, state: st, action, ctx }: {
    rows: R[]; from?: From; onplay?: (i: number) => void; onopen?: (i: number) => void; move?: (row: R, to: number) => void; drop?: (row: R, at: number) => void; dropText?: string;
    num?: boolean; mark?: boolean; scroller?: HTMLElement; under?: HTMLElement; sub?: Snippet<[R]>; state?: Snippet<[R]>; action?: Snippet<[R]>; ctx?: (r: R) => Context;
  } = $props();
  /** Se cambia aquí al arrastrar; los datos nuevos lo vuelven a poner al día. */
  let list = $derived(rows);
  let box = $state<HTMLElement>()!;
  let high = $state(60), a = $state(0), b = $state(24), focus = $state(0);
  let lifted = $state<string | number | null>(null), lift = $state(0), moving = $state(false);
  /** Mientras se arrastra, la fila «held» se ve en el puesto «to». Los nodos no se cambian de sitio: el navegador soltaría el ratón. */
  let calm = 0;
  let held = $state(-1), to = $state(0), landing = 0;
  // Los mismos datos otra vez, o con más al final (llega música parecida), no sueltan la fila que se está arrastrando.
  let keys: R["key"][] = [];
  $effect.pre(() => {
    const now = rows.map((r) => r.key);
    untrack(() => {
      const same = now.length >= keys.length && keys.every((k, i) => k === now[i]), one = Math.abs(now.length - keys.length) === 1 && keys.length > 0;
      keys = now;
      if (same) return;
      [held, lifted] = [-1, null];
      clearTimeout(landing);
      // Si entra o sale una, las demás se corren a su sitio.
      if (one) { moving = true; settle(); }
    });
  });
  const seat = (k: number) => (held < 0 ? k : k === held ? to : k > held && k <= to ? k - 1 : k < held && k >= to ? k + 1 : k);
  const shown = $derived.by(() => {
    const l = Array.from({ length: Math.max(0, Math.min(b, list.length) - a) }, (_, k) => a + k);
    return held >= 0 && held < list.length && (held < a || held >= b) ? [...l, held] : l;
  });
  const wheel = () => scroller ?? getView();

  function look() {
    if (!box) return;
    const q = box.getBoundingClientRect(), r = wheel().getBoundingClientRect();
    a = Math.max(0, Math.floor((r.top - q.top) / high) - 5);
    b = Math.max(a + 1, Math.ceil((r.bottom - q.top) / high) + 5);
    // Bajo la barra fija las filas se desvanecen: así no hace falta taparlas con nada.
    // En el móvil la barra se va con la página, y desvanecerlas una a una costaría fotogramas.
    if (!under || phone) return;
    const edge = under.getBoundingClientRect().bottom;
    const dim = (e: HTMLElement, top: number) => { const t = (top - edge) / (high * 0.6) + 1; e.style.filter = t < 1 ? `opacity(${Math.max(0, t).toFixed(2)})` : ""; };
    for (const f of box.children as HTMLCollectionOf<HTMLElement>) if (f.dataset.lift === undefined) dim(f, q.top + seat(+f.dataset.i!) * high);
    for (let e = box.previousElementSibling as HTMLElement | null; e && e !== under; e = e.previousElementSibling as HTMLElement | null) dim(e, e.getBoundingClientRect().top);
  }
  $effect(() => {
    prefs.density;
    high = parseFloat(getComputedStyle(box).getPropertyValue("--fila")) || 60;
    const w = wheel();
    let ask = 0;
    const soon = () => { ask ||= requestAnimationFrame(() => { ask = 0; look(); }); };
    w.addEventListener("scroll", soon, { passive: true });
    const o = new ResizeObserver(soon);
    o.observe(w);
    o.observe(document.getElementById("vista")!.firstElementChild ?? w);
    look();
    return () => { w.removeEventListener("scroll", soon); o.disconnect(); cancelAnimationFrame(ask); };
  });
  $effect(() => { list; a; b; under; look(); });

  const start = (i: number) => (onplay ? onplay(i) : play(list.map((r) => r.t), i, from));
  const shift = (x: number, y: number) => { const l = [...list], [r] = l.splice(x, 1); l.splice(y, 0, r); list = l; };
  const settle = () => { clearTimeout(calm); calm = window.setTimeout(() => (moving = false), 260); };

  async function key(e: KeyboardEvent, i: number) {
    if (e.key === "Enter" && e.target === e.currentTarget) { e.preventDefault(); return start(i); }
    if (e.key === "Delete" && drop) { e.preventDefault(); return drop(list[i], i); }
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    e.stopPropagation();
    const j = Math.max(0, Math.min(list.length - 1, i + d));
    if (e.altKey && move) {
      if (i === j) return;
      moving = true;
      shift(i, j);
      move(list[j], j);
      settle();
    }
    focus = j;
    const r = wheel().getBoundingClientRect(), y = box.getBoundingClientRect().top + j * high;
    if (y + high > r.bottom - 130) wheel().scrollTop += y + high - r.bottom + 130;
    if (y < r.top + 130) wheel().scrollTop -= r.top + 130 - y;
    look();
    await tick();
    box.querySelector<HTMLElement>(`[data-i="${j}"]`)?.focus({ preventScroll: true });
  }
  function grab(e: PointerEvent, i: number) {
    const grip = (e.target as Element).closest<HTMLElement>(".asa");
    if (!grip || e.button || !move || held >= 0) return;
    e.preventDefault();
    e.stopPropagation();
    const w = wheel(), s0 = w.scrollTop, y0 = e.clientY;
    let y = y0, edge = 0;
    [held, to] = [i, i];
    lifted = list[i].key;
    lift = i * high;
    moving = true;
    grip.setPointerCapture(e.pointerId);
    if (phone) buzz();
    const follow = () => {
      if (lifted === null) return;
      lift = Math.max(-high * 0.3, Math.min((list.length - 0.7) * high, i * high + y - y0 + w.scrollTop - s0));
      to = Math.max(0, Math.min(list.length - 1, Math.round(lift / high)));
    };
    const push = () => {
      const r = w.getBoundingClientRect(), d = y < r.top + 110 ? y - r.top - 110 : y > r.bottom - 130 ? y - r.bottom + 130 : 0;
      edge = d ? requestAnimationFrame(push) : 0;
      if (d) { w.scrollTop += Math.max(-16, Math.min(16, d * 0.18)); follow(); }
    };
    const go = (e: PointerEvent) => { y = e.clientY; follow(); edge ||= requestAnimationFrame(push); };
    const end = () => {
      cancelAnimationFrame(edge);
      grip.removeEventListener("pointermove", go);
      if (lifted === null) return;
      lifted = null;
      settle();
      // Se posa en su puesto y entonces cambia de verdad.
      const row = list[i], j = to;
      landing = window.setTimeout(() => { held = -1; if (i !== j) { shift(i, j); move(row, j); } }, 240);
    };
    grip.addEventListener("pointermove", go);
    onlost(grip, end);
  }
</script>

<div class={["tabla", "virt", { mueve: moving }]} bind:this={box} style:height="{list.length * high}px">
  {#each shown as i, k (list[i].key)}
    {const r = $derived(list[i])}
    {const c = $derived(ctx?.(r))}
    <Row t={r.t} data-i={i} tabindex={i === Math.min(focus, list.length - 1) || (k === 5 && (focus < a || focus >= b)) ? 0 : -1} num={num ? i + 1 : 0} grip={!!move} {mark}
      style="transform:{r.key === lifted ? `translateY(${lift}px) scale(1.012)` : `translateY(${seat(i) * high}px)`}" data-lift={r.key === lifted || undefined}
      onplay={() => start(i)} onopen={onopen && (() => onopen(i))} ctx={{ ...c, drop: drop && { t: dropText, f: () => drop(r, i) } }}
      onkeydown={(e: KeyboardEvent) => key(e, i)} onpointerdown={(e: PointerEvent) => grab(e, i)} onfocusin={() => (focus = i)}
      sub={sub && subOf} state={st && stateOf} action={action && actionOf}>
    </Row>
    {#snippet subOf()}{@render sub!(r)}{/snippet}
    {#snippet stateOf()}{@render st!(r)}{/snippet}
    {#snippet actionOf()}{@render action!(r)}{/snippet}
  {/each}
</div>
