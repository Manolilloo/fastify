# Plan de Fastify

El porqué de cada decisión está en [ANALISIS.md](ANALISIS.md); si los dos se contradicen, manda este.

## Qué es

Una app de Windows para uso propio y de unos amigos: buscas cualquier canción y suena, gratis y sin anuncios. Importa tus listas y tiene letras muy cuidadas, sobre todo en japonés y coreano. La referencia de uso es Kernl; el diseño será propio.

## Orden

**Primero toda la lógica. El diseño se hace después, con la lógica terminada.**

Mientras tanto hay una **interfaz de trabajo**: fea a propósito, sin animaciones ni tema, solo para usar y probar cada función. Se tirará entera.

Para que eso sea posible:

- La lógica vive en Rust y no sabe nada de la interfaz.
- La interfaz solo habla con ella por una lista cerrada de comandos y eventos, escrita en `docs/API.md`.
- Todo lo que hace la app se puede probar sin ventana.

## Tecnología

| Parte | Elección |
|---|---|
| Escritorio | Tauri 2 |
| Lógica | Rust |
| Interfaz | Svelte 5 + TypeScript |
| Sonido | libmpv |
| Música | YouTube Music y yt-dlp, como programa aparte que se actualiza solo |
| Datos | SQLite |
| Letras | LRCLIB; Lindera para leer japonés |
| Actualizaciones | Tauri Updater |

### Ajustes tras la fase 0

Medido el 27-12-2026; las cifras están en [docs/ESTADO.md](docs/ESTADO.md).

- **Caché de audio propia, por tramos.** Pidiendo la canción de una vez, YouTube la frena a 32 KB/s; por tramos, 1 MB llega en 0,1 s. Además permite aguantar cortes de red y no volver a bajar lo reciente.
- **Sin Deno.** yt-dlp abre los enlaces sin motor de JavaScript y tarda 2,3 s en vez de 3,6 s. Si algún día falla, la app prueba la vía completa.
- **Buscar primero por el código de grabación (ISRC)** cuando la lista importada lo trae.
- **Ritmo limitado y parada automática.** Unas 300 búsquedas en 8 minutos bastaron para que Google frenara la conexión.

## Fases de lógica

| Fase | Qué se construye | Terminada cuando |
|---|---|---|
| **0. Prueba** | Programa de consola: busca una canción, la hace sonar e importa una lista | Hay cifras de aciertos con una lista real de unas 100 canciones y de cuánto tarda en sonar cada una |
| **1. Suena** | Buscar canciones, álbumes y artistas. Cola, aleatorio, repetir, siguiente preparada, volumen, teclas multimedia | 2 horas seguidas sin cortes, cambiando de auriculares a mitad |
| **2. Tu música** | Biblioteca, me gusta, listas, historial, archivos locales. Importar listas de YouTube y Spotify, con lista «Revisar» para lo dudoso. Descargar canciones, álbumes y listas para escuchar sin conexión. Pantalla de Inicio: búsquedas y escuchas recientes, y sugerencias a partir de lo que suena, sin cuenta | Tus listas están dentro y la usas a diario |
| **3. Letras** | Por línea y por palabra, lectura de japonés y coreano, ajuste de desfase, corrección a mano | 20 canciones tuyas revisadas |
| **4. Resistencia** | Fallos de red, vídeos no disponibles, yt-dlp caducado, caché, consumo, bandeja | Se recupera sola de cada fallo provocado y cumple los objetivos de memoria y CPU |

## Después

| Fase | Qué |
|---|---|
| **5. Diseño** | Varias propuestas navegables, elegir una y rehacer la interfaz entera sobre la misma lógica |
| **6. Publicación** | Instalador, actualizaciones firmadas y canal Beta |

## Reglas

- **YouTube en una sola pieza**, sustituible. Si falla, siguen funcionando archivos, listas y letras.
- **Sin iniciar sesión** en Google ni usar cuentas ajenas. Sin saltarse DRM. Sin donaciones.
- **Un solo servicio propio**, el de perfiles y amigos (`servicio/`), decidido por el usuario el 28-12-2026. Es opcional, guarda lo mínimo y la música nunca pasa por él.
- **No usar los servidores ni las claves de Kernl** u otras apps.
- **No copiar código** de proyectos AGPL, GPL o EUPL (Limusic, Kopuz, Nuclear, Sunder). Leerlos para aprender, sí.
- yt-dlp y libmpv, solo de su origen oficial y comprobando la huella del archivo.
- Los enlaces de audio caducan: no se guardan.
- `hasWordSync` de LRCLIB puede ser falso: contar las palabras por línea antes de creerlo. Y no hacer peticiones en ráfaga: responde 429.
- Directos, remixes y versiones en otro idioma nunca se confunden con la original.
- Lo que el usuario corrige a mano no lo pisa ninguna actualización.

## Fuera de la primera versión

Traducción automática, visualizador, sincronizar con el móvil, plugins externos y editor de tiempos.

## Por decidir

- La lista de unas 100 canciones para la fase 0.
