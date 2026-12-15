<!-- V-03 banner: art + scrim, chips (loader, version, status), name, address, GRAJ / progress, ⚙, tabs (V-04). -->
<script lang="ts">
  import type { PackDetails } from "../api/client";
  import { loaderName } from "../api/loader";
  import { formatAgo, formatDuration, t, type Key } from "../i18n";
  import { app } from "../state/app.svelte";
  import PackArt from "./PackArt.svelte";
  import ServerStatus from "./ServerStatus.svelte";

  type Tab = "overview" | "mods" | "changes" | "settings";
  let { details, tab, onTab }: { details: PackDetails; tab: Tab; onTab: (t: Tab) => void } = $props();

  const id = $derived(details.id);
  const job = $derived(app.job?.packId === id ? app.job : null);
  const progress = $derived(job?.progress ?? null);
  const percent = $derived(progress && progress.total ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0);
  const loader = $derived(loaderName(details.loader));
  // ADR-0012: the game server's state from the hub — restart countdown before an update, failed start.
  const game = $derived(app.social?.servers?.find((s) => s.packId === id) ?? null);
  const restartMin = $derived(game?.restartAt ? Math.max(0, Math.ceil((game.restartAt * 1000 - app.clock) / 60_000)) : null);
  const tabs: { id: Tab; key: Key }[] = [
    { id: "overview", key: "server.tabOverview" },
    { id: "mods", key: "server.tabMods" },
    { id: "changes", key: "server.tabChanges" },
    { id: "settings", key: "server.tabSettings" },
  ];
</script>

<section class="banner">
  <PackArt {id} src={app.assets[id]?.banner} />
  <div class="scrim"></div>

  <div class="text">
    <div class="chips">
      <span class="chip glass">{loader} {details.minecraft}</span>
      <span class="chip glass">v{details.version}</span>
      {#if details.server}<span class="chip glass"><ServerStatus status={app.status[id]} long /></span>{/if}
    </div>
    <h1 class="t-display-xl">{details.name}</h1>
    <p class="sub">
      {details.server ? details.server.replace(/:25565$/, "") : t("status.singleplayer")}
      {#if details.lastPlayed}· {t("server.lastPlayed", { when: formatAgo(details.lastPlayed) })}{/if}
      {#if details.playTime.total}· {t("playtime.inBanner", { time: formatDuration(details.playTime.total) })}{/if}
      {#if !details.installedVersion}
        · {t("server.notInstalled")}
      {:else if details.installedVersion !== details.version}
        · <span class="upd">{t("start.updateOnPlay", { version: details.version })}</span>
      {/if}
    </p>
    {#if restartMin !== null}
      <p class="gs warn" role="status">
        {restartMin > 0
          ? t("server.restartIn", { n: restartMin, version: game?.restartVersion ?? "" })
          : t("server.restartNow", { version: game?.restartVersion ?? "" })}
      </p>
    {:else if game?.state === "failed"}
      <p class="gs bad" role="status">{t("server.startFailed", { version: game.failed ?? "" })}</p>
    {/if}
  </div>

  <div class="actions">
    {#if job}
      <div class="progress" role="status" aria-live="polite">
        <div class="ptop">
          <span class="pt">{progress ? t(`phase.${progress.phase}` as Key) : t("phase.catalog")}…</span>
          <span class="pr num">
            {#if progress && progress.total > 1}{percent}%{/if}
            {#if progress?.bytesPerSec}· {(progress.bytesPerSec / 1e6).toLocaleString(undefined, { maximumFractionDigits: 1 })} MB/s{/if}
          </span>
        </div>
        <div class="bar" class:indeterminate={!progress || progress.total <= 1}><div style:width="{percent}%"></div></div>
      </div>
    {:else if app.running === id}
      <div class="running"><span class="dot on"></span>{t("packs.running")}</div>
    {:else}
      <button class="play big" class:words={app.packAction(details) !== "play"} disabled={!!app.job || !!app.running} onclick={() => app.runPack(details)}>
        <svg width="24" height="24" viewBox="0 0 8 8" class="pixel" aria-hidden="true"
          ><path
            fill="currentColor"
            d={app.packAction(details) === "play" ? "M1 0h2v8H1zM3 1h2v6H3zM5 2h1v4H5zM6 3h1v2H6z" : "M3 0h2v3h2v1H6v1H5v1H3V5H2V4H1V3h2zM0 7h8v1H0z"}
          /></svg
        >
        {app.packActionLabel(details)}
      </button>
    {/if}
    <button class="gear" aria-label={t("server.tabSettings")} title={t("server.tabSettings")} onclick={() => onTab("settings")}>
      <svg width="20" height="20" viewBox="0 0 10 10" class="pixel" aria-hidden="true"
        ><path
          fill="currentColor"
          d="M4 0h2v2H4zM4 8h2v2H4zM0 4h2v2H0zM8 4h2v2H8zM1 1h2v2H1zM7 1h2v2H7zM1 7h2v2H1zM7 7h2v2H7zM3 2h4v1H3zM3 7h4v1H3zM2 3h1v4H2zM7 3h1v4H7z"
        /></svg
      >
    </button>
  </div>

  <nav aria-label={t("server.tabs")}>
    {#each tabs as x (x.id)}
      <button class:active={tab === x.id} aria-current={tab === x.id ? "page" : undefined} onclick={() => onTab(x.id)}>{t(x.key)}</button>
    {/each}
  </nav>
</section>

<style>
  .banner {
    position: relative;
    height: 320px;
    flex-shrink: 0;
    overflow: hidden;
  }
  .scrim {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, #0c0e1100 0%, #0c0e1173 40%, #0c0e11f2 82%);
  }
  .text {
    position: absolute;
    left: 40px;
    right: 420px;
    bottom: 68px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 4px;
  }
  .glass {
    padding: 4px 10px;
    background: #1f242ccc;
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
  .gs {
    margin: 8px 0 0;
    display: inline-block;
    padding: 6px 12px;
    border-radius: var(--radius-md);
    font-size: var(--font-size-sm);
    font-weight: 600;
    backdrop-filter: blur(8px);
  }
  .gs.warn {
    background: color-mix(in srgb, var(--color-state-warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--color-state-warning) 45%, transparent);
    color: var(--color-state-warning);
  }
  .gs.bad {
    background: color-mix(in srgb, var(--color-state-danger) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--color-state-danger) 45%, transparent);
    color: var(--color-state-danger);
  }
  .upd {
    color: var(--color-accent-400);
    font-weight: 600;
  }
  .actions {
    position: absolute;
    right: 40px;
    bottom: 68px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .big {
    height: 64px;
    min-width: 220px;
    padding: 0 28px;
    font-size: 32px;
    line-height: 36px;
    box-shadow: var(--shadow-play-glow);
  }
  /* The display font's Z reads like a 2: "Zainstaluj" and "Zaktualizuj" use the interface font. */
  .big.words {
    font-family: var(--font-family-body);
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0;
  }
  .progress {
    width: 320px;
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
    min-width: 220px;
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
  .gear {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-md);
    border: 1px solid var(--color-border-strong);
    background: #1f242ccc;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .gear:hover {
    background: var(--color-bg-elevated);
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
    border-bottom: 1px solid var(--color-border-subtle);
  }
  nav button {
    height: 48px;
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
</style>
