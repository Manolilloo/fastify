<!-- Ecualizador: una curva de luz que se coge por un punto o se dibuja de un trazo. Apagado se queda plana y deja su sombra, para comparar. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { flip } from "svelte/animate";
  import { BANDS, TOP, current, db, eq, hz, lowered, presets, setBand, setOn, usePreset, type Preset } from "../lib/eq.svelte";
  import { deletePreset, renamePreset, savePreset } from "../lib/eqPresets";
  import { menu, openMenu, type Ops } from "../lib/menu.svelte";
  import { calm, EASING, onlost, Spring } from "../lib/motion";
  import { direct } from "../lib/sound";
  import { ui } from "../lib/nav.svelte";
  import { phone } from "../lib/device";
  import { pull } from "../movil/movil";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Switch from "../parts/Switch.svelte";

  let late = $state(false), w = $state(0), h = $state(0), held = $state<number | null>(null), over = $state<number | null>(null), focus = $state(0);
  let field = $state<HTMLElement>(), line = $state<SVGPathElement>(), glow = $state<SVGPathElement>(), fill = $state<SVGPathElement>(), ghost = $state<SVGPathElement>(), stem = $state<SVGPathElement>();
  const beads: HTMLElement[] = [];
  $effect(() => { if (ui.eq) { late = true; return; } const t = setTimeout(() => (late = false), 240); return () => clearTimeout(t); });

  /* medidas: la primera columna es el previo; las otras diez, las bandas */
  const GAP = 0.55, unit = $derived(w / (BANDS.length + 1 + GAP)), pad = $derived(Math.min(34, h * 0.13));
  const x = (i: number) => (i < 0 ? 0.5 : 1.5 + GAP + i) * unit;
  const y = (v: number) => pad + (1 - (v + TOP) / (2 * TOP)) * (h - 2 * pad);
  const value = (py: number) => (1 - (py - pad) / (h - 2 * pad)) * 2 * TOP - TOP;
  const column = (px: number) => (px < unit * (1 + GAP / 2) ? -1 : Math.max(0, Math.min(BANDS.length - 1, Math.floor(px / unit - 1 - GAP))));

  /** Curva suave que pasa por los puntos y nunca se inventa una subida entre dos. */
  function curve(v: number[], px: (i: number) => number, py: (v: number) => number, a: number, b: number) {
    const n = v.length, d = v.slice(1).map((q, i) => q - v[i]), m = v.map((_, i) => (i === 0 || i === n - 1 ? 0 : d[i - 1] * d[i] <= 0 ? 0 : (2 * d[i - 1] * d[i]) / (d[i - 1] + d[i])));
    let s = `M${a} ${py(v[0]).toFixed(1)}L${px(0).toFixed(1)} ${py(v[0]).toFixed(1)}`;
    for (let i = 0; i < n - 1; i++) {
      const k = (px(i + 1) - px(i)) / 3;
      s += `C${(px(i) + k).toFixed(1)} ${py(v[i] + m[i] / 3).toFixed(1)} ${(px(i + 1) - k).toFixed(1)} ${py(v[i + 1] - m[i + 1] / 3).toFixed(1)} ${px(i + 1).toFixed(1)} ${py(v[i + 1]).toFixed(1)}`;
    }
    return `${s}L${b} ${py(v[n - 1]).toFixed(1)}`;
  }

  /* lo que se ve va detrás de lo que hay puesto con un muelle: elegir un preajuste dobla la curva, no la cambia de golpe */
  let asked = false;
  const draw = () => { if (asked) return; asked = true; queueMicrotask(paint); };
  const at = [-1, ...BANDS.keys()].map((i) => new Spring(untrack(() => (i < 0 ? eq.preamp : eq.bands[i])), draw, { resp: 0.36, damp: 0.78, eps: 0.004 }));
  const power = new Spring(untrack(() => (eq.enabled ? 1 : 0)), draw, { resp: 0.4, eps: 0.002 });
  function paint() {
    asked = false;
    if (!line || !w || !h) return;
    const v = at.slice(1).map((s) => s.v), a = x(0) - unit * 0.36, b = x(BANDS.length - 1) + unit * 0.36, k = power.v, p = curve(v.map((q) => q * k), x, y, a, b);
    line.setAttribute("d", p);
    glow!.setAttribute("d", p);
    fill!.setAttribute("d", `${p}L${b} ${y(0)}L${a} ${y(0)}Z`);
    ghost!.setAttribute("d", curve(v, x, y, a, b));
    at.forEach((s, i) => { if (beads[i]) beads[i].style.transform = `translate(${x(i - 1).toFixed(1)}px,${y(s.v).toFixed(1)}px)`; });
    stem!.setAttribute("d", `M${x(-1)} ${y(0)}V${y(at[0].v * k).toFixed(1)}`);
  }
  $effect(() => { const all = [eq.preamp, ...eq.bands]; all.forEach((v, i) => { if (held !== i - 1) at[i].to(v); }); });
  $effect(() => { power.to(eq.enabled && !direct() ? 1 : 0); });
  $effect(() => { w; h; if (line) untrack(paint); });

  /* arrastrar: de un punto, solo ese; desde fuera, o si el punto se lleva hacia el lado, la curva sigue al ratón y se dibuja de un trazo */
  function down(e: PointerEvent) {
    if (e.button) return;
    e.preventDefault();
    const q = field!.getBoundingClientRect(), bead = (e.target as Element).closest<HTMLElement>("[data-banda]"), one = bead ? +bead.dataset.banda! : column(e.clientX - q.left);
    let single = !!bead || one < 0;
    const off = bead ? y(at[one + 1].v) - (e.clientY - q.top) : 0;
    let last = one, lastV = 0, moved = !bead;
    const from = e.clientY;
    field!.setPointerCapture(e.pointerId);
    beads[one + 1]?.focus({ preventScroll: true });
    const put = (i: number, v: number) => { const c = Math.max(-TOP, Math.min(TOP, v)); setBand(i, c); if (i === held) at[i + 1].to(Math.abs(c) < 0.45 ? 0 : c, { now: single }); };
    const go = (e: PointerEvent) => {
      const v = value(e.clientY - q.top + off);
      if (single && one >= 0 && Math.abs(e.clientX - q.left - x(one)) > unit * 1.2 && Math.abs(e.clientX - q.left - x(one)) > Math.abs(e.clientY - from)) [single, moved, lastV] = [false, true, get(one)];
      if (!moved && Math.abs(v - at[one + 1].v) < 0.25) return;
      moved = true;
      if (single) return put(one, v);
      const i = Math.max(0, column(e.clientX - q.left)), n = Math.abs(i - last);
      // Un trazo rápido salta columnas: las de en medio también se ponen.
      for (let s = 1; s < n; s++) { const j = last + Math.sign(i - last) * s; setBand(j, lastV + ((v - lastV) * s) / n); }
      held = focus = i;
      put(i, v);
      [last, lastV] = [i, v];
    };
    const end = () => {
      field?.removeEventListener("pointermove", go);
      const i = held;
      held = null;
      if (i !== null) { beads[i + 1]?.focus({ preventScroll: true }); at[i + 1].to(i < 0 ? eq.preamp : eq.bands[i]); }
    };
    held = focus = one;
    if (!bead) { lastV = value(e.clientY - q.top); put(one, lastV); }
    field!.addEventListener("pointermove", go);
    onlost(field!, end);
  }
  const zero = (e: MouseEvent) => { const b = (e.target as Element).closest<HTMLElement>("[data-banda]"); setBand(b ? +b.dataset.banda! : column(e.clientX - field!.getBoundingClientRect().left), 0); };
  const get = (i: number) => (i < 0 ? eq.preamp : eq.bands[i]);
  const wheel = (el: HTMLElement) => {
    const f = (e: WheelEvent) => { e.preventDefault(); const i = column(e.clientX - el.getBoundingClientRect().left); setBand(i, get(i) - Math.sign(e.deltaY) * 0.5); };
    el.addEventListener("wheel", f, { passive: false });
    return () => el.removeEventListener("wheel", f);
  };
  function key(e: KeyboardEvent, i: number) {
    if (e.ctrlKey || e.altKey) return;
    const go = { ArrowLeft: -1, ArrowRight: 1 }[e.key], by = { ArrowUp: 0.5, ArrowDown: -0.5, PageUp: 3, PageDown: -3 }[e.key];
    const to = { Home: TOP, End: -TOP, Delete: 0, Backspace: 0, "0": 0 }[e.key];
    if (go) { focus = Math.max(-1, Math.min(BANDS.length - 1, i + go)); beads[focus + 1].focus(); }
    else if (by) setBand(i, get(i) + by);
    else if (to != null) setBand(i, to);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  const now = $derived(current()), all = $derived(presets()), mine = $derived(all.filter((p) => p.custom)), low = $derived(lowered());
  const mini = (p: Preset) => curve(p.bands, (i) => 1 + i * 3.8, (v) => 9 - v * 1.15, 1, 35.2);
  const naming = (label: string, value: string, done: (v: string) => void): Ops => [{ field: label, value, icon: "edita", done: (v) => { if (v) done(v); } }];
  /** Guardar lo de ahora: con otro nombre o encima de uno propio. */
  const save = (e: Event) => openMenu([...naming("Nombre del preajuste", "", savePreset), ...(mine.length ? [{ sep: true } as const, { p: "O cambiar uno tuyo" }, ...mine.map((p) => ({ t: p.name, icon: "ok" as const, f: () => savePreset(p.name, p.id) }))] : [])], e);
  const more = (p: Preset, e: Event) => openMenu([{ t: "Cambiar el nombre", icon: "edita", inside: () => naming("Nombre", p.name, (v) => renamePreset(p.id, v)) }, { t: "Borrarlo", icon: "borra", bad: true, f: () => deletePreset(p) }], e);
  const flat = $derived(!eq.preamp && eq.bands.every((b) => !b));
  const close = () => { ui.eq = false; document.getElementById("bEq")?.focus({ preventScroll: true }); };
</script>

<svelte:window
  onpointerdowncapture={(e) => { if (ui.eq && !(e.target as Element).closest("#eq,#barra,#opcine,#menu,#avisos,.cuadro")) ui.eq = false; }}
  onkeydowncapture={(e) => { if (e.key === "Escape" && ui.eq && !menu.now) { e.stopImmediatePropagation(); close(); } }} />

<aside id="eq" class={["lam", "cajon", { apagado: !eq.enabled || direct() }]} aria-label="Ecualizador" inert={!ui.eq}>
  {#if ui.eq || late}
    <header {@attach phone && pull(close)}><h2>Ecualizador</h2><span class="estado">{direct() ? "Esta canción va sin tocar a tu equipo" : eq.enabled ? "Encendido" : "Apagado"}</span><Switch on={eq.enabled} label="Ecualizador" onset={setOn} /><Bi i="x" t="Cerrar el ecualizador" onclick={close} /></header>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="onda" data-noarrastra bind:this={field} bind:clientWidth={w} bind:clientHeight={h} {@attach wheel} onpointerdown={down} ondblclick={zero}
      onpointermove={(e) => { if (held === null) over = column(e.clientX - e.currentTarget.getBoundingClientRect().left); }} onpointerleave={() => (over = null)}>
      {#if w && h}
        <svg width={w} height={h} aria-hidden="true">
          <defs><linearGradient id="luzeq" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={y(TOP)} y2={y(-TOP)}><stop offset="0" stop-opacity="1" /><stop offset=".5" stop-opacity=".08" /><stop offset="1" stop-opacity=".85" /></linearGradient></defs>
          {#each [-1, ...BANDS.keys()] as i}<rect class={["carril", { ve: (held ?? over) === i }]} x={x(i) - unit * 0.36} y={y(TOP) - 12} width={unit * 0.72} height={y(-TOP) - y(TOP) + 24} rx={unit * 0.36} />{/each}
          <line class="cero" x1={unit * (1 + GAP)} x2={w} y1={y(0)} y2={y(0)} />
          <path class="previo" bind:this={stem} /><path class="relleno" bind:this={fill} /><path class="sombra" bind:this={ghost} /><path class="halo" bind:this={glow} /><path class="linea" bind:this={line} />
        </svg>
      {/if}
      {#each [-1, ...BANDS.keys()] as i (i)}
        {const v = $derived(i < 0 ? eq.preamp : eq.bands[i])}
        <div class={["punto", { ve: held === i, pre: i < 0 }]} data-banda={i} bind:this={beads[i + 1]} role="slider" tabindex={focus === i ? 0 : -1} aria-orientation="vertical"
          aria-label={i < 0 ? "Volumen previo" : `${BANDS[i] < 1000 ? BANDS[i] : BANDS[i] / 1000} ${BANDS[i] < 1000 ? "hercios" : "kilohercios"}`} aria-valuemin={-TOP} aria-valuemax={TOP} aria-valuenow={v} aria-valuetext="{db(v)} decibelios"
          onkeydown={(e) => key(e, i)} onfocus={() => (focus = i)}><span><b>{db(v)}</b></span></div>
      {/each}
    </div>
    <div class="ejes" aria-hidden="true">
      {#each [-1, ...BANDS.keys()] as i}<div class={{ ve: (held ?? over) === i }} style={i < 0 ? `margin-right:${GAP * unit}px` : ""} title={i < 0 ? "Sube o baja todo a la vez, antes de las bandas" : undefined}><b>{db(i < 0 ? eq.preamp : eq.bands[i])}</b><small>{i < 0 ? "Previo" : hz(BANDS[i])}</small></div>{/each}
    </div>
    <div class="zonas" aria-hidden="true" style:padding-left="{unit * (1 + GAP)}px"><span style="flex:3">Graves</span><span style="flex:4">Voces</span><span style="flex:3">Brillo</span></div>

    <div class="estilos" role="group" aria-label="Preajustes">
      {#each all as p (p.id)}
        <button class="estilo" animate:flip={{ duration: calm() ? 0 : 260, easing: EASING }} aria-pressed={p === now} onclick={() => usePreset(p)} oncontextmenu={(e) => { if (p.custom) { e.preventDefault(); more(p, e); } }}>
          <svg width="36" height="18" viewBox="0 0 36 18" aria-hidden="true"><path d={mini(p)} /></svg><span class="corta">{p.name}</span></button>
      {/each}
    </div>
    <footer>
      <span><b>{now ? (now.custom ? "Un preajuste tuyo" : flat ? "Arrastra un punto, o dibuja la curva de un trazo" : "Preajuste de serie") : "A tu gusto, sin guardar"}</b>{#if low && !direct()}<small>El volumen baja {db(low).slice(1)} dB para que no distorsione</small>{/if}</span>
      {#if now?.custom}<Btn i="puntos" kind="sutil" onclick={(e) => more(now!, e)}>Cambiar o borrar</Btn>{:else if !now}<Btn i="suma" onclick={save}>Guardar</Btn>{/if}
    </footer>
  {/if}
</aside>
