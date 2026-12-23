<!-- F-47 (ADR-0018), F-65 "Modpack" in "Nowa paczka": the Modrinth modpack browser (filters on the left like
     "Dodaj zawartość") or a .mrpack file → a new local pack. Clicking a modpack opens its card: description, gallery,
     version, what the import takes and skips. Only files from Modrinth are taken; after the import it is an ordinary
     local pack. -->
<script lang="ts">
  import { untrack } from "svelte";
  import {
    type CategoryView,
    type HitView,
    local,
    type ModpackCard,
    type ModpackPreview,
    type ModpackVersionView,
    modpacks,
    openUrl,
    type SkippedView,
  } from "../api/client";
  import { loaderName } from "../api/loader";
  import { categoryName, GROUP_PL, LOADER_TAGS } from "../design/modrinthCategories";
  import { randomIconSeed } from "../design/packIcon";
  import { formatBytes, lang, t, type Key } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";
  import PackIcon from "./PackIcon.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const KEY = "modpack-import";
  const LOADERS = ["fabric", "neoforge", "forge"] as const;
  const sorts: { id: string; key: Key }[] = [
    { id: "downloads", key: "local.sortPopular" },
    { id: "follows", key: "local.sortFollows" },
    { id: "updated", key: "local.sortUpdated" },
    { id: "newest", key: "local.sortNewest" },
    { id: "relevance", key: "local.sortRelevance" },
  ];
  const catName = (c: string) => categoryName(c, lang() === "pl");
  const groupName = (g: string) => (lang() === "pl" && GROUP_PL[g]) || g;
  const compact = (n: number | null | undefined) => new Intl.NumberFormat(lang(), { notation: "compact", maximumFractionDigits: 1 }).format(n ?? 0);

  // ---- Browser ----
  let query = $state("");
  let sort = $state("downloads");
  let minecraft = $state("");
  let loader = $state("");
  let cats = $state<string[]>([]);
  let mcVersions = $state<string[]>([]);
  let allCats = $state<CategoryView[]>([]);
  let hits = $state<HitView[]>([]);
  let total = $state(0);
  let searching = $state(false);
  let error = $state("");
  let seq = 0;

  local
    .versions(null)
    .then((v) => (mcVersions = v ?? []))
    .catch(() => {});
  local
    .categories()
    .then((c) => (allCats = (c ?? []).filter((x) => x.kind === "modpack")))
    .catch(() => {});
  const groups = $derived.by(() => {
    const g: Record<string, string[]> = {};
    for (const c of allCats) (g[c.group] ??= []).push(c.name);
    return Object.entries(g);
  });

  async function search(append = false) {
    const n = ++seq;
    searching = true;
    error = "";
    const q = query.trim();
    try {
      const r = await modpacks.search(q, q && sort === "downloads" ? "relevance" : sort, append ? hits.length : 0, minecraft || null, loader || null, cats);
      if (n !== seq) return;
      hits = append ? [...hits, ...r.hits.filter((h) => !hits.some((x) => x.projectId === h.projectId))] : r.hits;
      total = r.total;
    } catch (e) {
      if (n === seq) error = describeLocal(e);
    } finally {
      if (n === seq) searching = false;
    }
  }
  $effect(() => {
    void sort;
    void minecraft;
    void loader;
    void cats;
    const timer = setTimeout(() => void search(), query ? 300 : 0);
    return () => clearTimeout(timer);
  });
  function toggleCat(c: string) {
    cats = cats.includes(c) ? cats.filter((x) => x !== c) : [...cats, c].slice(-5);
  }
  const filtered = $derived(!!(minecraft || loader || cats.length));
  function clearFilters() {
    minecraft = "";
    loader = "";
    cats = [];
  }

  // ---- Card ----
  let picked = $state<HitView | null>(null);
  let card = $state<ModpackCard | null>(null);
  let versions = $state<ModpackVersionView[] | null>(null);
  let versionId = $state("");
  let preview = $state<ModpackPreview | null>(null);
  let previewing = $state(false);
  let file = $state<ModpackPreview | null>(null);
  let name = $state("");
  let seed = $state(randomIconSeed());
  let busy = $state(false);
  let done = $state<{ id: string; name: string; skipped: SkippedView[] } | null>(null);
  const progress = $derived(app.job?.packId === KEY ? app.job.progress : null);

  /** Versions that match the browser's filters first; the rest stays available. */
  const fits = (v: ModpackVersionView) => (!minecraft || v.minecraft.includes(minecraft)) && (!loader || v.loaders.includes(loader));

  async function choose(h: HitView) {
    picked = h;
    file = null;
    card = null;
    preview = null;
    name = h.title.slice(0, 64);
    versions = null;
    versionId = "";
    error = "";
    modpacks
      .project(h.projectId)
      .then((c) => {
        if (picked?.projectId === h.projectId) card = c;
      })
      .catch(() => {});
    try {
      const v = await modpacks.versions(h.projectId);
      if (picked?.projectId !== h.projectId) return;
      versions = v;
      const pick = (l: ModpackVersionView[]) => l.find((x) => x.kind === "release") ?? l[0];
      versionId = (pick(v.filter(fits)) ?? pick(v))?.id ?? "";
    } catch (e) {
      versions = [];
      error = describeLocal(e);
    }
  }

  // What the chosen version holds: the .mrpack is downloaded once and kept for the import.
  let previewSeq = 0;
  async function loadPreview(id: string) {
    const n = ++previewSeq;
    preview = null;
    if (!id || app.job) return;
    previewing = true;
    app.job = { packId: KEY, progress: null };
    try {
      const p = await modpacks.preview(id);
      if (n === previewSeq) preview = p;
    } catch (e) {
      if (n === previewSeq) error = describeLocal(e);
    } finally {
      app.job = null;
      if (n === previewSeq) previewing = false;
    }
  }
  $effect(() => {
    const id = versionId;
    // Only the chosen version triggers it (loadPreview sets app.job, which must not re-run this).
    if (picked && id) untrack(() => void loadPreview(id));
  });

  async function pickFile() {
    error = "";
    try {
      const p = await modpacks.pick();
      if (!p) return;
      file = p;
      picked = null;
      name = p.name.slice(0, 64);
    } catch (e) {
      error = describeLocal(e);
    }
  }

  function back() {
    picked = null;
    file = null;
    card = null;
    preview = null;
    error = "";
  }

  async function importIt() {
    if (app.job) return;
    busy = true;
    error = "";
    app.job = { packId: KEY, progress: null };
    try {
      const r = file ? await modpacks.importFile(file.path, name.trim(), seed) : await modpacks.importModrinth(versionId, name.trim(), seed);
      await app.loadLocals();
      done = { id: r.pack.id, name: r.pack.name, skipped: r.skipped };
    } catch (e) {
      error = describeLocal(e);
    } finally {
      app.job = null;
      busy = false;
    }
  }

  function open() {
    if (done) app.route = { name: "local", id: done.id, tab: "overview" };
    onClose();
  }

  const loaderLabel = (l: string) => (l === "fabric" || l === "neoforge" || l === "forge" ? loaderName(l) : l);
  const versionLine = (v: ModpackVersionView) =>
    t("modpack.versionLine", { version: v.versionNumber, mc: v.minecraft[0] ?? "?", loader: v.loaders.map(loaderLabel).join(", ") });
  const REASONS = {
    notModrinth: "modpack.reason.notModrinth",
    jar: "modpack.reason.jar",
    folder: "modpack.reason.folder",
    notAllowed: "modpack.reason.notAllowed",
    otherSide: "modpack.reason.otherSide",
  } as const;
  const reasonKey = (r: string) => REASONS[r as keyof typeof REASONS] ?? REASONS.folder;
  const nameOk = $derived(name.trim().length > 0 && name.trim().length <= 64);
  const ready = $derived(nameOk && (!!file || (!!picked && !!versionId)));
  /** Markdown/HTML of the long description as readable text (no images, links shown by their text). */
  const plain = (md: string) =>
    md
      .replace(/<[^>]+>/g, "")
      .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
      .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
      .replace(/^#{1,6}\s*/gm, "")
      .replace(/[*_`]{1,3}/g, "")
      .replace(/\n{3,}/g, "\n\n")
      .trim();

  const hideImg = (e: Event) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden");
</script>

{#snippet skippedList(list: SkippedView[])}
  {#if list.length}
    <details class="skipped">
      <summary>{t("modpack.skippedTitle", { n: list.length })}</summary>
      <p class="hint">{t("modpack.skippedHint")}</p>
      <ul>
        {#each list as s, i (i)}
          <li><span class="mono">{s.name}</span> <span class="muted">· {t(reasonKey(s.reason))}</span></li>
        {/each}
      </ul>
    </details>
  {/if}
{/snippet}

{#snippet nameAndCreate()}
  <div class="row2">
    <div class="field grow">
      <label for="mp-name">{t("local.name")}</label>
      <input id="mp-name" class="input" bind:value={name} maxlength="64" disabled={busy} />
    </div>
    <div class="field">
      <span class="label">{t("local.icon")}</span>
      <div class="iconpick">
        <PackIcon id={seed} size={40} />
        <button class="btn sm" onclick={() => (seed = randomIconSeed())} disabled={busy}>{t("local.iconRandom")}</button>
      </div>
    </div>
  </div>
  <p class="hint">{t("modpack.independent")}</p>
  {#if progress && busy}
    <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax={progress.total} aria-valuenow={progress.done}>
      <div class="bar" style="width:{progress.total ? Math.round((progress.done / progress.total) * 100) : 0}%"></div>
    </div>
    <div class="hint">{t("shares.downloading", { done: progress.done, total: progress.total })}</div>
  {/if}
  {#if error}<p class="alert" role="alert">{error}</p>{/if}
  <div class="actions">
    <button class="btn" onclick={onClose} disabled={busy}>{t("common.cancel")}</button>
    <button class="btn primary" onclick={importIt} disabled={busy || previewing || !ready || !!app.job}>{busy ? t("modpack.importing") : t("modpack.import")}</button>
  </div>
{/snippet}

{#if done}
  <p class="alert info" role="status">{t("modpack.done", { name: done.name })}</p>
  {@render skippedList(done.skipped)}
  <div class="actions">
    <button class="btn" onclick={onClose}>{t("common.close")}</button>
    <button class="btn primary" onclick={open}>{t("modpack.open")}</button>
  </div>
{:else if file}
  <div class="chosen">
    <div class="grow">
      <div class="title">{file.name} <span class="muted">{file.version}</span></div>
      <div class="muted small">
        Minecraft {file.minecraft} · {file.loader ? `${loaderName(file.loader as "fabric")} ${file.loaderVersion ?? ""}` : "Vanilla"} ·
        {t("modpack.contents", { mods: file.mods, others: file.others, size: formatBytes(file.size ?? 0) })}
      </div>
    </div>
    <button class="btn sm" onclick={back} disabled={busy}>{t("modpack.back")}</button>
  </div>
  {@render skippedList(file.skipped)}
  {@render nameAndCreate()}
{:else if picked}
  <div class="card-view">
    <button class="link backlink" onclick={back} disabled={busy}>← {t("modpack.backToList")}</button>
    <div class="chosen">
      {#if card?.iconUrl ?? picked.iconUrl}<img src={card?.iconUrl ?? picked.iconUrl} alt="" width="56" height="56" onerror={hideImg} />{/if}
      <div class="grow">
        <div class="title big">{picked.title}</div>
        <div class="muted small">
          {picked.author} · ⬇ {compact(card?.downloads ?? picked.downloads)}{#if card} · ♥ {compact(card.followers)}{/if}
        </div>
        <div class="chips">
          {#each (card?.categories ?? picked.categories).filter((c) => !LOADER_TAGS.has(c)).slice(0, 6) as c (c)}<span class="chip">{catName(c)}</span>{/each}
        </div>
      </div>
      {#if card}<button class="btn sm" onclick={() => openUrl(card!.pageUrl)}>Modrinth ↗</button>{/if}
    </div>
    <p class="desc-full">{card?.description ?? picked.description}</p>
    {#if card?.gallery.length}
      <div class="gallery">{#each card.gallery.slice(0, 4) as g (g)}<img src={g} alt="" loading="lazy" onerror={hideImg} />{/each}</div>
    {/if}
    {#if card?.body}
      <details class="body">
        <summary>{t("modpack.fullDescription")}</summary>
        <p class="pre">{plain(card.body)}</p>
      </details>
    {/if}

    <div class="field">
      <label for="mp-ver">{t("modpack.version")}</label>
      {#if versions === null}
        <p class="hint">{t("common.loading")}</p>
      {:else if !versions.length}
        <p class="alert info">{t("modpack.noVersions")}</p>
      {:else}
        <select id="mp-ver" class="input" bind:value={versionId} disabled={busy || previewing}>
          {#if filtered && versions.some(fits)}
            <optgroup label={t("modpack.matching")}>
              {#each versions.filter(fits) as v (v.id)}<option value={v.id}>{versionLine(v)}{v.kind !== "release" ? ` (${v.kind})` : ""} · {formatBytes(v.size ?? 0)}</option>{/each}
            </optgroup>
            <optgroup label={t("modpack.otherVersions")}>
              {#each versions.filter((v) => !fits(v)) as v (v.id)}<option value={v.id}>{versionLine(v)}{v.kind !== "release" ? ` (${v.kind})` : ""} · {formatBytes(v.size ?? 0)}</option>{/each}
            </optgroup>
          {:else}
            {#each versions as v (v.id)}<option value={v.id}>{versionLine(v)}{v.kind !== "release" ? ` (${v.kind})` : ""} · {formatBytes(v.size ?? 0)}</option>{/each}
          {/if}
        </select>
      {/if}
    </div>
    {#if previewing}
      <p class="hint">{t("modpack.checking")}</p>
    {:else if preview}
      <p class="contents">
        Minecraft {preview.minecraft} · {preview.loader ? `${loaderName(preview.loader as "fabric")} ${preview.loaderVersion ?? ""}` : "Vanilla"} ·
        {t("modpack.contents", { mods: preview.mods, others: preview.others, size: formatBytes(preview.size ?? 0) })}
        {#if !preview.skipped.length}· <span class="ok">{t("modpack.nothingSkipped")}</span>{/if}
      </p>
      {@render skippedList(preview.skipped)}
    {/if}
    {@render nameAndCreate()}
  </div>
{:else}
  <div class="browser">
    <aside class="filters" aria-label={t("local.filters")}>
      <button class="btn" onclick={pickFile}>{t("modpack.file")}</button>
      <div class="field">
        <label for="mp-mc" class="overline">Minecraft</label>
        <select id="mp-mc" class="input sm" bind:value={minecraft}>
          <option value="">{t("modpack.anyVersion")}</option>
          {#each mcVersions as v (v)}<option value={v}>{v}</option>{/each}
        </select>
      </div>
      <div>
        <div class="overline gh">{t("modpack.loader")}</div>
        <div class="chips">
          <button class="chip cat" aria-pressed={loader === ""} onclick={() => (loader = "")}>{t("modpack.anyLoader")}</button>
          {#each LOADERS as l (l)}<button class="chip cat" aria-pressed={loader === l} onclick={() => (loader = l)}>{loaderName(l)}</button>{/each}
        </div>
      </div>
      {#each groups as [group, names] (group)}
        <div>
          <div class="overline gh">{groupName(group)}</div>
          <div class="chips">
            {#each names as c (c)}<button class="chip cat" aria-pressed={cats.includes(c)} onclick={() => toggleCat(c)}>{catName(c)}</button>{/each}
          </div>
        </div>
      {/each}
      <p class="hint">{t("modpack.fileHint")}</p>
    </aside>

    <div class="results">
      <div class="searchrow">
        <input class="input" type="search" placeholder={t("modpack.search")} aria-label={t("modpack.search")} bind:value={query} />
        <select class="input" aria-label={t("local.sort")} bind:value={sort}>
          {#each sorts as s (s.id)}<option value={s.id}>{t(s.key)}</option>{/each}
        </select>
      </div>
      <p class="hint">
        {t("modpack.results", { n: total.toLocaleString(lang()) })}
        {#if filtered}· <button class="link" onclick={clearFilters}>{t("local.clearFilters")}</button>{/if}
      </p>
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
      <ul class="cards" aria-busy={searching}>
        {#each hits as h (h.projectId)}
          <li>
            <button class="hit" onclick={() => choose(h)}>
              {#if h.iconUrl}<img class="ic" src={h.iconUrl} alt="" loading="lazy" onerror={hideImg} />{:else}<span class="ic letter">{h.title[0]}</span>{/if}
              <span class="text">
                <span class="tl"><span class="name">{h.title}</span> <span class="muted author">{h.author}</span></span>
                <span class="desc">{h.description}</span>
                <span class="chips meta">
                  <span class="hint num">⬇ {compact(h.downloads)}</span>
                  {#each h.categories.filter((c) => !LOADER_TAGS.has(c)).slice(0, 3) as c (c)}<span class="chip">{catName(c)}</span>{/each}
                </span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
      {#if searching}<p class="muted">{t("common.loading")}</p>
      {:else if !hits.length && !error}<p class="muted">{t("modpack.none")}</p>
      {:else if hits.length < total}<button class="btn more" onclick={() => search(true)}>{t("local.more")}</button>{/if}
    </div>
  </div>
{/if}

<style>
  .browser {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    gap: 24px;
    align-items: start;
    min-height: 0;
  }
  .filters {
    display: flex;
    flex-direction: column;
    gap: 16px;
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
    min-width: 0;
  }
  .results p,
  .hint {
    margin: 0;
  }
  .searchrow {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .hit {
    width: 100%;
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--color-border-subtle);
    background: var(--color-bg-elevated);
    text-align: left;
    color: inherit;
    cursor: pointer;
  }
  .hit:hover {
    border-color: var(--color-border-strong);
  }
  .ic {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-md);
    flex: none;
    object-fit: cover;
    background: var(--color-bg-surface);
  }
  .ic.letter {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: var(--color-text-secondary);
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .name,
  .title {
    font-weight: 600;
  }
  .title.big {
    font-size: var(--font-size-lg);
  }
  .author,
  .muted {
    color: var(--color-text-muted);
  }
  .desc {
    color: var(--color-text-secondary);
    font-size: var(--font-size-sm);
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .more {
    align-self: center;
  }
  .card-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .backlink {
    align-self: flex-start;
  }
  .row2,
  .chosen {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .row2 {
    align-items: flex-end;
  }
  .chosen img {
    border-radius: var(--radius-md);
    flex: none;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .desc-full,
  .contents {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .ok {
    color: var(--color-state-success);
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
  .body summary,
  .skipped summary {
    cursor: pointer;
    font-size: var(--font-size-sm);
  }
  .skipped summary {
    color: var(--color-state-warning);
  }
  .pre {
    white-space: pre-wrap;
    max-height: 260px;
    overflow-y: auto;
    color: var(--color-text-secondary);
    font-size: var(--font-size-sm);
  }
  .iconpick {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .label {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .small {
    font-size: var(--font-size-xs);
  }
  .mono {
    font-family: var(--font-family-mono);
    font-size: var(--font-size-xs);
  }
  .skipped ul {
    margin: 6px 0 0;
    padding-left: 18px;
    max-height: 140px;
    overflow-y: auto;
  }
  .progress {
    height: 6px;
    border-radius: 999px;
    background: var(--color-bg-elevated);
    overflow: hidden;
  }
  .bar {
    height: 100%;
    background: var(--color-accent-500);
    transition: width 0.2s;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
