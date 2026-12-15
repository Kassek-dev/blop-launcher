<!-- Modrinth versions of one mod for the pack's Minecraft and loader: "newest" (followed) or one fixed version. -->
<script lang="ts">
  import { enc, get } from "./api";
  import { date } from "./format";

  let { pack, project, value = $bindable(""), id = "ver" }: { pack: string; project: string; value?: string; id?: string } = $props();

  type V = { id: string; number: string; type: string; date: string };
  let list = $state<V[] | null>(null);
  let error = $state("");
  $effect(() => {
    const of = project;
    list = null;
    error = "";
    get(`/packs/${enc(pack)}/mod-versions?project=${enc(of)}`)
      .then((r) => of === project && (list = r))
      .catch((e) => of === project && (error = (e as Error).message));
  });
  const newest = $derived(list?.find((v) => v.type === "release"));
  const label = (v: V) => `${v.number} · ${date(Date.parse(v.date))}${v.type === "release" ? "" : ` · ${v.type}`}`;
</script>

<div class="field">
  <label for={id}>Wersja</label>
  <select {id} class="input" bind:value>
    <option value="">{newest ? `Najnowsza (teraz ${newest.number})` : "Najnowsza"}</option>
    {#if value && !list?.some((v) => v.id === value)}<option {value}>Obecnie przypięta</option>{/if}
    {#each list ?? [] as v (v.id)}<option value={v.id}>{label(v)}</option>{/each}
  </select>
  {#if error}<span class="err small">{error}</span>
  {:else if !list}<span class="small muted">Wczytuję wersje…</span>
  {:else if !newest}<span class="small muted">Nie ma stabilnego wydania — wybierz wersję beta lub alpha z listy.</span>
  {:else if value}<span class="small muted">Ta wersja zostanie, dopóki jej nie zmienisz — „Sprawdź aktualizacje” ją pominie.</span>{/if}
</div>
