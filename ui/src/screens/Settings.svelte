<!-- Ajustes. Los de aspecto se guardan en este ordenador y se ven al momento. -->
<script lang="ts">
  import { api, app, bytes, coverOf, now } from "../lib/api.svelte";
  import { glass } from "../lib/glass.svelte";
  import { setDelay, words } from "../lib/lyrics.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { smooth } from "../lib/motion";
  import { getView, go, type Place } from "../lib/nav.svelte";
  import { prefs, resetLook, type Prefs } from "../lib/prefs.svelte";
  import { later, toast } from "../lib/toast.svelte";
  import type { Info, Settings } from "../lib/types";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Slider from "../parts/Slider.svelte";
  import Switch from "../parts/Switch.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import AddFolder from "./AddFolder.svelte";
  import type { Snippet } from "svelte";
  let { place: _ }: { place: Place } = $props();
  const SECTIONS = [["look", "Aspecto"], ["motion", "Movimiento"], ["lyrics", "Letras"], ["sound", "Sonido"], ["space", "Espacio y carpetas"], ["app", "La app"]];
  let s = $state<Settings | null>(null), folders = $state<string[]>([]), info = $state.raw<Info | null>(null), at = $state("look");
  const load = async () => {
    s = (await api<Settings>("settings")) ?? null;
    folders = (await api<string[]>("folders")) ?? [];
    info = (await api<Info>("info")) ?? null;
  };
  load();
  const save = () => api("set_settings", { settings: s });
  const src = $derived(now() ? coverOf(now()!, true) : null);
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
  const piece = $derived(!info ? "" : info.audio.Err ? `Falta la pieza del sonido: ${info.audio.Err}` : info.ytdlp.Err ? `Falta la pieza de YouTube: ${info.ytdlp.Err}` : `Pieza de YouTube ${info.ytdlp.Ok}`);
</script>

