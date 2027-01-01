# Comandos y eventos

La interfaz solo habla con la lógica por aquí. La lista vive en [`crates/engine/src/api.rs`](../crates/engine/src/api.rs); lo que no esté en ella se rechaza.

## Cómo se llama

```ts
await invoke("api", { request: { cmd: "seek", args: { ms: 30000 } } });
```

`args` se omite si la orden no lleva datos. Todo error llega así, con un texto listo para enseñar:

```json
{ "kind": "offline", "message": "…" }
```

| `kind` | Qué ha pasado |
|---|---|
| `offline` | Sin conexión |
| `transient` | Fallo pasajero |
| `rate_limited` | Nos piden ir más despacio |
| `unavailable` | Esa canción ya no se puede poner |
| `outdated` | YouTube ha cambiado y la herramienta es vieja |
| `missing` | Falta yt-dlp o libmpv |
| `fatal` | Lo demás, incluida una orden mal escrita |

## Inicio

| Orden | Datos | Devuelve |
|---|---|---|
| `home` | | Todo lo de la pantalla (abajo), sin esperar a la red |
| `searched` | `query`, `track`: la canción elegida, o `null` si solo se ha buscado | |
| `forget_search` | `id`, o `null` para olvidarlas todas | |
| `heard` | `limit`, para cada clase | Lo mismo que `home.heard`, para «ver todo» |
| `colors` | `covers`: direcciones de portada, 200 como mucho | `{ dirección: "#rrggbb" }` con los que ya se saben |

`home` devuelve:

| Campo | Qué es |
|---|---|
| `searches` | `[{ id, query, song, at }]`, 12 como mucho, lo último primero. `song` es `null` si no se eligió nada |
| `heard` | Lo escuchado, lo último primero y mezclado: `{ type: "song", at, song }`, `{ type: "album", at, album: { id, name, artist, cover, color } }` o `{ type: "playlist", at, playlist }`. Hasta 20 de cada clase |
| `most_heard` | Las 12 que más ha puesto en el último mes, con dos escuchas como mínimo |
| `groups` | Lo recomendado, repartido en filas y en el orden en que se enseñan (abajo) |
| `suggestions` | Las canciones nuevas sin repartir: `[{ track, because, color }]`, 60 como mucho. `because` es `{ id, title, artist }`, la canción de la que viene, o `null` si es de lo más escuchado en general |
| `suggested_at`, `refreshing` | Cuándo se hicieron (Unix, en segundos) y si se están renovando ahora |

Cada grupo es `{ kind, title, because, items }`. `title` ya viene escrito, y `because` es la canción de la que sale o `null`.

| `kind` | Qué lleva | Tarjetas |
|---|---|---|
| `mixes` | «Tu mezcla», con lo suyo y lo nuevo por turnos, y hasta 6 más, cada una a partir de una canción suya | `mix` |
| `because` | «Porque te gusta X». Hasta 6 grupos, repartidos entre los demás | `track` |
| `artists` | Artistas que no conoce y que pegan con lo suyo. Hasta 10 | `artist` |
| `again` | Guardadas que no suenan desde hace dos semanas o nunca. Otras cada día | `song` |
| `albums` | Discos de los artistas que más pone. Hasta 20 | `album` |
| `from_artists` | Lo más escuchado de esos artistas que aún no tiene | `track` |
| `new_albums` | Discos de los artistas por descubrir | `album` |
| `popular` | Lo más escuchado ahora | `track` |

| Tarjeta (`type`) | Datos | Qué hace |
|---|---|---|
| `track` | `track`, `color` | `song_page { track }` o `play_track` |
| `song` | `song` | `song_page { song }` o `play` |
| `album` | `album`: `{ id, title, artist, kind, year, cover }`, `color` | `album { id }` |
| `artist` | `artist`: `{ id, name, cover }`, `color` | `artist { id }` |
| `mix` | `mix`: `{ id, title, subtitle, covers, tracks }`, `color`. `subtitle` dice quién sale; `covers`, hasta 4 portadas | Se abre con lo que ya trae y se pone con `play_tracks` |

Un grupo con pocas cosas no sale. Alguien sin nada guardado ve solo `popular`.

