<!-- F-34: admin announcements from the signed catalog — global ones on Start (packId null), pinned ones on a pack. -->
<script lang="ts">
  import { openUrl } from "../api/client";
  import { t, tx } from "../i18n";
  import { app } from "../state/app.svelte";

  let { packId = null }: { packId?: string | null } = $props();
  const list = $derived(app.announcements(packId));
</script>

{#if list.length}
  <ul class="announcements" aria-label={t("announce.label")}>
    {#each list as a (a.id)}
      <li class:important={a.important}>
        <svg width="16" height="16" viewBox="0 0 8 8" class="pixel" aria-hidden="true"
          ><path fill="currentColor" d="M5 0h1v8H5V7H4V6H2V5H0V2h2V1h2V0h1zM7 2h1v3H7z" /></svg
        >
        <span class="text">
          {#if a.important}<strong>{t("announce.important")}</strong>{/if}
          {tx(a.text)}
        </span>
        {#if a.url}
          <button class="link" onclick={() => openUrl(a.url!)}>{t("announce.more")}</button>
        {/if}
        <button class="btn sm icon" aria-label={t("announce.dismiss")} title={t("announce.dismiss")} onclick={() => app.dismiss(a.id)}>✕</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .announcements {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: 8px 8px 8px 14px;
    border-radius: var(--radius-md);
    font-size: var(--font-size-sm);
    line-height: 18px;
    background: #13241a;
    border: 1px solid #1f4230;
    color: var(--color-text-primary);
  }
  li svg {
    flex-shrink: 0;
    color: var(--color-accent-500);
  }
  li.important {
    background: #2a2213;
    border-color: #5a4720;
  }
  li.important svg,
  strong {
    color: var(--color-state-warning);
  }
  strong {
    font-weight: 600;
    margin-right: 4px;
  }
  .text {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .btn.sm.icon {
    height: 26px;
    width: 26px;
    flex-shrink: 0;
  }
</style>
