<!-- ADR-0013: first install before joining a friend — confirm with the download size. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { formatBytes, t } from "../i18n";
  import { app } from "../state/app.svelte";

  let { ask }: { ask: { packId: string; name: string; bytes: number | null } } = $props();
  let dialog: HTMLElement;
  onMount(() => dialog?.focus());

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") app.joinAsk = null;
  }
</script>

<div class="scrim" role="presentation" onkeydown={onKey}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="join-title" tabindex="-1">
    <h1 id="join-title">{t("join.installTitle", { name: ask.name })}</h1>
    <p>
      {ask.bytes ? t("join.installLead", { size: formatBytes(ask.bytes) }) : t("join.installLeadUnknown")}
    </p>
    <div class="actions">
      <button class="btn" onclick={() => (app.joinAsk = null)}>{t("common.cancel")}</button>
      <button class="btn primary" onclick={() => app.confirmJoin()}>{t("join.installGo")}</button>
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
    gap: 16px;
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
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
