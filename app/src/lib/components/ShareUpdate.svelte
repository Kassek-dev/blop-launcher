<!-- F-45 (mockup ShareReceived, ADR-0016 point 6a): a friend shared a new version of the pack I have a copy of —
     what changes, keep my additions, take their configs (mine go to a backup), "Zaktualizuj kopię". -->
<script lang="ts">
  import { type DiffView, type ShareView, shares } from "../api/client";
  import { formatAgo, formatDate, t } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";

  let { share, onDone }: { share: ShareView; onDone: (msg: string) => void } = $props();

  let diff = $state<DiffView | null>(null);
  let keepOwn = $state(true);
  let takeConfigs = $state(true);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    const id = share.id;
    shares
      .preview(id)
      .then((p) => (diff = p.diff))
      .catch((e) => (error = describeLocal(e)));
  });

  const daysLeft = $derived(Math.max(1, Math.ceil((share.expires * 1000 - app.clock) / 86_400_000)));
  const when = $derived(new Date(share.created * 1000).toISOString());

  async function apply() {
    if (app.job) return;
    busy = true;
    error = "";
    app.job = { packId: `local:${share.copyId}`, progress: null };
    try {
      const r = await shares.update(share.id, keepOwn, takeConfigs && !!share.configsSize);
      let msg = t("shares.updated", { from: share.fromName, date: formatDate(when) });
      if (r.missing.length) msg += " " + t("shares.missing", { names: r.missing.join(", ") });
      void app.refreshSocial();
      onDone(msg);
    } catch (e) {
      error = describeLocal(e);
    } finally {
      app.job = null;
      busy = false;
    }
  }

  function later() {
    app.sharesLater.add(share.id);
    onDone("");
  }
</script>

<section class="panel upd" aria-labelledby="su-title">
  <div class="top">
    <div>
      <h2 id="su-title">{t("shares.newVersion", { from: share.fromName })}</h2>
      <div class="hint">{formatAgo(when)} · {t("shares.validDays", { n: daysLeft })}</div>
    </div>
  </div>

  {#if diff}
    <div class="cols">
      {#if diff.added.length}
        <div>
          <div class="overline">{t("shares.diffAdded", { n: diff.added.length })}</div>
          {#each diff.added as i (i.name)}<div class="add">+ {i.name}</div>{/each}
        </div>
      {/if}
      {#if diff.removed.length}
        <div>
          <div class="overline">{t("shares.diffRemoved", { n: diff.removed.length })}</div>
          {#each diff.removed as i (i.name)}<div class="rem">− {i.name}</div>{/each}
        </div>
      {/if}
      {#if diff.updated.length}
        <div>
          <div class="overline">{t("shares.diffUpdated", { n: diff.updated.length })}</div>
          {#each diff.updated as i (i.name)}<div class="num">{i.name} <span class="muted">{i.from ?? "?"} → {i.to ?? "?"}</span></div>{/each}
        </div>
      {/if}
      {#if !diff.added.length && !diff.removed.length && !diff.updated.length}<p class="muted">{t("shares.diffNone")}</p>{/if}
    </div>
    {#if diff.own.length}
      <label class="ck"><input type="checkbox" bind:checked={keepOwn} disabled={busy} /> {t("shares.keepOwn", { names: diff.own.slice(0, 3).join(", ") })}</label>
    {/if}
    {#if share.configsSize}
      <label class="ck"><input type="checkbox" bind:checked={takeConfigs} disabled={busy} /> {t("shares.takeConfigs", { from: share.fromName })}</label>
    {/if}
  {:else if !error}
    <p class="muted">{t("common.loading")}</p>
  {/if}

  {#if error}<p class="alert" role="alert">{error}</p>{/if}

  <div class="actions">
    <span class="hint grow">{t("shares.updateHint")}</span>
    <button class="btn" disabled={busy} onclick={later}>{t("shares.later")}</button>
    <button class="btn primary" disabled={busy || !diff || !!app.job || !!app.running} onclick={apply}>{t("shares.updateGo")}</button>
  </div>
</section>

<style>
  .upd {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    border-color: var(--color-accent-700, var(--color-border-strong));
  }
  h2 {
    margin: 0;
    font-size: var(--font-size-md, 16px);
  }
  .cols {
    display: flex;
    gap: 32px;
    flex-wrap: wrap;
    font-size: var(--font-size-sm);
  }
  .add {
    color: var(--color-accent-400);
  }
  .rem {
    color: #ff8a80;
  }
  .ck {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--font-size-sm);
  }
  .ck input {
    accent-color: var(--color-accent-500);
  }
  .hint {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .muted {
    color: var(--color-text-muted);
  }
  p {
    margin: 0;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
</style>
