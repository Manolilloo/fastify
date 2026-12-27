<!-- La forma dice qué es: una canción es un cuadro; un álbum, una funda con su disco; una lista, un taco de fichas; un artista, un círculo. Dentro va `.frente` con la portada. -->
<script lang="ts" module>
  export type Kind = "song" | "album" | "list" | "artist";
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  let { kind, big = false, children }: { kind: Kind; big?: boolean; children: Snippet } = $props();
</script>

<div class={["arte", { cara: big }]} data-k={kind}>
  {#if kind === "album"}<i class="vinilo" aria-hidden="true"></i>{:else if kind === "list"}<i class="hoja3" aria-hidden="true"></i><i class="hoja2" aria-hidden="true"></i>{/if}
  {@render children()}
</div>
