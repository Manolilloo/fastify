<!-- El pase de una persona: su nombre, su código y su silueta, que sale del código igual que la de cada canción sale de su sonido. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { hueFor, seedOf } from "../lib/friends.svelte";
  import { mark } from "../lib/shape.svelte";
  import Code from "./Code.svelte";
  let { name, code, spin = false, children }: { name: string; code: string; spin?: boolean; children?: Snippet } = $props();
  // Sin código aún, la silueta sale de lo que se va escribiendo.
  const shape = $derived(mark(seedOf(code || name || "Fastify")));
</script>

<div class={["pase", { suyo: !!code }]} style:--t={code ? hueFor(code) : undefined}>
  <div class="arriba"><span>Fastify</span>{@render children?.()}</div>
  <b class={["nombre-p", { vacio: !name }]}>{name || "Tu nombre"}</b>
  <Code {code} {spin} />
  <svg viewBox="0 0 100 2" preserveAspectRatio="none" aria-hidden="true"><path style:d="path('{shape}')" /></svg>
</div>