- **Las búsquedas las apunta la interfaz**, no `search`: así no se guarda cada letra al escribir. Se llama a `searched` al dar a buscar y otra vez, con `track`, al elegir una. Ni un texto ni una canción salen dos veces.
- **Álbumes y listas** salen en lo escuchado si `play` o `play_tracks` llevan `from` (ver «Sonar»). Cuentan cuando se ha escuchado de verdad una de sus canciones.
- **Las sugerencias** se renuevan solas al pedir `home`, cada 8 horas como mucho; con menos de 6 canciones de las que partir, desde la primera hora si hay alguna más. Son 22 peticiones a YouTube como mucho, espaciadas y con lo ya abierto guardado. Llega el evento `home` tres veces: canciones y mezclas primero; discos de sus artistas después; artistas nuevos al final. Mientras, `refreshing` es verdadero y se ve lo anterior. Sin red se quedan las últimas y no se reintenta en 15 minutos.
- No se sugiere lo que ya tiene o ha escuchado, ni directos ni remixes, ni más de dos de un artista. Una sugerencia desaparece en cuanto se escucha o se guarda.
- Se ponen con `play_tracks`, como cualquier ficha.
- `clear_history` borra también las sugerencias, porque salen de ahí.

### Color de las portadas

Las canciones, álbumes, listas y sugerencias llevan `color`: `"#rrggbb"`, con contraste de 4,5 o más sobre cualquier fondo igual o más oscuro que `#1c1c1c`, así que vale para texto. Es `null` hasta que se calcula. Lo que devuelve `home` y la canción que suena se calculan solos; para lo demás (resultados de búsqueda, un álbum) se pide con `colors`. Cada portada se mira una sola vez. Una en blanco y negro da un gris neutro.

## Buscar

| Orden | Datos | Devuelve |
|---|---|---|
| `search` | `query`, `kind`: `songs` `videos` `albums` `artists` `playlists` | `{ tracks, albums, artists, playlists }`, solo con lo pedido. Una lista pública es `{ id, title, author, views, cover }`; `views` es un texto como `"2.8M"`, o `null` |
| `album` | `id` | `{ album, tracks }` |
| `artist` | `id` | `{ artist, top, all_songs, albums, singles, videos, listeners, about }`. `listeners` («32.8M») y `about` pueden faltar |
| `clip` | `song` | `{ duration_ms, synced }` si el artista tiene un videoclip suyo, o `null`. La imagen, sin sonido, está en `http://clip.localhost/<id>`, a trozos. Nunca da error: es un adorno |
| `song_page` | `song`: su número, o `track`: su ficha | Todo lo de la pantalla de una canción (abajo) |
| `online_playlist` | `link`: enlace o `id` de lista | `{ id, title, cover, tracks, unavailable, saved }`. Se guarda con `import_link { link: id }`; `saved` es su número en la biblioteca si ya está, o `null` |
| `remember` | `tracks` | Números de canción, en el mismo orden |

Repetir una petición contesta al momento, sin ir a YouTube: las búsquedas se recuerdan 10 minutos; las listas, una hora; los artistas, un día; los álbumes, un mes. Lo ya abierto se ve también sin red, tenga el tiempo que tenga.

`song_page` contesta al instante con lo que se sepa y pide el resto por detrás. Con cada parte que llega sale el evento `song_page` con `song`, el número: se vuelve a pedir y ya está. Son 3 peticiones a YouTube como mucho, la primera vez.

| Campo | Qué es |
|---|---|
| `song` | La canción, ya con `id`: vale para `like`, `save`, `lyrics`... Mirarla no la guarda en «Biblioteca» |
| `plays` | Veces que se ha escuchado |
| `album` | `{ id, title, artist, kind, year, cover }` o `null`. `kind` vacío y `year` nulo mientras no se saben; sin `id` no se puede abrir |
| `album_tracks` | Las canciones de ese álbum, con ella dentro |
| `artists` | `[{ id, name, cover }]`, todos. Solo el primero lleva foto |
| `artist_songs`, `artist_albums` | Lo más escuchado del primer artista, sin ella, y sus discos (`id`, `title`, `artist`, `kind`, `year`, `cover`) |
| `similar` | Hasta 20 fichas parecidas, sin otras versiones |
| `loading` | Falta algo y está en camino |
| `problem` | `{ kind, message }` si no ha podido llegar. A partir del minuto, pedirla otra vez lo reintenta |

