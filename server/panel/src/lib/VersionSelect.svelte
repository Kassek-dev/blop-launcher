<!-- Modrinth versions of one mod for the pack's Minecraft and loader: "newest" (followed) or one fixed version. -->
<script lang="ts">
  import { enc, get } from "./api";
  import { date } from "./format";

  let {
    pack,
    project,
    value = $bindable(""),
    none = $bindable(false),
    id = "ver",
  }: { pack: string; project: string; value?: string; /** Nothing fits this pack. */ none?: boolean; id?: string } = $props();

  type V = { id: string; number: string; type: string; date: string };
  let list = $state<V[] | null>(null);
  let error = $state("");
  $effect(() => {
    const of = project;
    list = null;
    error = "";
    none = false;
    get(`/packs/${enc(pack)}/mod-versions?project=${enc(of)}`)
      .then((r) => {
        if (of !== project) return;
        list = r;
        none = !r.length;
      })
      .catch((e) => of === project && (error = (e as Error).message));
  });
  // The server's rule for "newest": a release, else a beta, else an alpha (the list is newest first).
  const newest = $derived(list?.find((v) => v.type === "release") ?? list?.find((v) => v.type === "beta") ?? list?.[0]);
  const TYPE: Record<string, string> = { beta: "beta", alpha: "alfa" };
  const kind = (v: V) => (TYPE[v.type] ? ` · ${TYPE[v.type]}` : "");
  const label = (v: V) => `${v.number} · ${date(Date.parse(v.date))}${kind(v)}`;
  const chosen = $derived(value ? list?.find((v) => v.id === value) : newest);
</script>

<div class="field">
  <label for={id}>Wersja</label>
  <select {id} class="input" bind:value>
    <option value="">{newest ? `Najnowsza (teraz ${newest.number}${kind(newest)})` : "Najnowsza"}</option>
    {#if value && !list?.some((v) => v.id === value)}<option {value}>Obecnie przypięta</option>{/if}
    {#each list ?? [] as v (v.id)}<option value={v.id}>{label(v)}</option>{/each}
  </select>
  {#if error}<span class="err small">{error}</span>
  {:else if !list}<span class="small muted">Wczytuję wersje…</span>
  {:else if none}<span class="err small">Ten projekt nie ma wersji dla Minecrafta i loadera tej paczki.</span>
  {:else}
    {#if chosen && TYPE[chosen.type]}<span class="small warntext">To wersja {TYPE[chosen.type]}{newest?.type === "release" ? "" : " — stabilnego wydania dla tej paczki jeszcze nie ma"}. Może mieć błędy.</span>{/if}
    {#if value}<span class="small muted">Ta wersja zostanie, dopóki jej nie zmienisz — „Sprawdź aktualizacje” ją pominie.</span>{/if}
  {/if}
</div>

<style>
  .warntext {
    color: var(--color-state-warning);
  }
</style>
