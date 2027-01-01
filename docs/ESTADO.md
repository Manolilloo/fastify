# Estado

Última puesta al día: 1-1-2027. El plan está en [PLAN.md](../PLAN.md); los comandos y eventos, en [API.md](API.md).

Para abrirla: `.\abrir.cmd` desde la carpeta del proyecto. Los datos se guardan en `datos/`, que no va a git.

## Resumen

| Fase | Hecha | Qué falta para darla por terminada |
|---|---|---|
| 0. Prueba | sí, con una lista pública de 100 canciones | Repetirla con la lista del usuario |
| 1. Suena | sí | Cambiar de auriculares con música puesta |
| 2. Tu música | sí, con descargas sin conexión | Meter las listas del usuario y usarla a diario |
| 3. Letras | sí | Que el usuario revise 20 canciones suyas |
| 4. Resistencia | sí | Ver un cambio real de versión de yt-dlp: la descarga desde GitHub ya funciona, pero era la misma versión |
| 5. Interfaz | puesta, con la primera ronda de [retoques](RETOQUES.md) hecha: fondo desenfocado en lugar del cristal de franjas, Inicio nuevo, pantalla de canción y modo cine | Que el usuario la pruebe otra vez, y verla en un PC modesto |

El **ecualizador** se abre desde la barra, desde Ajustes › Sonido o con `Ctrl+E`: una curva que se arrastra por puntos o se dibuja de un trazo, con preajustes de serie y propios. Medido en la app real: 6 ms por fotograma al arrastrar, 184 MB abierto, 314 después de 900 movimientos seguidos y 201 a los ocho segundos.

El **sonido espacial** sale en Ajustes › Sonido con lo que la lógica ha comprobado, y Dolby Atmos solo se nombra cuando lo aplica Windows o lo lleva el archivo. Si un archivo va sin tocar al equipo, el volumen se desactiva y el ecualizador avisa de que no actúa. Ese caso se ha visto solo con datos simulados: falta un receptor, tele o barra con Dolby Atmos.

El **videoclip** de la tarjeta se busca entre los vídeos del artista y solo vale si lo ha subido él. Va mudo y a trozos, y nada se guarda en disco. Medido en la app real a 1280×800: 239 MB en Inicio con el panel, unos 290 en el modo cine sin vídeo y 410 con él. Procesador a 1920×1080: 44-49 % de un núcleo con letra y vídeo (35 % es la letra palabra a palabra), 22 % con el vinilo y 0,6 % en pausa. Se quita en Ajustes o con Bajo consumo.

**Discord** (`crates/discord`) habla con el Discord del mismo ordenador, sin cuenta ni contraseña. El Discord de este PC acepta el número de la aplicación; en el perfil se ve bien. En Android va por el Discord Social SDK: probado en el móvil del usuario, también con la pantalla apagada. Junto al nombre, en la lista de gente, sale el artista.

Los **perfiles y amigos** (`crates/friends` y `servicio/`) están hechos y probados con el servicio en este ordenador y cuatro personas a la vez, también con él caído. El servicio está publicado en Cloudflare desde el 28-12-2026 y contesta en unos 50 ms. Salen con la 0.3.0.

Las **jams** (`crates/jam`, `servicio/src/ronda.js` y el modo `Shared` de `crates/engine`) sirven para escuchar lo mismo a la vez. Por el servicio no pasa música: dice qué canción toca y por dónde va, y cada uno la pone en su PC. Con tres motores de verdad en este ordenador ([a_la_vez.rs](../crates/jam/examples/a_la_vez.rs)) se separan 12 ms al entrar a mitad y entre 0 y 1 ms en lo demás. Con el servicio publicado, por internet, entre 3 y 10 ms, y 52 ms al encadenar sola. Está sin medir entre casas distintas.

La **línea de tiempo** dibuja la silueta de cada canción, medida con una libmpv aparte: 0,4-0,7 s la primera vez. Hasta que llega, es una línea recta. Con ella, Inicio con el panel gasta un 6 % de un núcleo y 276 MB, sonando a 1920×1080. El 105-115 % de un núcleo que da a veces el vinilo sale solo al simular tamaños de ventana con las herramientas de prueba: con 20 cambios de tamaño reales y 8 de canción o pausa no pasó de 31 %.

