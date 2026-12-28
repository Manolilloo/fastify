# El servicio de perfiles y amigos

Un programa pequeño para Cloudflare Workers, en su plan gratuito. La app funciona igual sin él: si `FRIENDS` está vacío en `src-tauri/src/main.rs`, no enseña ni perfiles ni amigos.

- `src/gente.js`: las reglas. No sabe nada de internet.
- `src/ronda.js`: las reglas de una jam. Tampoco sabe nada de internet.
- `src/puerta.js`: comprueba cada petición y se la pasa a una única sala (un Durable Object con SQLite). Al ser una, dos personas nunca se llevan el mismo código.

## Qué guarda

Nombre, código, fecha de alta, la huella de la clave de cada perfil, quién es amigo de quién y las solicitudes. No guarda correos, direcciones de internet, registros de uso ni lo que se escucha. Mientras dura una jam tiene su cola y quién está dentro; se borra cuando lleva tres minutos vacía. Borrar el perfil borra todo salvo el código, que no se vuelve a dar a nadie.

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

## Jams

`GET /v1/jam?of=<código>` abre la propia o entra en la de un amigo, y `?id=<número>` vuelve a entrar tras un corte. Es una conexión WebSocket con la misma cabecera; los mensajes son JSON con el tipo en `t`.

- Llegan: `hello`, `queue`, `now` (canción, posición, hora del servicio, si suena y si se espera a alguien), `people`, `did`, `pong`, `no` y `bye`.
- Se mandan: `play`, `add`, `pause`, `resume`, `seek`, `next`, `previous`, `jump`, `remove`, `move`, `clear`, `ready`, `broken`, `ended`, `ping`, `leave` y, quien la lleva, `open` y `kick`.

Una canción nueva no arranca hasta que todos la tienen, con 6 segundos de espera como mucho. Caben 20 personas y 500 canciones, y solo entran amigos de quien la lleva. Si se va, la hereda otro.

## Probar y publicar

```powershell
npm install --ignore-scripts
npm run pruebas              # las reglas
npm run local                # el servicio entero, en este ordenador
node pruebas/red.mjs         # contra el anterior, en otra ventana
node pruebas/red-jam.mjs     # lo mismo con las jams
npm run publicar             # pide entrar en Cloudflare la primera vez
```

Para probar la app con el servicio local, ábrela con `MP_FRIENDS=http://127.0.0.1:8790`. La instalada no lo mira.
