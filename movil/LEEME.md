# Fastify en Android (prueba)

Es una prueba de si se puede, no una app terminada. Usa el mismo motor (`crates/`) y la misma interfaz (`ui/`) que la de Windows. Cambian dos piezas:

| Pieza | Windows | Android |
|---|---|---|
| Abrir una canción | `yt-dlp.exe` | yt-dlp dentro de la app, con Python ([fuente.py](gen/android/app/src/main/python/fuente.py)) |
| Salida de sonido | libmpv por WASAPI | la misma libmpv, por AudioTrack |

- [lib.rs](src/lib.rs) une el motor con Android. El motor vive con el proceso, no con la pantalla.
- [Puente.kt](gen/android/app/src/main/java/app/fastify/Puente.kt) es la única puerta entre Rust y Java.
- [Musica.kt](gen/android/app/src/main/java/app/fastify/Musica.kt) mantiene la música con la pantalla apagada: servicio, pantalla de bloqueo, auriculares y llamadas.

## Compilar

`bash movil/compila.sh x86_64` para el emulador o `arm64` para un móvil. Todo lo que hace falta está en `herramientas/` (no se sube):

- `rust-android`: Rust con los destinos de Android, aparte del del sistema (`RUSTUP_HOME`).
- `android/jniLibs`: las librerías de la versión 2026-09-17 de [mpv-android](https://github.com/mpv-android/mpv-android/releases), con su huella comprobada.
- `android/bajado/yt-dlp` y `android/ruedas`: el yt-dlp oficial (2026.12.12, huella comprobada) y las piezas que recomienda, de PyPI.

No se usa `tauri android build` porque crea enlaces simbólicos y Windows los pide con el modo desarrollador.
