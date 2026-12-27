# Reproductor musical: evaluación técnica

27 de diciembre de 2026. Sin una línea de código escrita: solo análisis.

Cada afirmación importante lleva su nivel:
**[C]** comprobado hoy en tu código, en tu PC, en la API o en la fuente oficial ·
**[R]** recomendación mía · **[S]** suposición o experiencia general, por comprobar.

## Veredicto

**Aprobado con cambios.** Decisión tomada tras la primera versión: reproductor completo desde cero, con catálogo grande y gratis e importación de listas, para uso propio y de unos amigos.

1. **Las letras son lo que lo distingue**, pero la app es un reproductor completo.
2. **El catálogo sale de YouTube Music**, como en Limusic o Kopuz. Funciona, va contra las condiciones de YouTube y se rompe cada cierto tiempo: va aislado en su propia pieza.
3. **Svelte 5 en lugar de React.**
4. **5 crates en lugar de 11 módulos**, sin plugins dinámicos.
5. **El objetivo de RAM sube a 180–250 MB** con la ventana abierta, y baja a 40–60 MB en la bandeja.

---

## A. Evaluación general

### Lo que ya tienes hecho

| Proyecto | Lo que he visto en el código [C] | Qué sirve aquí |
|---|---|---|
| **Aurion** | Python + pywebview (WebView2), JavaScript sin framework, GSAP, unos 937 KB de JS y 354 KB de CSS | Es tu experiencia más cercana. `core/palette.py` saca colores de portadas en OKLab: se porta a Rust tal cual |
| **Framelay** | Rust + Direct2D, 17 crates, unas 28.000 líneas. `provider-api` tiene prioridad, tiempo máximo y errores separados en temporal, perdido y fatal | El patrón de proveedores. El actualizador firmado con «todo o nada» y parada tras dos fallos |
| **ACTUALISALO** | Rust + Slint, 6 crates, unas 20.000 líneas | Ya sabes lo que cuesta una interfaz nativa en Rust |
| **Glaz** | Lua, shader GLSL y LINE Seed JP | El cristal hecho con shader y una fuente japonesa con licencia libre |
| **Moni** | Solo he mirado su ficha de GitHub, no el código: app Android con el motor de Moonlight | Nada directo |

No he encontrado React, Tauri ni un motor de audio propio en los cuatro que he revisado. Serían terreno nuevo.

### Complejidad, de mayor a menor

1. Catálogo de terceros: no por el código, sino porque no lo controlas.
2. Letras: encontrar la versión correcta y saber si sus tiempos son buenos.
3. Romanización japonesa.
4. Audio: sin cortes entre canciones, cambios de dispositivo y un reloj fiable.
5. Personalización «extrema»: cada opción multiplica lo que hay que probar.

### Qué lo diferencia de verdad

Menos de lo que parece, y conviene saberlo antes de empezar:

- **Limusic** es Rust + Tauri, tiene letras por palabra de nueve fuentes, editor propio y se actualiza solo en Windows. Nació en julio de 2026 y tiene 2.600 estrellas. [C]
- **Nuclear** ya enseña letras con furigana y traducción. [C]
- **AMLL** es un componente web de letras al estilo de Apple Music, muy trabajado. [C]

Lo que no he visto reunido en ninguno: **japonés y coreano como ciudadanos de primera** (original, lectura y traducción animados juntos), **honestidad sobre la calidad de los tiempos** y **funcionar sobre cualquier reproductor**. Ese es tu hueco.

### Riesgos

| Riesgo | Probabilidad | Impacto |
|---|---|---|
| Que la fuente de música se rompa o la prohíban | Muy alta si dependes de YouTube | Mata la app |
| Quedarse en un reproductor genérico a medias | Alta | Alto |
| Letras mal emparejadas o con tiempos falsos | Alta, ya la he visto | Medio |
| Animaciones que se comen la GPU | Media, ya te pasa en Aurion (ver G) | Medio |

---

## B. Stack

