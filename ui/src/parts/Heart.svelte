<!-- Me gusta: al marcarlo da un salto. -->
<script lang="ts">
  import { calm } from "../lib/motion";
  import Bi from "./Bi.svelte";
  let { on, onclick }: { on: boolean; onclick: () => void } = $props();
  function press(e: Event) {
    if (!on && !calm()) (e.currentTarget as Element).firstElementChild!.animate([{ scale: 1 }, { scale: 0.7, offset: 0.2 }, { scale: 1.32, offset: 0.55 }, { scale: 1 }], { duration: 460, easing: "ease-out" });
    onclick();
  }
</script>

<Bi i="cor" t={on ? "Quitar de Me gusta" : "Me gusta"} title={undefined} data-t={on ? "Quitar de Me gusta" : "Me gusta"} data-hace="gusta" aria-pressed={on} onclick={press} />
