<!-- V-12 "Dodaj zawartość" (mockup LocalMods, ADR-0010 points 16 and 20): Modrinth search limited to the pack's
     Minecraft and loader, and a mod card (icon, gallery, version that "Add" takes, dependencies, link to Modrinth). -->
<script lang="ts">
  import { type HitView, type LocalDetails, local, openUrl, type ProjectView } from "../api/client";
  import { loaderName } from "../api/loader";
  import { t, type Key } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";

  type Kind = "mod" | "resourcepack" | "shader";
  let {
    details,
    kind = $bindable("mod"),
    show = $bindable(null),
    onChanged,
    onClose,
  }: {
    details: LocalDetails;
    kind?: Kind;
    /** Project id or slug whose card is open (also from the installed list). */
    show?: string | null;
    onChanged: (msg: string) => void;
    onClose: () => void;
  } = $props();

  const id = $derived(details.pack.id);
  const vanilla = $derived(!details.pack.loader);
  const allowed = $derived(!vanilla || kind === "resourcepack");
  const target = $derived(`${details.pack.loader ? loaderName(details.pack.loader) : "Vanilla"} ${details.pack.minecraft}`);
  const kinds: { id: Kind; key: Key }[] = [
    { id: "mod", key: "local.kindMods" },
    { id: "resourcepack", key: "local.kindRp" },
    { id: "shader", key: "local.kindShaders" },
  ];

  // Category chips (mockup LocalMods): a few common Modrinth categories per type, several can be on (AND).
  const CATS: Record<Kind, string[]> = {
    mod: ["optimization", "utility", "decoration", "technology", "adventure", "magic", "storage", "worldgen", "food", "mobs"],
    resourcepack: ["vanilla-like", "simplistic", "realistic", "themed", "16x", "32x", "gui", "audio"],
    shader: ["vanilla-like", "semi-realistic", "realistic", "cartoon", "fantasy", "potato", "low", "high"],
  };
  let cats = $state<string[]>([]);
  const catLabel = (c: string) => {
    const key = `local.cat.${c}` as Key;
    return t(key) === key ? c : t(key);
  };
  function toggleCat(c: string) {
    cats = cats.includes(c) ? cats.filter((x) => x !== c) : [...cats, c].slice(-3);
  }

  let query = $state("");
  let sort = $state("downloads");
  let hits = $state<HitView[]>([]);
  let total = $state(0);
  let loading = $state(false);
  let error = $state("");
  let added = $state<Record<string, boolean>>({});
  let adding = $state<string | null>(null);
  let card = $state<ProjectView | null>(null);
  let cardAuthor = $state("");
  let seq = 0;
  /** Version picked on the card: "" = newest. */
  let pick = $state("");
  let cardLoading = $state(false);

  const inPack = (pid: string) => added[pid] || details.items.some((i) => i.projectId === pid);

  async function search(append = false) {
    if (!allowed) {
      hits = [];
      total = 0;
      return;
    }
    const n = ++seq;
    loading = true;
    error = "";
    try {
      const r = await local.search(id, kind, query.trim(), query.trim() && sort === "downloads" ? "relevance" : sort, append ? hits.length : 0, cats);
      if (n !== seq) return;
      hits = append ? [...hits, ...r.hits] : r.hits;
      total = r.total;
    } catch (e) {
      if (n === seq) error = describeLocal(e);
    } finally {
      if (n === seq) loading = false;
    }
  }

  // Debounced search when the query, type or order change.
  // A new type starts without categories (they differ per type).
  $effect(() => {
    void kind;
    cats = [];
  });
  $effect(() => {
    void kind;
    void sort;
    void cats;
    const q = query;
    const timer = setTimeout(() => void search(), q ? 300 : 0);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const s = show;
    card = null;
    pick = "";
    if (s) void loadCard(s, null);
  });

  /** The card for a version: its dependencies can differ from the newest one's. */
  async function loadCard(s: string, version: string | null) {
    cardLoading = true;
    try {
      const p = await local.project(id, s, version);
      if (show !== s || (version ?? "") !== pick) return;
      const first = !card;
      card = p;
      if (first && p.itemPinned && p.itemVersion) pick = p.itemVersion;
    } catch (e) {
      if (show === s) error = describeLocal(e);
    } finally {
      if (show === s) cardLoading = false;
    }
  }

  function onPick() {
    if (show && card && !card.itemPath) void loadCard(show, pick || null);
  }

  const versionLabel = (v: { number: string; kind: string; date: string }) =>
    `${v.number} · ${new Date(v.date).toLocaleDateString()}${v.kind === "release" ? "" : ` · ${v.kind}`}`;
  /** In the pack: is the picked version something else than what is there? */
  const picksOther = $derived(!!card && (pick ? pick !== card.itemVersion || !card.itemPinned : card.itemPinned));

  async function changeVersion() {
    if (app.job || !card?.itemPath || !show) return;
    const c = card;
    adding = c.id;
    error = "";
    app.job = { packId: `local:${id}`, progress: null };
    try {
      const r = await local.setVersion(id, c.itemPath!, pick || null);
      let msg = t("local.versionChanged", { name: c.title });
      if (r.added.length) msg += " " + t("local.addedWith", { name: c.title, deps: r.added.join(", ") });
      if (r.missing.length) msg += " " + t("local.missing", { ids: r.missing.join(", ") });
      onChanged(msg);
      card = await local.project(id, show);
    } catch (e) {
      error = describeLocal(e);
    } finally {
      adding = null;
      app.job = null;
    }
  }

  function open(h: HitView) {
    cardAuthor = h.author;
    show = h.projectId;
  }

  async function add(pid: string, name: string, version: string | null = null) {
    if (app.job) return;
    adding = pid;
    error = "";
    app.job = { packId: `local:${id}`, progress: null };
    try {
      const r = await local.add(id, pid, version);
      added[pid] = true;
      if (show && card?.id === pid) card = await local.project(id, show).catch(() => card);
      const deps = r.added.filter((n) => n !== name);
      let msg = deps.length ? t("local.addedWith", { name, deps: deps.join(", ") }) : t("local.added", { name });
      if (r.missing.length) msg += " " + t("local.missing", { ids: r.missing.join(", ") });
      onChanged(msg);
    } catch (e) {
      error = describeLocal(e);
    } finally {
      adding = null;
      app.job = null;
    }
  }

  const sideKey: Record<string, Key> = { both: "local.sideBoth", client: "local.sideClient", server: "local.sideServer", unknown: "local.sideUnknown" };
