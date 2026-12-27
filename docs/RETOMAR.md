# Retomar

Parado el 27-12-2026 a las 04:26 porque se apaga el PC. Todo está en commits.

## Descargas sin conexión

**Hecho:** cola, descarga, reanudación, pausa, cancelar, borrar, aviso de espacio, portada y letra ([downloads.rs](../crates/engine/src/downloads.rs)); el motor usa primero el archivo local; pantalla «Descargas»; órdenes en [API.md](API.md). Pasan 11 pruebas automáticas con piezas de mentira: corte de red, cierre, disco lleno, archivo dañado o borrado y petición repetida.

**Falta:**
- **No se ha descargado ninguna canción de verdad** ni se ha abierto la pantalla nueva en la app.
- La versión final (`release`) no se ha llegado a compilar con esto. Compilan la de pruebas del motor y la interfaz; `src-tauri` solo se ha comprobado con `cargo check`.
- La letra sin conexión no tiene prueba propia dentro de las descargas.
- Si yt-dlp caduca, la cola espera; quien lo actualiza es el motor, al sonar algo o una vez al día.

## Siguiente paso

1. `.\abrir.cmd` y comprobar que compila y abre.
2. Descargar 3 canciones de verdad, no más. Cortar la red a mitad, matar el proceso a mitad y escuchar sin red, con portada y letra.
3. Repetir entera la prueba de 2 horas: `mp larga datos-prueba/emparejado-1.json 122`.
4. Poner al día [ESTADO.md](ESTADO.md) y borrar este archivo.
