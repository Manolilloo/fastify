# Fastify en Android

Usa el mismo motor (`crates/`) y la misma interfaz (`ui/`) que la de Windows. Cambian dos piezas:

| Pieza | Windows | Android |
|---|---|---|
| Abrir una canción | `yt-dlp.exe` | yt-dlp dentro de la app, con Python ([fuente.py](gen/android/app/src/main/python/fuente.py)) |
| Salida de sonido | libmpv por WASAPI | la misma libmpv, por AudioTrack |

- [lib.rs](src/lib.rs) une el motor con Android. El motor vive con el proceso, no con la pantalla.
- [Puente.kt](gen/android/app/src/main/java/app/fastify/Puente.kt) es la única puerta entre Rust y Java.
- [Musica.kt](gen/android/app/src/main/java/app/fastify/Musica.kt) mantiene la música con la pantalla apagada: servicio, pantalla de bloqueo, auriculares y llamadas.

## La interfaz

Se compila aparte con `vite build --mode movil` y sale en `ui/dist-movil`. La de escritorio no carga nada de esto:

- `ui/src/lib/device.ts` dice si es el móvil (`phone`). Se decide al compilar.
- `ui/src/movil/` tiene lo que solo existe ahí: pestañas de abajo, minirreproductor, modo cine y gestos.
- `ui/src/styles/10-movil.css` adapta el resto. Sin cristal, máscaras ni sombras que se muevan: es lo que daba tirones.

## Compilar

`bash movil/compila.sh x86_64` para el emulador o `arm64` para un móvil. Con `final` detrás sale la versión firmada, que es la que se instala.

La firma se hace con `~/.fastify/android.p12` y su clave, `~/.fastify/android.clave`. Están fuera del proyecto y no se suben. **Hay que guardar una copia de las dos:** sin ellas, una versión nueva no se puede instalar encima de la anterior.

Todo lo que hace falta está en `herramientas/` (no se sube):

- `rust-android`: Rust con los destinos de Android, aparte del del sistema (`RUSTUP_HOME`).
- `android/jniLibs`: las librerías de la versión 2026-09-17 de [mpv-android](https://github.com/mpv-android/mpv-android/releases), con su huella comprobada.
- `android/bajado/yt-dlp` y `android/ruedas`: el yt-dlp oficial (2026.12.12, huella comprobada) y las piezas que recomienda, de PyPI.

No se usa `tauri android build` porque crea enlaces simbólicos y Windows los pide con el modo desarrollador.

## Lo que falta

- YouTube no deja abrir canciones en el emulador («confirma que no eres un robot»). Falta ver qué pasa en un móvil de verdad.
- No se actualiza sola: hay que instalar el archivo nuevo encima.
