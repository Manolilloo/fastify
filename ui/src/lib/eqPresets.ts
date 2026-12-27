// Preajustes propios del ecualizador: guardar, cambiar el nombre y borrar.
import { api, cut } from "./api.svelte";
import { eq, sent, take, type Equalizer, type Preset } from "./eq.svelte";
import { later, toast } from "./toast.svelte";

/** Guarda lo que hay puesto. Con `id`, encima de uno suyo. */
export async function savePreset(name: string, id?: string) {
  await sent();
  const v = await api<Equalizer>("save_equalizer_preset", id ? { name, id } : { name });
  take(v);
  if (v) toast(`«${cut(name)}» guardado`);
}
export const renamePreset = async (id: string, name: string) => take(await api<Equalizer>("rename_equalizer_preset", { id, name }));
export function deletePreset(p: Preset) {
  const back = () => { eq.gone = eq.gone.filter((x) => x !== p.id); };
  eq.gone = [...eq.gone, p.id];
  later(`«${cut(p.name)}» borrado`, "borra", async () => { take(await api<Equalizer>("delete_equalizer_preset", { id: p.id })); back(); }, back);
}