| Decisión | Elección [R] | Por qué | Descartado |
|---|---|---|---|
| Escritorio | **Tauri 2** | Núcleo en Rust y libertad visual web. Instalador y actualizador incluidos | **Electron**: trae su propio Chromium y no aporta nada aquí. **Slint/GPUI/Direct2D**: gastan mucho menos, pero letras con ruby, mezcla de alfabetos, blur y temas te costarían semanas que en CSS son horas |
| Interfaz | **Svelte 5 + TypeScript** | Compila a DOM directo, con poco código en ejecución. Más cerca de tu JavaScript actual | **React**: válido, pero su modelo de renderizado estorba en una vista que cambia 60 veces por segundo, y no lo usas ya. **Sin framework**: `anime_view.js` ya va por 89 KB; diez pantallas así no se mantienen |
| Animación | **CSS y WAAPI por defecto, GSAP para coreografías** | Lo sencillo corre en el compositor. GSAP ya lo dominas y es gratis | GSAP para todo |
| Audio | **libmpv**, detrás de una interfaz tuya | Con música por red gana: Opus, WebM, saltos y reconexión ya resueltos. Es lo que usa Limusic y conoces mpv por Glaz | **Rodio + Symphonia**: más ligero, pero Opus necesita un añadido y la red la harías tú. Es el plan B. **Motor propio sobre CPAL**: no |
| Datos | **SQLite con `rusqlite`, WAL y FTS5** | Un usuario, un proceso | ORM |
| Letras | **DOM propio**, fuera de la reactividad de Svelte | Control total del karaoke | AMLL: es AGPL-3.0 y tiene un solo mantenedor activo, que pide relevo |

**Tauri frente a Electron en RAM:** no te decidas por eso. En Windows los dos usan Chromium y no he encontrado una medida rigurosa que demuestre una gran diferencia. La ventaja de Tauri aquí es Rust y el tamaño del instalador.

**Audio, por qué no Symphonia de entrada [C]:** Symphonia marca Opus sin decodificador propio (hace falta el adaptador `libopus`) y AAC sin reproducción continua. MP3, FLAC y Vorbis sí la tienen.

**GSAP [C]:** su licencia gratuita permite tu uso. Prohíbe herramientas de animación sin código que compitan con Webflow, que no es el caso.

### Comunicación entre Rust y la interfaz

| Qué | Cómo |
|---|---|
| Play, buscar, cambiar ajustes | Comandos |
| Cambios de estado (canción, cola, pausa) | Eventos pequeños |
| Progreso de escaneo, visualizador | Canales; el visualizador en binario y a 30 Hz como mucho |
| Portadas | Protocolo propio con miniaturas en disco. Nunca en base64 |
| **Posición de la canción** | **No se envía 60 veces por segundo.** Rust manda un ancla y la interfaz calcula el resto |

La documentación de Tauri avisa de que los eventos no están pensados para baja latencia ni mucho volumen, y recomienda canales. [C]

---

## C. Ecosistema musical

### La respuesta incómoda

**No existe una forma autorizada de tener el catálogo de Spotify gratis y sin anuncios.** Los proyectos que lo ofrecen usan la API interna de YouTube o yt-dlp. Que sea privado y sin ánimo de lucro no lo cambia.

### Proyectos analizados [C]

| Proyecto | Tecnología | Estrellas | Licencia | Qué aprender |
|---|---|---|---|---|
| **Kernl** (la que usas) | Electron + React + youtubei.js, según un análisis ajeno de su versión 1.0.811 | — | Cerrada, que yo haya visto | Buscador, listas de Spotify y YouTube, letras. **Su música sale de YouTube** |
| Spotube | Kotlin | 51.600 | AGPL-3.0 | Todo el contenido llega por plugins |
| Pear Desktop | TypeScript | 34.300 | MIT | Extensión sobre un reproductor web |
| Nuclear | TypeScript y algo de Rust | 19.200 | AGPL-3.0 | **Capacidades declaradas** por proveedor; primero busca candidatos y resuelve el audio al ir a sonar |
| Echo | Kotlin | 3.700 | Propia | Extensiones en móvil |
| Limusic | Rust + Tauri + libmpv | 2.600 | GPL-3.0 | Orden configurable de fuentes de letras |
| Kopuz | Rust + GPUI | 2.100 | EUPL-1.2 | Reproductor como servicio, con ventanas como clientes |
| Sunder | Rust + Tauri + Svelte 5 + Rodio | 24 | AGPL-3.0 | Casi tu mismo stack: buena referencia de viabilidad |

Puedes estudiarlos todos. Copiar código AGPL, GPL o EUPL te obliga con su licencia.

El README de Sunder dedica una parte entera a los errores 403 cuando YouTube bloquea y a actualizar yt-dlp. Ese es el mantenimiento que heredarías.

