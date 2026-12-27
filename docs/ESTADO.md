# Estado

Última puesta al día: 27-12-2026. El plan está en [PLAN.md](../PLAN.md).

## Resumen

| Fase | Lógica escrita | Probada con piezas de mentira | Probada de verdad |
|---|---|---|---|
| 0. Prueba | sí | sí | búsqueda y descarga sí; **sonido no** |
| 1. Suena | sí | sí | **no**: falta libmpv |
| 2. Tu música | sí | sí | importación de 100 canciones por consola |
| 3. Letras | sí | sí | 100 canciones por consola |
| 4. Resistencia | sí | sí | **no** |

**Aún no ha sonado nada**: libmpv no está descargada. El modo automático de Claude bloqueó la descarga y necesita el permiso del usuario (ver «Qué falta del usuario»).

## Cifras medidas

Lista de prueba: [100 canciones](../pruebas/lista-100.csv) sacadas de listas públicas (30 japonesas, 20 coreanas, 20 en español, 16 en inglés, 7 directos y 7 remixes). **No es la del usuario.**

| Qué | Resultado |
|---|---|
| Emparejado en YouTube Music | 96 seguras, 4 a «Revisar», 0 errores |
| Comprobadas comparando el sonido con el fragmento oficial | 53 de 53 son la misma grabación; faltan 47 por comprobar |
| Buscar una canción | 0,35 s de media |
| Abrir el enlace de audio (yt-dlp) | 2,27 s de mediana, 3,2 s el peor |
| Primer MB de audio | 0,1 s |
| Letras en LRCLIB | 86 de 100 con tiempos (43 por palabra, 5 por frase, 38 por línea), 4 sin tiempos, 10 sin letra segura |
| Segundos hasta que suena | sin medir: falta libmpv |

## Fallos conocidos

- Unas 300 búsquedas en 8 minutos hicieron que Google frenara la conexión de casa el 27-12-2026 hacia las 03:00. La app va ahora a menos de la mitad de ese ritmo y se para sola si pasa. Durante un rato, YouTube o Google podrían pedir un captcha.
- YouTube rechaza a veces un enlace recién dado (403). La app espera a la hora que indica yt-dlp y reintenta; falta confirmarlo con uso largo.
- yt-dlp avisa de que funcionar sin un motor de JavaScript dejará de valer algún día.
- Algunos kanji raros salen sin lectura; se corrigen a mano.

## Qué falta del usuario

1. **Permiso para descargar yt-dlp y libmpv** a `herramientas/`, con [scripts/preparar.ps1](../scripts/preparar.ps1).
2. Su lista real de unas 100 canciones.
3. Cambiar de auriculares con música puesta.
4. Revisar la letra de 20 canciones suyas.
5. Usarla a diario.
