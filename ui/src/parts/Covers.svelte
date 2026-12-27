<!-- La portada de una ficha o cabecera; una mezcla enseña cuatro. -->
<script lang="ts">
  import { middle, sized } from "../lib/api.svelte";
  import Cover from "./Cover.svelte";
  let { cover, covers, name, sharp = false, lazy = true }: { cover: string | null; covers?: string[]; name: string; sharp?: boolean; lazy?: boolean } = $props();
</script>

{#if covers && covers.length > 3}<div class="cuatro">{#each covers.slice(0, 4) as c}<Cover src={middle(sized(c, true))} {name} {lazy} />{/each}</div>
{:else}<Cover src={sharp ? cover : middle(cover)} {name} {lazy} />{/if}
