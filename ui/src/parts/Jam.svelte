<!-- Escuchar juntos: abrir la tuya, unirte a la de un amigo o, ya dentro, quién está y quién manda. -->
<script lang="ts">
  import { fr } from "../lib/friends.svelte";
  import { hands, hostName, jam, joinJam, kick, leading, leaveJam, openJam, setHands, title, together } from "../lib/jam.svelte";
  import { rise } from "../lib/motion";
  import Bi from "./Bi.svelte";
  import Btn from "./Btn.svelte";
  import Persona from "./Persona.svelte";
  import Switch from "./Switch.svelte";
  const v = $derived(jam.now), theirs = $derived(fr.now.friends.filter((p) => p.jam));
  const note = (p: { code: string; here: boolean }) => (!p.here ? "Se le ha cortado, está volviendo" : p.code === v.me ? (leading() ? "Llevas tú la jam" : "Tú") : p.code === v.host ? "Lleva la jam" : "");
</script>

{#if together()}
  <section class="sec jam" aria-label="Jam">
    <header><div><h2>{title()}</h2>
      <p role="status">{v.phase === "lost" ? "Se ha cortado. Volviendo a entrar…" : v.people.length < 2 ? "Aún no hay nadie más. A tus amigos les sale en su pantalla de Amigos." : hands() ? "Suena lo mismo para todos, a la vez." : `La música la lleva ${hostName()}. Tú puedes añadir canciones.`}</p></div>
      <Btn disabled={jam.busy} onclick={leaveJam}>Salir</Btn></header>
    <div class="gente" role="list">{#each v.people as p (p.code)}<div {@attach rise}><Persona {p} note={note(p)} away={!p.here}>{#if leading() && p.code !== v.me}<Bi i="x" t="Sacar a {p.name}" onclick={() => kick(p.code)} />{/if}</Persona></div>{/each}</div>
    {#if leading()}<div class="manda"><span>Todos pueden cambiar la música<small>Si lo quitas, los demás solo pueden añadir a la cola.</small></span><Switch on={v.open} label="Todos pueden cambiar la música" onset={setHands} /></div>{/if}
  </section>
{:else if fr.now.friends.length}
  <section class="sec jam" aria-label="Jam">
    <header><div><h2>Escuchar juntos</h2><p>Abre una jam y tus amigos oyen lo mismo que tú, a la vez.</p></div>
      <Btn kind={theirs.length ? "" : "pri"} i="gente" disabled={jam.busy} onclick={openJam}>{v.phase === "joining" ? "Entrando…" : "Abrir una jam"}</Btn></header>
    {#if theirs.length}<div class="gente" role="list">{#each theirs as p (p.code)}<div {@attach rise}><Persona {p} note="Está en una jam"><Btn kind="pri" disabled={jam.busy} onclick={() => joinJam(p)}>Unirme</Btn></Persona></div>{/each}</div>{/if}
  </section>
{/if}
