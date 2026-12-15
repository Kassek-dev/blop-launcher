<!-- "Dodaj mody": Modrinth browser for one pack — everything for its Minecraft version (and loader, for mods),
     most popular first without a phrase; type, categories, sort; "Dodaj…" opens the add dialog. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { enc, get, post } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { act, toast } from "../lib/ui.svelte";
  import VersionSelect from "../lib/VersionSelect.svelte";

  let { id, minecraft, loader, onadded }: { id: string; minecraft: string; loader: string; onadded: () => void } = $props();

  type Kind = "mod" | "resourcepack" | "shader" | "datapack";
  const KINDS: [Kind, string][] = [
    ["mod", "Mody"],
    ["resourcepack", "Resourcepacki"],
    ["shader", "Shadery"],
    ["datapack", "Datapacki"],
  ];
  const SORTS: [string, string][] = [
    ["downloads", "Najpopularniejsze"],
    ["follows", "Najczęściej obserwowane"],
    ["updated", "Ostatnio zaktualizowane"],
    ["newest", "Najnowsze"],
    ["relevance", "Najlepiej pasujące"],
  ];
  // Modrinth category names → Polish (the rest shows as is).
  const CAT_PL: Record<string, string> = {
    adventure: "przygoda", cursed: "dziwne", decoration: "dekoracje", economy: "ekonomia", equipment: "ekwipunek",
    food: "jedzenie", "game-mechanics": "mechanika gry", library: "biblioteki", magic: "magia", management: "zarządzanie",
    minigame: "minigry", mobs: "moby", optimization: "optymalizacja", social: "społeczność", storage: "przechowywanie",
    technology: "technologia", transportation: "transport", utility: "narzędzia", worldgen: "generowanie świata",
    "vanilla-like": "jak vanilla", realistic: "realistyczne", simplistic: "proste", themed: "tematyczne", tweaks: "poprawki",
    "semi-realistic": "półrealistyczne", cartoon: "kreskówkowe", fantasy: "fantasy", atmosphere: "atmosfera",
    bloom: "bloom", shadows: "cienie", reflections: "odbicia", "colored-lighting": "kolorowe światło", "path-tracing": "path tracing",
    pbr: "PBR", foliage: "roślinność", potato: "bardzo słabe PC", low: "słabe PC", medium: "średnie PC", high: "mocne PC",
    audio: "dźwięki", blocks: "bloki", entities: "stworzenia", environment: "otoczenie", fonts: "czcionki", gui: "interfejs",
    items: "przedmioty", locale: "języki", models: "modele", "core-shaders": "core shadery", "combat": "walka",
  };
  const GROUP_PL: Record<string, string> = { categories: "Kategorie", features: "Cechy", resolutions: "Rozdzielczość", "performance impact": "Wymagania" };
  const LOADER_TAGS = new Set(["fabric", "forge", "neoforge", "quilt", "liteloader", "modloader", "rift", "bukkit", "spigot", "paper", "purpur", "folia", "sponge", "bungeecord", "velocity", "waterfall", "iris", "optifine", "canvas", "vanilla", "minecraft", "datapack", "babric", "bta-babric", "legacy-fabric", "ornithe", "nilloader", "java-agent", "mrpack"]);
  const catName = (c: string) => CAT_PL[c] ?? c.replace(/-/g, " ");

  let kind: Kind = $state("mod");
  let q = $state("");
  let sort = $state("downloads");
  let cats: string[] = $state([]);
  let allCats: Record<string, { name: string; group: string }[]> = $state({});
  let hits: any[] = $state([]);
  let total = $state(0);
  let loading = $state(false);
  let error = $state("");
  let seq = 0;

  // Filters open on a wide screen, folded on a phone.
  let filtersOpen = $state(true);
  onMount(async () => {
    filtersOpen = !window.matchMedia("(max-width: 800px)").matches;
    allCats = (await get("/modrinth/categories").catch(() => ({}))) ?? {};
  });

  const groups = $derived.by(() => {
    const list = allCats[kind === "datapack" ? "mod" : kind] ?? [];
    const g: Record<string, string[]> = {};
    for (const c of list) (g[c.group] ??= []).push(c.name);
    return Object.entries(g);
  });

  async function search(append = false) {
    const my = ++seq;
    loading = true;
    error = "";
    const params = new URLSearchParams({ type: kind, sort: q.trim() && sort === "downloads" ? "relevance" : sort, offset: String(append ? hits.length : 0) });
    if (q.trim()) params.set("q", q.trim());
    if (cats.length) params.set("categories", cats.join(","));
    try {
      const r = await get(`/packs/${enc(id)}/search?${params}`);
      if (my !== seq) return;
      hits = append ? [...hits, ...r.hits] : r.hits;
      total = r.total ?? 0;
    } catch (e) {
      if (my === seq) error = (e as Error).message;
    }
    if (my === seq) loading = false;
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void kind;
    void sort;
    void cats.length;
    void q;
    clearTimeout(timer);
    timer = setTimeout(() => search(false), q ? 350 : 0);
    return () => clearTimeout(timer);
  });
  function setKind(k: Kind) {
    if (k === kind) return;
    kind = k;
    cats = [];
  }
  function toggleCat(c: string) {
    cats = cats.includes(c) ? cats.filter((x) => x !== c) : [...cats, c].slice(-5);
  }

  // ---- Add ----
  let addOpen = $state(false);
  let addHit: any = $state(null);
  let addSide = $state("");
  let addVersion = $state("");
  let addOptional = $state(false);
  let addOff = $state(false);
  let addDesc = $state("");
  let addBusy = $state(false);
  function openAdd(h: any) {
    addHit = h;
    addSide = h.serverSide === "unsupported" ? "client" : h.clientSide === "unsupported" ? "server" : "";
    addVersion = "";
    addOptional = false;
    addOff = false;
    addDesc = "";
    addOpen = true;
  }
  async function add(e: SubmitEvent) {
    e.preventDefault();
    addBusy = true;
    const r = await act(() =>
      post(`/packs/${enc(id)}/mods`, { reference: `modrinth:${addHit.slug}${addVersion ? `@${addVersion}` : ""}`, side: addSide || null, optional: addOptional, off: addOff, description: addDesc || null }),
    );
    addBusy = false;
    if (r) {
      toast(`Dodano: ${r.join(", ")}`);
      addOpen = false;
      hits = hits.map((h) => (h.slug === addHit.slug ? { ...h, present: true } : h));
      onadded();
    }
  }
  const fmt = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1).replace(".", ",")} mln` : n >= 1e3 ? `${Math.round(n / 1e3)} tys.` : String(n));
  const loaderName = (t: string) => ({ fabric: "Fabric", neoforge: "NeoForge", forge: "Forge" })[t] ?? t;
</script>

<div class="browser">
  <aside class="filters">
    <div class="stack" style="gap: 4px">
      {#each KINDS as [k, label]}
        <button class="kind" aria-pressed={kind === k} onclick={() => setKind(k)}>{label}</button>
      {/each}
    </div>
    <details class="catbox" bind:open={filtersOpen}>
      <summary>Filtry{cats.length ? ` (${cats.length})` : ""}</summary>
      {#each groups as [group, names]}
        <div>
          <div class="gh">{GROUP_PL[group] ?? group}</div>
          <div class="chips">
            {#each names as c}
              <button class="chip" aria-pressed={cats.includes(c)} onclick={() => toggleCat(c)}>{catName(c)}</button>
            {/each}
          </div>
        </div>
      {/each}
    </details>
  </aside>

  <div class="results">
    <div class="row searchrow">
      <input class="input grow" type="search" placeholder="Szukaj na Modrinth…" bind:value={q} aria-label="Szukaj" />
      <select class="input" style="width: auto" bind:value={sort} aria-label="Sortowanie">
        {#each SORTS as [k, l]}<option value={k}>{l}</option>{/each}
      </select>
    </div>
    <p class="small muted" style="margin: 0 0 12px">
      Dla Minecrafta {minecraft}{kind === "mod" ? ` i ${loaderName(loader)}` : ""} · {total.toLocaleString("pl")} wyników{#if cats.length} · filtry: {cats.map(catName).join(", ")} <button class="link" onclick={() => (cats = [])}>wyczyść</button>{/if}
    </p>
    {#if error}<p class="err">{error}</p>{/if}
    <div class="cards">
      {#each hits as h (h.slug)}
        <div class="mod">
          {#if h.icon}<img src={h.icon} alt="" width="48" height="48" referrerpolicy="no-referrer" loading="lazy" />{:else}<span class="noicon"></span>{/if}
          <div class="grow" style="min-width: 0">
            <div class="row" style="gap: 6px; flex-wrap: nowrap">
              <a class="title" href="https://modrinth.com/{h.type}/{enc(h.slug)}" target="_blank" rel="noopener noreferrer">{h.title}</a>
              <span class="small faint ell">{h.author}</span>
            </div>
            <div class="small muted desc">{h.description}</div>
            <div class="row" style="gap: 6px; margin-top: 6px">
              <span class="small muted">⬇ {fmt(h.downloads ?? 0)}</span>
              {#each (h.categories ?? []).filter((c: string) => !LOADER_TAGS.has(c)).slice(0, 3) as c}<span class="chip">{catName(c)}</span>{/each}
            </div>
          </div>
          <div class="add">
            {#if h.present}<span class="tag ok">w paczce</span>{:else}<button class="btn sm primary" onclick={() => openAdd(h)}>Dodaj…</button>{/if}
          </div>
        </div>
      {/each}
    </div>
    {#if loading}<p class="muted">Szukam…</p>{:else if !hits.length && !error}<p class="muted">Nic nie znaleziono.</p>{/if}
    {#if !loading && hits.length < total}
      <div style="text-align: center; margin-top: 12px"><button class="btn" onclick={() => search(true)}>Pokaż więcej</button></div>
    {/if}
  </div>
</div>

<Dialog bind:open={addOpen} title="Dodaj {addHit?.title ?? ''}">
  <form class="stack" onsubmit={add}>
    {#if addHit}<VersionSelect pack={id} project={addHit.slug} bind:value={addVersion} />{/if}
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
    <p class="small muted" style="margin: 0">Wymagane zależności dodadzą się same. Pojawi się u graczy po wydaniu.</p>
    <div class="row"><button class="btn primary" disabled={addBusy}>{addBusy ? "Dodaję…" : "Dodaj"}</button><button type="button" class="btn" onclick={() => (addOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

<style>
  .browser {
    display: grid;
    grid-template-columns: 220px 1fr;
    gap: 20px;
    align-items: start;
  }
  .filters {
    display: flex;
    flex-direction: column;
    gap: 16px;
    position: sticky;
    top: 12px;
  }
  .kind {
    text-align: left;
    background: none;
    border: 0;
    border-radius: var(--radius-md);
    padding: 8px 10px;
    color: var(--color-text-secondary);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }
  .kind[aria-pressed="true"] {
    background: var(--color-bg-elevated);
    color: var(--color-text-primary);
    box-shadow: inset 3px 0 0 var(--color-accent-500);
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
  }
  .mod img,
  .noicon {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-md);
    flex-shrink: 0;
    background: var(--color-bg-elevated);
  }
  .title {
    font-weight: 600;
    color: var(--color-text-primary);
    text-decoration: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title:hover {
    text-decoration: underline;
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
  .add {
    flex-shrink: 0;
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
    .filters > .stack {
      flex-direction: row;
      flex-wrap: wrap;
    }
  }
</style>
