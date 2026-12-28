<!-- El código de una persona. Mientras no se sabe, sus cinco ruedas giran; al llegar, se paran una detrás de otra. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { calm } from "../lib/motion";
  let { code, spin = false }: { code: string; spin?: boolean } = $props();
  const REEL = "7K3MB9TX4RZ2WQ8D5HV6";
  /** Cuántas ruedas se han parado ya. */
  let still = $state(untrack(() => (code && !spin ? 5 : 0))), rolled = $state(false);
  $effect(() => {
    if (spin) { rolled = true; still = 0; return; }
    if (!code) return void (still = 0);
    if (!untrack(() => rolled) || calm()) return void (still = 5);
    const timer = setInterval(() => { if (++still >= 5) { clearInterval(timer); rolled = false; } }, 150);
    return () => clearInterval(timer);
  });
</script>

<span class="codigo" aria-label={code ? `Código ${[...code].join(" ")}` : "Todavía sin código"}><i>#</i>{#each [0, 1, 2, 3, 4] as i (i)}
  <span class="rul" aria-hidden="true">{#if code}<b class="mide">{code[i]}</b>{/if}{#if code && still > i}<b class={{ para: rolled }}>{code[i]}</b>{:else if (spin || code) && !calm()}<span class="gira-c" style:--i={i}>{#each REEL + REEL[0] as c, k (k)}<b>{c}</b>{/each}</span>{:else}<b class="hueco"></b>{/if}</span>
{/each}</span>