### Fuentes, clasificadas

| Fuente | Tipo | Realidad | Decisión [R] |
|---|---|---|---|
| **Tus archivos** | Abierta | Sin límites | **v1** |
| **Lo que suena en Windows** | API oficial del sistema | Título, posición, duración y controles de otras apps. Responde en tu PC [C]; falta probarla con Spotify | Extra, después de la v1 |
| **Subsonic (Navidrome)** | Abierta | Tu música o la de un amigo, en streaming. Según Kopuz, Bandcamp ofrece tus compras así en beta | **v1.1** |
| **Audius** | API gratuita | Ha respondido sin clave [C]. Catálogo independiente | v1.1 |
| **Jamendo** | Gratuita con límites | Solo uso no comercial, y prohíbe el modo sin conexión [C] | v2 |
| **Spotify oficial** | Condiciones estrictas | Premium, 5 usuarios como máximo y SDK no comercial [C]. Sin probar en WebView2 | Solo para importar listas, y mejor por CSV |
| **SoundCloud** | Condiciones estrictas | **Prohíbe mezclar su contenido con el de otros servicios** en una misma experiencia [C] | No encaja con tu idea |
| **librespot** | Comunitaria | Exige Premium y su propio README dice que Spotify probablemente lo prohíbe [C] | No |
| **YouTube por InnerTube o yt-dlp** | **No autorizada** | Los términos prohíben el acceso automatizado y la descarga sin permiso, y las normas de su API prohíben separar el audio [C] | **v1, por decisión tuya**, con las precauciones de abajo |

**Ojo con Ko-fi:** Jamendo considera comercial cualquier compensación económica. Un botón de donaciones en esta app podría sacarte de «no comercial» con Jamendo y con Spotify. Consúltalo antes de ponerlo.

### Catálogo completo: cómo se hace

1. **Buscar** en YouTube Music: canciones, álbumes, artistas y portadas.
2. **Resolver** el audio al ir a sonar, y el de la siguiente por adelantado. Los enlaces caducan en unas horas: no se guardan.
3. **Reproducir** con libmpv.

Aurion ya busca en YouTube y resuelve sus vídeos con yt-dlp (`core/youtube_catalog.py`, `core/youtube_media.py`): el terreno lo conoces. [C]

**Precauciones**

- **yt-dlp como programa aparte**, actualizable sin sacar versión nueva de la app. Es lo que más se romperá.
- **Sin iniciar sesión.** Así no arriesgas tu cuenta de Google.
- **Cada uno desde su PC**, sin servidor tuyo que reparta música.
- Sin donaciones, y sin saltarse DRM ni usar cuentas ajenas.
- **yt-dlp y libmpv, solo de su origen oficial** y comprobando la huella del archivo: son lo único ajeno que se ejecuta.
- Si YouTube falla, siguen funcionando tus archivos, listas y letras.

### Importar listas

| Origen | Cómo |
|---|---|
| **YouTube Music** | Enlace de la lista pública. Directo |
| **Spotify** | Archivo exportado (CSV). Su API exige Premium y admite 5 usuarios como máximo |
| **Otros** | CSV o M3U |

Cada canción se busca por ISRC si lo hay y, si no, por título, artista y duración. Lo dudoso va a una lista «Revisar» en vez de colar un directo o una versión cambiada. **El 90 % es creíble, pero está sin medir**: se comprueba en la fase 0 con una lista tuya.

### Extra para más adelante: «Lo que suena»

Windows ofrece a cualquier app la sesión multimedia activa. Tu app podría poner la letra y los colores a lo que suene en Spotify o en el navegador.

Límite por medir: cada app refresca la posición a su ritmo, y de eso depende si llega para karaoke o solo para líneas.

### Gestor de fuentes

- **Capacidades declaradas**: `buscar`, `reproducir`, `controlar`, `explorar`. La interfaz esconde lo que no haya.
- **Tiempo máximo por fuente** (unos 3 s) y resultados según llegan. Una fuente caída no frena a las demás.
- **Errores** con tu esquema de Framelay: temporal, no disponible, sin sesión, fatal.
- **Prioridad**: archivo local, después servidor propio, después catálogos abiertos.
- **Deduplicar**: ISRC → identificador de MusicBrainz → título y artista normalizados con duración de ±3 s. *Live*, *remix*, *English ver.* e *instrumental* **nunca** se fusionan.
- **Metadatos**: etiquetas del archivo, luego MusicBrainz y Cover Art Archive. Lo que corrijas a mano manda siempre.