Se pone con `play_track`, o con `play` y su número.

Una **ficha** (`Track`) viene de fuera y no tiene número. Una **canción** (`Song`) ya está en la biblioteca, tiene `id` y puede tener varias fuentes. `remember` convierte una en otra; no la guarda en «Biblioteca».

## Sonar

| Orden | Datos |
|---|---|
| `player` | Devuelve el estado (abajo) |
| `queue` | Devuelve `{ index, items: [{ uid, song, auto }], searching }` |
| `play_track` | `track`. Pone una canción suelta y detrás música parecida. Devuelve su número. Es lo que toca al darle a reproducir en un resultado de búsqueda, una sugerencia o la pantalla de una canción |
| `play` | `songs`, `start`: posición por la que empezar, o `null`; `from` (opcional): de dónde salen, `{ type: "playlist", id }` o `{ type: "album", id }` |
| `play_tracks` | `tracks`, `start`, `from` |
| `enqueue` / `enqueue_tracks` | `songs` / `tracks`, `next`: detrás de la actual o al final |
| `toggle` `pause` `resume` `next` `previous` `stop` | `stop` vacía la cola |
| `seek` | `ms` |
| `volume` | `value`: de 0 a 1 |
| `shape` | `song`. La silueta de la canción para la línea de tiempo: 200 fuerzas de 0 a 255. `null` si aún no ha llegado entera, así que se vuelve a pedir; lista vacía si no se puede medir. Tarda medio segundo y se calcula una vez por canción |
| `pulse` | `song`. Para moverse con ella: `{ bass, bands, lift }`, cada valor una letra de «0» (0) a «o» (63). `bass`: cuarenta por segundo, lo que empujan el bombo y el bajo. `bands`: veinte veces por segundo, seis seguidos, lo que empuja cada parte del sonido de 130 a 3800 Hz, de lo grave a lo agudo. `lift`: una por segundo, lo arriba que está la canción. `null` y vacío, como `shape` |
| `mute` `shuffle` | `on` |
| `repeat` | `mode`: `off` `all` `one` |
| `jump` `remove_from_queue` | `uid` |
| `move_in_queue` | `uid`, `to` |
| `clear_upcoming` | |
| `devices` | Devuelve `[{ id, name }]` |
| `set_device` | `id`, o `null` para el predeterminado de Windows |

Estas órdenes vuelven enseguida; el resultado llega por el evento `player`.

### Música parecida

Con el ajuste `autoplay`, la cola no se acaba: cuando quedan menos de 4 canciones por delante se añaden unas 20 del mismo estilo. Vale para todo lo que se ponga: una canción, un álbum o una lista.

- **`auto: true`** en la cola: la ha puesto la app. Van siempre al final; lo que se añade con `enqueue` queda delante. Moverla con `move_in_queue` la hace del usuario.
- **`searching`**: se están buscando. Llega el evento `queue` al empezar y al acabar. Tarda uno o dos segundos desde que suena la canción.
- `has_next` es verdadero aunque la cola parezca acabarse. `next` espera a que lleguen, con la actual sonando.
- No salen directos, remixes, versiones, títulos iguales a otro de la cola ni lo escuchado hace poco. Entre dos del mismo artista van otros tres, si los hay.
- Una canción que se pasa de largo no pide nada. Repetir la cola (`all`) quita lo automático.
- Sin red, sigue con lo que ya esté en el PC, primero del mismo artista. Si no hay nada, para sin error.

### Estado

| Campo | Qué es |
|---|---|
| `status` | `stopped` nada puesto · `loading` abriendo · `playing` · `paused` · `waiting` parada por un fallo pasajero, seguirá sola |
| `song`, `uid`, `duration_ms`, `has_next` | La actual |
| `clock` | `{ position_ms, at_ms, rate }`. La posición se calcula sola: `position_ms + (Date.now() − at_ms) × rate`. No llega un evento por segundo |
| `volume`, `muted`, `shuffle`, `repeat` | |
| `device`, `device_missing` | El elegido, y si está desconectado (suena por el predeterminado) |
| `problem` | `{ kind, message }`: por qué está parada o a qué espera |

