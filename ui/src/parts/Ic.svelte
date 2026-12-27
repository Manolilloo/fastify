<script lang="ts">
  import { ICONS, type Icon } from "../lib/icons";
  let { n, style }: { n: Icon | string; style?: string } = $props();
</script>

<svg class="ic" {style} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html ICONS[n as Icon]}</svg>