---

## D. Motor de letras

### Lo que he comprobado en LRCLIB

Su API ya devuelve `hasWordSync` y `lyricsfile`, un formato con tiempos por palabra. Pero **la marca no es de fiar**:

| Prueba con 23 canciones populares | Resultado |
|---|---|
| Con letra por línea | 23 |
| Sin ninguna marca de palabra | 5 (アイドル, うっせぇわ, 白日, 봄날, Celebrity) |
| Marcadas, y con palabras de verdad | 12 |
| **Marcadas, pero con la línea entera como una sola «palabra»** | **3** (Lemon, 夜に駆ける, 怪物) |
| Marcadas, sin revisar | 3 |

Más cosas que he visto:

- En japonés, «palabra» suele ser **frase**: 紅蓮華 trae 2,4 trozos por línea; Ditto, 6,3.
- Buscar «yoasobi idol» devuelve primero la **versión inglesa**, de 213 s en vez de 226. Emparejar por duración es obligatorio.
- Tras unas 20 peticiones seguidas en paralelo respondió 429. Caché permanente y una petición por canción.
- Son éxitos conocidos: con música menos popular la cobertura será menor.
- No he visto campos de traducción ni de romanización.

La **base TTML de AMLL** añade letras por palabra revisadas y con licencia CC0. Sirve de segunda fuente. Las letras siguen teniendo derechos de autor aunque la base sea abierta: guárdalas en tu PC y no las repartas con la app.

### Calidad medida, no declarada

```rust
enum Sync {
    Syllable, Word, Phrase, Line,     // reales, medidas al importar
    Estimated { from: Box<Sync> },    // calculada por nosotros
    None,
}
```

Al importar se cuentan los trozos por línea y se asigna el nivel. Un solo trozo por línea es `Line`, diga lo que diga la marca. La interfaz enseña siempre el nivel, y lo estimado **se anima distinto**: un barrido suave por la línea, nunca palabra a palabra fingiendo precisión.

### Recorrido

```
canción → búsqueda (LRCLIB, AMLL, .lrc junto al archivo)
        → puntuación (duración, artista, idioma, nivel medido)
        → formato común → lectura → traducción → SQLite → vista
```

### Lecturas

| Idioma | Herramienta | Fiabilidad |
|---|---|---|
| **Coreano** | Reglas de la romanización revisada, en Rust | Alta: es algorítmico. Cuidado con los cambios de sonido entre sílabas |
| **Japonés** | **Lindera** con IPADIC (10 MB comprimido) para la lectura, y de kana a rōmaji por tabla | Media. Las canciones usan lecturas inventadas que ningún diccionario acierta |
| **Chino** (futuro) | Pinyin por diccionario | Media, por los caracteres con varias lecturas |

UniDic pesa 46 MB comprimido; solo si IPADIC falla demasiado con tu música. **Hace falta corrección a mano desde el primer día**: clic en una palabra, escribir la lectura y que quede guardada para esa canción.

### Traducción

Servicio de traducción con tu propia clave, o modelo local más adelante. La letra entera de una vez para no perder el contexto, guardada para siempre y marcada como automática. Es opcional: la app no puede depender de ella.

### Karaoke

1. **Reloj.** Rust envía `{posición, instante, velocidad, en_marcha}` al empezar, pausar, saltar y cada segundo. La interfaz calcula: `posición + (ahora − instante) × velocidad`.
2. **Latencia.** Se resta el retraso de salida. Con Bluetooth puede ser grande, así que el ajuste se guarda **por dispositivo**, además del de cada canción.
3. **Pintado.** Dos capas de texto por palabra, la de arriba recortada con `clip-path`. Solo se anima la línea activa.
4. **Correcciones.** Si el desvío es menor de unos 80 ms se absorbe poco a poco; si es mayor, salta.
5. **Japonés.** `<ruby>` para el furigana. La lectura se ilumina con el trozo al que pertenece, y no se reparte en sílabas si el dato no existe.

---

## E. Arquitectura

### Módulos

