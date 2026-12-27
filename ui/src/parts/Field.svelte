<!-- Campo de texto de una línea con icono. Escape lo vacía. -->
<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { i = "lupa", value = $bindable(""), label, onenter, style, ...rest }: { i?: Icon; value?: string; label: string; onenter?: () => void; style?: string } & HTMLInputAttributes = $props();
</script>

<label class="campo" {style}><Ic n={i} /><input type="text" bind:value placeholder={label} aria-label={label} autocomplete="off" spellcheck="false" {...rest}
  onkeydown={(e) => { if (e.key === "Enter") onenter?.(); if (e.key === "Escape" && value) { e.stopPropagation(); value = ""; } }} /></label>
