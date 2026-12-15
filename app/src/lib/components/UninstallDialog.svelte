<!-- F-53: remove an installed server pack from this computer; worlds and screenshots stay unless the player says otherwise. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type LocalStats, local } from "../api/client";
  import { formatBytes, t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let { pack }: { pack: { id: string; name: string } } = $props();

  let keep = $state(true);
  let stats = $state<LocalStats | null>(null);
  let busy = $state(false);
  let error = $state("");
  let dialog: HTMLElement;

  onMount(() => {
    dialog?.focus();
    local.stats(pack.id, true).then((s) => (stats = s)).catch((e) => (error = describe(e)));
  });

  const close = () => (app.uninstalling = null);

  async function remove() {
    busy = true;
    error = "";
    try {
      await app.uninstall(pack.id, keep);
      app.notice = { packId: pack.id, text: t("uninstall.done"), kind: "info" };
      close();
    } catch (e) {
      error = describe(e);
      busy = false;
    }
  }
</script>

<div class="scrim" role="presentation" onkeydown={(e) => e.key === "Escape" && !busy && close()}>
  <div class="dialog" bind:this={dialog} role="alertdialog" aria-modal="true" aria-labelledby="ud-title" tabindex="-1">
    <h1 id="ud-title">{t("uninstall.title", { name: pack.name })}</h1>
    <p>{t("uninstall.lead")}</p>
    {#if stats}
      <div class="stats num">
        <div class="stat"><div class="sl">{t("local.worlds")}</div><div class="sv">{stats.worlds.length}</div></div>
        <div class="stat"><div class="sl">{t("local.size")}</div><div class="sv">{formatBytes(stats.size ?? 0)}</div></div>
      </div>
      {#if stats.worlds.length}<p class="hint">{t("local.deleteWorlds", { names: stats.worlds.map((w) => `„${w}”`).join(", ") })}</p>{/if}
    {/if}
    <label class="ck"><input type="checkbox" bind:checked={keep} disabled={busy} /> {t("uninstall.keep")}</label>
    {#if !keep}<p class="hint warn" role="status">{t("uninstall.lost")}</p>{/if}
    <p class="hint">{t("local.deleteShared")}</p>
    {#if error}<p class="alert" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" disabled={busy} onclick={close}>{t("common.cancel")}</button>
      <button class="btn danger" disabled={busy || !stats || !!app.job || !!app.running} onclick={remove}>{busy ? t("common.wait") : t("uninstall.go")}</button>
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
    width: 460px;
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
  h1 {
    margin: 0;
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 22px;
    line-height: 28px;
  }
  p {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .stats {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .stat {
    background: var(--color-bg-elevated);
    border-radius: var(--radius-md);
    padding: 10px 14px;
  }
  .sl {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .sv {
    font-size: 20px;
    font-weight: 600;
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
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .warn {
    color: var(--color-state-danger);
  }
</style>
