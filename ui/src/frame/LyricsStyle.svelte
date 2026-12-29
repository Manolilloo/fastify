<!-- Elegir cómo se ve cantar la letra, viéndolo a la vez. Está en los mandos del modo cine y en Ajustes. -->
<script lang="ts">
  import { ENTRIES, FOLLOWS, LOOKS } from "../lib/looks";
  import { prefs } from "../lib/prefs.svelte";
  import { stage } from "../lib/stage.svelte";
  import { ui } from "../lib/nav.svelte";
  import Sample from "../parts/Sample.svelte";
  import Slider from "../parts/Slider.svelte";
  import Switch from "../parts/Switch.svelte";
  /** En el modo cine, solo lo que se está viendo. */
  const whole = $derived(!ui.music || stage.mode !== "una"), one = $derived(!ui.music || stage.mode === "una");
  const still = $derived(prefs.motion === "sutil" ? "Tienes puestas las animaciones sutiles: cambia el color, pero nada se mueve." : prefs.saver ? "Con Bajo consumo el verso se enciende entero." : "");
</script>

<div class="deletra">
  <h3>Cómo se enciende</h3>
  <div class="pruebas">{#each LOOKS as [k, name] (k)}<Sample look={k} {name} on={prefs.look === k} onpick={() => (prefs.look = k)} />{/each}</div>
  {#if still}<p>{still}</p>{/if}
  {#if whole}<h3>Al pasar de verso, con la letra entera</h3>{@render chips(FOLLOWS, prefs.follow, (k) => (prefs.follow = k))}{/if}
  {#if one}<h3>Al entrar, verso a verso</h3>{@render chips(ENTRIES, prefs.entry, (k) => (prefs.entry = k))}{/if}
  <div class="linea"><span>Rebote</span><Slider label="Rebote" value={prefs.bounce} max={2} step={0.1} text={`${Math.round(prefs.bounce * 100)} %`} onset={(v) => (prefs.bounce = Math.round(v * 10) / 10)} /></div>
  <div class="linea"><span>Letra del color de la portada</span><Switch on={prefs.ink === "portada"} label="Letra del color de la portada" onset={(v) => (prefs.ink = v ? "portada" : "blanca")} /></div>
  <div class="linea"><span>Seguir la voz a ojo si la letra solo trae el tiempo de cada verso</span><Switch on={prefs.guess} label="Seguir la voz a ojo" onset={(v) => (prefs.guess = v)} /></div>
</div>

{#snippet chips<K extends string>(all: readonly (readonly [K, string])[], now: K, pick: (k: K) => void)}
  <div class="fichas">{#each all as [k, t] (k)}<button aria-pressed={k === now} onclick={() => pick(k)}>{t}</button>{/each}</div>
{/snippet}