{#snippet row(t: string, p: string, c: Snippet)}<div class="aj"><div><b>{t}</b>{#if p}<p>{p}</p>{/if}</div>{@render c()}</div>{/snippet}
{#snippet sample(text: Snippet)}<div class="muestra"><canvas {@attach glass(() => src)}></canvas><p>{@render text()}</p></div>{/snippet}

<div class="ajus">
  <nav aria-label="Apartados">{#each SECTIONS as [k, t]}<button aria-pressed={at === k} onclick={() => document.getElementById(`a-${k}`)?.scrollIntoView({ behavior: smooth() })}>{t}</button>{/each}</nav>
  <div>
    <section id="a-look"><h2>Aspecto</h2>
      {#snippet s1()}Así se verá el cristal{/snippet}{@render sample(s1)}
      {#snippet color()}<Tabs tabs={[["cover", "De la portada"], ["fixed", "Fijo"]]} value={prefs.color} label="Color" onpick={set("color")} />{/snippet}{@render row("Color", "De la portada que suena, o siempre el mismo.", color)}
      {#if prefs.color === "fixed"}{#snippet hue()}<div class="tonos" role="group" aria-label="Tono">{#each [25, 55, 90, 145, 195, 255, 300, 350] as h}<button style="--t:{h}" aria-label="Tono {h}" aria-pressed={prefs.hue === h} onclick={() => (prefs.hue = h)}></button>{/each}</div>{/snippet}{@render row("Tono", "", hue)}{/if}
      {#snippet veil()}<span class="val">{pct(1 - prefs.veil)}</span><Slider label="Transparencia" value={1 - prefs.veil} min={0.08} max={0.7} text={pct(1 - prefs.veil)} onset={(v) => (prefs.veil = 1 - v)} />{/snippet}{@render row("Transparencia", "Cuánto se ve la portada por detrás.", veil)}
      {#snippet relief()}<span class="val">{pct(prefs.relief)}</span><Slider label="Relieve del cristal" value={prefs.relief} text={pct(prefs.relief)} onset={set("relief")} />{/snippet}{@render row("Relieve del cristal", "De casi liso a muy acanalado.", relief)}
      {#snippet dense()}<Tabs tabs={[["normal", "Normal"], ["compacta", "Compacta"]]} value={prefs.density} label="Densidad" onpick={set("density")} />{/snippet}{@render row("Densidad", "Compacta enseña más canciones a la vez.", dense)}
      <div style="padding-top:14px"><Btn i="otra" kind="sutil" onclick={() => { resetLook(); toast("Aspecto original"); }}>Dejarlo como venía</Btn></div>
    </section>
    <section id="a-motion"><h2>Movimiento</h2>
      {#snippet mov()}<Tabs tabs={[["sutil", "Sutil"], ["equilibrado", "Equilibrado"], ["expresivo", "Expresivo"]]} value={prefs.motion} label="Animaciones" onpick={set("motion")} />{/snippet}{@render row("Animaciones", "Sutil quita los desplazamientos. Si Windows pide menos movimiento, se usa esta.", mov)}
      {#snippet saver()}<Switch on={prefs.saver} label="Bajo consumo" onset={set("saver")} />{/snippet}{@render row("Bajo consumo", "Sin desenfoques ni relleno palabra a palabra. Para portátiles justos o mientras juegas.", saver)}
    </section>
    <section id="a-lyrics"><h2>Letras</h2>
      {#snippet s2()}<span lang="ja"><ruby>夜<rt>よる</rt></ruby>の<ruby>水族館<rt>すいぞくかん</rt></ruby></span>{/snippet}{@render sample(s2)}
      {#snippet face()}<Tabs tabs={[["normal", "Normal"], ["ancha", "Redonda"], ["serifa", "Con remates"]]} value={prefs.face} label="Tipo de letra" onpick={set("face")} />{/snippet}{@render row("Tipo de letra", "", face)}
      {#snippet size()}<span class="val">{pct(prefs.size)}</span><Slider label="Tamaño" value={prefs.size} min={0.7} max={1.5} text={pct(prefs.size)} onset={set("size")} />{/snippet}{@render row("Tamaño", "", size)}
      {#snippet furi()}<Switch on={prefs.furigana} label="Furigana" onset={set("furigana")} />{/snippet}{@render row("Furigana", "La lectura en kana encima de los kanji.", furi)}
      {#snippet latin()}<Switch on={prefs.latin} label="Letras latinas" onset={set("latin")} />{/snippet}{@render row("Letras latinas", "Cómo suenan el japonés y el coreano, debajo.", latin)}
      {#if s}{#snippet pre()}<Switch on={s!.prefetch_lyrics} label="Buscar la letra de lo que suena" onset={(v) => { s!.prefetch_lyrics = v; save(); }} />{/snippet}{@render row("Buscar la letra de lo que suena", "Aunque no la estés mirando, para que esté lista al abrirla.", pre)}{/if}
    </section>
    <section id="a-sound"><h2>Sonido</h2>
      {#snippet dev()}<Btn onclick={out}><span class="corta" style="max-width:260px">{speaker}</span></Btn>{/snippet}{@render row("Sale por", "", dev)}
      {#snippet late()}<span class="val">{Math.round(words.delay)} ms</span><Slider label="Retraso de la salida" value={words.delay} max={600} step={0.02} text="{Math.round(words.delay)} milisegundos" onset={(v) => (words.delay = Math.round(v / 10) * 10)} ondone={() => setDelay(words.delay)} />{/snippet}
      {@render row("Retraso de esta salida", "Los auriculares Bluetooth suenan un poco tarde. Muévelo hasta que la letra vaya con la voz; se recuerda para cada salida.", late)}
    </section>
    <section id="a-space"><h2>Espacio y carpetas</h2>
      {#if s}{#snippet cache()}<span class="val" style="min-width:70px">{bytes(s!.cache_mb * 2 ** 20)}</span><Slider label="Memoria de lo escuchado" value={s!.cache_mb} min={100} max={8192} text={bytes(s!.cache_mb * 2 ** 20)} onset={(v) => (s!.cache_mb = Math.round(v / 50) * 50)} ondone={save} />{/snippet}{@render row("Memoria de lo escuchado", "Guarda lo último que ha sonado para no volver a pedirlo. Las descargas van aparte.", cache)}{/if}
      {#if info}{#snippet clear()}<Btn disabled={!info!.cache_bytes} onclick={async () => { const n = info!.cache_bytes; await api("clear_cache"); await load(); toast(`${bytes(Math.max(0, n - (info?.cache_bytes ?? 0)))} libres`); }}>Vaciarla</Btn>{/snippet}{@render row(info.cache_bytes ? `Ocupa ${bytes(info.cache_bytes)} ahora` : "Está vacía", "", clear)}{/if}
      {#each folders as f (f)}{#snippet rm()}<Bi i="x" t="Dejar de usar la carpeta" onclick={() => dropFolder(f)} />{/snippet}{@render row(f, "", rm)}{/each}
      <div style="padding-top:14px"><AddFolder i="suma" onadd={load}>Añadir carpeta</AddFolder></div>
    </section>
    <section id="a-app"><h2>La app</h2>
      {#if s}{#snippet tray()}<Switch on={s!.close_to_tray} label="Seguir en la bandeja" onset={(v) => { s!.close_to_tray = v; save(); }} />{/snippet}{@render row("Al cerrar, seguir en la bandeja", "La música no se corta al cerrar la ventana.", tray)}{/if}
      {#snippet bring()}<Btn i="baja" onclick={() => go("import")}>Traer listas</Btn>{/snippet}{@render row("Traer listas de otra app", "", bring)}
      {#snippet hist()}<Btn onclick={() => later("Historial borrado", "borra", async () => { await api("clear_history"); await api("forget_search", { id: null }); }, () => {})}>Borrarlo</Btn>{/snippet}{@render row("Lo que has buscado y escuchado", "Solo está en este ordenador. De ahí sale Inicio.", hist)}
      {#if info}<div class="aj"><div><b>Versión {info.version}</b><p>{piece}</p></div></div>{/if}
    </section>
  </div>
</div>
