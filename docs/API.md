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

## Buscar

| Orden | Datos | Devuelve |
|---|---|---|
| `search` | `query`, `kind`: `songs` `videos` `albums` `artists` | `{ tracks, albums, artists }` |
| `album` | `id` | `{ album, tracks }` |
| `artist` | `id` | `{ artist, top, all_songs, albums, singles }` |
| `online_playlist` | `link` | `{ id, title, tracks, unavailable }` |
| `remember` | `tracks` | Números de canción, en el mismo orden |

Una **ficha** (`Track`) viene de fuera y no tiene número. Una **canción** (`Song`) ya está en la biblioteca, tiene `id` y puede tener varias fuentes. `remember` convierte una en otra; no la guarda en «Biblioteca».

## Sonar

| Orden | Datos |
|---|---|
| `player` | Devuelve el estado (abajo) |
| `queue` | Devuelve `{ index, items: [{ uid, song }] }` |
| `play` | `songs`, `start`: posición por la que empezar, o `null` |
| `play_tracks` | `tracks`, `start` |
| `enqueue` / `enqueue_tracks` | `songs` / `tracks`, `next`: detrás de la actual o al final |
| `toggle` `pause` `resume` `next` `previous` `stop` | `stop` vacía la cola |
| `seek` | `ms` |
| `volume` | `value`: de 0 a 1 |
| `mute` `shuffle` | `on` |
| `repeat` | `mode`: `off` `all` `one` |
| `jump` `remove_from_queue` | `uid` |
| `move_in_queue` | `uid`, `to` |
| `clear_upcoming` | |
| `devices` | Devuelve `[{ id, name }]` |
| `set_device` | `id`, o `null` para el predeterminado de Windows |

Estas órdenes vuelven enseguida; el resultado llega por el evento `player`.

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
| `playlists` | Devuelve `[{ id, name, count, duration_ms, cover, origin, to_review }]` |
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
La portada incrustada de una canción propia está en `http://cover.localhost/<id>`.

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
| `fix_reading` | `song`, `text`, `reading` (vacío quita la corrección) | La letra |
| `device_delay` / `set_device_delay` | `device` / `device`, `ms` | Retraso propio de unos auriculares |

La letra es `{ song, source, sync, language, instrumental, lines, offset_ms, chosen }`. `sync` mide lo que hay de verdad: `none` `line` `phrase` `word` `syllable`.
Cada línea es `{ start_ms, end_ms, text, words: [{ text, start_ms, end_ms }], extra, reading }`, y `reading` es `{ latin, pieces: [{ text, latin, ruby: [{ base, reading }], corrected }] }`.

Momento de una línea en la canción: `start_ms + offset_ms + retraso del dispositivo`.

## Ajustes

`settings`, `set_settings { settings: { cache_mb, close_to_tray, prefetch_lyrics } }`, `clear_cache` e `info` (versiones, tamaño de la caché, si YouTube nos ha frenado y cómo se abrió la biblioteca).

## Eventos

Todos llegan por el canal `mp`, con `type`. Perder uno no rompe nada: se puede volver a preguntar.

| `type` | Datos | Cuándo |
|---|---|---|
| `player` | `state` | Cambia algo de lo que suena |
| `queue` | | Cambia la cola: pedirla con `queue` |
| `devices` | `devices` | Se enchufa o desenchufa una salida |
| `notice` | `code`: `skipped` `replaced` `tool_updated` `download_lost` (se bajará otra vez), `title`, `message` | Algo que contar sin parar la música |
| `library` | | Cambian canciones, listas o historial |
| `import` | `playlist` | Avanza una importación |
| `downloads` | | Cambia la cola de descargas: pedirla con `downloads` |
| `download` | `song`, `bytes`, `size` | Avanza una descarga |
| `lyrics` | `song` | Ya está la letra de esa canción |
