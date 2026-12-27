// Lo que hay escrito arriba. La pantalla de buscar lo sigue; `typed` y `enter` suben al escribir y al pulsar Intro.
import { go, here } from "./nav.svelte";
export const finder = $state({ q: "", typed: 0, enter: 0, box: undefined as HTMLInputElement | undefined });
export function find(q: string) {
  if (here().name !== "search") go("search", "", { q });
  finder.q = q;
  finder.typed++;
  finder.enter++;
}
