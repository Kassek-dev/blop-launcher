<!-- A mod's card (ADR-0010 point 20, F-55): description, gallery, version, dependencies; adds it to the pack or changes the
     version of one already there. Opened from the browser and from the installed list. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type LocalDetails, local, openUrl, type ProjectView } from "../api/client";
  import { categoryName, LOADER_TAGS } from "../design/modrinthCategories";
  import { lang, t, type Key } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";

  let {
    details,
    project,
    onChanged,
    onClose,
  }: { details: LocalDetails; project: { id: string; title: string; author?: string }; onChanged: (msg: string) => void; onClose: () => void } = $props();

  const id = $derived(details.pack.id);
  let card = $state<ProjectView | null>(null);
  /** Version picked: "" = newest. */
  let pick = $state("");
  let loading = $state(false);
  let busy = $state(false);
  let error = $state("");
  let dialog: HTMLElement;

  onMount(() => {
    dialog?.focus();
    void load(null);
  });

  /** The card for a version: its dependencies can differ from the newest one's. */
  async function load(version: string | null) {
    loading = true;
    error = "";
    try {
      const p = await local.project(id, project.id, version);
      if ((version ?? "") !== pick) return;
      const first = !card;
      card = p;
      if (first && p.itemPinned && p.itemVersion) pick = p.itemVersion;
    } catch (e) {
      if ((version ?? "") === pick) error = describeLocal(e);
    } finally {
      loading = false;
    }
  }

  const versionLabel = (v: { number: string; kind: string; date: string }) =>
    `${v.number} · ${new Date(v.date).toLocaleDateString(lang())}${v.kind === "release" ? "" : ` · ${v.kind}`}`;
  /** In the pack: is the picked version something else than what is there? */
  const picksOther = $derived(!!card && (pick ? pick !== card.itemVersion || !card.itemPinned : card.itemPinned));
  const blocked = $derived(busy || !!app.job || !!app.running);

  async function go() {
    if (!card || app.job) return;
    const { title, itemPath } = card;
    busy = true;
    error = "";
    app.job = { packId: `local:${id}`, progress: null };
    try {
      const r = itemPath ? await local.setVersion(id, itemPath, pick || null) : await local.add(id, card.id, pick || null);
      const deps = r.added.filter((n) => n !== title);
      let msg = itemPath ? t("local.versionChanged", { name: title }) : deps.length ? "" : t("local.added", { name: title });
      if (deps.length) msg += ` ${t("local.addedWith", { name: title, deps: deps.join(", ") })}`;
      if (r.missing.length) msg += ` ${t("local.missing", { ids: r.missing.join(", ") })}`;
      onChanged(msg.trim());
      onClose();
    } catch (e) {
      error = describeLocal(e);
    } finally {
      busy = false;
      app.job = null;
    }
  }

  const sideKey: Record<string, Key> = { both: "local.sideBoth", client: "local.sideClient", server: "local.sideServer", unknown: "local.sideUnknown" };
</script>

<div class="scrim" role="presentation" onkeydown={(e) => e.key === "Escape" && !busy && onClose()} onclick={(e) => e.target === e.currentTarget && !busy && onClose()}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="md-title" tabindex="-1">
    <div class="head">
      {#if card?.iconUrl}<img class="ic" src={card.iconUrl} alt="" />{:else}<span class="ic letter">{project.title[0]}</span>{/if}
      <div class="ht">
        <h1 id="md-title">{project.title}</h1>
        {#if project.author}<div class="hint">{t("local.by", { author: project.author })}</div>{/if}
      </div>
      {#if card}<button class="btn sm" onclick={() => openUrl(card!.pageUrl)}>Modrinth ↗</button>{/if}
    </div>

    <div class="body">
      {#if card}
        <p>{card.description}</p>
        {#if card.gallery.length}
          <div class="gallery">{#each card.gallery.slice(0, 3) as g (g)}<img src={g} alt="" loading="lazy" />{/each}</div>
        {/if}
        {#if card.versions.length && (!card.inPack || card.itemVersion)}
          <div class="field">
            <label for="ver">{t("local.version")}</label>
            <select id="ver" class="input" bind:value={pick} onchange={() => !card?.itemPath && load(pick || null)} disabled={busy}>
              <option value="">{card.newest ? t("local.versionNewest", { version: card.newest }) : t("local.versionNewestNone")}</option>
              {#if pick && !card.versions.some((v) => v.id === pick)}<option value={pick}>{t("local.pinned")}</option>{/if}
              {#each card.versions as v (v.id)}<option value={v.id}>{versionLabel(v)}</option>{/each}
            </select>
            {#if pick}<div class="hint">{t("local.versionKept")}</div>{/if}
          </div>
        {:else if !card.inPack}
          <p class="alert info">{t("local.version")}: {t("local.noVersion")}</p>
        {/if}
        <dl>
          <div class="kv"><dt>{t("local.side")}</dt><dd>{t(sideKey[card.side] ?? "local.sideUnknown")}</dd></div>
          {#if !card.inPack}
            <div class="kv">
              <dt>{t("local.deps")}</dt>
              <dd>{card.dependencies.length ? t("local.depsAuto", { names: card.dependencies.join(", ") }) : t("local.none")}</dd>
            </div>
          {/if}
        </dl>
        <div class="tags">
          {#each card.categories.filter((c) => !LOADER_TAGS.has(c)).slice(0, 5) as c (c)}<span class="chip">{categoryName(c, lang() === "pl")}</span>{/each}
        </div>
      {:else if !error}
        <p>{t("common.loading")}</p>
      {/if}
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
    </div>

    <div class="actions">
      {#if card?.inPack}<span class="in">{t("local.inPack")}</span>{/if}
      <button class="btn" disabled={busy} onclick={onClose}>{t("common.close")}</button>
      {#if card?.itemPath && card.itemVersion}
        <button class="btn primary" disabled={!picksOther || blocked} onclick={go}>{busy ? t("local.versionChanging") : t("local.versionChange")}</button>
      {:else if !card?.inPack}
        <button class="btn primary" disabled={!card?.version || loading || blocked} onclick={go}>{busy ? t("local.adding") : t("local.addToPack")}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: var(--layout-titlebar-height) 0 0 0;
    background: #0c0e11b3;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 10;
  }
  .dialog {
    width: 560px;
    max-height: calc(100% - 48px);
    padding: 24px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 16px;
    outline: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .ht {
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: var(--font-size-lg);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .ic {
    width: 56px;
    height: 56px;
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
  .body {
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .body p {
    margin: 0;
    line-height: 1.5;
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
    gap: 16px;
    font-size: var(--font-size-sm);
  }
  dt {
    color: var(--color-text-secondary);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }
  .in {
    margin-right: auto;
    font-size: var(--font-size-sm);
    font-weight: 600;
    color: var(--color-accent-300);
  }
  .hint {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
</style>