## Biblioteca

| Orden | Datos | Devuelve |
|---|---|---|
| `songs` | `text`, `liked`, `limit`, `offset` | Canciones, las últimas primero |
| `song` | `id` | Canción o `null` |
| `like` / `save` | `id`, `on` | |
| `correct` | `id`, `field`: `title` `artists` `album`, `value` (vacío quita la corrección) | |
| `recent` | `limit` | Últimas escuchadas |
| `clear_history` | | |

Cuenta como escuchada a los 30 segundos o a la mitad, lo que llegue antes.

## Listas

| Orden | Datos |
|---|---|
| `playlists` | Devuelve `[{ id, name, count, duration_ms, cover, color, origin, to_review }]` |
| `playlist` | `id`. Devuelve `[{ item, song }]`; `item` es el sitio, no la canción |
| `create_playlist` | `name`. Devuelve el número |
| `rename_playlist` / `delete_playlist` | `id`, `name` / `id` |
| `add_to_playlist` | `id`, `songs` |
| `remove_from_playlist` | `item` |
| `move_in_playlist` | `item`, `to` |

## Importar

| Orden | Datos | Devuelve |
|---|---|---|
| `import_file` | `name`, `data`: el archivo en base64 | `[{ playlist, name, total, skipped }]` |
| `import_link` | `link`: lista de YouTube | `{ playlist, name, total, skipped }` |
| `import_progress` | `playlist` | `{ total, pending, added, review, missing }` o `null` |
| `retry_import` | `playlist` | cuántas vuelve a buscar: las dudosas y las que no aparecieron. Si vino de Spotify, relee antes sus nombres |
| `cancel_import` | `playlist` | |
| `review` | | `[{ id, playlist, playlist_name, entry, candidates }]` |
| `accept_review` | `item`, `track` | |
| `dismiss_review` | `item` | |

Las canciones de un archivo se buscan en segundo plano, despacio a propósito, y siguen por donde iban tras un cierre.

## Descargas

Para escuchar sin conexión. Van aparte de la caché: nada de aquí se borra sin pedirlo. Un álbum o una lista se descargan pasando todas sus canciones; las fichas de internet, antes por `remember`.

| Orden | Datos | Devuelve |
|---|---|---|
| `download` | `songs`, `force` | `{ fits, added, already, estimated_bytes, free_bytes }` |
| `downloads` | | `{ paused, problem, used_bytes, free_bytes, items: [{ song, state, bytes, size, error }] }` |
| `pause_downloads` | `on` | |
| `cancel_downloads` | `songs` (`null`, todas) | |
| `delete_downloads` | `songs` | |

- Lo que se descarga entra en la biblioteca. Las canciones de un álbum se juntan por `song.album`, en el orden en que se pidieron.
- `fits` falso: no cabe y no se ha apuntado ninguna. Con `force` se apuntan igual, pero siempre queda 1 GB libre: al llegar ahí, la cola espera.
- `state` es `queued`, `done` o `failed`. Una fallida se reintenta con `download` y se quita con `cancel_downloads`, que nunca toca las terminadas.
- `problem` dice por qué espera la cola: sin red, YouTube nos frena, sin sitio... Sigue sola.
- Se baja una cada vez, con 15 segundos como mínimo entre dos canciones. La pausa y la cola sobreviven a un cierre.
- Una canción descargada tiene `offline: true` y su portada está en `http://cover.localhost/<id>`.

## Archivos propios

`folders`, `add_folder { path }` (devuelve `{ added, updated, removed, unreadable, total }`) y `remove_folder { path }`.
Los `.mka`, `.webm`, `.ac3`, `.eac3`, `.ec3` y `.thd` entran con el nombre del archivo y sin duración: no se saben leer sus etiquetas.
La portada incrustada de una canción propia está en `http://cover.localhost/<id>`. `cover` ya trae esa dirección en canciones, listas, álbumes y mezclas: no aparecen rutas del disco. `colors` también la acepta.

## Letras

