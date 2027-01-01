<!-- Los ambientes: cambian de una vez los colores, la letra, el reproductor y cómo se mueve todo. -->
<script lang="ts">
  import { coverOf, now } from "../lib/api.svelte";
  import { MOODS, setMood } from "../lib/mood";
  import { prefs } from "../lib/prefs.svelte";
  import Cover from "../parts/Cover.svelte";
  const t = $derived(now()), src = $derived(t ? coverOf(t) : null);
</script>

<div class="ambientes" role="group" aria-label="Ambiente">
  {#each MOODS as [k, name, about] (k)}
    <button aria-pressed={prefs.mood === k} data-k={k} onclick={() => setMood(k)}>
      <span class="escena" aria-hidden="true">{#if k === "cartel"}<span class="muro-e">{#each { length: 15 } as _}<i><Cover {src} name={t?.title ?? "Fastify"} /></i>{/each}</span>{/if}<span class="foto-e"><Cover {src} name={t?.title ?? "Fastify"} /></span><i class="tx-e"></i><i class="tx-e"></i><i class="tx-e"></i></span>
      <b>{name}</b><small>{about}</small>
    </button>
  {/each}
</div>
