# El oído fino

Modo «Máxima precisión» de las letras (Ajustes › Letras). No va en el instalador: la app baja las piezas de [piezas.json](piezas.json) si el usuario lo pide, y comprueba su huella. Están en [su propia versión de GitHub](https://github.com/Manolilloo/fastify/releases/tag/maxima-precision-1), con sus licencias. Una pieza publicada no se cambia: si hay otra, va en una versión nueva con otro nombre y otra huella.

Para compilar el programa: `scripts\voz.ps1`. Para probar otras piezas sin publicarlas, `MP_FINE` dice de dónde bajarlas y `piezas.json` lleva sus huellas.

`voz.cpp` aparta la voz de la música y dice qué letra suena cada 20 ms. Va en la gráfica con ONNX Runtime 1.24.4 y DirectML 1.15.4 (NuGet, Microsoft). Lo que saca lo usa [fine.rs](../crates/lyrics/src/fine.rs) para afinar la letra que ya ha colocado [align.rs](../crates/lyrics/src/align.rs).

| Modelo | De quién | Licencia | Convertido |
|---|---|---|---|
| Mel-Band RoFormer (`voz.onnx`) | KimberleyJensen | Libre: se puede usar y repartir, [según su autor](https://github.com/KimberleyJensen/Mel-Band-Roformer-Vocal-Model/issues/18) | 435 MB |
| MMS_FA (`oye.onnx`) | Meta | CC-BY-NC 4.0: hay que citarla y no vale para uso comercial | 603 MB |

`modelos/` son los guiones de Python que los convierten a decimales de 16 bits. En `voz.py`, la puerta GLU va escrita a mano: con la de siempre, DirectML da un resultado equivocado.

Medido con las mismas letras y canciones que el oído ligero (ver [ESTADO.md](../docs/ESTADO.md)):

| Medida | Oído ligero | Con el fino |
|---|---|---|
| Error de cada palabra, el del medio | 61 ms | 44 ms |
| Palabras a menos de 200 ms | 81 % | 90 % |
| Principios de verso a menos de 200 ms | 71 % | 80 % |

- Si con la voz apartada no se reconoce la letra, se afina la que sacó el ligero con la mezcla (2 de 35).
- Memoria de la gráfica: 3,1 GB mientras trabaja. Una canción de unos 3 minutos, alrededor de 24 s en una RTX 5080. Va con la prioridad más baja.
- En la gráfica integrada de un Ryzen 7 9800X3D da el resultado correcto, pero 5 s de canción tardan casi un minuto: ahí no compensa.