La interfaz está en `ui/src`: `screens/` (una por pantalla), `frame/` (barra, panel, cola, música y ventana pequeña), `parts/` (piezas que usan todas), `lib/` (datos, acciones y movimiento) y `styles/` (los colores, tamaños y tiempos, en `1-tokens.css`). La ventana va sin el marco de Windows: sus botones, la ventana pequeña y el selector de carpetas son órdenes de `src-tauri`, fuera de la API.

Medida en este PC con una biblioteca pequeña: 187-210 MB en Inicio, 226-242 con la letra puesta y 260-300 tras mucho uso. Al cambiar de pantalla muchas veces seguidas llega a 394 MB y luego baja sola. En pausa no pinta ningún fotograma. Con 12.000 canciones simuladas, la lista rueda a 6 ms por fotograma.

En la **0.8.1** (1-1-2027) la luz del fondo ya no late de serie (`prefs.flash`): le mareaba. El latido viene en Suave, los versos que no tocan se desenfocan según `prefs.haze`, y en pausa las ondas desaparecen. Los atributos de la raíz se ponen en `$effect.pre` (`applyPrefs`): los efectos de dentro van antes que los de fuera, y la letra se medía con el tamaño, la escritura o el tipo anteriores y rodaba a un sitio que ya no era.

El **volumen igualado** (`crates/audio/src/loud.rs`) mide la sonoridad de cada canción una vez (0,5 s) y la guarda. Con 190 canciones, de entre −24 y −4,4 LUFS pasan a entre −10 y −8,3. Frente a ffmpeg, el error típico es de 0,12 dB. Va encendido y se quita en Ajustes › Sonido.

Los **ambientes** (Cristal, Noche y Muro, que por dentro se llama `cartel`) están en `ui/src/lib/mood.ts` y `styles/13-ambientes.css`. No tocan lo que el usuario tenga elegido en Cristal. Hubo un cuarto, Hi-Fi, un Cartel con el título sobre la portada y otro de papel: no le gustaron. Muro (`parts/Wall.svelte` y `parts/Poster.svelte`) lo eligió entre seis muestras: pared inclinada con la portada repetida, quieta en el móvil y con Bajo consumo. Las **ondas** de detrás de la portada (`parts/Waves.svelte`, `lib/waves.ts`, colores en `lib/palette.ts`) las pinta WebGL solo en el ordenador, en Cristal y Noche, con `bands` de `pulse`: son olas suaves e iguales repartidas desde el centro, cortas y pegadas a propósito (unas grandes y sueltas, y otras en punta, no le gustaron), y en pausa no dibujan. El reflejo que recorre la tarjeta al inclinarla es solo del ordenador. El **latido** solo está en Cristal y Noche, y sale de `crates/audio/src/pulse.rs`: cuarenta veces por segundo, lo que empujan los graves de verdad (32-130 Hz), no un compás calculado. Se mide una vez, con la canción entera en el disco (0,2-0,65 s). Lo mueve la gráfica (`lib/pulse.svelte.ts`): a 1600×900, 165 cuadros por segundo sin ninguno lento, y la portada va con lo medido con menos de 10 ms de diferencia.

En el **móvil**, la 0.8.0 pide mucho menos que la 0.7.0. Medido en este PC con el procesador frenado cuatro veces: con la letra entera, de 77 a 27 repasos de la página por segundo, y con Bajo consumo de 68 a 12. Al abrir el modo cine, la espera inicial baja de unos 120 a unos 50 ms con la letra y de 75 a 20 con la portada. Falta verlo en el teléfono del usuario.

Los **enlaces capados** de YouTube, unos 3 de cada 10, dan el principio y luego un 403: se pide otro al momento, hasta ocho. En la prueba sonaron enteras 17 de 17 canciones, 7 de ellas con un enlace malo.

## Instalador

