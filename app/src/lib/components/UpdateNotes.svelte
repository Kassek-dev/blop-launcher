<!-- "What's new" of the available launcher version: notes from the release (docs/release-notes/<version>.md). -->
<script lang="ts">
  import { openUrl, type UpdateInfo } from "../api/client";
  import { t } from "../i18n";
  import { parseNotes } from "../notes";

  let { update, onClose }: { update: UpdateInfo; onClose: () => void } = $props();

  const blocks = $derived(parseNotes(update.notes));
  let dialog: HTMLElement;
  $effect(() => dialog.focus());
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="un-title" tabindex="-1">
    <h1 id="un-title">{t("update.notesTitle", { version: update.available ?? "" })}</h1>
    <div class="body">
      {#each blocks as b, i (i)}
        <svelte:element this={b.kind === "heading" ? "h2" : "p"} class={b.kind}>
          {#each b.parts as p, j (j)}{#if p.bold}<strong>{p.text}</strong>{:else if p.code}<code>{p.text}</code>{:else}{p.text}{/if}{/each}
        </svelte:element>
      {:else}
        <p class="text">{t("update.noNotes")}</p>
      {/each}
    </div>
    <div class="foot">
      <button class="link muted" onclick={() => openUrl(`${update.releasesUrl}/tag/v${update.available}`)}>{t("update.onGithub")} ↗</button>
      <button class="btn" onclick={onClose}>{t("common.close")}</button>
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
    max-height: calc(100vh - 120px);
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
  .body {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    user-select: text;
  }
  .heading {
    margin: 8px 0 0;
    font-size: var(--font-size-md);
    font-weight: 600;
  }
  .heading:first-child {
    margin-top: 0;
  }
  .text,
  .item {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .item {
    position: relative;
    padding-left: 16px;
  }
  .item::before {
    content: "";
    position: absolute;
    left: 2px;
    top: 9px;
    width: 5px;
    height: 5px;
    background: var(--color-accent-500);
  }
  strong {
    color: var(--color-text-primary);
    font-weight: 600;
  }
  code {
    font-family: var(--font-family-mono);
    font-size: var(--font-size-xs);
  }
  .foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
</style>
