<!-- V-12 "Dodaj zawartość": the same browser as "Dodaj mody" in the admin panel (F-57). Filters on the left, cards for the
     pack's Minecraft and loader on the right; "Dodaj…" opens the mod's card with the version choice. -->
<script lang="ts">
  import { type CategoryView, type HitView, type LocalDetails, local } from "../api/client";
  import { loaderName } from "../api/loader";
  import { categoryName, GROUP_PL, LOADER_TAGS } from "../design/modrinthCategories";
  import { lang, t, type Key } from "../i18n";
  import { describeLocal } from "../state/app.svelte";

  type Kind = "mod" | "resourcepack" | "shader";
  let { details, kind = $bindable("mod"), onOpen }: { details: LocalDetails; kind?: Kind; onOpen: (h: HitView) => void } = $props();

  const id = $derived(details.pack.id);
  const allowed = $derived(!!details.pack.loader || kind === "resourcepack");
  const target = $derived(
    `Minecraft ${details.pack.minecraft}${kind === "mod" && details.pack.loader ? ` · ${loaderName(details.pack.loader)}` : ""}`,
  );
  const kinds: { id: Kind; key: Key }[] = [
    { id: "mod", key: "local.kindMods" },
    { id: "resourcepack", key: "local.kindRp" },
    { id: "shader", key: "local.kindShaders" },
  ];
  const sorts: { id: string; key: Key }[] = [
    { id: "downloads", key: "local.sortPopular" },
    { id: "follows", key: "local.sortFollows" },
    { id: "updated", key: "local.sortUpdated" },
    { id: "newest", key: "local.sortNewest" },
    { id: "relevance", key: "local.sortRelevance" },
  ];
  const catName = (c: string) => categoryName(c, lang() === "pl");
  const groupName = (g: string) => (lang() === "pl" && GROUP_PL[g]) || g;

  let allCats = $state<CategoryView[]>([]);
  let cats = $state<string[]>([]);
  let query = $state("");
  let sort = $state("downloads");
  let hits = $state<HitView[]>([]);
  let total = $state(0);
  let loading = $state(false);
  let error = $state("");
  let seq = 0;

  local
    .categories()
    .then((c) => (allCats = c ?? []))
    .catch(() => {}); // no filters; the search reports a lost connection itself

  const groups = $derived.by(() => {
    const g: Record<string, string[]> = {};
    for (const c of allCats) if (c.kind === kind) (g[c.group] ??= []).push(c.name);
    return Object.entries(g);
  });
  const inPack = $derived(new Set(details.items.map((i) => i.projectId)));
  const downloads = (n: number | null) => new Intl.NumberFormat(lang(), { notation: "compact", maximumFractionDigits: 1 }).format(n ?? 0);

  async function search(append = false) {
    const n = ++seq;
    error = "";
    if (!allowed) {
      hits = [];
      total = 0;
      loading = false;
      return;
    }
    loading = true;
    const q = query.trim();
    try {
      const r = await local.search(id, kind, q, q && sort === "downloads" ? "relevance" : sort, append ? hits.length : 0, cats);
      if (n !== seq) return;
      hits = append ? [...hits, ...r.hits.filter((h) => !hits.some((x) => x.projectId === h.projectId))] : r.hits;
      total = r.total;
    } catch (e) {
      if (n === seq) error = describeLocal(e);
    } finally {
      if (n === seq) loading = false;
    }
  }

  $effect(() => {
    void kind;
    void sort;
    void cats;
    const timer = setTimeout(() => void search(), query ? 300 : 0);
    return () => clearTimeout(timer);
  });

  function setKind(k: Kind) {
    if (k === kind) return;
    kind = k;
    cats = []; // they differ per type
  }
  function toggleCat(c: string) {
    cats = cats.includes(c) ? cats.filter((x) => x !== c) : [...cats, c].slice(-5);
  }
</script>

