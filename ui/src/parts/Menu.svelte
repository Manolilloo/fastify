<!-- El menú flotante, con ratón y con teclado. -->
<script lang="ts">
  import { cubicIn } from "svelte/easing";
  import { sized } from "../lib/api.svelte";
  import { clean, closeMenu, menu, type Op } from "../lib/menu.svelte";
  import { calm, EASE } from "../lib/motion";
  import { phone } from "../lib/device";
  import Cover from "./Cover.svelte";
  import Ic from "./Ic.svelte";
  let box = $state<HTMLElement>()!;
  let ops = $state.raw<Op[]>([]), back: HTMLElement | null = null;

  $effect(() => {
    const o = menu.now;
    if (!o) return;
    ops = o.ops;
    const last = document.activeElement as HTMLElement | null, keys = !!last?.matches(":focus-visible");
    back = last;
    o.from?.setAttribute("data-menu-abierto", "");
    requestAnimationFrame(() => {
      if (!box) return;
      // En el móvil no sale junto al dedo: sube desde abajo, a todo lo ancho.
      if (phone) { box.style.visibility = ""; box.animate([{ transform: calm() ? "none" : "translateY(100%)", opacity: calm() ? 0 : 1 }, { transform: "none", opacity: 1 }], { duration: calm() ? 90 : 380, easing: EASE }); return; }
      const w = box.offsetWidth, h = box.offsetHeight;
      const x = o.aside ? 16 : Math.max(8, Math.min(innerWidth - w - 8, o.anchored ? (o.x - w < 8 ? o.from!.getBoundingClientRect().left : o.x - w) : o.x));
      const y = Math.max(8, Math.min(innerHeight - h - 8, o.up ? (o.from?.closest("#opcine")?.getBoundingClientRect().top ?? o.y) - h - 6 : o.y));
      Object.assign(box.style, { left: `${x}px`, top: `${y}px`, visibility: "", transformOrigin: `${o.aside ? Math.min(w, o.x - 20) : o.anchored ? w - 20 : o.x - x}px ${o.up ? h : Math.max(0, o.y - y)}px` });
      box.animate([{ opacity: 0, transform: calm() ? "none" : "scale(.94)" }, { opacity: 1, transform: "none" }], { duration: calm() ? 90 : 170, easing: EASE });
      if (keys && !box.contains(document.activeElement)) box.querySelector<HTMLElement>("button,input")?.focus();
    });
    return () => o.from?.removeAttribute("data-menu-abierto");
  });
  const close = () => { closeMenu(); if (back?.isConnected) back.focus({ preventScroll: true }); };
  function pick(o: Op) {
    if (!("t" in o)) return;
    if (o.inside) return void (ops = clean(o.inside()));
    if (!o.keep) close();
    o.f?.();
    if (o.keep) ops = clean(o.keep());
  }
  function key(e: KeyboardEvent) {
    const f = [...box.querySelectorAll<HTMLElement>("button,input")], d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (d) { e.preventDefault(); f[(f.indexOf(document.activeElement as HTMLElement) + d + f.length) % f.length]?.focus(); }
    if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); close(); }
    e.stopPropagation();
  }
  const leave = (n: Element) => { const o = +getComputedStyle(n).opacity; if (phone && !calm()) return { duration: 200, easing: cubicIn, css: (_: number, u: number) => `pointer-events:none;transform:translateY(${u * 105}%)` }; return { duration: calm() ? 70 : 120, css: (t: number) => `pointer-events:none;opacity:${t * o};transform:scale(${calm() ? 1 : 0.97 + 0.03 * t})` }; };
  const first = (el: HTMLInputElement) => { el.focus(); el.select(); };
</script>

<svelte:window
  onpointerdowncapture={(e) => { const t = e.target as Node; if (menu.now && !box.contains(t) && !menu.now.from?.contains(t)) closeMenu(); }}
  onblur={() => { if (!phone) closeMenu(); }} onresize={() => { if (!phone) closeMenu(); }} onwheel={(e) => { if (menu.now && !box.contains(e.target as Node)) closeMenu(); }}
  onkeydown={(e) => { if (menu.now && e.key === "Escape") { e.stopImmediatePropagation(); close(); } }} />

{#if menu.now}
  <div id="menu" class="lam" role="menu" tabindex="-1" bind:this={box} style="visibility:hidden" onkeydown={key} out:leave>
    {#each ops as o}
      {#if "sep" in o}<hr />
      {:else if "p" in o}<p>{o.p}</p>
      {:else if "part" in o}<o.part />
      {:else if "field" in o}
        <label class="campo">{#if o.icon}<Ic n={o.icon} />{/if}<input {@attach first} value={o.value ?? ""} placeholder={o.field} aria-label={o.field} lang={o.lang} spellcheck="false"
          onkeydown={(e) => { if (e.key === "Enter") { const v = e.currentTarget.value.trim(); close(); o.done(v); } }} /></label>
      {:else}
        <button class={["op", { mal: o.bad }]} role={o.on == null ? "menuitem" : "menuitemcheckbox"} aria-checked={o.on} onclick={() => pick(o)}>
          {#if o.cover}<i class="port"><Cover src={sized(o.cover.cover, false)} name={o.cover.name} /></i>{:else if o.icon}<Ic n={o.icon} />{/if}
          <span class="corta">{o.t}</span>
          {#if o.on}<small><Ic n="ok" /></small>{:else if o.s}<small>{o.s}</small>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}
