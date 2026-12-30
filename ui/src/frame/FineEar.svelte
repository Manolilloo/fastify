<!-- «Máxima precisión»: qué pide, bajarla, cómo va y borrarla. -->
<script lang="ts">
  import { app } from "../lib/api.svelte";
  import { fineSays, forgetFine, gb, setFine } from "../lib/ear.svelte";
  import type { Ear } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Dialog from "../parts/Dialog.svelte";
  import Switch from "../parts/Switch.svelte";
  let { e }: { e: Ear } = $props();
  const f = $derived(e.fine), whole = $derived(f.kept_mb >= f.size_mb), loading = $derived(f.on && f.state === "downloading" && !whole);
  let ask = $state<"" | "bajar" | "borrar">(""), wiping = $state(false);
  /** Lo que falta por bajar se pregunta antes; apagarla o volver a encenderla ya bajada, no. */
  const turn = (on: boolean) => { if (on && !whole) ask = "bajar"; else setFine(on); };
  const start = () => { ask = ""; setFine(true); };
  async function wipe() { wiping = true; await forgetFine(); [wiping, ask] = [false, ""]; }
</script>

<div class="aj fina">
  <div><b>Máxima precisión</b><p role="status">{fineSays(e, app.player?.song?.id)}</p>
    {#if loading}<div class="barraD" role="progressbar" aria-label="Descarga de la máxima precisión" aria-valuemin="0" aria-valuemax="100" aria-valuenow={f.percent}><i style:width="{f.percent}%"></i></div>{/if}</div>
  {#if f.available}
    {#if f.on && f.state === "failed"}<Btn onclick={() => setFine(true)}>Probar otra vez</Btn>{/if}
    {#if f.kept_mb > 0 && !loading}<Btn kind="sutil" onclick={() => (ask = "borrar")}>Borrar</Btn>{/if}
    {#if loading}<Btn onclick={() => setFine(false)}>Pausar</Btn>{:else}<Switch on={f.on} label="Máxima precisión" onset={turn} />{/if}
  {/if}
</div>

{#if ask === "bajar"}
  <Dialog title={f.kept_mb ? "¿Seguir con la descarga?" : "¿Bajar la máxima precisión?"} onclose={() => (ask = "")}>
    <p>Son {gb(f.size_mb)}{f.kept_mb ? `, y ya tienes ${gb(f.kept_mb)}` : ""}. Se baja aquí mismo, puedes pausarla y borrarla cuando quieras.</p>
    <p>Gasta bastante: mientras prepara una canción ocupa unos 3 GB de la memoria de tu gráfica ({f.gpu}, {f.gpu_gb} GB). Cada canción se prepara una vez, y con un juego a pantalla completa espera a que salgas.</p>
    <div class="acc"><Btn onclick={() => (ask = "")}>Dejarlo</Btn><Btn kind="pri" onclick={start}>{f.kept_mb ? "Seguir" : `Bajar ${gb(f.size_mb)}`}</Btn></div>
  </Dialog>
{:else if ask === "borrar"}
  <Dialog title="¿Borrar la máxima precisión?" onclose={() => (ask = "")}>
    <p>Libera {gb(f.kept_mb)}. Las letras que ya ha preparado se guardan, por si vuelves a bajarla.</p>
    <div class="acc"><Btn onclick={() => (ask = "")}>Dejarlo</Btn><Btn kind="pri" disabled={wiping} onclick={wipe}>Borrar</Btn></div>
  </Dialog>
{/if}
