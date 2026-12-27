<script lang="ts" generics="K extends string">
  let { tabs, value, label, onpick }: { tabs: [K, string][]; value: K; label: string; onpick: (k: K) => void } = $props();
</script>

<div class="tabs" role="group" aria-label={label}>
  {#each tabs as [k, t] (k)}<button aria-pressed={k === value} onclick={() => onpick(k)}>{t}</button>{/each}
</div>