<div class="browser">
  <aside class="filters" aria-label={t("local.filters")}>
    <div class="kinds" role="group" aria-label={t("local.kind")}>
      {#each kinds as k (k.id)}
        <button class="kind" aria-pressed={kind === k.id} onclick={() => setKind(k.id)}>{t(k.key)}</button>
      {/each}
    </div>
    {#if allowed}
      {#each groups as [group, names] (group)}
        <div>
          <div class="overline gh">{groupName(group)}</div>
          <div class="chips">
            {#each names as c (c)}
              <button class="chip cat" aria-pressed={cats.includes(c)} onclick={() => toggleCat(c)}>{catName(c)}</button>
            {/each}
          </div>
        </div>
      {/each}
    {/if}
  </aside>

  <div class="results">
    {#if !allowed}
      <p class="alert info">{kind === "mod" ? t("local.vanillaNoMods") : t("local.vanillaNoShaders")}</p>
    {:else}
      <div class="searchrow">
        <input class="input" type="search" aria-label={t("local.searchLabel")} placeholder={t("local.searchPlaceholder")} bind:value={query} />
        <select class="input" aria-label={t("local.sort")} bind:value={sort}>
          {#each sorts as s (s.id)}<option value={s.id}>{t(s.key)}</option>{/each}
        </select>
      </div>
      <p class="hint">
        {t("local.results", { target, n: total.toLocaleString(lang()) })}
        {#if cats.length}· {cats.map(catName).join(", ")} <button class="link" onclick={() => (cats = [])}>{t("local.clearFilters")}</button>{/if}
      </p>
      {#if kind === "shader" && details.shaderMod}
        <p class="hint">{t("local.shaderNeeds", { mod: details.shaderMod === "oculus" ? "Oculus" : "Iris" })}</p>
      {/if}
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
      <ul class="cards">
        {#each hits as h (h.projectId)}
          <li>
            {#if h.iconUrl}<img class="ic" src={h.iconUrl} alt="" loading="lazy" />{:else}<span class="ic letter">{h.title[0]}</span>{/if}
            <div class="text">
              <div class="tl"><button class="name" title={t("local.details", { name: h.title })} onclick={() => onOpen(h)}>{h.title}</button> <span class="muted author">{h.author}</span></div>
              <div class="desc">{h.description}</div>
              <div class="chips meta">
                <span class="hint num">⬇ {downloads(h.downloads)}</span>
                {#each h.categories.filter((c) => !LOADER_TAGS.has(c)).slice(0, 3) as c (c)}<span class="chip">{catName(c)}</span>{/each}
              </div>
            </div>
            {#if h.inPack || inPack.has(h.projectId)}
              <span class="in">{t("local.inPack")}</span>
            {:else}
              <button class="btn primary sm" aria-label={t("local.addFor", { name: h.title })} onclick={() => onOpen(h)}>{t("local.addMore")}</button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if loading}<p class="muted">{t("common.loading")}</p>
      {:else if !hits.length && !error}<p class="muted">{t("local.noResults")}</p>
      {:else if hits.length < total}<button class="btn more" onclick={() => search(true)}>{t("local.more")}</button>{/if}
    {/if}
  </div>
</div>

<style>
  .browser {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: 24px;
    align-items: start;
  }
  .filters {
    position: sticky;
    top: 12px;
    max-height: calc(100vh - var(--layout-titlebar-height) - 24px);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .kinds {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .kind {
    padding: 8px 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    text-align: left;
    font-weight: 600;
    color: var(--color-text-secondary);
  }
  .kind:hover {
    color: var(--color-text-primary);
  }
  .kind[aria-pressed="true"] {
    background: var(--color-bg-elevated);
    color: var(--color-text-primary);
    box-shadow: inset 3px 0 0 var(--color-accent-500);
  }
  .gh {
    margin-bottom: 8px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .cat {
    cursor: pointer;
    color: var(--color-text-secondary);
  }
  .cat:hover {
    color: var(--color-text-primary);
  }
  .cat[aria-pressed="true"] {
    background: color-mix(in srgb, var(--color-accent-500) 18%, transparent);
    border-color: var(--color-accent-500);
    color: var(--color-text-primary);
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .results p {
    margin: 0;
  }
  .searchrow {
    display: flex;
    gap: 8px;
  }
  .searchrow input {
    flex: 1;
    min-width: 0;
  }
  .searchrow select {
    width: 220px;
    flex-shrink: 0;
  }
  .cards {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 10px;
  }
  .cards li {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
  }
  .ic {
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    border-radius: var(--radius-md);
    object-fit: cover;
    background: var(--color-bg-elevated);
  }
  .letter {
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: var(--color-text-secondary);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .tl {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .name,
  .author {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name {
    padding: 0;
    border: 0;
    background: none;
    font-weight: 600;
    color: var(--color-text-primary);
  }
  .name:hover {
    text-decoration: underline;
  }
  .author {
    flex: 1 1 0;
    min-width: 24px;
    font-size: var(--font-size-xs);
  }
  .desc {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    margin-top: 2px;
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .meta {
    margin-top: 8px;
  }
  .in {
    white-space: nowrap;
    font-size: var(--font-size-sm);
    font-weight: 600;
    color: var(--color-accent-300);
  }
  .more {
    align-self: center;
  }
  .muted {
    color: var(--color-text-muted);
  }
  .hint {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
</style>
