<!-- Hueco con la forma de lo que va a llegar. -->
<script lang="ts">
  let { n }: { n: number } = $props();
</script>

<div class="tabla" aria-hidden="true">
  {#each { length: n } as _, i}
    <div class="fila"><i class="port esq"></i><div><b class="esq" style="height:13px;width:{38 + ((i * 17) % 40)}%"></b><small class="esq" style="height:11px;margin-top:7px;width:{22 + ((i * 13) % 25)}%"></small></div></div>
  {/each}
</div>
