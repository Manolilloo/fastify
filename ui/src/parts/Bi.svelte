<!-- Botón redondo de un icono. `t` es su nombre: se lee y sale al pasar el ratón. -->
<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { i, t, class: c = "", ...rest }: { i: Icon; t: string } & HTMLButtonAttributes = $props();
</script>

<button class={["bi", c]} aria-label={t} title={t} {...rest}><Ic n={i} /></button>
