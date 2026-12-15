<!-- F-50: play time of a pack on this computer. Nothing is shown before the first counted session. -->
<script lang="ts">
  import type { PackDetails } from "../api/client";
  import { formatAgo, formatDuration, t } from "../i18n";

  let { time }: { time: PackDetails["playTime"] } = $props();
</script>

{#if time.total}
  <section class="pt">
    <h2 class="overline">{t("playtime.title")}</h2>
    <div class="cols num">
      <div><div class="k">{t("playtime.total")}</div><div class="v">{formatDuration(time.total)}</div></div>
      <div><div class="k">{t("playtime.week")}</div><div class="v">{time.week ? formatDuration(time.week) : "—"}</div></div>
      <div class="recent">
        <div class="k">{t("playtime.recent")}</div>
        <ul>
          {#each time.recent as s (s.start)}<li><span>{formatAgo(s.start)}</span> {formatDuration(s.seconds)}</li>{/each}
        </ul>
      </div>
    </div>
    <p class="k">{t("playtime.hint")}</p>
  </section>
{/if}

<style>
  .pt {
    margin-top: 20px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-lg);
  }
  h2,
  p {
    margin: 0;
  }
  .cols {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 48px;
  }
  .k {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .v {
    font-size: 20px;
    line-height: 28px;
    font-weight: 600;
  }
  .recent {
    flex: 1;
    min-width: 260px;
  }
  ul {
    margin: 0;
    padding: 4px 0 0;
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 24px;
    font-size: var(--font-size-sm);
  }
  li span {
    color: var(--color-text-secondary);
  }
</style>
