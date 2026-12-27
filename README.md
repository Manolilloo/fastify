<p align="center"><img src="docs/media/cabecera.svg" alt="El logo de Fastify, un botón de reproducir con el sonido moviéndose alrededor, y el nombre, que se ilumina como la letra de una canción" width="100%"></p>

**Fastify es un reproductor de música para Windows.** Buscas una canción y suena, gratis, sin anuncios y sin crear una cuenta. La música sale de YouTube Music; las letras, de LRCLIB. Está hecho para uso propio y de unos amigos.

<p><img src="docs/media/buscar.webp" alt="Se busca «yoasobi» y salen sus canciones; después se busca «karol g», se pone PROVENZA y la app cambia de color" width="100%"></p>

## La letra, palabra por palabra

<p><img src="docs/media/letra.webp" alt="El modo cine con PROVENZA, de KAROL G: a la izquierda, la portada; a la derecha, el texto se ilumina palabra por palabra mientras suena" width="100%"></p>

El modo cine llena la ventana con la portada y la letra, que se ilumina al ritmo de la voz. Se abre con `Ctrl+↑`.

- **Va palabra a palabra cuando la letra trae esos tiempos.** Si solo los trae por verso, se ilumina el verso entero.
- **Pulsa un verso** y la canción salta hasta él.
- **Si algo está mal, se arregla:** puedes elegir otra letra, corregirla o ajustar el retraso de unos auriculares Bluetooth.

<p><img src="docs/media/japones.webp" alt="El modo cine con アイドル, de YOASOBI: texto en japonés con la lectura encima de cada kanji y la pronunciación en letras latinas debajo" width="100%"></p>

El japonés sale con la lectura encima de los kanji y la pronunciación debajo; el coreano, con su pronunciación. También puedes dejar solo la versión romanizada.

## Se tiñe con lo que suena

<p><img src="docs/media/inicio.webp" alt="La pantalla de Inicio pasa del morado al rojo, al azul y al gris al poner canciones de YOASOBI, Bad Bunny, NewJeans y Daddy Yankee" width="100%"></p>

El fondo, los botones y el texto toman el color de la portada. Inicio reúne lo último que has puesto, tus mezclas y canciones parecidas a las que te gustan.

- **Sigue sola:** al acabar una canción suelta, viene otra parecida.
- **Ventana pequeña** con `Ctrl+M`, siempre a la vista mientras haces otra cosa.
- **En la bandeja:** cierras la ventana y la música no se corta. Funciona con las teclas multimedia.

## Un ecualizador que se dibuja

<p><img src="docs/media/ecualizador.webp" alt="El ecualizador: el ratón dibuja la curva de un trazo y después elige dos preajustes" width="100%"></p>

Arrastra un punto o dibuja la curva entera de un trazo. Se abre con `Ctrl+E`.

- **Diez bandas**, preajustes de serie y los que guardes tú.
- **Baja el volumen lo justo** cuando subes mucho una banda, para que no distorsione.
- **Dolby Atmos:** si lo tienes activado en Windows, Fastify le entrega los ocho canales que pide. YouTube Music da estéreo, así que sus canciones suenan envolventes, pero no son mezclas Atmos.

## Tu música, la que ya tienes

- **Trae tus listas** de YouTube con su enlace, o de Spotify con un archivo CSV de Exportify o TuneMyMusic. Lo dudoso te lo pregunta.
- **Descarga** canciones, álbumes y listas para oírlos sin conexión.
- **Abre carpetas del ordenador** y mezcla tus archivos con lo demás.

## A tu gusto

<p><img src="docs/media/ajustes.webp" alt="Ajustes de aspecto: fondo, desenfoque, opacidad, color, tamaño y esquinas" width="100%"></p>

Fondo, desenfoque, color, tamaño, esquinas, tipo de letra, cantidad de movimiento y qué partes salen en Inicio. Todo se ve al momento.

## Instalar

Fastify es para Windows 11. El instalador trae todo lo que hace falta y no pide permisos de administrador.