| Orden | Datos | Devuelve |
|---|---|---|
| `lyrics` | `song` | La letra (abajo), buscándola si hace falta |
| `lyrics_options` | `song`, `title`, `artist` (los dos `null`: lo que encuentra sola; si no, se busca justo eso, y un artista vacío es cualquiera) | Otras letras posibles, con `trusted` |
| `choose_lyrics` | `song`, `option`: una de las anteriores | La letra |
| `lyrics_text` | `song` | La letra en LRC, para corregirla |
| `write_lyrics` | `song`, `text`: LRC o sin tiempos; vacío, ninguna | La letra |
| `reset_lyrics` | `song` | La automática otra vez |
| `lyrics_offset` | `song`, `ms` | |
| `ear` | | `{ available, on, state, percent, problem, fine }`. `state`: `off` `downloading` `ready` `failed`. `available` es falso en el móvil y en procesadores sin AVX2 |
| `set_ear` | `on` | Lo mismo. Escucha en este ordenador lo que suena y lo siguiente, y la letra pasa a traer medido el tiempo de cada palabra. La primera vez baja el modelo, de 31 MB |
| `set_ear_fine` | `on` | Lo mismo. «Máxima precisión»: aparta antes la voz de la música, en la gráfica. Necesita `ear` encendido. En `fine`: `{ available, gpu, gpu_gb, on, state, percent, problem, size_mb, kept_mb, song, waiting }`; `available` pide una gráfica de 6 GB, `song` es la que está afinando y `waiting` dice que hay canciones esperando a que se cierre un juego. Apagarla a media descarga la para, y al volver sigue por donde iba |
| `forget_ear_fine` | | Lo mismo. La apaga y borra lo descargado |
| `fix_reading` | `song`, `text`, `reading` (vacío quita la corrección) | La letra |
| `device_delay` / `set_device_delay` | `device` / `device`, `ms` | Retraso propio de unos auriculares |

La letra es `{ song, source, sync, guessed, heard, language, instrumental, lines, offset_ms, chosen }`. `sync` mide lo que hay de verdad: `none` `line` `phrase` `word` `syllable`.
`heard` dice que los tiempos de `words` salen de escuchar la canción aquí: `sync` pasa a `word`. Si la letra no casa con lo que suena, se queda como estaba. La escrita a mano no se toca.
`guessed` dice que los tiempos de `words` están calculados: la letra solo traía los de cada línea. No se guardan, y la interfaz los pinta con un borde suave.
`source` es `lrclib`, `youtube` o la del archivo propio. Se busca en ese orden: archivo, LRCLIB con tiempos, YouTube Music, LRCLIB sin tiempos.
Cada línea es `{ start_ms, end_ms, text, words: [{ text, start_ms, end_ms }], extra, reading }`, y `reading` es `{ latin, pieces: [{ text, latin, ruby: [{ base, reading }], corrected }] }`.

Momento de una línea en la canción: `start_ms + offset_ms + retraso del dispositivo`.

## Ecualizador

Diez bandas, ±12 dB. Todas las órdenes devuelven la misma vista, así que no hace falta volver a pedirla.

| Orden | Datos |
|---|---|
| `equalizer` | |
| `set_equalizer` | Solo lo que cambia: `enabled`, `preset` (su `id`), `preamp`, `bands` (las diez) |
| `save_equalizer_preset` | `name`: guarda lo que hay puesto. Con `id`, encima de uno suyo |
| `rename_equalizer_preset` | `id`, `name` |
| `delete_equalizer_preset` | `id`. Lo que suena no cambia |

| Campo de la vista | Qué es |
|---|---|
| `enabled` | Encendido. Se puede elegir y mover con él apagado: no suena hasta encenderlo |
| `bands`, `preamp` | Lo que ha puesto el usuario, en dB |
| `preset` | El `id` del preajuste que coincide con lo puesto, o `null` si lo ha tocado a mano |
| `gain` | Lo que cambia de verdad el volumen, en dB: `preamp`, o menos si así se pasaría del máximo |
| `frequencies`, `range` | El centro de cada banda en Hz (31,25 a 16.000) y el tope, 12 |
| `presets` | `[{ id, name, preamp, bands, custom }]`: 11 de serie y detrás los suyos (`custom: true`) |

