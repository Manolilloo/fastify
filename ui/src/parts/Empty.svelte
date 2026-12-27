<!-- Pantalla sin nada: qué pasa y qué se puede hacer. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { i = "disco", title, children, actions }: { i?: Icon; title: string; children: Snippet; actions?: Snippet } = $props();
</script>

<div class="vacio">
  <div class="placa"><Ic n={i} /></div>
  <div><h2>{title}</h2><p>{@render children()}</p><div class="acc">{@render actions?.()}</div></div>
</div>
