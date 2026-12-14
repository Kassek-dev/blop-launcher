<!-- F-45 (mockup ShareIncoming): preview of a friend's shared pack, its name on my list, "Dodaj paczkę" with progress. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type SharePreview, type ShareView, shares } from "../api/client";
  import { loaderName } from "../api/loader";
  import { formatBytes, t } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";
  import LocalIcon from "./LocalIcon.svelte";

  let { share, onClose }: { share: ShareView; onClose: () => void } = $props();

  let preview = $state<SharePreview | null>(null);
  let name = $state("");
  let busy = $state(false);
  let error = $state("");
  let added = $state<{ id: string; name: string; missing: string[] } | null>(null);
  let dialog: HTMLElement;

  const key = "local:share";
  const progress = $derived(app.job?.packId === key ? app.job.progress : null);

  onMount(() => {
    name = share.name;
    dialog?.focus();
    shares
      .preview(share.id)
      .then((p) => (preview = p))
      .catch((e) => (error = describeLocal(e)));
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && !busy) onClose();
  }

  async function add() {
    if (app.job) return;
    busy = true;
    error = "";
    app.job = { packId: key, progress: null };
    try {
      const r = await shares.accept(share.id, name.trim());
      added = { id: r.pack.id, name: r.pack.name, missing: r.missing };
      await app.loadLocals();
      void app.refreshSocial();
    } catch (e) {
      error = describeLocal(e);
    } finally {
      app.job = null;
      busy = false;
    }
  }

  function open() {
    if (added) app.route = { name: "local", id: added.id, tab: "overview" };
    onClose();
  }

  const icon = $derived({ id: share.id, iconSeed: share.iconSeed, iconImage: null });
  const nameOk = $derived(name.trim().length > 0 && name.trim().length <= 64);
</script>

<div class="scrim" role="presentation" onkeydown={onKey}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="sa-title" tabindex="-1">
    <div class="head">
      <LocalIcon pack={icon} size={56} />
      <div>
        <h1 id="sa-title">{t("shares.fromTitle", { name: share.name, from: share.fromName })}</h1>
        <div class="chips">
          <span class="chip">{share.loader ? loaderName(share.loader) : "Vanilla"}</span>
          <span class="chip">Minecraft {share.minecraft}</span>
        </div>
      </div>
    </div>

    {#if added}
      <p class="alert info" role="status">{t("shares.added", { name: added.name })}</p>
      {#if added.missing.length}<p class="warn">{t("shares.missing", { names: added.missing.join(", ") })}</p>{/if}
    {:else}
      <div class="field">
        <label class="label" for="sa-name">{t("shares.nameHere")}</label>
        <input id="sa-name" class="input" bind:value={name} maxlength="64" disabled={busy} />
      </div>

      <div class="field">
        <span class="label">{t("local.contents")} · {t("share.items", { mods: share.mods, others: share.others })}</span>
        {#if preview}
          <ul class="items">
            {#each preview.items.slice(0, 6) as i (i.name)}
              <li><span>{i.name}</span><span class="muted num">{i.version ?? ""}</span></li>
            {/each}
          </ul>
          {#if preview.items.length > 6}<div class="muted sm">{t("shares.more", { n: preview.items.length - 6 })}</div>{/if}
        {:else if !error}
          <div class="muted">{t("common.loading")}</div>
        {/if}
      </div>

      <p class="hint">
        {#if share.configsSize}{t("shares.configsFrom", { from: share.fromName, size: formatBytes(share.configsSize) })}{/if}
        {t("shares.download", { size: formatBytes(share.size ?? 0) })}
      </p>
      {#if progress}
        <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax={progress.total} aria-valuenow={progress.done}>
          <div class="bar" style="width:{progress.total ? Math.round((progress.done / progress.total) * 100) : 0}%"></div>
        </div>
        <div class="hint">{t("shares.downloading", { done: progress.done, total: progress.total })}</div>
      {/if}
    {/if}

    {#if error}<p class="alert" role="alert">{error}</p>{/if}

    <div class="actions">
      {#if added}
        <button class="btn" onclick={onClose}>{t("common.close")}</button>
        <button class="btn primary" onclick={open}>{t("shares.open")}</button>
      {:else}
        <button class="btn" disabled={busy} onclick={onClose}>{t("common.cancel")}</button>
        <button class="btn primary" disabled={busy || !preview || !nameOk || !!app.job} onclick={add}>{busy ? t("local.creating") : t("shares.add")}</button>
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
    width: 480px;
    max-height: calc(100vh - 80px);
    overflow-y: auto;
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 14px;
    outline: none;
  }
  .head {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  h1 {
    margin: 0 0 6px;
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 20px;
    line-height: 26px;
  }
  .chips {
    display: flex;
    gap: 6px;
  }
  .chip {
    font-size: var(--font-size-xs);
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--color-bg-elevated);
    color: var(--color-text-secondary);
  }
  p {
    margin: 0;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .label {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .items {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: var(--font-size-sm);
  }
  .items li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  .hint,
  .sm {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .muted {
    color: var(--color-text-muted);
  }
  .warn {
    color: var(--color-state-warning);
    font-size: var(--font-size-sm);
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