- **Se puede llamar a `set_equalizer` en cada movimiento del ratón.** Se oye en unas dos décimas y llega al valor sin saltos: 12 dB tardan medio segundo. Se guarda solo cuando deja de moverse.
- **No satura:** el volumen baja lo que suba la curva entera, que puede ser más que la banda más alta porque las vecinas se suman. Por eso `preamp` hacia arriba solo se nota si la curva baja. Conviene enseñar `gain` para que se entienda.
- Los nombres no se repiten, sin distinguir mayúsculas. Los de serie no se cambian ni se borran. Los errores traen un `message` listo para enseñar.
- Apagado, el ecualizador no está en la cadena de sonido.
- Es el mismo para todas las salidas de audio.

## Cómo suena, y Dolby Atmos

`sound` devuelve `{ playing, spatial }`. Solo dice lo comprobado.

| `playing` (`null` si no suena nada) | Qué es |
|---|---|
| `codec` | `opus`, `flac`, `eac3`, `truehd`… |
| `channels`, `layout` | Los del archivo: 2 y `stereo`, 6 y `5.1`… |
| `atmos` | El propio archivo lleva la marca de Dolby Atmos |
| `direct` | Va sin tocar a un equipo que lo descodifica: ni ecualizador ni volumen ni silencio de la app |
| `out_channels` | Canales que se entregan a Windows, o `null` si no hay salida o va directo |

`spatial` es lo que Windows aplica a la salida elegida: `off`, `atmos_headphones`, `atmos_home_theater`, `atmos_speakers`, `dts`, `windows_sonic`, `other` (uno que no conocemos) o `unknown` (no lo ha dicho).
No hay aviso cuando se cambia en Windows: pedirlo al abrir la pantalla.

Lo que se puede decir, y lo que no:

| Situación | Verdad |
|---|---|
| `atmos: false` y `spatial: atmos_*` | «Windows aplica Dolby Atmos a tu salida.» La canción **no** es Atmos. Es siempre el caso de YouTube Music, que da estéreo |
| `atmos: true`, `direct: false` | «El archivo lleva Dolby Atmos y suena en `layout`.» Las alturas no se separan: van dentro de esos canales |
| `atmos: true`, `direct: true` | «Dolby Atmos, sin tocar hacia tu equipo.» Desactivar volumen y ecualizador |
| `atmos: false`, `spatial: off` | No nombrar Atmos |

**`atmos_direct`** (ajuste, apagado de serie): manda sin tocar los archivos propios con Dolby Atmos (E-AC-3 y TrueHD) a un receptor, tele o barra. Vale desde la siguiente canción. Mientras suenan, los demás programas se quedan sin esa salida. Si el equipo no lo acepta, la canción suena normal y con su ecualizador. Con auriculares no sirve de nada.

**`surround`** (`off`, `soft`, `wide`; apagado de serie): reparte lo que está en estéreo. No es Dolby Atmos. Si Windows aplica sonido espacial a la salida, le llega la canción en 7.1 (`out_channels: 8`) y la coloca él; si no, se abre el estéreo. Lo que ya trae más de dos canales no se toca. Se oye al momento; si se cambia el sonido espacial en Windows, vale desde la siguiente canción.

**`even`** (encendido de serie): todas las canciones suenan igual de fuertes, a −9 LUFS. Cada una se mide una vez, al llegar entera al disco; si ya está sonando, llega a su sitio en segundo y medio.

**`max_volume`** (de 0,1 a 1; 0,5 de serie): cuánto suena con el volumen al máximo. 1 es sin rebajar nada.

**`discord`** (encendido de serie): con Discord abierto en el mismo ordenador, el perfil dice «Escuchando Fastify» con la canción y un botón que abre el proyecto en GitHub. El número de la aplicación, que es público, está en `DISCORD_APP` (`src-tauri/src/main.rs`); vacío, ni se conecta ni sale el ajuste. En Android nace apagado. La orden `discord_who` (fuera de esta API, como `has_discord`) dice si contesta: `{ state: "on" | "missing" | "silent", name, user }`; en Android, sin nombre.

**`import_link`** acepta listas y álbumes públicos de Spotify, sin cuenta: lee los nombres de su página para insertar y los busca como los de un archivo. Enseña 100 como mucho: `capped` avisa de que pueden faltar.

## Ajustes

