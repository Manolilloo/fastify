<!-- Ajustes. Los de aspecto se guardan en este aparato y se ven al momento. -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { api, app, bytes, coverOf, loadSound, now } from "../lib/api.svelte";
  import { ear, earSays, loadEar, setEar } from "../lib/ear.svelte";
  import { current, eq, setOn } from "../lib/eq.svelte";
  import { setDelay, words } from "../lib/lyrics.svelte";
  import { phone } from "../lib/device";
  import { openMenu } from "../lib/menu.svelte";
  import { smooth } from "../lib/motion";
  import { getView, go, ui, type Place } from "../lib/nav.svelte";
  import { backNow, HOME, prefs, resetLook, showPart, type Prefs } from "../lib/prefs.svelte";
  import { scene } from "../lib/scene.svelte";
  import { softly } from "../lib/soft.svelte";
  import { describe } from "../lib/sound";
  import { later, toast } from "../lib/toast.svelte";
  import type { Info, Settings } from "../lib/types";
  import { check, readNews, restart, status, up } from "../lib/updates.svelte";
  import type { Icon } from "../lib/icons";
  import Ic from "../parts/Ic.svelte";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Slider from "../parts/Slider.svelte";
  import Switch from "../parts/Switch.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import FineEar from "../frame/FineEar.svelte";
  import LyricsStyle from "../frame/LyricsStyle.svelte";
  import Moods from "../frame/Moods.svelte";
  import AddFolder from "./AddFolder.svelte";
  import { untrack, type Snippet } from "svelte";
  let { place }: { place: Place } = $props();
  /** En el móvil, cada apartado es una pantalla; en el ordenador van todos seguidos. */
  const see = (k: string) => !phone || place.arg === k;
  const ABOUT: [string, string, Icon, string][] = [["look", "Aspecto", "edita", "Fondo, color y tamaño"], ["lyrics", "Modo cine y letras", "texto", "Qué se ve, idioma y tipo de letra"], ["sound", "Sonido", "eq", "Ecualizador, envolvente y retraso"], ["home", "Inicio", "casa", "Qué filas salen"], ["motion", "Movimiento y batería", "reloj", "Animaciones y bajo consumo"], ["space", "Descargas y espacio", "baja", "Lo guardado y tu música"], ["app", "La app", "info", "Traer listas, historial y versión"]];
  const SECTIONS = [["look", "Aspecto"], ["home", "Inicio"], ["motion", "Movimiento"], ["lyrics", "Letras"], ["sound", "Sonido"], ["space", "Espacio y carpetas"], ["app", "La app"]];
  let s = $state<Settings | null>(null), folders = $state<string[]>([]), info = $state.raw<Info | null>(null), at = $state("look");
  const load = async () => {
    s = (await api<Settings>("settings")) ?? null;
    folders = (await api<string[]>("folders")) ?? [];
    info = (await api<Info>("info")) ?? null;
  };
  load();
  loadSound();
  $effect(() => { app.ear; loadEar(); });
  // Con cascos no sirve de nada, y estar ahí hacía creer que sí.
  const receiver = $derived(!!s && s.atmos_direct !== undefined && (s.atmos_direct || app.sound?.spatial !== "atmos_headphones"));
  const save = () => api("set_settings", { settings: s });
  const src = $derived(now() ? coverOf(now()!, true) : scene.spare);
  const pct = (v: number) => `${Math.round(v * 100)} %`;
  const device = $derived(app.player?.device ?? null);
  const speaker = $derived(app.player?.device_missing ? "Desconectado: suena por el de Windows" : (app.devices.find((d) => d.id === device)?.name ?? "El que use Windows"));
  const out = (e: Event) => openMenu([{ t: "El que use Windows", on: !device, f: () => api("set_device", { id: null }) }, ...app.devices.map((d) => ({ t: d.name, on: d.id === device, f: () => api("set_device", { id: d.id }) }))], e);
  function look() {
    const v = getView();
    let a = SECTIONS[0][0];
    for (const [k] of SECTIONS) if ((document.getElementById(`a-${k}`)?.getBoundingClientRect().top ?? 1e9) < innerHeight * 0.35) a = k;
    at = v.scrollTop + v.clientHeight > v.scrollHeight - 6 ? "app" : a;
  }
  $effect(() => { const v = getView(); v.addEventListener("scroll", look, { passive: true }); return () => v.removeEventListener("scroll", look); });
  const set = <K extends keyof Prefs>(k: K) => (v: Prefs[K]) => { prefs[k] = v; };
  function dropFolder(f: string) {
    folders = folders.filter((x) => x !== f);
    later("Carpeta fuera de la biblioteca. Los archivos siguen donde estaban", "carpeta", () => api("remove_folder", { path: f }), () => { folders = [...folders, f]; });
  }
  const piece = $derived(!info ? "" : info.audio.Err ? `Falta la pieza del sonido: ${info.audio.Err}` : info.ytdlp.Err ? `Falta la pieza de YouTube: ${info.ytdlp.Err}` : `Pieza de YouTube ${info.ytdlp.Ok}.`);
  const EQ_AT = phone ? "También en el modo cine." : "También en la barra o con Ctrl+E.";
  let hasDiscord = $state(false);
  invoke<boolean>("has_discord").then((v) => (hasDiscord = v), () => {});
  /** Con qué cuenta sale. Se pregunta a Discord al verlo, al encenderlo y al volver a la app. */
  type Who = { state: "on" | "missing" | "silent"; name?: string; user?: string };
  let who = $state.raw<Who | null>(null), looking = $state(false);
  const shares = $derived(hasDiscord && !!s?.discord && see("sound"));
  async function meet() {
    if (!shares || looking) return;
    looking = true;
    who = await invoke<Who | null>("discord_who").catch(() => null) ?? { state: "silent" };
    looking = false;
  }
  $effect(() => { if (shares) untrack(meet); else who = null; });
  const link = $derived.by((): [string, string] => {
    if (!who) return ["Buscando Discord…", ""];
    if (who.state === "on") return [`Conectado${who.name || who.user ? ` como ${who.name || who.user}` : " con Discord"}`, `${who.name && who.user ? `@${who.user}. ` : ""}${phone ? "Sale en la cuenta con la que has entrado en la app de Discord" : "Es la cuenta de tu Discord"}: no hay que vincular nada. Si la cambias allí, cambia aquí.`];
    if (who.state === "missing") return phone ? ["Falta la app de Discord", "Instálala en este móvil y entra con tu cuenta."] : ["Discord no está abierto", "Ábrelo en este ordenador con tu cuenta."];
    return ["Discord no contesta", "Ábrelo, comprueba que has entrado con tu cuenta y vuelve."];
  });
