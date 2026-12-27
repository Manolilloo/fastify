<script lang="ts">
  import { shift, words } from "../lib/lyrics.svelte";
  import Bi from "../parts/Bi.svelte";
  const s = $derived((words.view?.offset_ms ?? 0) / 1000);
</script>

<div class="desfase">
  <span>La letra sale</span>
  <Bi i="ant" t="Antes" onclick={() => shift(-250)} />
  <b>{s ? `${Math.abs(s).toLocaleString("es", { maximumFractionDigits: 2 })} s ${s < 0 ? "antes" : "después"}` : "a su hora"}</b>
  <Bi i="sig" t="Después" onclick={() => shift(250)} />
</div>
