<!-- F-65 "Nowa paczka → Z modpacka": Modrinth modpack browser (filters like "Dodaj mody"), then the modpack's card with
     description, gallery, version and what the import takes (ADR-0021: also files from GitHub/GitLab and jars from
     overrides/mods) before creating the pack. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { categoryName as catName, GROUP_PL, LOADER_TAGS } from "../../../../app/src/lib/design/modrinthCategories";
  import { enc, get, post } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { size } from "../lib/format";
  import { act, go, toast } from "../lib/ui.svelte";

  const SORTS: [string, string][] = [
    ["downloads", "Najpopularniejsze"],
    ["follows", "Najczęściej obserwowane"],
    ["updated", "Ostatnio zaktualizowane"],
    ["newest", "Najnowsze"],
    ["relevance", "Najlepiej pasujące"],
  ];
  const LOADERS: [string, string][] = [
    ["", "Każdy"],
    ["fabric", "Fabric"],
    ["neoforge", "NeoForge"],
    ["forge", "Forge"],
  ];
  const loaderName = (l: string) => LOADERS.find(([k]) => k === l)?.[1] ?? l;
  const fmt = (n: number) => new Intl.NumberFormat("pl", { notation: "compact", maximumFractionDigits: 1 }).format(n);
  const REASON: Record<string, string> = {
    NotModrinth: "z innego adresu",
    Jar: "plik .jar w overrides",
    Folder: "nieobsługiwany folder",
    NotAllowed: "nie pasuje do loadera",
    OtherSide: "żadna strona",
  };

  let q = $state("");
  let sort = $state("downloads");
  let mc = $state("");
  let loader = $state("");
  let cats: string[] = $state([]);
  let mcList: string[] = $state([]);
  let allCats: { name: string; group: string }[] = $state([]);
  let hits: any[] = $state([]);
  let total = $state(0);
  let loading = $state(false);
  let error = $state("");
  let seq = 0;
  let filtersOpen = $state(true);

  onMount(async () => {
    filtersOpen = !window.matchMedia("(max-width: 800px)").matches;
    const c = await get("/modrinth/categories").catch(() => ({}));
    allCats = c?.modpack ?? [];
    const v = await get("/versions").catch(() => null);
    mcList = v?.releases ?? [];
  });
  const groups = $derived.by(() => {
    const g: Record<string, string[]> = {};
    for (const c of allCats) (g[c.group] ??= []).push(c.name);
    return Object.entries(g);
  });

  async function search(append = false) {
    const my = ++seq;
    loading = true;
    error = "";
    const p = new URLSearchParams({ sort: q.trim() && sort === "downloads" ? "relevance" : sort, offset: String(append ? hits.length : 0) });
    if (q.trim()) p.set("q", q.trim());
    if (mc) p.set("mc", mc);
    if (loader) p.set("loader", loader);
    if (cats.length) p.set("categories", cats.join(","));
    try {
      const r = await get(`/modrinth/modpacks?${p}`);
      if (my !== seq) return;
      hits = append ? [...hits, ...r.hits.filter((h: any) => !hits.some((x) => x.id === h.id))] : r.hits;
      total = r.total ?? 0;
    } catch (e) {
      if (my === seq) error = (e as Error).message;
    }
    if (my === seq) loading = false;
  }
  $effect(() => {
    void sort;
    void mc;
    void loader;
    void cats;
    const t = setTimeout(() => search(), q ? 300 : 0);
    void q;
    return () => clearTimeout(t);
  });
  function toggleCat(c: string) {
    cats = cats.includes(c) ? cats.filter((x) => x !== c) : [...cats, c].slice(-5);
  }
  const filtered = $derived(!!(mc || loader || cats.length));

  // ---- Card ----
  let open = $state(false);
  let hit: any = $state(null);
  let card: any = $state(null);
  let version = $state("");
  let preview: any = $state(null);
  let previewing = $state(false);
  let previewError = $state("");
  let newId = $state("");
  let busy = $state(false);

  const fits = (v: any) => (!mc || v.minecraft.includes(mc)) && (!loader || v.loaders.includes(loader));
  const line = (v: any) => `${v.number} · Minecraft ${v.minecraft[0] ?? "?"} · ${v.loaders.map(loaderName).join(", ")}${v.type !== "release" ? ` (${v.type})` : ""}${v.size ? ` · ${size(v.size)}` : ""}`;
  const slugId = (s: string) =>
    s
      .toLowerCase()
      .replace(/[^a-z0-9-]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 48) || "modpack";

  async function openCard(h: any) {
    hit = h;
    card = null;
    preview = null;
    previewError = "";
    version = "";
    newId = slugId(h.slug);
    open = true;
    card = await act(() => get(`/modrinth/modpacks/${enc(h.id)}`));
    if (!card || hit !== h) return;
    const pick = (l: any[]) => l.find((v) => v.type === "release") ?? l[0];
    version = (pick(card.versions.filter(fits)) ?? pick(card.versions))?.id ?? "";
  }
  let pseq = 0;
  async function loadPreview(v: string) {
    const my = ++pseq;
    preview = null;
    previewError = "";
    if (!v || !card) return;
    previewing = true;
    try {
      const r = await get(`/modrinth/modpack-preview?slug=${enc(card.slug)}&version=${enc(v)}`);
      if (my === pseq) preview = r;
    } catch (e) {
      if (my === pseq) previewError = (e as Error).message;
    }
    if (my === pseq) previewing = false;
  }
  $effect(() => {
    const v = version;
    if (open && v) untrack(() => loadPreview(v));
  });

  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!card || !version) return;
    busy = true;
    const r = await act(() => post(`/packs/import?id=${enc(newId)}&slug=${enc(`${card.slug}@${version}`)}`));
    busy = false;
    if (r) {
      toast(`Zaimportowano „${r.name}”: ${r.added} pozycji${r.failed.length ? `, pominięto ${r.failed.length}` : ""}`);
      open = false;
      go(`/paczki/${enc(newId)}`);
    }
  }
  /** Markdown/HTML of the long description as readable text. */
  const plain = (md: string) =>
    md
      .replace(/<[^>]+>/g, "")
      .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
      .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
      .replace(/^#{1,6}\s*/gm, "")
      .replace(/[*_`]{1,3}/g, "")
      .replace(/\n{3,}/g, "\n\n")
      .trim();
</script>

<div class="page">
  <a class="back" href="#/paczki">← Paczki</a>
  <div class="head">
    <div>
      <h1>Nowa paczka z modpacka</h1>
      <p class="sub">Modpacki z Modrinth dla Fabric, NeoForge i Forge. Kliknij modpack, żeby zobaczyć opis i zawartość, potem utwórz z niego paczkę serwera.</p>
    </div>
  </div>
  <div class="browser">
    <aside class="filters">
      <details class="catbox" bind:open={filtersOpen}>
        <summary>Filtry{filtered ? " (włączone)" : ""}</summary>
        <div class="field">
          <label for="fmc" class="gh">Minecraft</label>
          <select id="fmc" class="input" bind:value={mc}>
            <option value="">Każda wersja</option>
            {#each mcList as v}<option value={v}>{v}</option>{/each}
          </select>
        </div>
        <div>
          <div class="gh">Loader</div>
          <div class="chips">
            {#each LOADERS as [k, l]}<button class="chip" aria-pressed={loader === k} onclick={() => (loader = k)}>{l}</button>{/each}
          </div>
        </div>
        {#each groups as [group, names]}
          <div>
            <div class="gh">{GROUP_PL[group] ?? group}</div>
            <div class="chips">
              {#each names as c}<button class="chip" aria-pressed={cats.includes(c)} onclick={() => toggleCat(c)}>{catName(c)}</button>{/each}
            </div>
          </div>
        {/each}
      </details>
    </aside>

    <div class="results">
      <div class="row searchrow">
        <input class="input grow" type="search" placeholder="Szukaj modpacków na Modrinth…" bind:value={q} aria-label="Szukaj" />
        <select class="input" style="width: auto" bind:value={sort} aria-label="Sortowanie">
          {#each SORTS as [k, l]}<option value={k}>{l}</option>{/each}
        </select>
      </div>
      <p class="small muted" style="margin: 0 0 12px">
        {total.toLocaleString("pl")} modpacków{#if filtered} · <button class="link" onclick={() => { mc = ""; loader = ""; cats = []; }}>wyczyść filtry</button>{/if}
      </p>
      {#if error}<p class="err">{error}</p>{/if}
      <div class="cards">
        {#each hits as h (h.id)}
          <button class="mod" onclick={() => openCard(h)}>
            {#if h.icon}<img src={h.icon} alt="" width="48" height="48" referrerpolicy="no-referrer" loading="lazy" />{:else}<span class="noicon"></span>{/if}
            <span class="grow" style="min-width: 0">
              <span class="row" style="gap: 6px; flex-wrap: nowrap"><span class="title">{h.title}</span><span class="small faint ell">{h.author}</span></span>
              <span class="small muted desc">{h.description}</span>
              <span class="row" style="gap: 6px; margin-top: 6px">
                <span class="small muted">⬇ {fmt(h.downloads ?? 0)}</span>
                {#each (h.categories ?? []).filter((c: string) => !LOADER_TAGS.has(c)).slice(0, 3) as c}<span class="chip">{catName(c)}</span>{/each}
              </span>
            </span>
          </button>
        {/each}
      </div>
      {#if loading}<p class="muted">Szukam…</p>{:else if !hits.length && !error}<p class="muted">Nic nie znaleziono.</p>{/if}
      {#if !loading && hits.length < total}
        <div style="text-align: center; margin-top: 12px"><button class="btn" onclick={() => search(true)}>Pokaż więcej</button></div>
      {/if}
    </div>
  </div>
</div>

<Dialog bind:open wide title={hit?.title ?? ""}>
  {#if hit}
    <form class="stack" onsubmit={create}>
      <div class="row" style="gap: 14px; flex-wrap: nowrap; align-items: flex-start">
        {#if card?.icon ?? hit.icon}<img class="big" src={card?.icon ?? hit.icon} alt="" width="64" height="64" referrerpolicy="no-referrer" />{/if}
        <div class="grow" style="min-width: 0">
          <div class="small muted">{hit.author} · ⬇ {fmt(card?.downloads ?? hit.downloads ?? 0)}{#if card} · ♥ {fmt(card.followers ?? 0)}{/if}</div>
          <p style="margin: 6px 0 0">{card?.description ?? hit.description}</p>
        </div>
        {#if card}<a class="btn sm" href={card.url} target="_blank" rel="noopener noreferrer">Modrinth ↗</a>{/if}
      </div>
      {#if card?.gallery?.length}
        <div class="gallery">{#each card.gallery.slice(0, 4) as g}<img src={g} alt="" loading="lazy" referrerpolicy="no-referrer" />{/each}</div>
      {/if}
      {#if card?.body}
        <details><summary class="small">Pełny opis</summary><p class="pre">{plain(card.body)}</p></details>
      {/if}
      {#if !card}
        <p class="muted">Wczytuję…</p>
      {:else if !card.versions.length}
        <p class="err">Ten modpack nie ma wersji dla Fabric, NeoForge ani Forge.</p>
      {:else}
        <div class="field">
          <label for="mpv">Wersja modpacka</label>
          <select id="mpv" class="input" bind:value={version} disabled={busy}>
            {#if filtered && card.versions.some(fits)}
              <optgroup label="Pasujące do filtrów">{#each card.versions.filter(fits) as v}<option value={v.id}>{line(v)}</option>{/each}</optgroup>
              <optgroup label="Pozostałe">{#each card.versions.filter((v: any) => !fits(v)) as v}<option value={v.id}>{line(v)}</option>{/each}</optgroup>
            {:else}
              {#each card.versions as v}<option value={v.id}>{line(v)}</option>{/each}
            {/if}
          </select>
        </div>
        {#if previewing}
          <p class="small muted" style="margin: 0">Sprawdzam zawartość modpacka…</p>
        {:else if previewError}
          <p class="err">{previewError}</p>
        {:else if preview}
          <div class="box">
            <div>Minecraft {preview.minecraft} · {preview.loader ? `${loaderName(preview.loader.type)} ${preview.loader.version}` : "vanilla"} · {size(preview.size)}</div>
            <div class="small muted">
              Z Modrinth: {preview.mods} modów, {preview.others} innych{#if preview.fromServer} · na serwer Blop (GitHub, GitLab, pliki z overrides): {preview.fromServer}{/if}
            </div>
            {#if preview.skipped.length}
              <details style="margin-top: 6px">
                <summary class="small warn-t">Pominięte ({preview.skipped.length})</summary>
                <ul class="small">{#each preview.skipped as s}<li><code>{s.name}</code> · {REASON[s.reason] ?? s.reason}</li>{/each}</ul>
              </details>
            {:else}
              <div class="small ok-t">Nic nie zostanie pominięte.</div>
            {/if}
          </div>
        {/if}
        <div class="field">
          <label for="mpid">Identyfikator nowej paczki</label>
          <input id="mpid" class="input" bind:value={newId} required pattern="[a-z0-9][a-z0-9\-]{'{'}1,47{'}'}" />
          <span class="hint">Nazwę, RAM i adres serwera ustawisz potem. Import niczego nie wydaje.</span>
        </div>
        <div class="row">
          <button class="btn primary" disabled={busy || previewing || !version}>{busy ? "Tworzę… (to może potrwać)" : "Utwórz paczkę"}</button>
          <button type="button" class="btn" onclick={() => (open = false)}>Anuluj</button>
        </div>
      {/if}
    </form>
  {/if}
</Dialog>

<style>
  .back {
    display: inline-block;
    margin-bottom: 12px;
    color: var(--color-text-secondary);
    text-decoration: none;
  }
  .browser {
    display: grid;
    grid-template-columns: 220px 1fr;
    gap: 20px;
    align-items: start;
  }
  .filters {
    position: sticky;
    top: 12px;
  }
  .catbox > summary {
    display: none;
  }
  .catbox {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .catbox[open] {
    display: flex;
  }
  .searchrow {
    flex-wrap: nowrap;
    margin-bottom: 12px;
  }
  .gh {
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--color-text-tertiary, var(--color-text-secondary));
    margin-bottom: 6px;
    display: block;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button.chip {
    cursor: pointer;
    color: var(--color-text-secondary);
    font-family: inherit;
  }
  button.chip[aria-pressed="true"] {
    border-color: var(--color-accent-500);
    color: var(--color-text-primary);
    background: color-mix(in srgb, var(--color-accent-500) 18%, var(--color-bg-elevated));
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 10px;
  }
  .mod {
    display: flex;
    gap: 12px;
    padding: 12px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    align-items: flex-start;
    text-align: left;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .mod:hover {
    border-color: var(--color-border-strong);
  }
  .mod > .grow {
    display: flex;
    flex-direction: column;
  }
  .mod img,
  .noicon {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-md);
    flex-shrink: 0;
    background: var(--color-bg-elevated);
  }
  .big {
    border-radius: var(--radius-md);
    flex-shrink: 0;
  }
  .title {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .desc {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    margin-top: 2px;
  }
  .ell {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .gallery {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .gallery img {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
  }
  .pre {
    white-space: pre-wrap;
    max-height: 240px;
    overflow-y: auto;
    font-size: 13px;
    color: var(--color-text-secondary);
  }
  .box {
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
  }
  .box ul {
    margin: 6px 0 0;
    padding-left: 18px;
    max-height: 140px;
    overflow-y: auto;
  }
  .warn-t {
    color: var(--color-state-warning);
    cursor: pointer;
  }
  .ok-t {
    color: var(--color-state-success);
  }
  .link {
    background: none;
    border: 0;
    padding: 0;
    color: var(--color-accent-500);
    cursor: pointer;
    font: inherit;
  }
  @media (max-width: 800px) {
    .searchrow {
      flex-wrap: wrap;
    }
    .searchrow > * {
      flex: 1 1 100%;
      width: 100% !important;
    }
    .catbox {
      display: block;
    }
    .catbox > summary {
      display: list-item;
      cursor: pointer;
      font-weight: 600;
      margin-bottom: 10px;
    }
    .catbox > div {
      margin-bottom: 12px;
    }
    .browser {
      grid-template-columns: 1fr;
    }
    .filters {
      position: static;
    }
    .gallery {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