</script>

{#snippet row(t: string, p: string, c: Snippet)}<div class="aj"><div><b>{t}</b>{#if p}<p>{p}</p>{/if}</div>{@render c()}</div>{/snippet}
{#snippet sample(text: Snippet)}<div class="muestra">{#if backNow() !== "solido"}<canvas {@attach softly(() => src, () => prefs.blur, () => prefs.hue)}></canvas>{/if}{@render text()}</div>{/snippet}

<!-- El sonido espacial se cambia en Windows, que no avisa: se mira otra vez al volver. -->
<svelte:window onfocus={() => { loadSound(); meet(); }} />
{#if phone && !place.arg}
  <div class="apartados">{#each ABOUT as [k, t, i, d] (k)}<button onclick={() => go("settings", k, { title: t })}><Ic n={i} /><span><b>{t}</b><small>{d}</small></span><Ic n="abajo" /></button>{/each}</div>
{:else}
<div class="ajus">
  <nav aria-label="Apartados">{#each SECTIONS as [k, t]}<button aria-pressed={at === k} onclick={() => document.getElementById(`a-${k}`)?.scrollIntoView({ behavior: smooth() })}>{t}</button>{/each}</nav>
  <div>
    {#if see("look")}
    <section id="a-look"><h2>Aspecto</h2>
      {#snippet s1()}<p class="verso">Así se verá el fondo</p>{/snippet}{@render sample(s1)}
      <div class="aj sola"><div><b>Ambiente</b><p>Cambia de una vez los colores, la letra y el reproductor. Lo que elijas debajo se guarda para cada vez que vuelvas a Cristal.</p></div></div><Moods />
      {#if prefs.mood === "cristal"}{#snippet back()}<Tabs tabs={[["vivo", "En movimiento"], ["quieto", "Quieto"], ["solido", "Un color"]]} value={prefs.back} label="Fondo" onpick={set("back")} />{/snippet}{@render row("Fondo", prefs.saver && prefs.back === "vivo" ? "Ahora no se mueve porque tienes puesto Bajo consumo, en Movimiento y batería." : "La portada desenfocada, con vida mientras suena la música, quieta o solo su color.", back)}{/if}
      {#if backNow() !== "solido"}
        {#snippet blur()}<span class="val">{pct(prefs.blur)}</span><Slider label="Desenfoque" value={prefs.blur} text={pct(prefs.blur)} onset={set("blur")} />{/snippet}{@render row("Desenfoque", "De casi reconocer la portada a solo sus colores.", blur)}
        {#snippet veil()}<span class="val">{pct(prefs.veil)}</span><Slider label="Opacidad" value={prefs.veil} text={pct(prefs.veil)} onset={set("veil")} />{/snippet}{@render row("Opacidad", "Más opaco oscurece el fondo y se lee mejor.", veil)}
      {/if}
      {#snippet color()}<Tabs tabs={[["cover", "De la portada"], ["fixed", "Fijo"]]} value={prefs.color} label="Color" onpick={set("color")} />{/snippet}{@render row("Color", "El de los botones y el texto.", color)}
      {#if prefs.color === "fixed"}{#snippet hue()}<div class="tonos" role="group" aria-label="Tono">{#each [25, 55, 90, 145, 195, 255, 300, 350] as h}<button style="--t:{h}" aria-label="Tono {h}" aria-pressed={prefs.hue === h} onclick={() => (prefs.hue = h)}></button>{/each}</div>{/snippet}{@render row("Tono", "", hue)}{/if}
      {#snippet scale()}<Tabs tabs={[["0.9", "Pequeño"], ["1", "Normal"], ["1.12", "Grande"], ["1.25", "Enorme"]]} value={String(prefs.scale)} label="Tamaño de todo" onpick={(v) => (prefs.scale = +v)} />{/snippet}{@render row("Tamaño de todo", phone ? "" : "Además crece solo con la ventana.", scale)}
      {#snippet corners()}<Tabs tabs={[["0.35", "Marcadas"], ["1", "Redondas"], ["1.6", "Muy redondas"]]} value={String(prefs.corners)} label="Esquinas" onpick={(v) => (prefs.corners = +v)} />{/snippet}{@render row("Esquinas", "", corners)}
      {#if !phone}{#snippet search()}<Tabs tabs={[["centro", "Centrada"], ["ancha", "A todo lo ancho"]]} value={prefs.search} label="Caja de buscar" onpick={set("search")} />{/snippet}{@render row("Caja de buscar", "", search)}{/if}
      {#if !phone}{#snippet raised()}<Switch on={prefs.raised} label="Relieve en la caja de buscar" onset={set("raised")} />{/snippet}{@render row("Relieve en la caja de buscar", "", raised)}{/if}
      {#snippet dense()}<Tabs tabs={[["normal", "Normales"], ["compacta", "Compactas"]]} value={prefs.density} label="Filas de canciones" onpick={set("density")} />{/snippet}{@render row("Filas de canciones", "Compactas enseñan más a la vez.", dense)}
      <div style="padding-top:.875rem"><Btn i="otra" kind="sutil" onclick={() => { resetLook(); toast("Aspecto original"); }}>Dejarlo como venía</Btn></div>
    </section>
    {/if}
    {#if see("home")}
    <section id="a-home"><h2>Inicio</h2>
      {#each HOME as [k, t] (k)}{#snippet part()}<Switch on={!prefs.hide.includes(k)} label={t} onset={(v) => showPart(k, v)} />{/snippet}{@render row(t, "", part)}{/each}
    </section>
    {/if}
    {#if see("motion")}
    <section id="a-motion"><h2>Movimiento</h2>
      {#snippet mov()}<Tabs tabs={[["sutil", "Sutil"], ["equilibrado", "Equilibrado"], ["expresivo", "Expresivo"]]} value={prefs.motion} label="Animaciones" onpick={set("motion")} />{/snippet}{@render row("Animaciones", "Sutil quita los desplazamientos. Si " + (phone ? "Android" : "Windows") + " pide menos movimiento, se usa esta.", mov)}
      {#snippet beats()}<Tabs tabs={[["no", "No"], ["suave", "Suave"], ["normal", "Normal"], ["fuerte", "Fuerte"]]} value={prefs.beat} label="Latido con la música" onpick={set("beat")} />{/snippet}{@render row("Latido con la música", prefs.saver || prefs.motion === "sutil" ? `Ahora no late: tienes puesto ${prefs.saver ? "Bajo consumo" : "el movimiento sutil"}.` : prefs.mood === "cartel" ? "En Muro no late: solo en Cristal y en Noche." : "La portada empuja con los bajos, y en el estribillo se abre. Empieza cuando la canción ha llegado entera.", beats)}
      {#if prefs.beat !== "no" && prefs.mood !== "cartel"}{#snippet flash()}<Switch on={prefs.flash} label="La luz del fondo también late" onset={set("flash")} />{/snippet}{@render row("La luz del fondo también late", "Sube y baja con cada golpe. Si te marea, déjalo quitado.", flash)}{/if}
      {#if !phone}{#snippet waves()}<Switch on={prefs.waves} label="Ondas detrás de la portada" onset={set("waves")} />{/snippet}{@render row("Ondas detrás de la portada", prefs.mood === "cartel" ? "En Muro no salen: solo en Cristal y en Noche." : "Olas de luz suaves con los colores de la portada que se mueven con cada parte del sonido, en el modo cine.", waves)}{/if}
      {#snippet tilt()}<Switch on={prefs.tilt} label="Portadas que se inclinan" onset={set("tilt")} />{/snippet}{@render row("Portadas que se inclinan", phone ? "En el modo cine, la portada sigue el movimiento de tu mano." : "Siguen al ratón, con la luz pasándoles por encima.", tilt)}
      {#if phone}{#snippet touch()}<Switch on={prefs.touch} label="Toques en la mano" onset={set("touch")} />{/snippet}{@render row("Toques en la mano", "Un toquecito al dar a Me gusta, mover la barra, girar el disco o cambiar de canción.", touch)}{/if}
      {#snippet saver()}<Switch on={prefs.saver} label="Bajo consumo" onset={set("saver")} />{/snippet}{@render row("Bajo consumo", "Fondo quieto, sin transparencias ni relleno palabra a palabra. Para " + (phone ? "móviles justos o con poca batería." : "portátiles justos o mientras juegas."), saver)}
    </section>
    {/if}
    {#if see("lyrics")}
    <section id="a-lyrics"><h2>Letras</h2>
      {#snippet s2()}<p class="verso" lang={prefs.roman === "sola" ? undefined : "ja"}>{#if prefs.roman === "sola"}Yoru no suizokukan{:else}<span class="pal"><ruby>夜<rt>よる</rt></ruby>{#if prefs.roman === "debajo"}<span class="lat">yoru</span>{/if}</span><span class="pal">の{#if prefs.roman === "debajo"}<span class="lat">no</span>{/if}</span><span class="pal"><ruby>水族館<rt>すいぞくかん</rt></ruby>{#if prefs.roman === "debajo"}<span class="lat">suizokukan</span>{/if}</span>{/if}</p>{/snippet}{@render sample(s2)}
      {#if phone}{#snippet how()}<Tabs tabs={[["una", "Verso a verso"], ["toda", "Entera"]]} value={prefs.verse} label="Cómo se ve la letra" onpick={(v) => { prefs.verse = v; if (prefs.lyrics !== "nada") prefs.lyrics = v; }} />{/snippet}{@render row("Cómo se ve la letra", "Se enciende y se apaga en el modo cine.", how)}
      {:else}{#snippet mode()}<Tabs tabs={[["toda", "Letra entera"], ["una", "Un verso"], ["nada", "Sin letra"]]} value={prefs.lyrics} label="Modo cine" onpick={set("lyrics")} />{/snippet}{@render row("Al abrir el modo cine", "", mode)}{/if}
      {#snippet art()}<Tabs tabs={[["vinilo", "Un vinilo"], ["carta", "La tarjeta"]]} value={prefs.art} label="Cuando no hay letra" onpick={set("art")} />{/snippet}{@render row("Cuando no hay letra", "Lo que se ve en el modo cine.", art)}
      {#snippet clip()}<Switch on={prefs.clip} label="Videoclip en la tarjeta" onset={set("clip")} />{/snippet}{@render row("Videoclip en la tarjeta", "Mudo, si el artista tiene uno. Gasta unos 5 MB por minuto de vídeo, y con Bajo consumo no se pone.", clip)}
      {#snippet roman()}<Tabs tabs={[["no", "Original"], ["debajo", "Las dos"], ["sola", "Romanizada"]]} value={prefs.roman} label="Japonés y coreano" onpick={set("roman")} />{/snippet}{@render row("Japonés y coreano", "Romanizada quita su escritura y deja solo cómo suena.", roman)}
      {#if prefs.roman !== "sola"}{#snippet furi()}<Switch on={prefs.furigana} label="Furigana" onset={set("furigana")} />{/snippet}{@render row("Furigana", "La lectura en kana encima de los kanji.", furi)}{/if}
      {#if ear.now?.available}{const e = $derived(ear.now)}{#snippet hears()}{#if e.on && e.state === "failed"}<Btn onclick={() => setEar(true)}>Probar otra vez</Btn>{/if}<Switch on={e.on} label="Clavar la letra escuchando la canción" onset={setEar} />{/snippet}<div role="status">{@render row("Clavar la letra escuchando la canción", earSays(e), hears)}</div>{#if e.on}<FineEar {e} />{/if}{/if}
      {#if !phone}<LyricsStyle />{/if}
      {#snippet face()}<Tabs tabs={[["normal", "Normal"], ["ancha", "Redonda"], ["serifa", "Con remates"]]} value={prefs.face} label="Tipo de letra" onpick={set("face")} />{/snippet}{@render row("Tipo de letra", "", face)}
      {#snippet size()}<span class="val">{pct(prefs.size)}</span><Slider label="Tamaño" value={prefs.size} min={0.6} max={1.7} text={pct(prefs.size)} onset={set("size")} />{/snippet}{@render row("Tamaño", phone ? "" : "En el modo cine, también con Ctrl y la rueda del ratón.", size)}
      {#snippet align()}<Tabs tabs={[["izquierda", "Izquierda"], ["centro", "Centro"]]} value={prefs.align} label="Colocación" onpick={set("align")} />{/snippet}{@render row("Colocación de la letra entera", "", align)}
      {#snippet haze()}<span class="val">{pct(prefs.haze)}</span><Slider label="Desenfoque de los otros versos" value={prefs.haze} text={pct(prefs.haze)} onset={set("haze")} />{/snippet}{@render row("Desenfoque de los otros versos", "Con la letra entera, para que mande el que se canta." + (phone ? " En móviles justos puede ir a tirones." : ""), haze)}
      {#snippet breathe()}<Switch on={prefs.breathe} label="Encoger la portada en pausa" onset={set("breathe")} />{/snippet}{@render row("Encoger la portada en pausa", "", breathe)}
      {#if s}{#snippet pre()}<Switch on={s!.prefetch_lyrics} label="Buscar la letra de lo que suena" onset={(v) => { s!.prefetch_lyrics = v; save(); }} />{/snippet}{@render row("Buscar la letra de lo que suena", "Aunque no la estés mirando, para que esté lista al abrirla.", pre)}{/if}
    </section>
    {/if}
    {#if see("sound")}
    <section id="a-sound"><h2>Sonido</h2>
      {#if eq.ready}{#snippet equal()}<Btn i="eq" onclick={() => (ui.eq = true)}>Abrirlo</Btn><Switch on={eq.enabled} label="Ecualizador" onset={setOn} />{/snippet}{@render row("Ecualizador", eq.enabled ? `Encendido${current() ? `, con «${current()!.name}»` : ", a tu gusto"}. ${EQ_AT}` : `Apagado. ${EQ_AT}`, equal)}{/if}
      {#if s?.even !== undefined}{#snippet even()}<Switch on={s!.even!} label="Igualar el volumen" onset={(v) => { s!.even = v; save(); }} />{/snippet}{@render row("Igualar el volumen", "Unas canciones vienen mucho más bajas que otras. Así suenan todas igual de fuerte, sin tocar tú nada.", even)}{/if}
      {#if !phone}{#if s?.max_volume !== undefined}{#snippet top()}<span class="val">{pct(s!.max_volume!)}</span><Slider label="Volumen máximo" value={s!.max_volume!} min={0.1} max={1} text={pct(s!.max_volume!)} onset={(v) => (s!.max_volume = Math.round(v * 50) / 50)} ondone={save} />{/snippet}{@render row("Volumen máximo", "Hasta dónde llega la barra de abajo. Bájalo si te suena demasiado fuerte, y súbelo si con tus altavoces se queda corto.", top)}{/if}{/if}
      {#if s?.surround !== undefined}{#snippet round()}<Tabs tabs={[["off", "Apagado"], ["soft", "Suave"], ["wide", "Amplio"]]} value={s!.surround!} label="Sonido envolvente" onpick={(v) => { s!.surround = v; save().then(() => setTimeout(loadSound, 700)); }} />{/snippet}{@render row("Sonido envolvente", "Reparte la canción a tu alrededor, sobre todo con cascos. Se oye al momento.", round)}{/if}
      {#if s && s.autoplay !== undefined}{#snippet auto()}<Switch on={s!.autoplay!} label="Seguir con música parecida" onset={(v) => { s!.autoplay = v; save(); }} />{/snippet}{@render row("Seguir con música parecida", "Cuando se acaba lo que has puesto.", auto)}{/if}
      {#if s?.discord !== undefined && hasDiscord}{#snippet dis()}<Switch on={s!.discord!} label="Enseñarlo en Discord" onset={(v) => { s!.discord = v; save(); }} />{/snippet}{@render row("Enseñarlo en Discord", (phone ? "Con la app de Discord en este móvil y tu cuenta dentro. " : "Si está abierto, ") + (phone ? "Tu" : "tu") + " perfil dice «Escuchando Fastify» con la canción, el artista y por dónde va. En pausa se quita.", dis)}
        {#if s!.discord}{#snippet again()}{#if who && who.state !== "on"}<Btn disabled={looking} onclick={meet}>{looking ? "Buscando…" : "Probar otra vez"}</Btn>{/if}{/snippet}<div role="status">{@render row(link[0], link[1], again)}</div>{/if}{/if}
      {#if !phone}{#snippet dev()}<Btn onclick={out}><span class="corta" style="max-width:16rem">{speaker}</span></Btn>{/snippet}{@render row("Sale por", "", dev)}{/if}
      {#snippet late()}<span class="val">{Math.round(words.delay)} ms</span><Slider label="Retraso de la salida" value={words.delay} max={600} step={0.02} text="{Math.round(words.delay)} milisegundos" onset={(v) => (words.delay = Math.round(v / 10) * 10)} ondone={() => setDelay(words.delay)} />{/snippet}
      {@render row("Retraso de esta salida", "Los auriculares Bluetooth suenan un poco tarde. Muévelo hasta que la letra vaya con la voz; se recuerda para cada salida.", late)}
      {#if !phone}{#if app.sound}{#snippet spatial()}{/snippet}{@render row("Lo que hace Windows", describe(), spatial)}{/if}{/if}
      {#if !phone}{#if receiver}{#snippet raw()}<Switch on={s!.atmos_direct!} label="Mandar Dolby Atmos sin tocar" onset={(v) => { s!.atmos_direct = v; save(); }} />{/snippet}{@render row("Mandar Dolby Atmos sin tocar", "Solo para un receptor, tele o barra con Dolby Atmos, y solo con archivos tuyos que lo lleven. Mientras suenan, los demás programas se quedan sin esa salida. Si tu equipo no puede, la canción suena normal. Vale desde la siguiente.", raw)}{/if}{/if}
    </section>
    {/if}
    {#if see("space")}
    <section id="a-space"><h2>Espacio y carpetas</h2>
      {#if s}{#snippet cache()}<span class="val" style="min-width:4.4rem">{bytes(s!.cache_mb * 2 ** 20)}</span><Slider label="Memoria de lo escuchado" value={s!.cache_mb} min={100} max={8192} text={bytes(s!.cache_mb * 2 ** 20)} onset={(v) => (s!.cache_mb = Math.round(v / 50) * 50)} ondone={save} />{/snippet}{@render row("Memoria de lo escuchado", "Guarda lo último que ha sonado para no volver a pedirlo. Las descargas van aparte.", cache)}{/if}
      {#if info}{#snippet clear()}<Btn disabled={!info!.cache_bytes} onclick={async () => { const n = info!.cache_bytes; await api("clear_cache"); await load(); toast(`${bytes(Math.max(0, n - (info?.cache_bytes ?? 0)))} libres`); }}>Vaciarla</Btn>{/snippet}{@render row(info.cache_bytes ? `Ocupa ${bytes(info.cache_bytes)} ahora` : "Está vacía", "", clear)}{/if}
      {#each folders as f (f)}{#snippet rm()}<Bi i="x" t="Dejar de usar la carpeta" onclick={() => dropFolder(f)} />{/snippet}{@render row(f, "", rm)}{/each}
      {#snippet down()}<Btn i="baja" onclick={() => go("downloads")}>Ver descargas</Btn>{/snippet}{@render row("Descargas", "Lo guardado para escuchar sin conexión.", down)}
      <div style="padding-top:.875rem"><AddFolder i="suma" onadd={load}>{phone ? "Sumar la música del móvil" : "Añadir carpeta"}</AddFolder></div>
    </section>
    {/if}
    {#if see("app")}
    <section id="a-app"><h2>La app</h2>
      {#if !phone}{#if s}{#snippet tray()}<Switch on={s!.close_to_tray} label="Seguir en la bandeja" onset={(v) => { s!.close_to_tray = v; save(); }} />{/snippet}{@render row("Al cerrar, seguir en la bandeja", "La música no se corta al cerrar la ventana.", tray)}{/if}{/if}
      {#snippet bring()}<Btn i="baja" onclick={() => go("import")}>Traer listas</Btn>{/snippet}{@render row("Traer listas de otra app", "", bring)}
      {#snippet hist()}<Btn onclick={() => later("Historial borrado", "borra", async () => { await api("clear_history"); await api("forget_search", { id: null }); }, () => {})}>Borrarlo</Btn>{/snippet}{@render row("Lo que has buscado y escuchado", "Solo está en este " + (phone ? "móvil" : "ordenador") + ". De ahí sale Inicio.", hist)}
      {#if s?.updates !== undefined}{#snippet fresh()}<Switch on={s!.updates!} label="Actualizarse sola" onset={(v) => { s!.updates = v; save(); }} />{/snippet}{@render row("Actualizarse sola", phone ? "Baja las versiones nuevas con wifi y te pregunta antes de ponerlas." : "Baja las versiones nuevas y las pone al cerrar, o cuando no suena nada y no estás haciendo nada.", fresh)}{/if}
      {#if info}{#snippet ver()}<Btn onclick={readNews}>Novedades</Btn>{#if up.now?.phase === "ready"}<Btn kind="pri" onclick={restart}>{phone ? "Ponerla" : "Reiniciar y ponerla"}</Btn>{:else if up.now && up.now.phase !== "off"}<Btn disabled={["checking", "downloading", "installing"].includes(up.now.phase)} onclick={check}>{up.now.phase === "waiting" ? "Bajarla" : "Buscar"}</Btn>{/if}{/snippet}{@render row(`Versión ${info.version}`, [status(), piece].filter(Boolean).join(" "), ver)}{/if}
    </section>
    {/if}
  </div>
</div>
{/if}
