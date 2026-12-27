<script lang="ts">
  let { on, label, onset }: { on: boolean; label: string; onset: (v: boolean) => void } = $props();
</script>

<button class="inte" role="switch" aria-checked={on} aria-label={label} onclick={() => onset(!on)}></button>