[instalador.ps1](../scripts/instalador.ps1) crea `Fastify_<versión>_x64-setup.exe`, de unos 65 MB (unos 207 instalada). Se instala por usuario, sin permisos de administrador. Lleva yt-dlp y libmpv con sus licencias. El programa va en `%LOCALAPPDATA%\Fastify` y los datos en `%LOCALAPPDATA%\propio.musicplayer`, así que una versión nueva no los toca. La carpeta de datos no lleva el nombre de la app a propósito: si cambia, no se pierde nada.

- **Probado:** lo empaquetado, copiado a otra carpeta y sin datos, se abre, encuentra sus piezas y pone una canción.
- **Instalado de verdad** por el usuario el 28-12-2026 (0.2.0): se abre y va bien.
- **Sin probar:** desinstalar, y otro PC.
- **Falta:** firma digital (Windows avisa al abrirlo).

El **icono** es la F morada. Se dibuja en `src-tauri/icons/icono.svg`; hasta 32 píxeles se usa `icono-pequeno.svg`, con los brazos más separados. De ellos salen `icon.ico` (la de 32 va la primera, que es la que Tauri usa en la ventana y la bandeja) y `docs/media/icono-1024.png`, para Discord.

## Actualizaciones automáticas

`crates/update` busca una versión nueva en las publicaciones de GitHub, comprueba la firma del autor y la huella, la descarga y la pone al cerrar o al pulsar «Reiniciar ahora». Al abrir la nueva, una portada cuenta los cambios de [novedades.json](../ui/src/novedades.json).

- **Probado:** con un servidor, una clave y un instalador de mentira, desde que la encuentra hasta que se cierra y lo ejecuta. También la portada de novedades.
- **Clave creada el 28-12-2026.** La parte pública va en `src-tauri/firma.pub`; la privada está en `%USERPROFILE%\.fastify`, fuera del proyecto. La primera versión publicada es la 0.2.1.
- **Probado por el usuario:** la 0.2.0 instalada pasó sola a la 0.2.1. Desde la 0.2.2 la app pregunta si reiniciar en cuanto termina de descargar, también en el modo cine; espera si se está escribiendo o hay otra ventana abierta, y si se deja para luego se pone al cerrar. [version.ps1](../scripts/version.ps1) ya se ha ejecutado entero: la firma y la huella de la 0.2.0 son correctas, y una ficha alterada se rechaza.
- **En Android** ([Version.kt](../movil/gen/android/app/src/main/java/app/fastify/Version.kt)) la pone el sistema, que pregunta la primera vez. Con datos avisa y no baja nada hasta que se pide.
- La copia del proyecto avisa, pero no se instala sola: eso lo hace la instalada.
- La clave privada se guarda en `%USERPROFILE%\.fastify`, fuera del proyecto. Si se pierde, las copias ya instaladas no aceptarán más versiones.

Para sacar una versión: subir el número en `Cargo.toml`, contar los cambios en `novedades.json`, ejecutar `scripts\version.ps1` y publicar **todo** lo que deja en `target\publicar`, lo de Windows y lo de Android, con la etiqueta `v<versión>`.

## Cifras medidas

Lista de prueba: [100 canciones](../pruebas/lista-100.csv) sacadas de listas públicas (30 japonesas, 20 coreanas, 20 en español, 16 en inglés, 7 directos y 7 remixes). **No es la del usuario.**

