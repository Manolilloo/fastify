<!-- Botón que abre el selector de Windows y suma la carpeta. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { api, many } from "../lib/api.svelte";
  import type { Icon } from "../lib/icons";
  import { toast } from "../lib/toast.svelte";
  import { pickFolder } from "../lib/window";
  import Btn from "../parts/Btn.svelte";
  let { i = "carpeta", kind = "", children, onadd }: { i?: Icon; kind?: "" | "pri"; children: Snippet; onadd?: () => void } = $props();
  let busy = $state(false);
  async function add() {
    const path = await pickFolder();
    if (!path) return;
    busy = true;
    const r = await api<{ total: number; added: number; unreadable: number }>("add_folder", { path });
    busy = false;
    if (r) toast(r.total ? `${many(r.total)} en la carpeta, ${r.added} nuevas${r.unreadable ? ` y ${r.unreadable} que no se pueden leer` : ""}` : "En esa carpeta no hay música", { icon: "carpeta", bad: !r.total });
    onadd?.();
  }
</script>

<Btn {i} {kind} disabled={busy} onclick={add}>{#if busy}Leyendo la carpeta…{:else}{@render children()}{/if}</Btn>
