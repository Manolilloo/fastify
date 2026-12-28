<!-- El sello de una persona: su silueta en su color. -->
<script lang="ts">
  import { hueFor, seedOf } from "../lib/friends.svelte";
  import { mark } from "../lib/shape.svelte";
  let { code, t }: { code: string; /** Sin nombre es un adorno: quien lee la pantalla no lo oye. */ t?: string } = $props();
</script>

<span class="trazo" style:--t={hueFor(code)} role={t ? "img" : undefined} aria-label={t} aria-hidden={!t} title={t}><svg viewBox="0 0 100 2" preserveAspectRatio="none"><path style:d="path('{mark(seedOf(code))}')" /></svg></span>
