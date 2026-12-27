<!-- Lo que le pasa a la conexión o a YouTube: el mismo aviso en todas las pantallas. -->
<script lang="ts">
  import { app, call } from "../lib/api.svelte";
  import { go } from "../lib/nav.svelte";
  import Btn from "./Btn.svelte";
  import Note from "./Note.svelte";
  const k = $derived(app.trouble?.kind);
  const wait = $derived(Math.ceil(app.blocked / 60));
  const retry = () => { app.trouble = null; if (app.player?.status === "waiting") call("resume").catch(() => {}); app.retry++; };
</script>

{#if k === "offline"}
  <Note i="sinred">Sin conexión. Suena todo lo que tienes descargado.
    {#snippet actions()}<Btn kind="sutil" onclick={retry}>Reintentar</Btn><Btn onclick={() => go("library", "offline")}>Ver descargadas</Btn>{/snippet}</Note>
{:else if k === "rate_limited"}
  <Note i="reloj">YouTube nos ha frenado un rato. {wait ? `Vuelvo a pedirle dentro de ${wait} ${wait === 1 ? "minuto" : "minutos"}.` : "Vuelvo a pedirle en unos minutos."} Lo descargado suena igual.
    {#snippet actions()}<Btn onclick={retry}>Probar ya</Btn>{/snippet}</Note>
{:else if k === "missing"}
  <Note i="alerta" bad>Falta una pieza para que suene la música: {app.trouble?.message}. Se recupera con scripts\preparar.ps1.</Note>
{:else if k === "outdated"}
  <Note i="alerta">YouTube ha cambiado algo y la pieza que lo lee se ha quedado vieja. Se actualiza sola; lo tuyo sigue sonando.</Note>
{/if}