```
┌─────────────── Interfaz (Svelte, se puede destruir) ───────────────┐
│  pantallas · letras · temas                                        │
└───────▲ eventos y canales ───────────────────── comandos ▼─────────┘
┌──────────────────────────── app (Tauri) ───────────────────────────┐
│  estado · cola · ventana · bandeja · teclas multimedia · updater   │
└────┬──────────────┬───────────────┬────────────────┬───────────────┘
   audio         sources          lyrics          library
     └──────────────┴──── core ─────┴────────────────┘
              tipos y contratos, sin dependencias
```

De tus 11 módulos quedan **5 crates y la app**. Listas, búsqueda, metadatos, caché y ajustes viven en `library`, porque comparten base de datos. El actualizador es un plugin de Tauri.

**La decisión que más te da:** el audio vive en Rust y sobrevive a la ventana. Al ir a la bandeja se destruye el WebView entero y la música sigue. Framelay ya lo hace.

### Carpetas

```
crates/
  core/      tipos, errores, traits
  audio/     libmpv, reloj, dispositivos
  sources/   youtube, local, importar
  lyrics/    fuentes, formatos, medida, lecturas
  library/   SQLite, migraciones, escaneo, búsqueda, listas
src-tauri/   comandos, eventos, bandeja, actualizador
ui/
  pantallas/  componentes/  letras/  temas/  movimiento/
pruebas/     audios sin derechos, letras, respuestas grabadas
```

### Datos

```
recording    id, título, artista, álbum, duración, isrc?, mbid?
source_ref   recording_id, fuente, id_externo, calidad, disponible, visto
artist · album · album_track
playlist · playlist_item (posición, recording_id)
lyrics       recording_id, fuente, idioma, nivel_medido, desfase_ms, elegida
lyric_text   lyrics_id, tipo (original | lectura | traducción), automática, contenido
correction   ámbito, clave, valor        ← nunca la pisa una actualización
play_history · setting · http_cache (caducidad)
```

Las listas apuntan a la **grabación**, no a la fuente: si una desaparece, la lista sigue viva.

### Contratos

```rust
trait Source: Send + Sync {
    fn info(&self) -> SourceInfo;                       // id, prioridad, capacidades
    async fn search(&self, q: &Query) -> Result<Vec<Hit>, SourceError>;
    async fn resolve(&self, r: &SourceRef) -> Result<Playable, SourceError>;
}
trait Player {                                          // libmpv; más adelante, la sesión de Windows
    fn command(&self, c: PlayerCommand);
    fn state(&self) -> watch::Receiver<PlayerState>;    // incluye el ancla del reloj
}
trait LyricsSource { async fn find(&self, t: &TrackKey) -> Result<Vec<RawLyrics>, SourceError>; }
```

Las letras solo conocen `Player`: cambiar de motor o añadir «Lo que suena» no las toca. (Es un boceto: para guardar varias fuentes en una lista, los métodos `async` necesitarán `async-trait` o un `enum`.)

- **Plugins:** en la v1 son implementaciones compiladas, activables en ajustes. Cargar código ajeno exige aislamiento, versiones y permisos para una app de unos pocos amigos. Si algún día hace falta, WASM.
- **Hilos:** uno para audio, uno que escribe en SQLite y Tokio para la red. En el hilo de audio no se reserva memoria, ni se bloquea, ni se escribe en disco.
- **Errores:** cada crate con los suyos; la interfaz recibe código, mensaje y si se puede reintentar.
- **Pruebas:** formatos y lecturas con casos reales, incluida la falsa marca de Lemon; fuentes con respuestas grabadas; deriva del reloj en una hora; interfaz con capturas de pocas pantallas.
- **Dependencias:** `Cargo.lock` en el repositorio, `cargo-deny` para licencias y avisos.

---

## F. Diseño

### Identidad

**Cuestiono el glassmorphism como identidad.** Glaz ya es cristal, y es lo que lleva medio GitHub. Tus mejores ideas son objetos: el tomo y el vinilo de Aurion, o la línea que es a la vez búsqueda y progreso.

Propuesta: **la letra es la interfaz**. La tipografía manda, el color sale de la portada y el cristal queda para lo que de verdad flota: la barra y los menús. En reposo la app parece un cartel tipográfico; cuando suena, se mueve con la voz.

### Pantallas

