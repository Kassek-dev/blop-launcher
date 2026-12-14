<script lang="ts">
  import { onMount } from "svelte";
  import { del, enc, get, post, put, upload } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { ago, date, plural, size } from "../lib/format";
  import { act, go, toast } from "../lib/ui.svelte";
  import Configs from "./Configs.svelte";

  let { id, tab }: { id?: string; tab?: string } = $props();

  let packs: any[] = $state([]);
  let proposals: any[] = $state([]);
  let p: any = $state(null);
  let error = $state("");
  const current = $derived(tab ?? "zawartosc");

  async function loadList() {
    try {
      packs = await get("/packs");
      const pr = await get("/proposals").catch(() => ({ proposals: [] }));
      proposals = pr.proposals ?? [];
      if (!id && packs.length) go(`/paczki/${enc(packs[0].id)}`);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function loadPack() {
    if (!id) return;
    try {
      p = await get(`/packs/${enc(id)}`);
      error = "";
    } catch (e) {
      p = null;
      error = (e as Error).message;
    }
  }
  onMount(loadList);
  $effect(() => {
    void id;
    updates = null;
    loadPack();
  });
  const reload = () => Promise.all([loadPack(), loadList()]);
  const setTab = (t: string) => go(`/paczki/${enc(id ?? "")}/${t}`);

  // ---- Content: search + add ----
  let q = $state("");
  let hits: any[] = $state([]);
  let searching = $state(false);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function onSearch() {
    clearTimeout(searchTimer);
    if (q.trim().length < 2) {
      hits = [];
      return;
    }
    searchTimer = setTimeout(async () => {
      searching = true;
      hits = (await act(() => get(`/packs/${enc(id!)}/search?q=${enc(q)}`))) ?? [];
      searching = false;
    }, 350);
  }
  let addOpen = $state(false);
  let addRef = $state("");
  let addTitle = $state("");
  let addSide = $state("");
  let addOptional = $state(false);
  let addOff = $state(false);
  let addDesc = $state("");
  let addBusy = $state(false);
  function openAdd(h: any) {
    addRef = `modrinth:${h.slug}`;
    addTitle = h.title;
    addSide = h.serverSide === "unsupported" ? "client" : h.clientSide === "unsupported" ? "server" : "";
    addOptional = false;
    addOff = false;
    addDesc = "";
    addOpen = true;
  }
  async function add(e: SubmitEvent) {
    e.preventDefault();
    addBusy = true;
    const r = await act(() =>
      post(`/packs/${enc(id!)}/mods`, { reference: addRef, side: addSide || null, optional: addOptional, off: addOff, description: addDesc || null }),
    );
    addBusy = false;
    if (r) {
      toast(`Dodano: ${r.join(", ")}`);
      addOpen = false;
      hits = [];
      q = "";
      reload();
    }
  }
  async function remove(m: any) {
    if (!confirm(`Usunąć ${m.name} z paczki? Gracze stracą go po następnym wydaniu.`)) return;
    if (await act(() => del(`/packs/${enc(id!)}/mods?key=${enc(m.key)}`), `Usunięto ${m.name}`)) reload();
  }

  // ---- Updates ----
  let updates: any = $state(null);
  let checking = $state(false);
  let picked: Record<string, boolean> = $state({});
  async function checkUpdates() {
    checking = true;
    updates = await act(() => get(`/packs/${enc(id!)}/updates`));
    checking = false;
    picked = Object.fromEntries((updates?.updates ?? []).map((u: any) => [u.key, true]));
    if (updates && !updates.updates.length && !updates.loader) toast("Wszystko aktualne");
  }
  async function applyUpdates() {
    const keys = Object.entries(picked).filter(([, v]) => v).map(([k]) => k);
    if (!keys.length) return;
    checking = true;
    const r = await act(() => post(`/packs/${enc(id!)}/updates`, { keys }), "Zaktualizowano — zmiany czekają na wydanie");
    checking = false;
    if (r) {
      updates = null;
      reload();
    }
  }
  const updateOf = $derived(Object.fromEntries((updates?.updates ?? []).map((u: any) => [u.key, u])));

  // ---- New pack / import ----
  let newOpen = $state(false);
  let newMode: "empty" | "mrpack" = $state("empty");
  let newId = $state("");
  let newMc = $state("1.21.1");
  let newLoader = $state("fabric");
  let newSlug = $state("");
  let newFile: FileList | undefined = $state();
  let newBusy = $state(false);
  let newError = $state("");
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
      await loadList();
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
      await loadList();
      go(`/paczki/${enc(propId)}`);
    }
  }
  async function removeProposal(nr: number) {
    if (!confirm(`Usunąć propozycję nr ${nr}?`)) return;
    if (await act(() => del(`/proposals/${nr}`), "Propozycja usunięta")) loadList();
  }

  // ---- Settings ----
  let toml = $state("");
  let tomlBusy = $state(false);
  $effect(() => {
    if (p) toml = p.toml;
  });
  async function saveToml() {
    tomlBusy = true;
    if (await act(() => put(`/packs/${enc(id!)}/toml`, { text: toml }), "Zapisano pack.toml")) reload();
    tomlBusy = false;
  }
  async function setImage(kind: "icon" | "banner", files: FileList | null) {
    const f = files?.[0];
    if (!f) return;
    if (await act(() => upload("PUT", `/packs/${enc(id!)}/image/${kind}`, f), kind === "icon" ? "Ikona ustawiona" : "Baner ustawiony")) reload();
  }
  async function removeImage(kind: "icon" | "banner") {
    if (await act(() => del(`/packs/${enc(id!)}/image/${kind}`), "Usunięto")) reload();
  }

  const loaderName = (t: string) => ({ fabric: "Fabric", neoforge: "NeoForge", forge: "Forge" })[t] ?? t;
  const sideText = (s: string | null) => (s === "client" ? "tylko klient" : s === "server" ? "tylko serwer" : "klient i serwer");
  const typeText: Record<string, string> = { mod: "mod", resourcepack: "resourcepack", shader: "shader", datapack: "datapack" };
