<!-- Cabecera de lista, álbum y artista. Recoge la portada que viaja desde donde se pulsó. -->
<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { lang } from "../lib/api.svelte";
  import { glass } from "../lib/glass.svelte";
  import { calm } from "../lib/motion";
  import { land } from "../lib/nav.svelte";
  import Cover from "./Cover.svelte";
  let { title, cover, round = false, onrename, edit = false, meta }: {
    title: string; cover: string | null; round?: boolean; onrename?: (v: string) => void;
    /** Empieza con el nombre abierto para cambiarlo. */
    edit?: boolean; meta: Snippet;
  } = $props();
  let h = $state<HTMLElement>()!, writing = $state(false);

  function arrive(c: HTMLElement) {
    const f = land();
    if (!f || untrack(calm) || !f.rect.width) return;
    const r = c.getBoundingClientRect(), q = f.rect, n = document.createElement("div");
    n.style.cssText = `position:fixed;z-index:25;overflow:hidden;pointer-events:none;left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px;border-radius:${getComputedStyle(c).borderRadius}`;
    n.append(f.node);
    document.body.append(n);
    c.style.visibility = "hidden";
    const from = `translate(${q.left + q.width / 2 - r.left - r.width / 2}px,${q.top + q.height / 2 - r.top - r.height / 2}px) scale(${Math.max(q.width / r.width, q.height / r.height)})`;
    const a = n.animate([{ transform: from }, { transform: "none" }], { duration: 420, easing: "cubic-bezier(.3,1.02,.4,1)" });
    const end = () => { n.remove(); c.style.visibility = ""; };
    a.onfinish = a.oncancel = end;
    return end;
  }
  function write() {
    if (!onrename) return;
    writing = true;
    h.contentEditable = "plaintext-only";
    h.focus();
    getSelection()?.selectAllChildren(h);
  }
  function done(ok: boolean) {
    if (!writing) return;
    writing = false;
    h.removeAttribute("contenteditable");
    getSelection()?.removeAllRanges();
    const v = h.textContent!.replace(/\s+/g, " ").trim();
    h.textContent = ok && v ? v : title;
    if (ok && v && v !== title) onrename?.(v);
    h.blur();
  }
  // El texto se pone a mano porque también se escribe encima.
  $effect(() => { if (!writing) h.textContent = title; });
  $effect(() => { if (edit) write(); });
</script>

<header class="portico">
  <canvas {@attach glass(() => cover)}></canvas>
  <div class={["cara", { red: round }]} {@attach arrive}><Cover src={cover} name={title} lazy={false} /></div>
  <div class="inf">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_missing_content -->
    <h1 class={{ largo: title.length > 30 }} lang={lang(title)} bind:this={h} title={onrename && !writing ? "Doble clic para cambiar el nombre" : undefined}
      ondblclick={write} onblur={() => done(true)}
      onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") { e.preventDefault(); done(true); } if (e.key === "Escape") done(false); }}></h1>
    <div class="meta">{@render meta()}</div>
  </div>
</header>
