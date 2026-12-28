# El servicio de perfiles y amigos

Un programa pequeño para Cloudflare Workers, en su plan gratuito. La app funciona igual sin él: si `FRIENDS` está vacío en `src-tauri/src/main.rs`, no enseña ni perfiles ni amigos.

- `src/gente.js`: las reglas. No sabe nada de internet.
- `src/puerta.js`: comprueba cada petición y se la pasa a una única sala (un Durable Object con SQLite). Al ser una, dos personas nunca se llevan el mismo código.

## Qué guarda

Nombre, código, fecha de alta, la huella de la clave de cada perfil, quién es amigo de quién y las solicitudes. No guarda correos, direcciones de internet, registros de uso ni lo que se escucha. Borrar el perfil borra todo salvo el código, que no se vuelve a dar a nadie.

No hay contraseñas: la app inventa una clave de 256 bits al crear el perfil y solo está en ese ordenador, en `datos/amigos.json`. Si se pierde, no se puede recuperar el perfil.

## Órdenes

`POST /v1/<orden>`, con `Authorization: Bearer <clave>` y un cuerpo JSON. Salvo `find` y `erase`, todas devuelven `{ me, friends, received, sent }`.

| Orden | Datos |
|---|---|
| `create`, `rename` | `name`, 20 letras como mucho |
| `state` | |
| `find` | `code`: `K7M2P`, `#K7M2P` o `Nombre#K7M2P`. Devuelve `{ code, name, relation }` |
| `ask`, `accept`, `decline`, `cancel`, `remove` | `code` |
| `erase` | |

Quien pide no se entera de un «no»: le sigue saliendo como enviada, y volver a pedirlo no vuelve a molestar. Si los dos se piden, ya son amigos.

Límites: 20 búsquedas y 120 peticiones por minuto, 300 amigos, 50 solicitudes sin contestar, 6 perfiles por hora desde la misma casa y 500 al día entre todos. Al pasarse del plan gratuito, Cloudflare deja de contestar hasta el día siguiente; no cobra.

## Probar y publicar

```powershell
npm install --ignore-scripts
npm run pruebas              # las reglas
npm run local                # el servicio entero, en este ordenador
node pruebas/red.mjs         # contra el anterior, en otra ventana
npm run publicar             # pide entrar en Cloudflare la primera vez
```

Para probar la app con el servicio local, ábrela con `MP_FRIENDS=http://127.0.0.1:8790`. La instalada no lo mira.
