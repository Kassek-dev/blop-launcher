<!-- Packs: tiles (icon, loader, version, unreleased changes), players' proposals, "Nowa paczka". -->
<script lang="ts">
  import { onMount } from "svelte";
  import PackIcon from "../lib/PackIcon.svelte";
  import { del, enc, get, post, upload } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { ago, date, plural, size } from "../lib/format";
  import { act, go, toast } from "../lib/ui.svelte";

  let packs: any[] = $state([]);
  let removed: any[] = $state([]);
  let proposals: any[] = $state([]);
  let loaded = $state(false);
  let error = $state("");

  async function load() {
    try {
      packs = await get("/packs");
      const pr = await get("/proposals").catch(() => ({ proposals: [] }));
      proposals = pr.proposals ?? [];
      removed = await get("/removed-packs").catch(() => []);
    } catch (e) {
      error = (e as Error).message;
    }
    loaded = true;
  }
  onMount(load);

  // ---- Deleted packs (30 days) ----
  const daysLeft = (iso: string) => Math.max(0, Math.ceil((Date.parse(iso) - Date.now()) / 86_400_000));
  async function restore(r: any) {
    if (!confirm(`Przywrócić paczkę ${r.title}?${r.catalogEntry ? " Gracze znów ją zobaczą w launcherze." : ""}`)) return;
    if (await act(() => post(`/removed-packs/${enc(r.name)}/restore`), `Przywrócono ${r.title}`)) load();
  }

  const loaderName = (t: string) => ({ fabric: "Fabric", neoforge: "NeoForge", forge: "Forge" })[t] ?? t;

  // ---- New pack ----
  type LoaderId = "fabric" | "neoforge" | "forge";
  const LOADERS: LoaderId[] = ["fabric", "neoforge", "forge"];
  let newOpen = $state(false);
  let newMode: "empty" | "mrpack" = $state("empty");
  let newId = $state("");
  let newMc = $state("");
  let newLoader: LoaderId = $state("fabric");
  let newSlug = $state("");
  let newFile: FileList | undefined = $state();
  let newBusy = $state(false);
  let newError = $state("");
  type Versions = { releases: string[]; loaders: Record<LoaderId, string[]> };
  let versions = $state<Versions | null>(null);
  let versionsError = $state("");

  async function openNew() {
    newOpen = true;
    newError = "";
    if (versions) return;
    try {
      versions = await get("/versions");
      newMc = mcList[0] ?? "";
    } catch (e) {
      versionsError = (e as Error).message;
    }
  }
  // Minecraft versions any loader supports, newest first; then only the loaders that have the chosen one.
  function supported(v: Versions | null, mc: string): LoaderId[] {
    return v ? LOADERS.filter((l) => v.loaders[l].includes(mc)) : LOADERS;
  }
  const mcList = $derived<string[]>(versions ? versions.releases.filter((v: string) => supported(versions, v).length) : []);
  const loadersFor = $derived(newMc ? supported(versions, newMc) : LOADERS);
  $effect(() => {
    if (versions && newMc && !loadersFor.includes(newLoader) && loadersFor.length) newLoader = loadersFor[0];
  });
  const hidden = $derived(LOADERS.filter((l) => !loadersFor.includes(l)));

  async function createPack(e: SubmitEvent) {
    e.preventDefault();
    newBusy = true;
    newError = "";
    try {
      if (newMode === "empty") {
        await post("/packs", { id: newId, minecraft: newMc, loader: newLoader });
      } else {
        const f = newFile?.[0];
        const path = `/packs/import?id=${enc(newId)}${f ? "" : `&slug=${enc(newSlug)}`}`;
        const r = f ? await upload("POST", path, f) : await post(path);
        toast(`Zaimportowano „${r.name}”: ${r.added} pozycji${r.failed.length ? `, pominięto ${r.failed.length}` : ""}`);
      }
      newOpen = false;
      go(`/paczki/${enc(newId)}`);
    } catch (err) {
      newError = (err as Error).message;
    }
    newBusy = false;
  }

  // ---- Proposals ----
  let propOpen = $state(false);
  let prop: any = $state(null);
  let propId = $state("");
  let propBusy = $state(false);
  async function showProposal(nr: number) {
    prop = await act(() => get(`/proposals/${nr}`));
    if (prop) {
      propId = (prop.pack?.name ?? "paczka").toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "paczka";
      propOpen = true;
    }
  }
  async function importProposal(e: SubmitEvent) {
    e.preventDefault();
    propBusy = true;
    const r = await act(() => post(`/proposals/${prop.nr}/import`, { id: propId }));
    propBusy = false;
    if (r) {
      toast(`Utworzono ${propId}: ${r.added} pozycji${r.configs ? `, ${r.configs} plików configu` : ""}`);
      propOpen = false;
      go(`/paczki/${enc(propId)}`);
    }
  }
  async function removeProposal(nr: number) {
    if (!confirm(`Usunąć propozycję nr ${nr}?`)) return;
    if (await act(() => del(`/proposals/${nr}`), "Propozycja usunięta")) load();
  }
