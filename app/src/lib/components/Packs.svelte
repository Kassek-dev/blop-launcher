<!-- M3 pack list: Play (sync + launch) with progress, changelog and optional mods. The v2 mockup views replace it in M5. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { JobProgress } from "../api/bindings";
  import {
    type CatalogView,
    CoreError,
    jobCancel,
    onGameExited,
    onJobProgress,
    type OptionalFile,
    packs,
    type PlayStarted,
    type Text,
  } from "../api/client";
  import { errorMessage, lang, t, type Key } from "../i18n";

  let catalog = $state<CatalogView | null>(null);
  let loadError = $state("");
  let busy = $state<string | null>(null);
  let running = $state<string | null>(null);
  let progress = $state<JobProgress | null>(null);
  let started = $state<PlayStarted | null>(null);
  let message = $state("");
  let failed = $state(false);
  let optional = $state<Record<string, OptionalFile[]>>({});

  const tx = (text: Text | null) => (text ? (lang() === "en" ? text.en : text.pl) : "");

  async function load() {
    try {
      catalog = await packs.catalog();
      for (const p of catalog.packs) {
        if (p.installedVersion) optional[p.id] = await packs.optional(p.id);
      }
    } catch (e) {
      loadError = e instanceof CoreError ? errorMessage(e.code) : String(e);
    }
  }
  load();

  const unProgress = onJobProgress((p) => (progress = p));
  const unExit = onGameExited((packId, code) => {
    if (running === packId) running = null;
    message = t("packs.exited", { code: code ?? "—" });
    failed = code !== 0 && code !== null;
  });
  onDestroy(() => {
    void unProgress.then((u) => u());
    void unExit.then((u) => u());
  });

  const percent = $derived(progress && progress.total ? Math.round((progress.done / progress.total) * 100) : 0);

  async function play(id: string, repair = false) {
    busy = id;
    failed = false;
    message = "";
    started = null;
    progress = null;
    try {
      started = await packs.play(id, repair);
      running = id;
      message = `${t("packs.started", { version: started.version })} · ${t("packs.synced", { downloaded: started.downloaded, deleted: started.deleted })}`;
      await load();
    } catch (e) {
      failed = true;
      message = e instanceof CoreError ? `${errorMessage(e.code)} (${e.message})` : String(e);
    } finally {
      busy = null;
      progress = null;
    }
  }

  async function toggle(packId: string, file: OptionalFile) {
    await packs.setOptional(packId, file.path, !file.enabled);
    optional[packId] = await packs.optional(packId);
  }

  function playLabel(installed: string | null, version: string) {
    if (!installed) return t("packs.install");
    return installed === version ? t("packs.play") : t("packs.update");
  }
</script>

<section class="packs">
  <h2 class="t-display-md">{t("packs.title")}</h2>
  {#if loadError}
    <p class="error">{loadError}</p>
  {:else if catalog}
    {#if catalog.offline}
      <p class="muted">{t("packs.offline")}</p>
    {/if}
    {#each catalog.packs as p (p.id)}
      <article class="pack">
        <div class="row">
          <div class="info">
            <strong>{p.name}</strong>
            <span class="meta">
              {p.version} · MC {p.minecraft} · {p.loader} {p.loaderVersion}
              {#if p.installedVersion}· {t("packs.installed")} {p.installedVersion}{/if}
            </span>
            {#if p.summary}<span class="summary">{tx(p.summary)}</span>{/if}
          </div>
          <div class="actions">
            {#if p.installedVersion}
              <button class="ghost" disabled={!!busy || running === p.id} onclick={() => play(p.id, true)}>{t("packs.repair")}</button>
            {/if}
            <button class="play" disabled={!!busy || running === p.id} onclick={() => play(p.id)}>
              {running === p.id ? t("packs.running") : playLabel(p.installedVersion, p.version)}
            </button>
          </div>
        </div>

        {#if busy === p.id && progress}
          <div class="status">
            <span>{t(`phase.${progress.phase}` as Key)}</span>
            <span class="mono">{progress.done}/{progress.total} · {((progress?.bytesPerSec ?? 0) / 1e6).toFixed(1)} MB/s</span>
            {#if progress.phase !== "launch"}
              <button class="link" onclick={() => jobCancel()}>{t("packs.cancel")}</button>
            {/if}
          </div>
          <div class="bar"><div class="fill" style:width="{percent}%"></div></div>
        {/if}

        {#if started && started.packId === p.id && started.changes.length}
          <div class="changes">
            <strong>{t("packs.changes")}</strong>
            {#each started.changes as c (c.version)}
              <div class="entry">
                <span class="mono">{c.version} · {c.date}</span>
                {#if c.notes}<p>{tx(c.notes)}</p>{/if}
                <ul>
                  {#each c.items as item, i (i)}
                    <li><span class="kind {item.kind}">{t(`change.${item.kind}` as Key)}</span> {tx(item.text)}</li>
                  {/each}
                </ul>
              </div>
            {/each}
          </div>
        {/if}

        {#if optional[p.id]?.length}
          <details>
            <summary>{t("packs.optional")}</summary>
            <p class="muted">{t("packs.optionalHint")}</p>
            {#each optional[p.id] as f (f.path)}
              <label class="opt">
                <input type="checkbox" checked={f.enabled} disabled={!!busy} onchange={() => toggle(p.id, f)} />
                <span>{f.name}</span>
                {#if f.description}<small>{tx(f.description)}</small>{/if}
              </label>
            {/each}
          </details>
        {/if}
      </article>
    {:else}
      <p class="muted">{t("packs.empty")}</p>
    {/each}
    {#if message}
      <p class:error={failed} class="message">{message}</p>
    {/if}
  {/if}
</section>

<style>
  .packs {
    display: grid;
    gap: var(--space-3);
  }
  h2 {
    margin: 0;
  }
  .pack {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-border-default);
    border-radius: var(--radius-md);
    background: var(--color-bg-surface);
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    align-items: center;
  }
  .info {
    display: grid;
    gap: var(--space-1);
  }
  .meta,
  .summary,
  .muted,
  small {
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }
  .actions {
    display: flex;
    gap: var(--space-2);
  }
  button {
    height: 36px;
    padding: 0 var(--space-4);
    border-radius: var(--radius-md);
    border: 0;
    cursor: pointer;
    font: inherit;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .play {
    background: var(--color-accent-500);
    color: var(--color-text-on-accent);
    font-weight: 600;
  }
  .play:hover:not(:disabled) {
    background: var(--color-accent-400);
  }
  .ghost {
    background: transparent;
    border: 1px solid var(--color-border-strong);
    color: var(--color-text-secondary);
  }
  .link {
    height: auto;
    padding: 0;
    background: none;
    color: var(--color-accent-400);
  }
  .status {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
    color: var(--color-text-secondary);
    font-size: var(--font-size-sm);
  }
  .mono {
    font-family: var(--font-family-mono);
  }
  .bar {
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--color-bg-elevated);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--color-accent-500);
    transition: width var(--motion-duration-fast) linear;
  }
  .changes ul {
    margin: var(--space-1) 0 0;
    padding-left: var(--space-4);
  }
  .changes p {
    margin: var(--space-1) 0 0;
    color: var(--color-text-secondary);
  }
  .kind {
    font-weight: 600;
  }
  .kind.added {
    color: var(--color-accent-400);
  }
  .kind.removed {
    color: var(--color-state-danger);
  }
  details summary {
    cursor: pointer;
    color: var(--color-text-secondary);
  }
  .opt {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
    padding: var(--space-1) 0;
  }
  .message {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .error {
    color: var(--color-state-danger);
  }
</style>