| Qué | Resultado |
|---|---|
| Emparejado en YouTube Music | 96 seguras, 4 a «Revisar», 0 errores |
| Comprobadas comparando el sonido con el fragmento oficial | 64 de 64 son la misma grabación. El resto no tiene fragmento o no se ha comprobado |
| Desde que se pulsa hasta que suena | 1,8 s de mediana, 2,1 s nueve de cada diez, 3,1 s la peor (38 canciones, 38 suenan) |
| Hueco entre canciones de la cola | 1 ms |
| Dos horas seguidas con sonido (121 minutos, 30 canciones) | 0 cortes y 1 ms entre canciones. El único hueco mayor, 0,86 s antes de la primera, es de la propia prueba: pregunta la versión de yt-dlp antes de poner música |
| Letras en LRCLIB, con los nombres que da YouTube | 91 de 100 seguras (88 con tiempos y 3 sin ellos), 9 sin letra segura |
| Buscar una canción | 0,35 s de media |
| Letras con tiempos en YouTube Music (29-12-2026) | 33 de 34 canciones pedidas. Se usa cuando LRCLIB no tiene letra segura con tiempos |
| Palabras calculadas, cuando la letra solo trae el tiempo de cada línea | Error de 0,18 s de mediana y 69 % a menos de 0,3 s, en 19 canciones con tiempos reales. A partes iguales eran 0,28 s y 52 % |
| Ajustar la letra al oído (simulado, con un pulso de ±0,12 s) | Acierta el 48 % con un toque, el 91 % con dos y el 99 % con tres |
| Los 15 estilos de letra a 1280×800 | Unos 157 fotogramas por segundo y 42-48 % de un núcleo con letra y fondo |

Probado y descartado para las palabras: alinear por el sonido sin modelo de voz (0,22-0,26 s, peor que el cálculo) y la base de AMLL (2 de 60 canciones).

| Consumo, sumando WebView2 | Medido | Objetivo |
|---|---|---|
| Con ventana, interfaz de trabajo anterior | 102–109 MB | |
| Con ventana, interfaz Cristal | 187-210 MB en Inicio, 226-242 con la letra, 260-300 tras mucho uso, picos de 394 | 180–250 MB |
| En la bandeja | 17 MB parada, 28 MB sonando | 40–60 MB |
| CPU en pausa | 0,00 % de un núcleo en la bandeja, 0,2–0,8 % con la ventana anterior | menos de 1 % |
| CPU sonando | 0,3–1,4 % en la bandeja, 1,6 % con la ventana anterior | |

## Antes y después de optimizar

Con 8.000 canciones y 30.000 escuchas inventadas, alternando la versión de partida y la nueva. Son medianas; el PC tenía otros programas trabajando. Las dos versiones se midieron con la interfaz de trabajo anterior, para comparar solo la lógica: con la interfaz Cristal, el arranque y la memoria son otros.

| Qué | Antes | Después |
|---|---|---|
| Abrir el Inicio, en la ventana | 469 ms | 17 ms |
| Añadir una carpeta de 1.500 canciones | 2,6 s | 0,2 s |
| Ver una cola de 8.000 (sin contar la ventana) | 72 ms | 29 ms |
| Ver la biblioteca entera (sin contar la ventana) | 58 ms | 23 ms |
| Pantalla de información, desde la segunda vez | 312 ms | 0,1 ms |
| Verse la app al abrirla | 526–545 ms | 528–567 ms, igual |
| Desde que se pulsa hasta que suena (5 canciones por versión) | 2,1 s | 2,3 s, dentro de lo que varía |
| Memoria con ventana, sonando | 104 MB | 102 MB, igual |

Además: una letra difícil de encontrar no hace esperar a la siguiente; volver a una canción saltada, a una búsqueda, a un álbum o a un artista no gasta otra petición a YouTube; y la cola solo se escribe en disco cuando cambia. Esto está comprobado con pruebas automáticas, no cronometrado con YouTube.

Probado y descartado: dejar yt-dlp en espera (ahorra 0,25 s por canción y cuesta 45 MB de memoria) y abrir la lógica a la vez que la ventana (casi todo el arranque es de WebView2).

Se mide con [medidas.rs](../crates/cli/examples/medidas.rs), [biblioteca-grande.py](../pruebas/biblioteca-grande.py) y [arranque.mjs](../pruebas/ventana/arranque.mjs), siempre sobre una copia de los datos.

## Ecualizador: el sonido

Medido con tonos generados que pasan por la libmpv de la app ([eq_measure.rs](../crates/audio/src/eq_measure.rs)).

