# Estado

Última puesta al día: 27-12-2026. El plan está en [PLAN.md](../PLAN.md); los comandos y eventos, en [API.md](API.md).

Para abrirla: `.\abrir.cmd` desde la carpeta del proyecto. Los datos se guardan en `datos/`, que no va a git.

## Resumen

| Fase | Hecha | Qué falta para darla por terminada |
|---|---|---|
| 0. Prueba | sí, con una lista pública de 100 canciones | Repetirla con la lista del usuario |
| 1. Suena | sí | **Repetir la prueba de 2 horas**: se cortó al apagar el PC tras unos 40 minutos y 9 canciones, sin cortes hasta ahí. No está superada. Y cambiar de auriculares con música puesta |
| 2. Tu música | casi | Probar con canciones reales las descargas sin conexión (solo probadas con piezas de mentira, ver [RETOMAR.md](RETOMAR.md)), meter las listas del usuario y usarla a diario |
| 3. Letras | sí | Que el usuario revise 20 canciones suyas |
| 4. Resistencia | sí | Actualizar yt-dlp de verdad desde GitHub (probado solo con un servidor de mentira) |

La interfaz es fea a propósito: se tira entera en la fase 5.

## Cifras medidas

Lista de prueba: [100 canciones](../pruebas/lista-100.csv) sacadas de listas públicas (30 japonesas, 20 coreanas, 20 en español, 16 en inglés, 7 directos y 7 remixes). **No es la del usuario.**

| Qué | Resultado |
|---|---|
| Emparejado en YouTube Music | 96 seguras, 4 a «Revisar», 0 errores |
| Comprobadas comparando el sonido con el fragmento oficial | 64 de 64 son la misma grabación. El resto no tiene fragmento o no se ha comprobado |
| Desde que se pulsa hasta que suena | 1,8 s de mediana, 2,1 s nueve de cada diez, 3,1 s la peor (38 canciones, 38 suenan) |
| Hueco entre canciones de la cola | 1 ms |
| Letras en LRCLIB | 86 de 100 con tiempos (43 por palabra, 5 por frase, 38 por línea), 4 sin tiempos, 10 sin letra segura |
| Buscar una canción | 0,35 s de media |

| Consumo, sumando WebView2 | Medido | Objetivo |
|---|---|---|
| Con ventana | 102–109 MB | 180–250 MB |
| En la bandeja | 17 MB parada, 28 MB sonando | 40–60 MB |
| CPU en pausa | 0,00 % de un núcleo en la bandeja, 0,2–0,8 % con ventana | menos de 1 % |
| CPU sonando | 0,3–1,4 % en la bandeja, 1,6 % con ventana | |

## Fallos provocados en la app real

| Fallo | Qué hace |
|---|---|
| Red cortada antes de abrir una canción | Lo dice, espera y suena sola al volver |
| Red cortada a mitad de descarga, y saltar a un trozo que falta | Espera y sigue en el mismo segundo, a los 4 s de volver la red |
| YouTube pide ir más despacio (ocurrió de verdad) | Se para 5 minutos sin insistir y sigue sola |
| Matar el proceso mientras suena | Al abrir está la misma canción, en su sitio y con su cola |
| Cambiar de salida de audio con la música puesta (6 salidas) | Sigue sonando; se pierde como mucho 0,3 s |
| Falta yt-dlp o libmpv | Lo dice; la biblioteca y las letras siguen funcionando |
| Cerrar la ventana | Sigue sonando en la bandeja y con las teclas multimedia |

Solo con piezas de mentira, en las pruebas automáticas: vídeo borrado y su repuesto, yt-dlp caducado y su actualización, archivo de la caché dañado, archivo propio borrado, base de datos dañada, y canciones que fallan todas seguidas.

## Fallos conocidos

- **Google frenó la conexión de casa** hacia las 03:00 del 27-12-2026, tras unas 300 búsquedas en 8 minutos, y hubo otro aviso suelto después. La app va ahora a menos de la mitad de ese ritmo y se para sola. Durante un rato, YouTube o Google podrían pedir un captcha.
- Con una conexión muy lenta (60 KB/s) YouTube contesta «demuestra que no eres un robot» y la canción no abre. A 300 KB/s va bien.
- yt-dlp avisa de que funcionar sin un motor de JavaScript dejará de valer algún día.
- Algunos kanji raros salen sin lectura, o con una que no es la de la canción; se corrigen a mano.
- Al cambiar de salida de audio la canción salta unas tres décimas.
- En «sonando ahora» de Windows la app aún no sale con su nombre: hace falta el instalador (fase 6).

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
