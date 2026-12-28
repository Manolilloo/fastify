# Escenas para los clips

Seis escenas que enseñan la app con música, portadas y letras inventadas. Nada de lo que sale es de nadie más, y no hace falta conexión.

Los clips del README ya no salen de aquí: se grabaron con canciones populares, también con `MP_DATA` y sin sonido. En todas se cambió la letra por un texto nuestro con `write_lyrics`, también para el panel derecho, y se apagó el videoclip: así no se publican letras ni vídeos ajenos. Esta biblioteca inventada sirve para enseñar la app sin nada de nadie.

## Preparar la biblioteca

Hacen falta Python con Pillow, ffmpeg y la app compilada. Desde la carpeta del proyecto, en PowerShell:

```powershell
python -X utf8 pruebas\musica-inventada.py C:\clips
$env:MP_DATA = 'C:\clips\datos'; $env:MP_NO_KEYS = '1'
Start-Process target\release\reproductor.exe
```

1. En **Ajustes › Espacio y carpetas**, añadir `C:\clips\musica` (24 canciones de 100 segundos).
2. Salir desde el icono de la bandeja y volver a pasar la primera línea: pone listas, escuchas, mezclas y sugerencias.
3. Abrir otra vez. Con `MP_DATA`, esta copia no toca la biblioteca de verdad y puede estar abierta a la vez.

Antes de grabar otro día, repetir el paso 2 con la app cerrada: las sugerencias caducan a las ocho horas y entonces Inicio pediría otras, con portadas reales.

Para grabar: ventana de 1280 × 800, movimiento normal y fondo «En movimiento». `MP_SILENT = '1'` la deja sin sonido.

## Las escenas

| | Escena | Qué hacer | Segundos |
|---|---|---|---|
| 1 | **Inicio se tiñe con lo que suena** | Con «Verano de papel» puesta, pulsar el play de «Cristal y lluvia» y luego el de «Neón»: fondo, botones y texto cambian de color con cada portada | 7 |
| 2 | **La letra, palabra por palabra** | Poner «Verano de papel», `Ctrl+↑` para el modo cine y llevar la canción a 0:12. Al final, clic en «Verano de papel» para saltar a ese verso | 9 |
| 3 | **Letra japonesa con lectura** | En el modo cine, «夜のパレード» desde 0:20: furigana sobre los kanji y la pronunciación debajo | 7 |
| 4 | **El ecualizador** | `Ctrl+E`, dibujar la curva de un trazo de izquierda a derecha, elegir dos preajustes seguidos y apagarlo y encenderlo | 9 |
| 5 | **Una portada que vuela** | En Inicio, abrir el disco «Fiesta en el tejado», ponerlo a sonar y volver con `Alt+←` | 6 |
| 6 | **La ventana pequeña** | `Ctrl+M` con «Luces de paso», pasar el ratón por encima, cambiar a la barra fina y volver | 7 |

La que más distingue a la app es la 2: se entiende sin sonido.
