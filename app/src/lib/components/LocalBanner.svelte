<!-- V-12 banner of a local pack (mockup LocalBanner): icon, chips (own pack, loader, Minecraft), name, origin and last
     played, GRAJ / progress, ⋯ menu, tabs. -->
<script lang="ts">
  import type { LocalDetails } from "../api/client";
  import { loaderName } from "../api/loader";
  import { formatAgo, formatDate, formatDuration, t, type Key } from "../i18n";
  import { app, type LocalTab } from "../state/app.svelte";
  import LocalIcon from "./LocalIcon.svelte";

  let {
    details,
    tab,
    onTab,
    updates = 0,
    menu = $bindable(false),
  }: { details: LocalDetails; tab: LocalTab; onTab: (t: LocalTab) => void; updates?: number; menu?: boolean } = $props();

  const key = $derived(`local:${details.pack.id}`);
  const job = $derived(app.job?.packId === key ? app.job : null);
  const progress = $derived(job?.progress ?? null);
  const percent = $derived(progress && progress.total ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0);
  const origin = $derived(details.originPackId ? app.packName(details.originPackId) : details.originName);
  const tabs: { id: LocalTab; key: Key }[] = [
    { id: "overview", key: "server.tabOverview" },
    { id: "mods", key: "local.tabContent" },
    { id: "add", key: "local.tabAdd" },
    { id: "settings", key: "server.tabSettings" },
  ];
</script>