1. Abre `Fastify_0.1.0_x64-setup.exe`. De momento no se descarga de aquí: te lo pasa quien te haya enseñado la app.
2. No lleva firma digital, así que Windows puede avisar de que no lo reconoce. Si te fías de quien te lo pasa, pulsa **Más información** y **Ejecutar de todas formas**.
3. Para desinstalarla, ve a Configuración › Aplicaciones. Tu música y tus listas se conservan, salvo que marques que se borren.

No se actualiza sola: para poner una versión nueva, abre su instalador encima.

## Tus datos

Tu biblioteca, tus listas, el historial y las descargas se guardan en `%LOCALAPPDATA%\propio.musicplayer` y no salen de tu ordenador. No hay cuentas ni servidor propio.

Fastify se conecta con:

| Servicio | Para qué | Qué recibe |
|---|---|---|
| YouTube Music | Buscar, escuchar, portadas y sugerencias | Lo que buscas y pones, sin iniciar sesión |
| LRCLIB | Letras | El título y el artista |
| GitHub | Buscar una vez al día una versión nueva de yt-dlp | Nada tuyo |

## Lo que aún falla

- Si haces muchas búsquedas muy seguidas, YouTube puede frenar la conexión. La app espera unos minutos y sigue sola.
- Con una conexión muy lenta, algunas canciones no abren.
- Depende de YouTube: si cambia algo, puede dejar de sonar hasta que yt-dlp se ponga al día. Tus archivos, tus listas y las descargas siguen funcionando.
- Mandar archivos Dolby Atmos intactos a un receptor o una barra de sonido está hecho, pero sin probar con un equipo real.

## Para desarrolladores

La lógica está en Rust y no sabe nada de la interfaz, hecha con Svelte 5 sobre Tauri 2. Las dos hablan por una lista cerrada de [órdenes y eventos](docs/API.md).

Hacen falta [Rust](https://rustup.rs) con las herramientas de C++ de Visual Studio y [Node.js](https://nodejs.org).

```powershell
# Descarga yt-dlp y libmpv y comprueba su huella
powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1

# Compila y abre la app, con los datos en la carpeta del proyecto
.\abrir.cmd

# Pruebas
cargo test --workspace
npm --prefix ui run check

# Crea el instalador en target\instalador\release\bundle\nsis
powershell -ExecutionPolicy Bypass -File scripts\instalador.ps1
```

<details>
<summary>Cómo está organizado</summary>

| Carpeta | Qué hay |
|---|---|
| `crates/core` | Tipos comunes |
| `crates/sources` | YouTube Music y yt-dlp, en una sola pieza sustituible |
| `crates/audio` | Caché por tramos, libmpv y ecualizador |
| `crates/lyrics` | Letras, japonés y coreano |
| `crates/library` | Biblioteca en SQLite |
| `crates/engine` | Cola, descargas y todo lo que une lo anterior |
| `crates/keys` | Teclas multimedia de Windows |
| `crates/cli` | La lógica desde la consola, para probarla sin ventana |
| `src-tauri` | La ventana y la bandeja |
| `ui` | La interfaz |
| `diseno` | Los tres diseños entre los que se eligió |

El [estado del proyecto](docs/ESTADO.md) recoge lo medido, lo probado y lo que falta. Los clips usan canciones reales, pero el texto que sale en el modo cine es nuestro, no su letra: [así se graban](docs/ESCENAS.md).

</details>

## Créditos y licencia

Con [yt-dlp](https://github.com/yt-dlp/yt-dlp), [mpv](https://mpv.io), [LRCLIB](https://lrclib.net), [Lindera](https://github.com/lindera/lindera), [Tauri](https://tauri.app) y [Svelte](https://svelte.dev). Las fuentes Geist y Google Sans Flex tienen [licencia OFL](ui/src/fonts/OFL.txt).

El código de Fastify tiene [licencia MIT](LICENSE).

Fastify no tiene relación con YouTube, Google, Spotify ni Dolby, ni con el framework Fastify para Node.js. Las portadas y los nombres de las canciones que se ven aquí son de sus dueños. Reproducir YouTube fuera de sus aplicaciones va contra sus condiciones de uso: úsalo para ti, bajo tu responsabilidad, y apoya a los artistas que escuchas.
