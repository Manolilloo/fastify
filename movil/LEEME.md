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

### Para que no dé tirones

En un móvil de 120 Hz (Xiaomi 24090RA29G, WebView 159) el JavaScript de la página va a 60 cuadros por segundo, pero lo que anima la gráfica (`element.animate` y CSS con `transform` y `opacity`) va a 120. Por eso:

- `ui/src/movil/viaje.ts` calcula entero el viaje del modo cine al soltar el dedo y se lo da a la gráfica.
- Nada de variables CSS que cambien en cada cuadro, ni `filter:blur` animado.
- Lo que el cine tapa sigue pintado: esconderlo obliga a pintarlo entero al empezar a bajar el dedo.
- `MainActivity.kt` pide el modo de pantalla con más Hz.
- `ui/src/movil/pintor.ts` pinta el fondo en otro hilo, en un cuadro de 168 píxeles de ancho y 24 veces por segundo, con el velo y los golpes ya dentro: la pantalla se rellena una vez y no cinco. Se entrega con `bitmaprenderer`; un lienzo `2d` del otro hilo sale en blanco en Android.
- La página solo se rehace cuando hace falta. Lo que la obliga a hacerlo en cada cuadro, y por eso no se usa aquí: retrasos en transiciones y animaciones (`transition-delay`, `animation-delay`), animar `border-radius`, animar algo que no se ve o que una regla con `!important` pisa, `inert` en una pantalla grande y `[marca de la raíz] … > *`, que recalcula la app entera.
- Mientras se abre, se cierra o se arrastra el modo cine (`stage.moving`), el fondo espera, el videoclip se funde con la portada y no se cambian los colores de la app.

Para medir: `FASTIFY_MIRA=1 bash movil/compila.sh arm64 final` deja conectarse por cable a la página con la misma firma. Esa no se reparte. Los cuadros de verdad salen de `dumpsys SurfaceFlinger --latency`; `requestAnimationFrame` engaña, porque se queda en 60. Con música, contar solo los cuadros del gesto: antes y después el fondo va a 24 a propósito.

## Discord

La tarjeta es la misma que en el PC (`crates/discord`); aquí la lleva el Social SDK (`movil/src/discord.rs`), que habla con la app de Discord del móvil. Nadie vincula su cuenta ni da permisos. El ajuste nace apagado y, hasta que se enciende, la pieza ni se carga. El SDK necesita una pantalla de la app antes de conectar (`Puente.presenta`); sin ella se cierra todo. Sigue con la pantalla apagada. En pausa se suelta la conexión para no tener Discord despierto. El micrófono y el Bluetooth que pide el SDK para las llamadas se quitan en `AndroidManifest.xml`.

En Android, Discord puede dar un nombre de relleno («Discord User») en lugar de la cuenta. No se enseña: Ajustes dice solo que está conectado.

## Actualizaciones

Es `crates/update`, como en el PC: la misma clave, su propia ficha (`fastify-android.json`) y `Fastify-Android.apk`. Con wifi se baja sola; con datos, avisa y espera a que se pida. Rust comprueba firma y huella, y `Version.kt` se la da a Android, que exige además que el APK lleve la firma de siempre. La primera vez, Android pide permiso para instalar desde Fastify.

Android 12 o posterior deja ponerla sin preguntar. HyperOS (Xiaomi, Redmi, POCO) no: la cancela con «Permission denied» después de pasar por Play Protect, y no enseña nada. Ahí se pregunta desde el principio, y en otra marca que haga lo mismo, a partir del primer fallo. Play Protect puede salir igual: eso lo decide Google. Probado el 1-1-2027 en un Redmi con HyperOS 3.

Para probarlas: `FASTIFY_PRUEBA_ORIGEN` y `FASTIFY_PRUEBA_CLAVE` al compilar apuntan a otro sitio y otra clave. `scripts/version.ps1` las quita.

## Compilar

`bash movil/compila.sh x86_64` para el emulador o `arm64` para un móvil. Con `final` detrás sale la versión firmada, que es la que se instala.

La firma se hace con `~/.fastify/android.p12` y su clave, `~/.fastify/android.clave`. Están fuera del proyecto y no se suben. **Hay que guardar una copia de las dos:** sin ellas, una versión nueva no se puede instalar encima de la anterior.

Todo lo que hace falta está en `herramientas/` (no se sube):

- `rust-android`: Rust con los destinos de Android, aparte del del sistema (`RUSTUP_HOME`).
- `android/jniLibs`: libmpv y FFmpeg sin partes GPL, que se bajan de la [acción de GitHub](../.github/workflows/libmpv-android.yml) que los compila (`gh run download -n libmpv-lgpl-arm64-v8a`). Son las versiones de mpv-android 2026-09-17. Las suyas ya hechas llevan GPL y no se pueden repartir junto a la pieza de Discord.
- `discord/discord_partner_sdk.aar`: el [Discord Social SDK](https://docs.discord.com/developers/discord-social-sdk) para C++, 1.10 o posterior (probado con el 1.11.25943). Se baja con una cuenta de desarrollador y sus condiciones no dejan repartirlo suelto, solo dentro de la app. Sin él todo compila igual y no sale la opción de Discord.
- `android/bajado/yt-dlp` y `android/ruedas`: el yt-dlp oficial (2026.12.12, huella comprobada) y las piezas que recomienda, de PyPI, menos mutagen, que es GPL y aquí no hace falta.

No se usa `tauri android build` porque crea enlaces simbólicos y Windows los pide con el modo desarrollador.

## Lo que falta

- YouTube no deja abrir canciones en el emulador («confirma que no eres un robot»). En un móvil de verdad, sí.
- Android cierra la app al actualizarla y no deja abrirla sola: sale un aviso para volver a ella.
