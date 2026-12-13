<!-- F-25 Mods tab: every file of the pack, searchable, with source and a link to the project page. -->
<script lang="ts">
  import { type ModView, openUrl } from "../api/client";
  import { formatBytes, t, type Key } from "../i18n";

  let { mods }: { mods: ModView[] } = $props();

  let query = $state("");
  let kind = $state("all");

  const kinds = $derived(["all", ...new Set(mods.map((m) => m.kind))]);
  const shown = $derived(
    mods.filter(
      (m) =>
        (kind === "all" || m.kind === kind) &&
        (query.trim() === "" || `${m.name} ${m.file}`.toLowerCase().includes(query.trim().toLowerCase())),
    ),
  );
  const total = $derived(shown.reduce((a, m) => a + (m.size ?? 0), 0));
  const sourceName: Record<string, string> = { modrinth: "Modrinth", curseforge: "CurseForge", direct: "Blop" };
</script>

<section class="panel mods">
  <div class="tools">
    <input class="input sm search" type="search" bind:value={query} placeholder={t("mods.search")} aria-label={t("mods.search")} />
    {#if kinds.length > 2}
      <div class="seg" role="group" aria-label={t("mods.kind")}>
        {#each kinds as k (k)}
          <button aria-pressed={kind === k} onclick={() => (kind = k)}>{t(`mods.kind.${k}` as Key)}</button>
        {/each}
      </div>
    {/if}
    <span class="sum num">{t("mods.count", { n: shown.length, size: formatBytes(total) })}</span>
  </div>

  <ul>
    {#each shown as m (m.file + m.kind)}
      <li class:off={!m.enabled}>
        <div class="main">
          <div class="name">
            {m.name}
            {#if m.optional}<span class="chip">{m.enabled ? t("mods.optionalOn") : t("mods.optionalOff")}</span>{/if}
          </div>
          <div class="file">{m.file}</div>
        </div>
        <span class="src {m.source}">{sourceName[m.source] ?? m.source}</span>
        <span class="size num">{formatBytes(m.size ?? 0)}</span>
        {#if m.pageUrl}
          <button class="btn sm icon" title={t("mods.page")} aria-label={`${t("mods.page")}: ${m.name}`} onclick={() => openUrl(m.pageUrl!)}>↗</button>
        {:else}
          <span class="nolink"></span>
        {/if}
      </li>
    {:else}
      <li class="empty">{t("mods.none")}</li>
    {/each}
  </ul>
</section>

<style>
  .mods {
    gap: 12px;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .search {
    width: 260px;
  }
  .sum {
    margin-left: auto;
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 96px 72px 36px;
    align-items: center;
    gap: 12px;
    padding: 8px 4px;
    border-top: 1px solid var(--color-border-subtle);
    font-size: var(--font-size-md);
  }
  li:first-child {
    border-top: 0;
  }
  li.off {
    opacity: 0.55;
  }
  .main {
    min-width: 0;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 500;
  }
  .file {
    font-family: var(--font-family-mono);
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
  }
  .src {
    font-size: var(--font-size-xs);
    font-weight: 600;
    color: var(--color-text-secondary);
  }
  .src.modrinth {
    color: var(--color-accent-400);
  }
  .src.curseforge {
    color: #f28c5b;
  }
  .size {
    text-align: right;
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .empty {
    display: block;
    color: var(--color-text-secondary);
  }
</style>