<section class="banner">
  <div class="art" aria-hidden="true">
    <div class="grid"></div>
    <i style="left:160px;top:32px;background:#5ce1e61f"></i>
    <i style="left:256px;top:96px;background:#5ce1e614"></i>
    <i style="left:352px;top:64px;width:64px;background:#8a5a3626"></i>
    <i style="left:64px;top:128px;background:#8a5a361f"></i>
  </div>

  <div class="text">
    <div class="icon"><LocalIcon pack={details.pack} size={96} /></div>
    <div class="col">
      <div class="chips">
        <span class="chip own"
          ><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"
            ><circle cx="12" cy="8" r="4" /><path d="M4 22c0-4 4-7 8-7s8 3 8 7" /></svg
          >{details.sharedBy ? t("local.fromFriend") : t("local.ownPack")}</span
        >
        <span class="chip">{details.pack.loader ? loaderName(details.pack.loader) : "Vanilla"}</span>
        <span class="chip">Minecraft {details.pack.minecraft}</span>
      </div>
      <h1 class="t-display-xl">{details.pack.name}</h1>
      <p class="sub">
        {#if details.sharedBy}{t("local.sharedFrom", { name: details.sharedBy, date: details.sharedAt ? formatDate(details.sharedAt) : "" })}{:else if details.modpack}{t("local.fromModpackOrigin", { name: details.modpack })}{:else if origin}{t(
            "local.copyOf",
            { name: origin },
          )}{:else}{t("local.ownPackLong")}{/if}
        {#if details.pack.lastPlayed}· {t("server.lastPlayed", { when: formatAgo(details.pack.lastPlayed) })}{/if}
        {#if details.playTime.total}· {t("playtime.inBanner", { time: formatDuration(details.playTime.total) })}{/if}
      </p>
    </div>
  </div>

  <div class="actions">
    {#if job}
      <div class="progress" role="status" aria-live="polite">
        <div class="ptop">
          <span class="pt">{progress ? t(`phase.${progress.phase}` as Key) : t("local.preparing")}…</span>
          <span class="pr num">
            {#if progress && progress.total > 1}{percent}%{/if}
            {#if progress?.bytesPerSec}· {(progress.bytesPerSec / 1e6).toLocaleString(undefined, { maximumFractionDigits: 1 })} MB/s{/if}
          </span>
        </div>
        <div class="bar" class:indeterminate={!progress || progress.total <= 1}><div style:width="{percent}%"></div></div>
      </div>
      <button class="btn sm" onclick={() => app.cancel()}>{t("packs.cancel")}</button>
    {:else if app.running === key}
      <div class="running"><span class="dot on"></span>{t("packs.running")}</div>
    {:else}
      <button class="play big" disabled={!!app.job || !!app.running} onclick={() => app.playLocal(details.pack.id)}>
        <svg width="24" height="24" viewBox="0 0 8 8" class="pixel" aria-hidden="true"
          ><path fill="currentColor" d="M1 0h2v8H1zM3 1h2v6H3zM5 2h1v4H5zM6 3h1v2H6z" /></svg
        >
        {t("server.play")}
      </button>
    {/if}
    <button class="more" class:open={menu} aria-label={t("local.menu")} title={t("local.menu")} aria-haspopup="menu" aria-expanded={menu} onclick={() => (menu = !menu)}>
      <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" /></svg>
    </button>
  </div>

  <nav aria-label={t("server.tabs")}>
    {#each tabs as x (x.id)}
      <button class:active={tab === x.id} aria-current={tab === x.id ? "page" : undefined} onclick={() => onTab(x.id)}>
        {t(x.key)}
        {#if x.id === "mods" && updates > 0}<span class="count" title={t("local.updatesTitle", { n: updates })}>{updates}</span>{/if}
      </button>
    {/each}
  </nav>
</section>

<style>
  .banner {
    position: relative;
    height: 240px;
    flex-shrink: 0;
    overflow: hidden;
    background: var(--color-bg-surface);
  }
  .art {
    position: absolute;
    right: 0;
    top: 0;
    width: 488px;
    height: 192px;
  }
  .grid {
    position: absolute;
    inset: 0;
    background-image: linear-gradient(#ffffff08 1px, transparent 1px), linear-gradient(90deg, #ffffff08 1px, transparent 1px);
    background-size: 32px 32px;
  }
  .art i {
    position: absolute;
    width: 32px;
    height: 32px;
  }
  .art::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, var(--color-bg-surface) 0%, #141a2000 70%);
  }
  .text {
    position: absolute;
    left: 40px;
    top: 36px;
    right: 360px;
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .icon :global(.icon) {
    border: 1px solid var(--color-border-default);
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chip {
    padding: 4px 10px;
  }
  .own {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: color-mix(in srgb, var(--color-accent-500) 12%, transparent);
    border-color: color-mix(in srgb, var(--color-accent-500) 40%, transparent);
    color: var(--color-accent-300, #8af0ac);
    font-weight: 600;
  }
  h1 {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    margin: 0;
    font-size: var(--font-size-md);
    color: #c9d0da;
  }
  .actions {
    position: absolute;
    right: 40px;
    top: 52px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .big {
    height: 64px;
    min-width: 200px;
    padding: 0 28px;
    font-size: 32px;
    line-height: 36px;
    box-shadow: var(--shadow-play-glow);
  }
  .progress {
    width: 280px;
    height: 64px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 8px;
  }
  .ptop {
    display: flex;
    justify-content: space-between;
    font-size: var(--font-size-sm);
  }
  .pt {
    font-weight: 600;
  }
  .pr {
    color: var(--color-text-secondary);
  }
  .running {
    height: 64px;
    min-width: 200px;
    padding: 0 24px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-weight: 600;
  }
  .more {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-md);
    border: 1px solid var(--color-border-strong);
    background: var(--color-bg-elevated);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .more.open {
    border-color: var(--color-accent-500);
  }
  nav {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 48px;
    padding: 0 40px;
    display: flex;
    gap: 28px;
    background: var(--color-bg-surface);
    border-top: 1px solid var(--color-border-subtle);
    border-bottom: 1px solid var(--color-border-subtle);
  }
  nav button {
    height: 48px;
    display: flex;
    align-items: center;
    gap: 8px;
    background: none;
    border: 0;
    border-bottom: 2px solid transparent;
    padding: 0;
    color: var(--color-text-secondary);
    font-size: var(--font-size-md);
    font-weight: 600;
  }
  nav button:hover {
    color: var(--color-text-primary);
  }
  nav button.active {
    color: var(--color-text-primary);
    border-bottom-color: var(--color-accent-500);
  }
  .count {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--color-state-warning) 15%, transparent);
    color: var(--color-state-warning);
    font-size: var(--font-size-xs);
    line-height: 18px;
  }
</style>