</script>

<aside class="panel-side" aria-label={t("local.addTitle")}>
  <div class="top">
    <div>
      <h2>{t("local.addTitle")}</h2>
      <div class="hint">{t("local.addOnly", { target })}</div>
    </div>
    <button class="btn sm icon" aria-label={t("common.close")} onclick={onClose}>✕</button>
  </div>

  {#if error}<p class="alert" role="alert">{error}</p>{/if}

  {#if show}
    <button class="link back" onclick={() => (show = null)}>← {t("local.backToResults")}</button>
    {#if !card}
      <p class="muted">{t("common.loading")}</p>
    {:else}
      <div class="chead">
        {#if card.iconUrl}<img class="ic big" src={card.iconUrl} alt="" />{:else}<span class="ic big letter">{card.title[0]}</span>{/if}
        <div>
          <h3>{card.title}</h3>
          {#if cardAuthor}<div class="hint">{t("local.by", { author: cardAuthor })}</div>{/if}
          <div class="tags">{#each card.categories.slice(0, 4) as c (c)}<span class="chip">{c}</span>{/each}</div>
        </div>
      </div>
      <div class="cact">
        {#if card.inPack || inPack(card.id)}
          <span class="in">{added[card.id] ? t("local.addedShort") : t("local.inPack")}</span>
        {:else}
          <button class="btn primary" disabled={!card.version || cardLoading || !!app.job || !!adding} onclick={() => add(card!.id, card!.title, pick || null)}>
            {adding === card.id ? t("local.adding") : t("local.addToPack")}
          </button>
        {/if}
        <button class="btn" onclick={() => openUrl(card!.pageUrl)}>Modrinth ↗</button>
      </div>
      {#if card.versions.length && (!card.inPack || card.itemVersion)}
        <div class="vrow">
          <label for="ver" class="hint">{t("local.versionFor", { target })}</label>
          <div class="vsel">
            <select id="ver" class="input sm" bind:value={pick} onchange={onPick} disabled={!!adding}>
              <option value="">{card.newest ? t("local.versionNewest", { version: card.newest }) : t("local.versionNewestNone")}</option>
              {#if pick && !card.versions.some((v) => v.id === pick)}<option value={pick}>{t("local.pinned")}</option>{/if}
              {#each card.versions as v (v.id)}<option value={v.id}>{versionLabel(v)}</option>{/each}
            </select>
            {#if card.itemPath}
              <button class="btn sm" disabled={!picksOther || !!app.job || !!app.running || !!adding} onclick={changeVersion}>
                {adding === card.id ? t("local.versionChanging") : t("local.versionChange")}
              </button>
            {/if}
          </div>
          {#if pick}<div class="hint">{t("local.versionKept")}</div>{/if}
        </div>
      {:else if !card.inPack}
        <p class="hint">{t("local.versionFor", { target })}: {t("local.noVersion")}</p>
      {/if}
      {#if card.gallery.length}
        <div class="gallery">
          {#each card.gallery.slice(0, 3) as g (g)}<img src={g} alt="" loading="lazy" />{/each}
        </div>
      {/if}
      <dl>
        <div class="kv"><dt>{t("local.side")}</dt><dd>{t(sideKey[card.side] ?? "local.sideUnknown")}</dd></div>
        <div class="kv">
          <dt>{t("local.deps")}</dt>
          <dd>{card.dependencies.length ? t("local.depsAuto", { names: card.dependencies.join(", ") }) : t("local.none")}</dd>
        </div>
      </dl>
      <p class="desc">{card.description}</p>
      <p class="hint">{t("local.cardSource")}</p>
    {/if}
  {:else}
    <div class="kinds" role="tablist" aria-label={t("local.kind")}>
      {#each kinds as k (k.id)}
        <button role="tab" aria-selected={kind === k.id} onclick={() => (kind = k.id)}>{t(k.key)}</button>
      {/each}
    </div>
    {#if !allowed}
      <p class="alert info">{kind === "mod" ? t("local.vanillaNoMods") : t("local.vanillaNoShaders")}</p>
    {:else}
      {#if kind === "shader" && details.shaderMod}
        <p class="hint">{t("local.shaderNeeds", { mod: details.shaderMod === "oculus" ? "Oculus" : "Iris" })}</p>
      {/if}
      <input class="input" type="search" aria-label={t("local.searchLabel")} placeholder={t("local.searchPlaceholder")} bind:value={query} />
      <div class="cats" role="group" aria-label={t("local.categories")}>
        {#each CATS[kind] as c (c)}
          <button class="chip cat" aria-pressed={cats.includes(c)} onclick={() => toggleCat(c)}>{catLabel(c)}</button>
        {/each}
      </div>
      <div class="sortrow">
        <label for="sort" class="hint">{t("local.sort")}</label>
        <select id="sort" class="input sm" bind:value={sort}>
          <option value="downloads">{t("local.sortPopular")}</option>
          <option value="updated">{t("local.sortUpdated")}</option>
          <option value="relevance">{t("local.sortRelevance")}</option>
        </select>
      </div>
      <ul class="results">
        {#each hits as h (h.projectId)}
          <li>
            <button class="icbtn" aria-label={t("local.details", { name: h.title })} onclick={() => open(h)}>
              {#if h.iconUrl}<img class="ic" src={h.iconUrl} alt="" loading="lazy" />{:else}<span class="ic letter">{h.title[0]}</span>{/if}
            </button>
            <div class="rtext">
              <div><button class="link name" onclick={() => open(h)}>{h.title}</button> <span class="muted">{t("local.by", { author: h.author })}</span></div>
              <div class="rdesc">{h.description}</div>
            </div>
            {#if h.inPack || inPack(h.projectId)}
              <span class="in">{added[h.projectId] ? t("local.addedShort") : t("local.inPack")}</span>
            {:else}
              <button class="btn sm" disabled={!!app.job || !!adding} onclick={() => add(h.projectId, h.title)}>
                {adding === h.projectId ? "…" : t("local.add")}
              </button>
            {/if}
          </li>
        {:else}
          {#if !loading}<li class="muted">{t("local.noResults")}</li>{/if}
        {/each}
      </ul>
      {#if loading}<p class="muted">{t("common.loading")}</p>{/if}
      {#if !loading && hits.length < total}
        <button class="btn sm more" onclick={() => search(true)}>{t("local.more")}</button>
      {/if}
    {/if}
  {/if}
</aside>

<style>
  .panel-side {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 440px;
    padding: 20px;
    overflow-y: auto;
    background: var(--color-bg-surface);
    border-left: 1px solid var(--color-border-default);
    box-shadow: -12px 0 32px #00000066;
    display: flex;
    flex-direction: column;
    gap: 12px;
    z-index: 5;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  h2 {
    margin: 0;
    font-size: var(--font-size-lg);
  }
  h3 {
    margin: 0;
    font-size: var(--font-size-lg);
  }
  .kinds {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
  }
  .kinds button {
    flex: 1;
    height: 30px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-text-secondary);
    font-weight: 600;
    font-size: var(--font-size-sm);
  }
  .kinds button[aria-selected="true"] {
    background: var(--color-border-default);
    color: var(--color-text-primary);
  }
  .cats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .cat {
    cursor: pointer;
    font-size: var(--font-size-xs);
  }
  .cat[aria-pressed="true"] {
    background: color-mix(in srgb, var(--color-accent-500) 18%, transparent);
    border-color: var(--color-accent-500);
    color: var(--color-text-primary);
  }
  .sortrow {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }
  .sortrow select {
    width: auto;
  }
  .results {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .results li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
    border-radius: var(--radius-md);
  }
  .results li:hover {
    background: var(--color-bg-elevated);
  }
  .icbtn {
    padding: 0;
    border: 0;
    background: none;
  }
  .ic {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    flex-shrink: 0;
    object-fit: cover;
    background: var(--color-bg-elevated);
  }
  .ic.big {
    width: 64px;
    height: 64px;
  }
  .letter {
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: var(--color-text-secondary);
  }
  .rtext {
    flex: 1;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    color: var(--color-text-primary);
  }
  .rdesc {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .in {
    font-size: var(--font-size-sm);
    color: var(--color-accent-300);
    font-weight: 600;
    white-space: nowrap;
  }
  .more {
    align-self: center;
  }
  .back {
    align-self: flex-start;
  }
  .chead {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .cact {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .vrow {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .vsel {
    display: flex;
    gap: 8px;
  }
  .vsel select {
    flex: 1;
    min-width: 0;
  }
  .vsel button {
    white-space: nowrap;
  }
  .gallery {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  .gallery img {
    width: 100%;
    aspect-ratio: 16 / 10;
    object-fit: cover;
    border-radius: var(--radius-sm);
    background: var(--color-bg-elevated);
  }
  dl {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: var(--font-size-sm);
  }
  dt {
    color: var(--color-text-secondary);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  .desc {
    margin: 0;
    line-height: 1.5;
  }
  .muted {
    color: var(--color-text-muted);
  }
  .hint {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
</style>
