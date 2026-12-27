<!-- Cabecera de lista, álbum y artista. Recoge la portada que viaja desde donde se pulsó. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { lang } from "../lib/api.svelte";
  import { arrive } from "../lib/flight";
  import { scene } from "../lib/scene.svelte";
  import Art, { type Kind } from "./Art.svelte";
  import Covers from "./Covers.svelte";
  let { title, cover, covers, kind, onrename, edit = false, meta, acts }: {
    title: string; cover: string | null; covers?: string[]; kind: Kind; onrename?: (v: string) => void;
    /** Empieza con el nombre abierto para cambiarlo. */
    edit?: boolean; meta: Snippet;
    /** Botones debajo del nombre. */
    acts?: Snippet;
  } = $props();
  let h = $state<HTMLElement>()!, writing = $state(false);

  // El fondo de toda la ventana sale de esta portada.
  $effect(() => { scene.page = cover; return () => { if (scene.page === cover) scene.page = null; }; });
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

<header class="portico" data-k={kind}>
  <Art {kind} big><div class="frente" {@attach arrive}><Covers {cover} {covers} name={title} sharp lazy={false} /></div></Art>
  <div class="inf">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_missing_content -->
    <h1 class={{ largo: title.length > 30 }} lang={lang(title)} bind:this={h} title={onrename && !writing ? "Doble clic para cambiar el nombre" : undefined}
      ondblclick={write} onblur={() => done(true)}
      onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") { e.preventDefault(); done(true); } if (e.key === "Escape") done(false); }}></h1>
    <div class="meta">{@render meta()}</div>
    {#if acts}<div class="acc">{@render acts()}</div>{/if}
  </div>
</header>
