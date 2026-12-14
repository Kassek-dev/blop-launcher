<!-- F-47 (ADR-0018) "Modpack" in "Nowa paczka": a modpack from the Modrinth search or a .mrpack file → a new local pack.
     Only files from Modrinth are taken; the rest is listed as skipped. After the import it is an ordinary local pack. -->
<script lang="ts">
  import { modpacks, type HitView, type ModpackPreview, type ModpackVersionView, type SkippedView } from "../api/client";
  import { loaderName } from "../api/loader";
  import { randomIconSeed } from "../design/packIcon";
  import { formatBytes, t } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";
  import PackIcon from "./PackIcon.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const KEY = "modpack-import";
  let query = $state("");
  let hits = $state<HitView[] | null>(null);
  let searching = $state(false);
  let picked = $state<HitView | null>(null);
  let versions = $state<ModpackVersionView[] | null>(null);
  let versionId = $state("");
  let file = $state<ModpackPreview | null>(null);
  let name = $state("");
  let seed = $state(randomIconSeed());
  let busy = $state(false);
  let error = $state("");
  let done = $state<{ id: string; name: string; skipped: SkippedView[] } | null>(null);
  const progress = $derived(app.job?.packId === KEY ? app.job.progress : null);

  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;
  async function search() {
    const n = ++seq;
    searching = true;
    try {
      const r = await modpacks.search(query.trim(), query.trim() ? "relevance" : "downloads", 0);
      if (n === seq) hits = r.hits;
    } catch (e) {
      if (n === seq) error = describeLocal(e);
    } finally {
      if (n === seq) searching = false;
    }
  }
  $effect(() => {
    void query;
    clearTimeout(timer);
    timer = setTimeout(search, 300);
    return () => clearTimeout(timer);
  });

  async function choose(h: HitView) {
    picked = h;
    file = null;
    name = h.title.slice(0, 64);
    versions = null;
    versionId = "";
    error = "";
    try {
      versions = await modpacks.versions(h.projectId);
      versionId = (versions.find((v) => v.kind === "release") ?? versions[0])?.id ?? "";
    } catch (e) {
      versions = [];
      error = describeLocal(e);
    }
  }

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

  const versionLine = (v: ModpackVersionView) =>
    t("modpack.versionLine", {
      version: v.versionNumber,
      mc: v.minecraft[0] ?? "?",
      loader: v.loaders.map((l) => (l === "fabric" || l === "neoforge" || l === "forge" ? loaderName(l) : l)).join(", "),
    });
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

  // A missing icon shows as the empty tile, not a broken-image glyph.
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

{#if done}
  <p class="alert info" role="status">{t("modpack.done", { name: done.name })}</p>
  {@render skippedList(done.skipped)}
  <div class="actions">
    <button class="btn" onclick={onClose}>{t("common.close")}</button>
    <button class="btn primary" onclick={open}>{t("modpack.open")}</button>
  </div>
{:else if picked || file}
  <div class="chosen">
    {#if picked}
      {#if picked.iconUrl}<img src={picked.iconUrl} alt="" width="40" height="40" onerror={hideImg} />{/if}
      <div class="grow">
        <div class="title">{picked.title}</div>
        <div class="muted small">{picked.author}</div>
      </div>
    {:else if file}
      <div class="grow">
        <div class="title">{file.name} <span class="muted">{file.version}</span></div>
        <div class="muted small">
          Minecraft {file.minecraft} · {file.loader ? `${loaderName(file.loader as "fabric")} ${file.loaderVersion ?? ""}` : "Vanilla"} ·
          {t("modpack.contents", { mods: file.mods, others: file.others, size: formatBytes(file.size ?? 0) })}
        </div>
      </div>
    {/if}
    <button class="btn sm" onclick={back} disabled={busy}>{t("modpack.back")}</button>
  </div>

  {#if picked}
    <div class="field">
      <label for="mp-ver">{t("modpack.version")}</label>
      {#if versions === null}
        <p class="hint">{t("common.loading")}</p>
      {:else if !versions.length}
        <p class="alert info">{t("modpack.noVersions")}</p>
      {:else}
        <select id="mp-ver" class="input" bind:value={versionId} disabled={busy}>
          {#each versions as v (v.id)}
            <option value={v.id}>{versionLine(v)}{v.kind !== "release" ? ` (${v.kind})` : ""} · {formatBytes(v.size ?? 0)}</option>
          {/each}
        </select>
      {/if}
    </div>
  {/if}
  {#if file}{@render skippedList(file.skipped)}{/if}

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

  {#if progress}
    <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax={progress.total} aria-valuenow={progress.done}>
      <div class="bar" style="width:{progress.total ? Math.round((progress.done / progress.total) * 100) : 0}%"></div>
    </div>
    <div class="hint">{t("shares.downloading", { done: progress.done, total: progress.total })}</div>
  {/if}
  {#if error}<p class="alert" role="alert">{error}</p>{/if}
  <div class="actions">
    <button class="btn" onclick={onClose} disabled={busy}>{t("common.cancel")}</button>
    <button class="btn primary" onclick={importIt} disabled={busy || !ready || !!app.job}>{busy ? t("modpack.importing") : t("modpack.import")}</button>
  </div>
{:else}
  <div class="searchrow">
    <input class="input grow" type="search" placeholder={t("modpack.search")} aria-label={t("modpack.search")} bind:value={query} />
    <button class="btn" onclick={pickFile}>{t("modpack.file")}</button>
  </div>
  <p class="hint">{t("modpack.fileHint")}</p>
  <ul class="hits" aria-busy={searching}>
    {#if hits && !hits.length}<li class="muted">{t("modpack.none")}</li>{/if}
    {#each hits ?? [] as h (h.projectId)}
      <li>
        <button class="hit" onclick={() => choose(h)}>
          {#if h.iconUrl}<img src={h.iconUrl} alt="" width="36" height="36" loading="lazy" onerror={hideImg} />{:else}<span class="noicon"></span>{/if}
          <span class="grow">
            <span class="title">{h.title}</span>
            <span class="muted small desc">{h.description}</span>
          </span>
          <span class="muted small">{t("modpack.downloads", { n: Math.round(h.downloads ?? 0).toLocaleString() })}</span>
        </button>
      </li>
    {/each}
  </ul>
  {#if error}<p class="alert" role="alert">{error}</p>{/if}
{/if}

<style>
  .row2,
  .searchrow,
  .chosen {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .row2 {
    align-items: flex-end;
  }
  .grow {
    flex: 1;
    min-width: 0;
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
  .hint {
    margin: 0;
  }
  .hits {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 320px;
    overflow-y: auto;
  }
  .hit {
    width: 100%;
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 10px;
    border-radius: var(--radius-md);
    border: 1px solid transparent;
    background: var(--color-bg-elevated);
    text-align: left;
  }
  .hit:hover {
    border-color: var(--color-border-strong);
  }
  .hit img,
  .chosen img,
  .noicon {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-sm);
    flex: none;
    background: var(--color-bg-surface);
  }
  .hit .grow {
    display: flex;
    flex-direction: column;
  }
  .title {
    font-weight: 600;
  }
  .desc {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .small {
    font-size: var(--font-size-xs);
  }
  .muted {
    color: var(--color-text-muted);
  }
  .mono {
    font-family: var(--font-family-mono);
    font-size: var(--font-size-xs);
  }
  .skipped summary {
    cursor: pointer;
    color: var(--color-state-warning);
    font-size: var(--font-size-sm);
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
