// Preajustes propios del ecualizador: guardar, cambiar el nombre y borrar.
import { api, cut } from "./api.svelte";
import { eq, loadEq, type Preset } from "./eq.svelte";
import { later, toast } from "./toast.svelte";

/** Con `id`, cambia uno que ya existe. */
export async function savePreset(name: string, id?: string) {
  if ((await api("save_eq_preset", { id: id ?? null, name, preamp: eq.preamp, bands: [...eq.bands] })) === undefined) return;
  await loadEq();
  toast(`«${cut(name)}» guardado`);
}
export async function renamePreset(id: string, name: string) {
  await api("rename_eq_preset", { id, name });
  loadEq();
}
export function deletePreset(p: Preset) {
  const all = eq.presets;
  eq.presets = all.filter((x) => x.id !== p.id);
  later(`«${cut(p.name)}» borrado`, "borra", async () => { await api("delete_eq_preset", { id: p.id }); loadEq(); }, () => { eq.presets = all; });
}