</script>

<div class="page">
  <div class="head">
    <h1>Paczki</h1>
    <div class="actions"><button class="btn primary" onclick={openNew}>+ Nowa paczka</button></div>
  </div>

  {#each proposals as pr (pr.nr)}
    <div class="box-warn row" style="margin-bottom: 16px">
      <div class="grow"><b>Propozycja od {pr.from}:</b> „{pr.name}” · {pr.minecraft} · {plural(pr.items, "pozycja", "pozycje", "pozycji")} · {ago(pr.created)}{#if pr.comment}<div class="small muted">„{pr.comment}”</div>{/if}</div>
      <button class="btn sm" onclick={() => showProposal(pr.nr)}>Utwórz paczkę…</button>
      <button class="btn sm" onclick={() => removeProposal(pr.nr)}>Usuń</button>
    </div>
  {/each}

  {#if error}<p class="err">{error}</p>{/if}

  <div class="tiles">
    {#each packs as p (p.id)}
      <a class="tile" href="#/paczki/{enc(p.id)}">
        <PackIcon id={p.iconItem ?? p.id} src={p.icon ? `/api/packs/${enc(p.id)}/image/icon?v=${enc(p.version ?? "")}` : null} size={56} />
        <div class="grow" style="min-width: 0">
          <div class="name">{p.name ?? p.id}</div>
          {#if p.error}
            <div class="small err">{p.error}</div>
          {:else}
            <div class="small muted">{loaderName(p.loader?.type)} · Minecraft {p.minecraft}</div>
            <div class="row" style="gap: 6px; margin-top: 6px">
              {#if p.released}<span class="tag">v{p.version}{#if p.releasedAt} · {date(p.releasedAt)}{/if}</span>{:else}<span class="tag">niewydana</span>{/if}
              {#if p.pending}<span class="tag warn">{plural(p.pending, "zmiana", "zmiany", "zmian")}</span>{/if}
              {#if !p.inCatalog && p.released}<span class="tag bad">poza katalogiem</span>{/if}
            </div>
            <div class="small faint" style="margin-top: 4px">{plural(p.mods, "pozycja", "pozycje", "pozycji")}</div>
          {/if}
        </div>
      </a>
    {/each}
    <button class="tile new" onclick={openNew}>
      <span class="plus" aria-hidden="true">+</span>
      <div><div class="name">Nowa paczka</div><div class="small muted">pusta albo z modpacka</div></div>
    </button>
  </div>
  {#if loaded && !packs.length && !error}<p class="muted">Nie ma jeszcze paczek — utwórz pierwszą.</p>{/if}

  {#if removed.length}
    <h2 class="removed-h">Usunięte paczki</h2>
    <p class="small muted" style="margin: 0 0 10px">Trzymane 30 dni (poza kopią zapasową), potem znikają na dobre.</p>
    <div class="card" style="padding: 0; overflow: hidden">
      <table class="t">
        <tbody>
          {#each removed as r (r.name)}
            <tr>
              <td><b>{r.title}</b>{#if r.title !== r.id} <span class="faint small">{r.id}</span>{/if}<div class="small muted">{r.version ? `v${r.version}` : "niewydana"}{r.minecraft ? ` · ${loaderName(r.loader ?? "")} ${r.minecraft}` : ""}</div></td>
              <td class="small muted">usunięta {date(Date.parse(r.deletedAt))}<div>zniknie za {plural(daysLeft(r.expiresAt), "dzień", "dni", "dni")}</div></td>
              <td style="text-align: right; white-space: nowrap">
                <a class="btn sm" href={`/api/removed-packs/${enc(r.name)}/zip`} download>Pobierz .zip</a>
                <button class="btn sm" onclick={() => restore(r)}>Przywróć</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<Dialog bind:open={newOpen} title="Nowa paczka">
  <form class="stack" onsubmit={createPack}>
    <div class="seg" role="group" aria-label="Skąd">
      <button type="button" aria-pressed={newMode === "empty"} onclick={() => (newMode = "empty")}>Pusta</button>
      <button type="button" aria-pressed={newMode === "mrpack"} onclick={() => (newMode = "mrpack")}>Z modpacka</button>
    </div>
    <div class="field">
      <label for="nid">Identyfikator (nazwa folderu)</label>
      <input id="nid" class="input" bind:value={newId} required pattern="[a-z0-9][a-z0-9\-]{'{'}1,47{'}'}" placeholder="np. survival-2027" />
      <span class="hint">Małe litery, cyfry i myślniki. Nazwę dla graczy ustawisz potem.</span>
    </div>
    {#if newMode === "empty"}
      {#if versionsError}
        <div class="err">Nie mogę pobrać listy wersji: {versionsError}</div>
      {:else if !versions}
        <p class="small muted" style="margin: 0">Pobieram wersje Minecrafta i loaderów…</p>
      {:else}
        <div class="field">
          <label for="nmc">Minecraft</label>
          <select id="nmc" class="input" bind:value={newMc} required>
            {#each mcList as v}<option value={v}>{v}</option>{/each}
          </select>
        </div>
        <div class="field">
          <span class="label" id="nl">Loader</span>
          <div class="seg" role="group" aria-labelledby="nl">
            {#each loadersFor as l}
              <button type="button" aria-pressed={newLoader === l} onclick={() => (newLoader = l)}>{loaderName(l)}</button>
            {/each}
          </div>
          {#if hidden.length}<span class="hint">{hidden.map(loaderName).join(" i ")} — brak dla Minecrafta {newMc}{hidden.includes("neoforge") ? " (NeoForge jest od 1.20.2)" : ""}.</span>{/if}
        </div>
      {/if}
    {:else}
      <div class="field"><label for="nf">Plik .mrpack</label><input id="nf" type="file" accept=".mrpack" bind:files={newFile} /></div>
      <div class="row"><a class="btn" href="#/modpacki" onclick={() => (newOpen = false)}>Przeglądaj modpacki z Modrinth…</a></div>
      <details class="small">
        <summary class="muted">Albo wpisz projekt ręcznie (slug[@wersja])</summary>
        <input id="ns" class="input" style="margin-top: 8px" bind:value={newSlug} placeholder="np. fabulously-optimized" aria-label="Projekt z Modrinth" />
      </details>
    {/if}
    {#if newError}<div class="err">{newError}</div>{/if}
    <div class="row">
      <button class="btn primary" disabled={newBusy || (newMode === "empty" && !newMc)}>{newBusy ? "Tworzę… (to może potrwać)" : "Utwórz"}</button>
      <button type="button" class="btn" onclick={() => (newOpen = false)}>Anuluj</button>
    </div>
  </form>
</Dialog>

<Dialog bind:open={propOpen} title="Propozycja nr {prop?.nr}">
  {#if prop}
    <form class="stack" onsubmit={importProposal}>
      <p style="margin: 0"><b>{prop.from}</b>: „{prop.pack?.name}” · {prop.pack?.minecraft}{#if prop.comment}<br /><span class="muted">„{prop.comment}”</span>{/if}</p>
      <div class="console" style="max-height: 200px">{(prop.pack?.content ?? []).map((i: any) => `${i.name}${i.versionNumber ? " " + i.versionNumber : ""}`).join("\n")}</div>
      {#if prop.configs}<p class="small muted" style="margin: 0">Z folderem config ({size(Math.floor((prop.configs.length * 3) / 4))}).</p>{/if}
      <div class="field">
        <label for="pid">Identyfikator nowej paczki</label>
        <input id="pid" class="input" bind:value={propId} required pattern="[a-z0-9][a-z0-9\-]{'{'}1,47{'}'}" />
      </div>
      <div class="row"><button class="btn primary" disabled={propBusy}>{propBusy ? "Tworzę…" : "Utwórz paczkę"}</button><button type="button" class="btn" onclick={() => (propOpen = false)}>Anuluj</button></div>
    </form>
  {/if}
</Dialog>

<style>
  .removed-h {
    margin: 32px 0 4px;
    font-size: 18px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
  }
  .tile {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 16px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    color: inherit;
    text-decoration: none;
    text-align: left;
    font: inherit;
    cursor: pointer;
    transition: border-color 120ms, background 120ms;
  }
  .tile:hover {
    border-color: var(--color-accent-500);
    background: var(--color-bg-elevated);
  }
  .name {
    font-weight: 600;
    font-size: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .new {
    align-items: center;
    border-style: dashed;
  }
  .plus {
    width: 56px;
    height: 56px;
    border-radius: var(--radius-lg);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 28px;
    color: var(--color-accent-500);
    background: var(--color-bg-elevated);
    flex-shrink: 0;
  }
</style>