`settings`, `set_settings { settings: { cache_mb, close_to_tray, prefetch_lyrics, autoplay, atmos_direct, surround, max_volume, even, discord, updates } }`, `clear_cache` e `info` (versiones, tamaño de la caché, si YouTube nos ha frenado y cómo se abrió la biblioteca).

## Actualizaciones

Van fuera de `api`: son órdenes propias de la ventana, como sus botones.

| Orden | Qué hace |
|---|---|
| `update_state` | Devuelve el estado: `phase`, y según cuál, la versión, lo descargado o el fallo |
| `update_check` | Busca ahora |
| `update_restart` | Cierra la app, pone la versión descargada y la vuelve a abrir |

`phase` es `off` (sin clave de firma), `idle`, `checking`, `current`, `downloading`, `ready`, `installing`, `manual` (hay una nueva, pero esta copia no está instalada) o `error`. Cada cambio llega por el evento de ventana `update`, no por el canal `mp`. Con el ajuste `updates` quitado solo se busca a mano. Lo descargado se pone también al cerrar la app.

## Perfil y amigos

Van aparte de `api`, con `invoke("friends", { request: { cmd, args } })`. Los errores llegan igual. Habla con el servicio de [`servicio/`](../servicio/README.md).

| Orden | Datos | Devuelve |
|---|---|---|
| `state` | | Lo último que se sabe, sin red: `{ me: { code, name }, friends, received, sent }`, con `me` nulo si no hay perfil. `null` si esta copia no tiene servicio |
| `refresh`, `create`, `rename`, `add`, `accept`, `decline`, `cancel`, `remove` | `name` o `code` | Lo mismo, recién traído |
| `find` | `code` | `{ code, name, relation }`: `me`, `friend`, `received`, `sent` o `none` |
| `erase` | | Todo vacío |

Cada persona es `{ code, name, at }`. La interfaz pregunta al abrir, al volver a la ventana y cada tres minutos mientras está a la vista.

## Eventos

Todos llegan por el canal `mp`, con `type`. Perder uno no rompe nada: se puede volver a preguntar.

| `type` | Datos | Cuándo |
|---|---|---|
| `player` | `state` | Cambia algo de lo que suena |
| `queue` | | Cambia la cola: pedirla con `queue` |
| `sound` | | Cambian los canales, el Dolby Atmos o la forma de salir: pedirlo con `sound` |
| `devices` | `devices` | Se enchufa o desenchufa una salida |
| `notice` | `code`: `skipped` `replaced` `tool_updated` `download_lost` (se bajará otra vez), `title`, `message` | Algo que contar sin parar la música |
| `library` | | Cambian canciones, listas o historial |
| `import` | `playlist` | Avanza una importación |
| `downloads` | | Cambia la cola de descargas: pedirla con `downloads` |
| `download` | `song`, `bytes`, `size` | Avanza una descarga |
| `lyrics` | `song` | Ya está la letra de esa canción, o se han afinado sus tiempos |
| `ear` | | Ha cambiado cómo va el oído de las letras |
| `song_page` | `song` | Ha llegado algo más de esa pantalla: pedirla con `song_page` |
| `home` | | Hay sugerencias o búsquedas nuevas, o la renovación ha fallado: pedirlo con `home` |
| `colors` | `colors`: `{ dirección: "#rrggbb" }`, o `song:<id>` si la portada va dentro del archivo | Colores recién calculados, en tandas |

## Jams

`invoke("jam", { request: { cmd, args } })`: `state`, `open` (la propia, con lo que esté sonando), `join { code }`, `leave`, `control { open }` y `kick { code }` (estas dos, solo quien la lleva). Devuelve la vista `{ phase, me, host, open, people: [{ code, name, here }], by }`; `phase` es `off`, `joining`, `on` o `lost`, y `by` dice quién ha puesto cada `uid` de la cola.

El evento `jam` trae `{ type: "view", view }`, `{ type: "did", code, name, what, title, n, mine }`, `{ type: "no", message }` o `{ type: "bye", message }`. La pantalla se guía por el evento: la respuesta de la orden puede ser más vieja.

Mientras se está dentro, las órdenes de siempre de `api` (poner, pausa, saltar, cola) van a la jam. `shuffle` y `repeat` fallan. Al salir vuelve la cola propia, en pausa y donde estaba.
