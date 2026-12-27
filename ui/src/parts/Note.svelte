<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { i, bad = false, children, actions }: { i: Icon; bad?: boolean; children: Snippet; actions?: Snippet } = $props();
</script>

<div class={["nota", { mal: bad }]} role="status"><Ic n={i} /><span>{@render children()}</span>{@render actions?.()}</div>
