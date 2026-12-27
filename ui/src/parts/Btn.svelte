<!-- Botón con texto. `kind`: pri (el principal) o sutil. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { i, kind = "", children, ...rest }: { i?: Icon; kind?: "" | "pri" | "sutil"; children: Snippet } & HTMLButtonAttributes = $props();
</script>

<button class={["b", kind]} {...rest}>{#if i}<Ic n={i} />{/if}{@render children()}</button>