| Qué | Resultado |
|---|---|
| Cada banda a +12 y a −12 dB | error menor de 0,1 dB en las diez |
| Todo al máximo, con un tono de 20 Hz a 20 kHz a tope | llega a 1,001 de 1: baja sola 18,4 dB |
| Arrastrar deprisa, encender y apagar con música puesta | 0 muestras perdidas de 336.000 y sin chasquidos |
| Apagado | sale idéntico, muestra a muestra, y el filtro no está en la cadena |
| Procesador, sonando (sin contar la interfaz) | 0,5–0,9 % de un núcleo apagado, 1,4–1,6 % encendido |
| Memoria | unos 3 MB más encendido |

Probado de 8.000 a 192.000 Hz, en mono y estéreo. Los archivos de menos de 44.100 Hz pasan a esa frecuencia mientras está encendido: al encenderlo o apagarlo con uno sonando puede haber un corte breve. Con el procesador al doble de su capacidad no se pierden muestras, aunque un control arrastrado puede dejar escalones algo mayores.

El filtro empieza de cero en cada canción: tarda unas centésimas en asentarse. Solo podría notarse con graves muy subidos en discos sin pausas.
No hay un ajuste distinto por salida de audio.

## Dolby Atmos

| Qué | Estado |
|---|---|
| YouTube Music | Da estéreo. No hay Atmos que sacar |
| Dolby Atmos de Windows | Probado en este PC: los A50 lo tienen activo, Windows acepta 7.1 en modo compartido y la app le entrega los ocho canales. Con una salida estéreo se mezcla a dos |
| Saber si Windows lo aplica, y cuál | Con la función oficial [`ActiveSpatialAudioFormat`](https://learn.microsoft.com/uwp/api/windows.media.audio.spatialaudiodeviceconfiguration.activespatialaudioformat). Probado |
| Saber si un archivo lo lleva | E-AC-3 en `.eac3`, `.m4a` y `.mka`: probado con tonos propios a los que se puso la marca. TrueHD: el mismo camino, sin probar |
| Mandarlo sin tocar | La salida recibe intactas las 33 tramas de 33. Apagado de serie |
| Volver a lo normal si el equipo no lo acepta | Probado con una salida de este PC. La vuelta propia de libmpv se queda muda: la arregla la app |

**Sin probar, por falta de equipo o de permiso:**

- Que un receptor o barra encienda «Dolby Atmos» con `atmos_direct`.
- Un archivo comercial con Atmos, en E-AC-3 o TrueHD.
- Activar o quitar Dolby Atmos en Windows con música puesta. Si Windows cambia el formato de la salida, libmpv la rehace y se salta un cuarto de segundo (0,25-0,28 s, forzándolo en los A50).

Sin receptor, un archivo Atmos suena en sus 5.1 o 7.1 canales. Las alturas van dentro de ellos: separarlas necesita un descodificador de Dolby.

## Pantalla de Inicio

La lógica está hecha y probada en la app real; el diseño la usa con una sola llamada, [`home`](API.md#inicio).

- Responde en 3 ms con pocos datos y en 17 ms con 8.000 canciones y 30.000 escuchas, medido en la ventana.
- Recién instalada, sugiere lo más escuchado en España. Con tres canciones con «me gusta» (coreana, española y japonesa) salieron 30 sugerencias, 10 por cada una, todas con su motivo y su color.
- Las sugerencias son la radio que YouTube Music da de cada canción: 4 peticiones cada 8 horas como mucho. Tardan unos 20 segundos, por detrás, y mientras se ven las anteriores. La primera vez no hay anteriores: unos 8 segundos.
- Las canciones propias del disco no dan sugerencias, porque no tienen vídeo de YouTube del que partir.
- Lo escuchado antes de esta versión no sabe de qué lista o álbum venía: solo sale como canción suelta.

## Música parecida y recomendaciones

Probado con YouTube de verdad el 27-12-2026, sin sonido y con datos aparte.

- **Qué suena después.** Se puso una canción suelta de cuatro estilos («アイドル» de YOASOBI, «MALAMENTE» de ROSALÍA, «Blinding Lights» de The Weeknd y «オトノケ» de Creepy Nuts). Cada una sonó a los 1,7-2,0 s y tuvo 20 parecidas detrás a los 3,4-3,9 s. Ninguna repetía título ni era una versión de la que sonaba.
- **Inicio.** Con 7 canciones guardadas salen 14 filas. La primera preparación tarda más de un minuto y medio, porque va despacio con YouTube, y enseña lo que va llegando. Ya preparado, se pide en 2 ms sin optimizar.
- **Pantalla de canción.** Contesta al momento y se completa en menos de 8 s.
- La biblioteca se actualiza sin perder nada: comprobado con dos copias de datos de prueba.
- Las parecidas son las que da YouTube Music, así que a veces se cuela alguna de otro estilo.

## Descargas sin conexión

Probadas en la app real con un sencillo de tres canciones, descargado entero desde la ventana:

| Prueba | Resultado |
|---|---|
| Cortar la red a mitad de la primera | Espera y sigue desde el mega que ya tenía |
| Matar la app a mitad de la segunda | Al abrir, sigue por donde iba |
| Archivos retomados | Enteros, sin huecos ni trozos repetidos |
| Tiempo de una canción a velocidad normal | 6 s |
| Las tres sin red, tras reabrir la app | Suenan, con portada y letra |
| Pausar, borrar, volver a pedir y cancelar | Funciona, y borra los archivos aunque estén sonando |

Con piezas de mentira, 12 pruebas más: disco lleno, archivo dañado o borrado, petición repetida, vídeo borrado y su repuesto, y que un fallo de la salida de audio no tire una descarga buena.

## Fallos provocados en la app real

| Fallo | Qué hace |
|---|---|
| Red cortada antes de abrir una canción | Lo dice, espera y suena sola al volver |
| Red cortada a mitad de descarga, y saltar a un trozo que falta | Espera y sigue en el mismo segundo, a los 4 s de volver la red |
| YouTube pide ir más despacio (ocurrió de verdad) | Se para 5 minutos sin insistir y sigue sola |
| Matar el proceso mientras suena | Al abrir está la misma canción, en su sitio y con su cola |
| Cambiar de salida de audio con la música puesta (6 salidas) | Sigue sonando; se pierde o se adelanta entre 0,2 y 0,7 s |
| Falta yt-dlp o libmpv | Lo dice; la biblioteca y las letras siguen funcionando |
| Cerrar la ventana | Sigue sonando en la bandeja y con las teclas multimedia |

Solo con piezas de mentira, en las pruebas automáticas: vídeo borrado y su repuesto, yt-dlp caducado y su actualización, archivo de la caché dañado, archivo propio borrado, base de datos dañada, y canciones que fallan todas seguidas.

## Fallos conocidos

- **Google frenó la conexión de casa** hacia las 03:00 del 27-12-2026, tras unas 300 búsquedas en 8 minutos, y hubo otro aviso suelto después. La app va ahora a menos de la mitad de ese ritmo y se para sola. Durante un rato, YouTube o Google podrían pedir un captcha.
- El 28-12-2026, trayendo una lista de 99 a dos búsquedas por segundo, YouTube bloqueó a las 120 o así, en un minuto; a los 16 minutos ya contestaba. Las listas van ahora a una cada segundo y medio hasta 100 en 8 minutos, y después a una cada 4 segundos.
- Con una conexión muy lenta (60 KB/s) YouTube contesta «demuestra que no eres un robot» y la canción no abre. A 300 KB/s va bien.
- yt-dlp avisa de que funcionar sin un motor de JavaScript dejará de valer algún día.
- YouTube da los artistas en inglés («UMEDA CYPHER») y LRCLIB puede tenerlos con el original («梅田サイファー»). Si no hay letra segura, la app pregunta a YouTube el nombre original, lo guarda y busca otra vez. Sin confirmar el artista, una letra solo se ofrece como dudosa.
- De las 10 canciones que salían sin letra segura en la lista de prueba, ninguna era por ese motivo: buscadas con su nombre original tampoco están en LRCLIB. Al repasarlas aparecieron otras 3 que fallaban por tener el título doble («Tunnel (터널)»), ya arregladas.
- Algunos kanji raros salen sin lectura, o con una que no es la de la canción; se corrigen a mano.
- Al cambiar de salida de audio la canción salta entre 0,2 y 0,7 s.
- El 27-12-2026 a las 13:45 YouTube volvió a pedir calma con la red de prueba limitada a 300 KB/s. A los 6 minutos, a velocidad normal, bajó a la primera. La pausa de 5 minutos no se recuerda si se cierra la app. A las 15:50 pasó otra vez, al medir con 14 canciones nuevas seguidas; a las 16:39 ya iba bien.
- Las canciones añadidas a una lista después de descargarla no se descargan solas: hay que volver a pulsar «Descargar todas».
- Si yt-dlp caduca, las descargas esperan; lo actualiza la app al poner una canción o una vez al día.
- En «sonando ahora» de Windows, la app compilada desde el proyecto no sale con su nombre. La instalada debería: falta comprobarlo instalándola.

## Memoria (29-12-2026)

La app y su motor web juntos, 1280×800, con el mismo recorrido, un videoclip local de 720 y sin tocar el aspecto. «Privada» es la columna del Administrador de tareas; «reservada», toda la que pide.

| Momento | Antes: privada / reservada | Ahora: privada / reservada |
|---|---|---|
| Inicio | 266 / 553 MB | 212 / 505 MB |
| Modo cine con vídeo | 431 / 718 MB | 347 / 625 MB |
| Pico tras entrar y salir cinco veces | 667 / 1.268 MB | 511 / 1.106 MB |
| Y 12 s después | 552 / 871 MB | 396 / 676 MB |

- El motor web recoge su basura antes (`--js-flags` en [memory.rs](../src-tauri/src/memory.rs)). Con la letra y el vídeo en marcha, 165 fotogramas por segundo antes y ahora.
- Minimizada seguía dibujando: 71 % de un núcleo. Ahora, entre el 2 y el 3 %, y al volver está lista en unos 10 ms.
- Descartado, pedir memoria «baja» cada poco con la ventana a la vista: en Inicio el Administrador de tareas enseñaba 117 MB, pero la reservada no bajaba. Windows solo la apartaba.
- Descartado, el videoclip a 480: unos 35 MB menos y se vería peor con la ventana grande.
- Descartado, la gráfica dentro del proceso principal: unos 50 MB menos, pero un fallo gráfico tumbaría la app.

## El oído de las letras (30-12-2026, versión 0.6.0)

Solo en Windows y apagado de serie: Ajustes › Letras › «Clavar la letra escuchando la canción». Un programa aparte ([oido.cpp](../oido/oido.cpp), sobre whisper.cpp con el modelo «tiny») escucha la canción cuando su audio ya está entero y dice a qué suena cada instante; [align.rs](../crates/lyrics/src/align.rs) busca ahí las palabras que ya se conocen. No transcribe: la letra no cambia, solo sus tiempos. Se hace una vez por canción y se guarda.

Medido con 40 letras de LRCLIB tal como llegan, de 14 canciones de las que hay tiempos medidos por personas (10.813 palabras), sin descontar que la letra entera vaya corrida:

| Medida | Sin el oído | Primera versión | Ahora |
|---|---|---|---|
| Error de cada palabra, el del medio | 280 ms | 70 ms | 61 ms |
| Palabras a menos de 200 ms | 39 % | 80 % | 81 % |
| Primera palabra del verso, el del medio | 114 ms | 140 ms | 110 ms |

- **Por qué se notaba el desfase en la primera versión** (30-12-2026): los principios de verso se quedaban pegados a los tiempos de la letra, que van puestos a ojo, y alguna canción se quedaba sin afinar, como «唱», con la letra medio segundo antes que la voz. Ahora los principios buscan dónde arranca la voz y una letra corrida se busca hasta 5,4 s a cada lado.
- **El primer examen engañaba** (decía 187 → 64 ms): partía del inicio exacto de cada verso y descontaba lo que la letra fuera corrida.
- **Letras que no son:** 28 de 28 de otra canción, rechazadas. Si no casa, se queda como estaba. De esas 40, una no se reconoce: va corrida 8,6 s.
- **Letras que ya traen tiempos por palabra medidos:** se respetan, pero se mueven enteras si van corridas 60 ms o más.
- **No casan** algunas muy cargadas, como «AIZO»: se quedan con los tiempos calculados.
- **Mientras suena:** lo que va corrida la letra se corrige a los 5 s y queda afinada a los 16-17, también atado a un solo núcleo. Las cuatro siguientes de la cola se preparan antes si su audio ya está en el disco.
- **Gasto:** un solo hilo con prioridad baja, 7-15 s de procesador por canción y hasta 170 MB mientras escucha. Después el programa se cierra. En un PC modesto de verdad, sin medir.
- **En pantalla:** cada palabra empieza a moverse unos 50 ms antes de la voz, porque el bote tarda en verse (`AHEAD` en `Music.svelte`).
- **Al paso de la canción** (0.6.1): la animación de cada palabra dura según lo que tarda en llegar la siguiente (`--t`, entre 0,35 y 0,8). En «Floor Killer», con «Rebote», el punto más alto caía 117 ms después de la hora de la palabra; ahora, 15 ms (55 palabras, medido en la ventana).
- **Con dos hilos** acababa 2 s antes, pero en un ordenador ocupado se estorbaban: más de 48 s de procesador por canción. Descartado.
- Volver a pasarlo por una biblioteca: [oido.rs](../crates/engine/examples/oido.rs), con una copia de los datos.

## Máxima precisión (30-12-2026, versión 0.7.0)

Opción aparte dentro de «Clavar la letra escuchando la canción», apagada de serie y solo con una gráfica de 6 GB. Antes de escuchar aparta la voz de la música; el motor y las medidas están en [voz/LEEME.md](../voz/LEEME.md).

- **Descarga:** 1,1 GB en cinco piezas, dentro de la app, con barra, pausa y borrado. Si se corta sigue por donde iba, y cada pieza se comprueba antes de usarla ([pack.rs](../crates/engine/src/pack.rs)).
- **Orden:** primero el oído ligero, que se ve en segundos, y encima el fino. Lo afinado se guarda en su propia tabla: al apagarlo o borrarlo vuelve lo del ligero.
- **Con un juego, una película o una presentación a pantalla completa** espera, y si se abre a mitad de una canción lo deja y la repite después ([machine.rs](../crates/engine/src/machine.rs)). Comprobado con un juego de verdad: con él delante, la gráfica iba al 98 % y la canción apenas avanzaba.
- **Tiempo:** unos 24 s por canción en una RTX 5080 sin nada más. Al apagarla a mitad, el programa de la gráfica se cierra en 0,3 s. Solo prepara mientras suena algo.
- **Si falla dos canciones seguidas** se para y lo dice en Ajustes; las letras siguen con el oído ligero.
- Pasarlo por una biblioteca: [fino.rs](../crates/engine/examples/fino.rs), con una copia de los datos.

## Qué falta del usuario

A tener en cuenta: al minuto de abrir la app, y luego una vez al día, busca en el GitHub oficial de yt-dlp si hay versión nueva; si la hay, la descarga a `herramientas/yt-dlp-app`, comprueba su huella y la usa.

1. Su lista real de unas 100 canciones, exportada a CSV (por ejemplo con TuneMyMusic).
2. Cambiar de auriculares con música puesta.
3. Revisar la letra de 20 canciones suyas.
4. Usarla a diario.

## Cómo se prueba

```powershell
cargo test
```

Con sonido real, sin ventana (`MP_SILENT=1` lo deja mudo): `mp sonar`, `mp larga` y `mp salidas`, en [crates/cli](../crates/cli/src/main.rs). La ventana se maneja con [pruebas/ventana](../pruebas/ventana), el consumo se mide con [medir.ps1](../pruebas/medir.ps1) y las teclas con [teclas.ps1](../pruebas/teclas.ps1).