</script>

<div class="page">
  {#each proposals as pr (pr.nr)}
    <div class="box-warn row" style="margin-bottom: 16px">
      <div class="grow"><b>Propozycja od {pr.from}:</b> „{pr.name}” · {pr.minecraft} · {plural(pr.items, "pozycja", "pozycje", "pozycji")} · {ago(pr.created)}{#if pr.comment}<div class="small muted">„{pr.comment}”</div>{/if}</div>
      <button class="btn sm" onclick={() => showProposal(pr.nr)}>Utwórz paczkę…</button>
      <button class="btn sm" onclick={() => removeProposal(pr.nr)}>Usuń</button>
    </div>
  {/each}

  {#if error}<p class="err">{error}</p>{/if}

  <div class="head">
    <div class="row" style="gap: 16px; flex-wrap: nowrap; align-items: flex-start">
      {#if p}
        <div class="icon">
          {#if p.icon}<img src="/api/packs/{enc(p.id)}/image/icon?v={enc(p.version)}" alt="" width="56" height="56" style="image-rendering: pixelated" />{:else}<span class="faint">{p.id.slice(0, 2)}</span>{/if}
        </div>
      {/if}
      <div>
        <div class="row">
          <h1 style="margin: 0">{p?.name ?? id ?? "Paczki"}</h1>
          <select class="input sm" style="width: auto" aria-label="Paczka" value={id} onchange={(e) => go(`/paczki/${enc((e.target as HTMLSelectElement).value)}`)}>
            {#each packs as x}<option value={x.id}>{x.id}{x.pending ? ` · ${x.pending} zmian` : ""}</option>{/each}
          </select>
          <button class="btn sm" onclick={() => ((newOpen = true), (newError = ""))}>+ Nowa paczka…</button>
        </div>
        {#if p}
          <div class="row" style="margin-top: 8px">
            <span class="tag">{loaderName(p.loader.type)} {p.resolved?.loader ?? p.loader.version}</span>
            <span class="tag">Minecraft {p.minecraft}</span>
            {#if p.releases.length}<span class="tag">wydana v{p.releases[0].version} · {date(p.releases[0].at)}</span>{:else}<span class="tag">niewydana</span>{/if}
            {#if p.changes.length && p.releases.length}<span class="tag warn">{plural(p.changes.length, "niewydana zmiana", "niewydane zmiany", "niewydanych zmian")}</span>{/if}
          </div>
        {/if}
      </div>
    </div>
    {#if p}<div class="actions"><a class="btn primary lg" href="#/paczki/{enc(p.id)}/wydanie">Wydaj…</a></div>{/if}
  </div>

  {#if p}
    <div class="tabs" role="tablist">
      {#each [["zawartosc", `Zawartość · ${p.mods.length}`], ["configi", "Configi"], ["wydania", "Wydania"], ["ustawienia", "Ustawienia"]] as [k, l]}
        <button role="tab" aria-selected={current === k} onclick={() => setTab(k)}>{l}</button>
      {/each}
    </div>

    {#if current === "zawartosc"}
      <div class="row" style="margin-bottom: 16px; flex-wrap: nowrap">
        <input class="input grow" placeholder="Dodaj z Modrinth: mod, resourcepack, shader…" bind:value={q} oninput={onSearch} aria-label="Szukaj na Modrinth" />
        <button class="btn" onclick={checkUpdates} disabled={checking}>{checking ? "Sprawdzam…" : "Sprawdź aktualizacje"}</button>
      </div>
      {#if hits.length || searching}
        <div class="card" style="margin-bottom: 16px; padding: 8px">
          {#if searching}<p class="empty" style="padding: 8px">Szukam…</p>{/if}
          {#each hits as h (h.slug)}
            <div class="row hit">
              {#if h.icon}<img src={h.icon} alt="" width="32" height="32" referrerpolicy="no-referrer" />{:else}<span class="sq" style="background: var(--color-bg-elevated)"></span>{/if}
              <div class="grow"><b>{h.title}</b> <span class="small muted">{typeText[h.type] ?? h.type} · {h.downloads?.toLocaleString("pl")} pobrań</span><div class="small muted ell">{h.description}</div></div>
              {#if h.present}<span class="tag">już jest</span>{:else}<button class="btn sm" onclick={() => openAdd(h)}>Dodaj…</button>{/if}
            </div>
          {/each}
        </div>
      {/if}
      {#if updates && (updates.updates.length || updates.loader)}
        <div class="box-ok" style="margin-bottom: 16px">
          <div class="row" style="margin-bottom: 10px">
            <b class="grow">{plural(updates.updates.length, "mod ma", "mody mają", "modów ma")} nowsze wersje dla {loaderName(p.loader.type)} {p.minecraft}</b>
            <button class="btn primary sm" onclick={applyUpdates} disabled={checking}>Aktualizuj zaznaczone ({Object.values(picked).filter(Boolean).length})</button>
          </div>
          {#each updates.updates as u (u.key)}
            <label class="row" style="padding: 4px 0"><input type="checkbox" bind:checked={picked[u.key]} /> {u.name} <span class="small muted mono">{u.from} → {u.to}</span></label>
          {/each}
          {#if updates.loader}<p class="small muted" style="margin: 8px 0 0">Loader: {updates.loader.from} → {updates.loader.to} (zmienia się przy aktualizacji wszystkiego).</p>{/if}
        </div>
      {/if}
      <div class="card" style="padding: 8px 12px">
        <table class="t">
          <thead><tr><th>Nazwa</th><th>Wersja</th><th class="hide-m">Gdzie</th><th>Uwagi</th><th></th></tr></thead>
          <tbody>
            {#each p.mods as m (m.key)}
              <tr>
                <th scope="row"><b>{m.name}</b>{#if m.source?.type !== "modrinth"}<div class="small faint">{m.source?.type}</div>{/if}</th>
                <td class="mono small">{m.version ?? "—"}{#if m.pinned}<span class="faint"> (przypięta)</span>{/if}</td>
                <td class="hide-m muted small">{sideText(m.side)}</td>
                <td>
                  {#if updateOf[m.key]}<span class="tag ok">aktualizacja {updateOf[m.key].to}</span>
                  {:else if m.status === "added"}<span class="tag warn">nowy, niewydany</span>
                  {:else if m.status === "updated"}<span class="tag warn">zmieniony, niewydany</span>
                  {:else if m.optional}<span class="small muted">opcjonalny{m.optional.default ? "" : ", domyślnie wyłączony"}</span>
                  {:else if m.side === "server"}<span class="small muted">tylko na serwerze gry</span>
                  {:else if m.path && !m.path.startsWith("mods/")}<span class="small muted">{m.path.split("/")[0]}</span>{/if}
                </td>
                <td class="r"><button class="btn sm" onclick={() => remove(m)} aria-label="Usuń {m.name}">Usuń</button></td>
              </tr>
            {:else}
              <tr><td colspan="5" class="empty">Paczka jest pusta — wyszukaj mod powyżej.</td></tr>
            {/each}
            {#each p.changes.filter((c: any) => c.kind === "removed") as c}
              <tr><th scope="row" class="faint"><s>{c.text}</s></th><td></td><td class="hide-m"></td><td><span class="tag bad">usunięty, niewydany</span></td><td></td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if current === "configi"}
      <Configs id={p.id} />
    {:else if current === "wydania"}
      <div class="card" style="padding: 8px 12px">
        <table class="t">
          <thead><tr><th>Wersja</th><th>Wydana</th></tr></thead>
          <tbody>
            {#each p.releases as r}<tr><th scope="row" class="mono">{r.version}</th><td>{date(r.at)}</td></tr>{:else}<tr><td colspan="2" class="empty">Jeszcze nie wydana.</td></tr>{/each}
          </tbody>
        </table>
      </div>
    {:else}
      <div class="grid g-wide">
        <div class="card" style="padding: 0; overflow: hidden">
          <div class="row" style="padding: 12px 16px; border-bottom: 1px solid var(--color-border-subtle)">
            <code class="grow">pack.toml</code>
            <button class="btn primary sm" onclick={saveToml} disabled={tomlBusy || toml === p.toml}>Zapisz</button>
          </div>
          <textarea class="code" bind:value={toml} spellcheck="false" aria-label="pack.toml"></textarea>
        </div>
        <div class="stack">
          <div class="card">
            <h2>Obrazki</h2>
            <p class="small muted">Ikona: kwadratowy PNG (najlepiej 32×32 lub 64×64, pikselowy). Baner: szeroki PNG lub WebP, ok. 2256×640. Widać je po wydaniu.</p>
            <div class="row" style="margin-bottom: 8px">
              <label class="btn sm">Ikona…<input type="file" accept="image/png" hidden onchange={(e) => setImage("icon", (e.target as HTMLInputElement).files)} /></label>
              {#if p.icon}<button class="btn sm" onclick={() => removeImage("icon")}>Usuń ikonę</button>{/if}
            </div>
            <div class="row">
              <label class="btn sm">Baner…<input type="file" accept="image/png,image/webp" hidden onchange={(e) => setImage("banner", (e.target as HTMLInputElement).files)} /></label>
              {#if p.banner}<button class="btn sm" onclick={() => removeImage("banner")}>Usuń baner</button>{/if}
            </div>
          </div>
          <div class="card">
            <h2>Pomoc</h2>
            <p class="small muted">Tu zmienisz nazwę, opis, RAM (<code>[memory]</code>), adres serwera (<code>[server]</code>), argumenty JVM i reguły configów. Plik jest sprawdzany przed zapisem; <code>id</code> paczki musi zostać. Zmiany trafią do graczy z następnym wydaniem.</p>
          </div>
        </div>
      </div>
    {/if}
  {:else if !error && !packs.length}
    <div class="card"><p class="empty">Nie ma jeszcze paczek. Utwórz pierwszą przyciskiem „Nowa paczka”.</p></div>
  {/if}
</div>

<Dialog bind:open={addOpen} title="Dodaj {addTitle}">
  <form class="stack" onsubmit={add}>
    <div class="field">
      <label for="side">Gdzie</label>
      <select id="side" class="input" bind:value={addSide}>
        <option value="">wg Modrinth (klient i/lub serwer)</option>
        <option value="client">tylko gracze</option>
        <option value="server">tylko serwer gry</option>
      </select>
    </div>
    <label class="row"><input type="checkbox" bind:checked={addOptional} /> Gracz może go wyłączyć</label>
    {#if addOptional}
      <label class="row"><input type="checkbox" bind:checked={addOff} /> Domyślnie wyłączony</label>
      <input class="input" placeholder="Opis dla graczy (opcjonalnie)" bind:value={addDesc} maxlength="200" />
    {/if}
    <p class="small muted" style="margin: 0">Wymagane zależności dodadzą się same. Mod pojawi się u graczy po wydaniu.</p>
    <div class="row"><button class="btn primary" disabled={addBusy}>{addBusy ? "Dodaję…" : "Dodaj"}</button><button type="button" class="btn" onclick={() => (addOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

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
      <div class="row">
        <div class="field grow"><label for="nmc">Minecraft</label><input id="nmc" class="input" bind:value={newMc} required /></div>
        <div class="field grow">
          <label for="nl">Loader</label>
          <select id="nl" class="input" bind:value={newLoader}><option value="fabric">Fabric</option><option value="neoforge">NeoForge</option><option value="forge">Forge</option></select>
        </div>
      </div>
    {:else}
      <div class="field"><label for="nf">Plik .mrpack</label><input id="nf" type="file" accept=".mrpack" bind:files={newFile} /></div>
      <div class="field"><label for="ns">…albo projekt z Modrinth (slug[@wersja])</label><input id="ns" class="input" bind:value={newSlug} placeholder="np. fabulously-optimized" /></div>
    {/if}
    {#if newError}<div class="err">{newError}</div>{/if}
    <div class="row"><button class="btn primary" disabled={newBusy}>{newBusy ? "Tworzę… (to może potrwać)" : "Utwórz"}</button><button type="button" class="btn" onclick={() => (newOpen = false)}>Anuluj</button></div>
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
  .icon {
    width: 72px;
    height: 72px;
    border-radius: 10px;
    background: var(--color-bg-elevated);
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--font-family-display);
    font-size: 24px;
    flex-shrink: 0;
  }
  .hit {
    padding: 8px;
    flex-wrap: nowrap;
    border-radius: 6px;
  }
  .hit:hover {
    background: var(--color-bg-elevated);
  }
  .hit img {
    border-radius: 6px;
  }
  .ell {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  label.btn {
    cursor: pointer;
  }
</style>
