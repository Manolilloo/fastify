<!-- Me gusta: al marcarlo da un salto y suelta chispas. -->
<script lang="ts">
  import { burst } from "../lib/burst";
  import { calm } from "../lib/motion";
  import { buzz } from "../movil/movil";
  import Bi from "./Bi.svelte";
  let { on, onclick }: { on: boolean; onclick: () => void } = $props();
  function press(e: Event) {
    if (!on && !calm()) (e.currentTarget as Element).firstElementChild!.animate([{ scale: 1 }, { scale: 0.7, offset: 0.2 }, { scale: 1.32, offset: 0.55 }, { scale: 1 }], { duration: 460, easing: "ease-out" });
    buzz(on ? "tic" : "si");
    if (!on) burst((e.currentTarget as Element).firstElementChild!);
    onclick();
  }
</script>

<Bi i="cor" t={on ? "Quitar de Me gusta" : "Me gusta"} title={undefined} data-t={on ? "Quitar de Me gusta" : "Me gusta"} data-hace="gusta" aria-pressed={on} onclick={press} />
