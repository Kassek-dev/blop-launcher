<!-- Changelog items with the mockup symbols: + added, ↑ updated, − removed, ⚙ changed. -->
<script lang="ts">
  import type { ChangelogView } from "../api/client";
  import { t, tx, type Key } from "../i18n";

  let { entry, limit = 0 }: { entry: ChangelogView; limit?: number } = $props();
  const sym: Record<string, string> = { added: "+", updated: "↑", removed: "−", changed: "⚙" };
  const items = $derived(limit ? entry.items.slice(0, limit) : entry.items);
</script>

{#if entry.notes}<p class="notes">{tx(entry.notes)}</p>{/if}
<ul>
  {#each items as item, i (i)}
    <li>
      <span class="sym {item.kind}" title={t(`change.${item.kind}` as Key)} aria-label={t(`change.${item.kind}` as Key)}>{sym[item.kind] ?? "•"}</span>
      <span>{tx(item.text)}</span>
    </li>
  {/each}
</ul>

<style>
  .notes {
    margin: 0 0 6px;
    font-size: var(--font-size-md);
    color: #c9d0da;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--font-size-md);
    line-height: 20px;
  }
  li {
    display: flex;
    gap: 10px;
  }
  .sym {
    width: 12px;
    flex-shrink: 0;
    font-weight: 700;
    text-align: center;
    color: var(--color-text-secondary);
  }
  .added {
    color: var(--color-state-success);
  }
  .updated {
    color: var(--color-state-info);
  }
  .removed {
    color: var(--color-state-danger);
  }
  .changed {
    color: var(--color-state-warning);
  }
</style>