De 10 a **5**: Inicio, Buscar, Biblioteca (artistas, álbumes y listas son vistas suyas), Ajustes y **Escena**, que une reproducción, letra y cola. El modo compacto y el inmersivo son tamaños de Escena, no pantallas nuevas.

### Componentes

Barra de reproducción, portada, fila de canción, rejilla virtualizada, línea de letra, panel, menú, control deslizante y aviso. Nueve bien hechos bastan para la v1.

### Movimiento

| Perfil | Comportamiento |
|---|---|
| Sutil | Fundidos cortos, sin rebote. Se activa solo si Windows pide menos movimiento |
| Equilibrado | Elementos compartidos entre pantallas. Por defecto |
| Expresivo | Coreografías al cambiar de canción y letra con más presencia |
| Bajo consumo | Sin blur ni visualizador; la letra cambia por línea |

Reglas: todo se puede interrumpir, y **nada se mueve en pausa**.

### Personalización

Variables CSS en tres niveles: valores base, significado y componente. En la v1, **cuatro temas buenos y seis controles**: color, transparencia, tipografía, tamaño de letra, densidad y movimiento. Mover paneles libremente queda fuera: es un proyecto entero y suele empeorar el diseño.

---

## G. Rendimiento

### La medida que vale: Aurion en tu PC, hoy

| Parte | Memoria privada |
|---|---|
| Proceso principal (Python) | 81 MB |
| WebView2: GPU | 89 MB |
| WebView2: página | 49 MB |
| WebView2: navegador y otros | 44 MB |
| **Total** | **263 MB** |

WebView2 se lleva **182 MB** antes de contar tu código. Los 80–120 MB que pedías no salen con ninguna interfaz web parecida a la de Aurion.

**Además, su proceso de GPU gastaba el 104 % de un núcleo durante 12 segundos**, con la página al 3 %. No sé qué había en pantalla ni la causa, pero es justo el fallo que hay que evitar aquí.

### Objetivos revisados

| | Tu objetivo | Mi propuesta |
|---|---|---|
| RAM con ventana | 80–180 MB | **180–250 MB** |
| RAM en bandeja, sonando | — | **40–60 MB** (estimado; el motor de Framelay usa 39) |
| CPU en pausa | Casi nula | **< 1 % de un núcleo**, sumando WebView2 |
| CPU con letras | — | < 10 % de un núcleo |
| Inicio hasta poder usarla | < 2 s | < 1,5 s en tu PC, < 3 s en el de tus amigos |
| Controles | < 100 ms | < 50 ms en local; en red manda la conexión |
| Animación | 60 FPS | 60 FPS, con 95 de cada 100 fotogramas por debajo de 16,7 ms |

Tu Ryzen 9800X3D con RTX 5080 lo esconde todo. **Prueba en el peor PC de tus amigos.**

### Cuellos de botella

| Dónde | Solución |
|---|---|
| `backdrop-filter` sobre fondo animado | Portada desenfocada una vez, pequeña y ampliada; blur vivo solo en la barra |
| Capas con `will-change` por todas partes | Solo durante la animación |
| Portadas a tamaño original | Miniaturas de 64, 256 y 640 px generadas en Rust |
| Listas de miles de canciones | Virtualización y páginas por cursor |
| Bucles que siguen en pausa u ocultos | Un único reloj de animación que se apaga |
| Escaneo de biblioteca | Lotes en una transacción y baja prioridad |

**Herramientas:** DevTools de Edge (rendimiento y capas), Administrador de tareas sumando el grupo WebView2, Windows Performance Analyzer para audio y arranque, y **Framelay** para los fotogramas si reconoce la ventana. Siempre en compilación *release* y con 10 minutos de reproducción.

---

## H. Plan

**Las fases están en [PLAN.md](PLAN.md)**: primero toda la lógica, con una interfaz de trabajo, y el diseño al final.

Plazo orientativo: unas seis o siete semanas a tiempo completo [S]. Escribir código no será tu límite: Framelay tiene 28.000 líneas en 14 commits. Lo serán probar, escuchar y pulir.

**Se pospone:** traducción automática, «Lo que suena», Subsonic y Audius (v1.1), visualizador, ecualizador, chino, recomendaciones, paneles móviles, plugins externos y editor de tiempos.

### Actualizaciones

**Tauri Updater basta.** [C] Exige firma y no deja desactivarla, y permite elegir el canal en tiempo de ejecución cambiando la dirección. No he visto que incluya recuperación si la versión nueva no arranca. Añade dos ideas de Framelay:

- parar tras dos fallos seguidos;
- conservar el instalador anterior y ofrecer volver si no arranca. Con copia de la base de datos antes de migrar.

La firma del actualizador **no evita el aviso de SmartScreen**: para eso hace falta un certificado de firma de código. Con pocos amigos, basta con avisarles, como en Aurion.

---

## I. Riesgos y alternativas

**Evitaría**
- Repartir YouTube por todo el código: una sola pieza, sustituible.
- Un motor de audio propio antes de tener una medida que lo pida.
- Fiarme de `hasWordSync`.
- Una clave de API dentro de la app: se puede extraer.

**Simplificaría**
- 11 módulos → 5. 10 pantallas → 5. Personalización total → 4 temas y 6 controles.

**Cambiaría**
- React → Svelte. Rodio → libmpv. Proveedores en la fase 5 → en la 1.

**Si la fase 0 sale mal**

| Falla | Salida |
|---|---|
| La importación acierta poco | Mejor emparejamiento y pantalla «Revisar» antes de seguir |
| La canción tarda demasiado en sonar | Preparar la siguiente por adelantado y hablar con YouTube directamente, como Limusic |
| libmpv pesa o deriva | Rodio + Symphonia con el añadido de Opus |
| Blur por debajo de 60 FPS | Fondo pregenerado, sin blur vivo |

**La alternativa barata:** contribuir a Limusic o personalizar Spotify, que ya tienes con Spicetify. Llegarías antes a escuchar música con letras bonitas. Hazlo tuyo solo si quieres construirlo, que es una razón perfectamente válida.

---

## J. Recomendación final

> **Tauri 2 · Rust · Svelte 5 + TypeScript · CSS/WAAPI + GSAP · libmpv + yt-dlp · SQLite · Lindera · Tauri Updater**

Un reproductor propio, con todo tu catálogo y tus listas, y las mejores letras en japonés y coreano que puedas hacer.

**Por dónde empezar:** por la fase 0 de [PLAN.md](PLAN.md).

---

## Fuentes

**Escritorio y audio:** [Tauri Updater](https://v2.tauri.app/plugin/updater/) · [Tauri: eventos y canales](https://v2.tauri.app/develop/calling-frontend/) · [Rendimiento de WebView2](https://learn.microsoft.com/microsoft-edge/webview2/concepts/performance) · [Symphonia](https://github.com/pdeljanov/Symphonia) · [Rodio](https://github.com/RustAudio/rodio) · [CPAL](https://github.com/RustAudio/cpal) · [Licencia de GSAP](https://gsap.com/community/standard-license/)

**Letras:** [LRCLIB](https://github.com/tranxuanthang/lrclib) · [AMLL](https://github.com/amll-dev/applemusic-like-lyrics) · [AMLL TTML DB](https://github.com/amll-dev/amll-ttml-db) · [Lindera](https://github.com/lindera/lindera)

**Proyectos:** [Kernl](https://kernl.uk/about) · [análisis de Kernl](https://github.com/superbiggamez-crypto/Kernl) · [Limusic](https://github.com/SimoHypers/limusic) · [Nuclear](https://github.com/nukeop/nuclear) · [Kopuz](https://github.com/Kopuz-org/kopuz) · [Sunder](https://github.com/FrogSnot/Sunder) · [Spotube](https://github.com/team-spotube/spotube) · [Echo](https://github.com/brahmkshatriya/echo) · [Pear Desktop](https://github.com/pear-devs/pear-desktop) · [librespot](https://github.com/librespot-org/librespot)

**Condiciones:** [YouTube](https://www.youtube.com/static?gl=ES&template=terms&hl=en) · [Normas de la API de YouTube](https://developers.google.com/youtube/terms/developer-policies-guide) · [Spotify, cambios de febrero de 2026](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security) · [Spotify Web Playback SDK](https://developer.spotify.com/documentation/web-playback-sdk) · [SoundCloud](https://developers.soundcloud.com/docs/api/terms-of-use) · [Jamendo](https://devportal.jamendo.com/api_terms_of_use) · [Audius](https://docs.audius.org/api/)

**No comprobado:** las condiciones de Audius, los límites exactos de Jamendo y MusicBrainz, el Web Playback SDK dentro de WebView2 y la posición que da Spotify a Windows.
