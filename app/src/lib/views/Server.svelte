<!-- V-03/V-04 server view: banner + tabs Przegląd / Zmiany / Ustawienia; V-05 install progress replaces the tab while preparing. -->
<script lang="ts">
  import { untrack } from "svelte";
  import Announcements from "../components/Announcements.svelte";
  import { type OptionalFile, type PackDetails, packs, type SystemInfo, launcher } from "../api/client";
  import Changelog from "../components/Changelog.svelte";
  import InstallSteps from "../components/InstallSteps.svelte";
  import ModsList from "../components/ModsList.svelte";
  import PlayTime from "../components/PlayTime.svelte";
  import ServerBanner from "../components/ServerBanner.svelte";
  import { formatBytes, formatDate, t, tx } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  type Tab = "overview" | "mods" | "changes" | "settings";
  let { id, tab }: { id: string; tab: Tab } = $props();

  let details = $state<PackDetails | null>(null);
  let error = $state("");
  let system = $state<SystemInfo | null>(null);
  let copied = $state(false);
  let saved = $state(false);
  let advanced = $state(false);

  // Editable copies of the overrides.
  let memoryMb = $state(4096);
  let jvmArgs = $state("");
  let resW = $state("");
  let resH = $state("");
  let autoConnect = $state<boolean | null>(null);

  async function load(packId: string) {
    error = "";
    try {
      const d = await packs.details(packId);
      if (packId !== id) return;
      details = d;
      memoryMb = d.settings.memoryMb ?? defaultMb(d);
      jvmArgs = (d.settings.jvmArgs ?? []).join(" ");
      resW = d.settings.resolution ? String(d.settings.resolution[0]) : "";
      resH = d.settings.resolution ? String(d.settings.resolution[1]) : "";
      autoConnect = d.settings.autoConnect;
    } catch (e) {
      if (packId === id) error = describe(e);
    }
  }

  $effect(() => {
    details = null;
    void load(id);
  });
  // Reload after a play (installed version, optional mods, last played change).
  $effect(() => {
    if (app.lastStart?.packId === id && !app.job) void load(id);
  });
  $effect(() => {
    if (app.packTick) void load(untrack(() => id));
  });
  // Only the play time after a game ends: settings being edited stay.
  $effect(() => {
    if (!app.exits) return;
    const packId = id;
    packs
      .details(packId)
      .then((d) => {
        if (details && packId === id) details.playTime = d.playTime;
      })
      .catch(() => {});
  });
  launcher
    .system()
    .then((s) => (system = s))
    .catch(() => {});

  const installed = $derived(!!details?.installedVersion);
  const preparing = $derived(app.job?.packId === id);
  const totalMb = $derived(system?.totalMemoryMb ?? 16384);
  const minMb = $derived(Math.max(1024, Math.ceil((details?.memoryMinMb ?? 1024) / 512) * 512));
  const maxMb = $derived(Math.max(minMb + 512, Math.min(32768, Math.floor((totalMb - 2048) / 512) * 512)));
  const gb = (mb: number) => `${(mb / 1024).toLocaleString(undefined, { maximumFractionDigits: 1 })} GB`;
  const ramHint = $derived.by(() => {
    if (!details) return { text: "", warn: false };
    if (memoryMb > totalMb - 4096) return { text: t("server.ramTooHigh"), warn: true };
    if (memoryMb < details.memoryRecommendedMb) return { text: t("server.ramLow"), warn: true };
    if (memoryMb === details.memoryRecommendedMb) return { text: t("server.ramRecommended"), warn: false };
    return { text: "", warn: false };
  });
  /** RAM without the pack's own setting (F-63): the launcher-wide one, else the admin's recommendation; not below the minimum. */
  function defaultMb(d: { memoryRecommendedMb: number; memoryMinMb: number }): number {
    return Math.max(app.settings?.defaultMemoryMb ?? d.memoryRecommendedMb, d.memoryMinMb, 1024);
  }
  const globalMb = $derived(app.settings?.defaultMemoryMb ?? null);
  const globalPos = $derived(details && globalMb !== null ? ((globalMb - minMb) / (maxMb - minMb)) * 100 : -1);
  const followsDefault = $derived(!!details && details.settings.memoryMb === null);
  async function useGlobal() {
    if (!details) return;
    details.settings.memoryMb = null;
    memoryMb = defaultMb(details);
    await save(true);
  }
  const recommendedPos = $derived(details ? ((details.memoryRecommendedMb - minMb) / (maxMb - minMb)) * 100 : 0);

  async function copyAddress() {
    if (!details?.server) return;
    await navigator.clipboard.writeText(details.server.replace(/:25565$/, ""));
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  async function save(asDefault = false) {
    if (!details || !installed) return;
    const w = Number(resW);
    const h = Number(resH);
    try {
      await packs.setSettings(id, {
        memoryMb: asDefault || (memoryMb === defaultMb(details) && details.settings.memoryMb === null) ? null : memoryMb,
        jvmArgs: jvmArgs.trim() ? jvmArgs.trim().split(/\s+/) : null,
        resolution: w >= 320 && h >= 240 ? [w, h] : null,
        autoConnect,
      });
      details.settings.memoryMb = asDefault ? null : memoryMb;
      saved = true;
      setTimeout(() => (saved = false), 1500);
    } catch (e) {
      error = describe(e);
    }
  }

  async function toggle(file: OptionalFile) {
    try {
      await packs.setOptional(id, file.path, !file.enabled);
      file.enabled = !file.enabled;
    } catch (e) {
      error = describe(e);
    }
  }

  function setTab(tab: Tab) {
    app.route = { name: "server", id, tab };
  }
</script>

<div class="server scroll" data-ctx="server:{id}">
  {#if details}
    <ServerBanner {details} {tab} onTab={setTab} />
  {:else}
    <div class="banner-skeleton"></div>
  {/if}

  <div class="content">
    <Announcements packId={id} />
    {#if error}<p class="alert" role="alert">{error}</p>{/if}
    {#if !details}
      {#if !error}<p class="muted">{t("common.loading")}</p>{/if}
    {:else if preparing}
      <InstallSteps {details} />
    {:else if tab === "overview"}
      <div class="cols3">
        <section class="panel">
          <h2 class="overline">{t("server.about")}</h2>
          <p class="desc">{tx(details.description) || t("server.noDescription")}</p>
          {#if details.server}
            <div class="field">
              <span class="hint">{t("server.address")}</span>
              <div class="addr">
                <code>{details.server.replace(/:25565$/, "")}</code>
                <button class="btn icon" aria-label={t("server.copy")} title={copied ? t("server.copied") : t("server.copy")} onclick={copyAddress}>
                  {copied ? "✓" : "⧉"}
                </button>
              </div>
            </div>
          {/if}
        </section>
        <section class="panel">
          {#if details.changelog[0]}
            <h2 class="overline">{t("server.whatsNew", { version: details.changelog[0].version })}</h2>
            <Changelog entry={details.changelog[0]} limit={4} />
            <button class="link left" onclick={() => setTab("changes")}>{t("server.allChanges")} →</button>
          {:else}
            <h2 class="overline">{t("packs.changes")}</h2>
            <p class="muted">{t("server.noChanges")}</p>
          {/if}
        </section>
        <section class="panel">
          <h2 class="overline">{t("server.details")}</h2>
          <div class="stats num">
            <button class="stat link-stat" onclick={() => setTab("mods")}><div class="k">{t("server.mods")} →</div><div class="v">{details.modCount}</div></button>
            <div class="stat"><div class="k">{t("server.ramRec")}</div><div class="v">{gb(details.memoryRecommendedMb)}</div></div>
            <div class="stat"><div class="k">{t("server.size")}</div><div class="v">{details.installSize ? formatBytes(details.installSize) : "—"}</div></div>
            <div class="stat">
              <div class="k">{t("server.players")}</div>
              <div class="v">
                {#if typeof app.status[id] === "object" && app.status[id]?.online}{app.status[id].players} / {app.status[id].maxPlayers}{:else}—{/if}
              </div>
            </div>
          </div>
        </section>
      </div>
      <PlayTime time={details.playTime} />
    {:else if tab === "mods"}
      <ModsList mods={details.mods} />
    {:else if tab === "changes"}
      <div class="changes">
        {#each details.changelog as c, i (c.version)}
          {#if i > 0}<div class="sep"></div>{/if}
          <div class="ver">
            <div>
              <div class="vhead">
                <span class="vnum">{c.version}</span>
                {#if c.version === details.installedVersion}
                  <span class="pill">{t("server.installedBadge")}</span>
                {:else if i === 0 && details.installedVersion !== c.version}
                  <span class="pill new">{t("server.newBadge")}</span>
                {/if}
              </div>
              <div class="date">{formatDate(c.date)}</div>
            </div>
            <div><Changelog entry={c} /></div>
          </div>
        {:else}
          <p class="muted">{t("server.noChanges")}</p>
        {/each}
      </div>
    {:else}
      {#if !installed}<p class="alert info">{t("server.settingsAfterInstall")}</p>{/if}
      <div class="settings">
        <section class="panel">
          <h2 class="h">{t("server.ram")}</h2>
          <div class="ramline num">
            <span class="ramval">{gb(memoryMb)}</span>
            <span class="ramhint" class:warn={ramHint.warn}>{ramHint.text}</span>
          </div>
          <input
            type="range"
            min={minMb}
            max={maxMb}
            step="512"
            bind:value={memoryMb}
            onchange={() => save()}
            disabled={!installed}
            aria-label={t("server.ram")}
            aria-valuetext={gb(memoryMb)}
          />
          <div class="scale num">
            <span>{gb(minMb)}</span>
            {#if recommendedPos >= 0 && recommendedPos <= 100}
              <span class="rec" style:left="{recommendedPos}%">▲ {t("server.recommended", { ram: gb(details.memoryRecommendedMb) })}</span>
            {/if}
            {#if globalMb !== null && globalMb !== details.memoryRecommendedMb && globalPos >= 0 && globalPos <= 100}
              <span class="rec glob" style:left="{globalPos}%">▲ {t("server.global", { ram: gb(globalMb) })}</span>
            {/if}
            <span>{gb(maxMb)}</span>
          </div>
          <div class="hint">
            {#if followsDefault}{globalMb !== null ? t("server.ramFollowsGlobal") : t("server.ramFollowsPack")}
            {:else}<button class="link" onclick={useGlobal} disabled={!installed}>{globalMb !== null ? t("server.ramUseGlobal") : t("server.ramUsePack")}</button>{/if}
          </div>
          {#if system}<div class="hint">{t("server.ramSystem", { total: gb(system.totalMemoryMb) })}</div>{/if}
        </section>

        <section class="panel">
          <h2 class="h">{t("packs.optional")}</h2>
          {#each details.optional as f (f.path)}
            <div class="row">
              <div>
                <div>{f.name}</div>
                {#if f.description}<div class="hint">{tx(f.description)}</div>{/if}
              </div>
              <button class="switch" role="switch" aria-checked={f.enabled} aria-label={f.name} disabled={!installed || !!app.job} onclick={() => toggle(f)}
              ></button>
            </div>
          {:else}
            <p class="muted">{t("server.noOptional")}</p>
          {/each}
          {#if details.optional.length}<div class="hint">{t("packs.optionalHint")}</div>{/if}
        </section>

        <section class="panel wide adv">
          <button class="advbtn" aria-expanded={advanced} onclick={() => (advanced = !advanced)}>
            {t("server.advanced")} <span class="muted">{advanced ? "▴" : "▾"}</span>
          </button>
          {#if advanced}
            <div class="advgrid">
              <div class="field">
                <span class="label">Java</span>
                <div class="ro">{t("server.javaAuto", { major: details.javaMajor ?? "—" })}</div>
              </div>
              <div class="field">
                <label for="jvm">{t("server.jvmArgs")}</label>
                <input
                  id="jvm"
                  class="input sm mono"
                  bind:value={jvmArgs}
                  onchange={() => save()}
                  disabled={!installed}
                  placeholder={details.jvmArgs.join(" ") || "-XX:+UseG1GC"}
                  spellcheck="false"
                />
              </div>
              <div class="field">
                <span class="label">{t("server.resolution")}</span>
                <div class="res">
                  <input class="input sm num" inputmode="numeric" bind:value={resW} onchange={() => save()} disabled={!installed} placeholder="1280" aria-label={t("server.width")} />
                  ×
                  <input class="input sm num" inputmode="numeric" bind:value={resH} onchange={() => save()} disabled={!installed} placeholder="720" aria-label={t("server.height")} />
                </div>
              </div>
              {#if details.server}
                <div class="row span">
                  <div>
                    <div>{t("server.autoConnect")}</div>
                    <div class="hint">{t("server.autoConnectHint")}</div>
                  </div>
                  <button
                    class="switch"
                    role="switch"
                    aria-checked={autoConnect ?? details.autoConnect}
                    aria-label={t("server.autoConnect")}
                    disabled={!installed}
                    onclick={() => {
                      autoConnect = !(autoConnect ?? details!.autoConnect);
                      void save();
                    }}
                  ></button>
                </div>
              {/if}
              <div class="tools span">
                <button class="btn sm" disabled={!installed} onclick={() => packs.openFolder(id).catch((e) => (error = describe(e)))}>{t("server.openFolder")}</button>
                <button class="btn sm" disabled={!installed || !!app.job || !!app.running} onclick={() => app.repair(id)}>{t("packs.repair")}</button>
                {#if saved}<span class="hint ok">{t("common.saved")}</span>{/if}
              </div>
            </div>
          {/if}
        </section>
        {#if installed}
          <section class="panel wide">
            <div class="row">
              <div class="hint">{t("uninstall.hint")}</div>
              <button class="btn sm danger" disabled={!!app.job || !!app.running} onclick={() => (app.uninstalling = { id, name: details!.name })}>{t("uninstall.menu")}</button>
            </div>
          </section>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .server {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .banner-skeleton {
    height: 320px;
    flex-shrink: 0;
    background: var(--color-bg-surface);
  }
  .content {
    padding: 24px 40px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .alert {
    margin: 0;
  }
  .muted {
    color: var(--color-text-secondary);
  }
  .cols3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .desc {
    margin: 0;
    font-size: var(--font-size-md);
    line-height: 20px;
    color: #c9d0da;
    user-select: text;
  }
  .addr {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  code {
    flex: 1;
    padding: 8px 10px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    font-family: var(--font-family-mono);
    font-size: var(--font-size-sm);
    user-select: text;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .left {
    align-self: flex-start;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .stat {
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-lg);
    padding: 12px 14px;
  }
  .link-stat {
    text-align: left;
    color: inherit;
  }
  .link-stat:hover {
    border-color: var(--color-border-strong);
  }
  .k {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .v {
    font-size: 20px;
    line-height: 26px;
    font-weight: 600;
  }
  .changes {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .ver {
    display: grid;
    grid-template-columns: 160px minmax(0, 1fr);
    gap: 24px;
  }
  .vhead {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .vnum {
    font-size: var(--font-size-lg);
    font-weight: 600;
  }
  .date {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .pill {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    color: #c9d0da;
    font-size: var(--font-size-xs);
    font-weight: 500;
  }
  .pill.new {
    background: #13241a;
    border-color: #1f4230;
    color: var(--color-accent-400);
  }
  .sep {
    height: 1px;
    background: var(--color-border-subtle);
  }
  .settings {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .h {
    margin: 0;
    font-size: var(--font-size-lg);
    font-weight: 600;
  }
  .ramline {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .ramval {
    font-size: 20px;
    line-height: 26px;
    font-weight: 600;
  }
  .ramhint {
    font-size: var(--font-size-sm);
    color: var(--color-accent-400);
  }
  .ramhint.warn {
    color: var(--color-state-warning);
  }
  input[type="range"] {
    width: 100%;
    accent-color: var(--color-accent-500);
  }
  .scale {
    position: relative;
    height: 16px;
    display: flex;
    justify-content: space-between;
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .rec.glob {
    color: var(--color-text-secondary);
    top: 1.2em;
  }
  .rec {
    position: absolute;
    transform: translateX(-50%);
    color: var(--color-accent-400);
    font-weight: 600;
    white-space: nowrap;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: var(--font-size-md);
  }
  .wide {
    grid-column: 1 / -1;
  }
  .adv {
    padding: 0;
    gap: 0;
  }
  .advbtn {
    display: flex;
    justify-content: space-between;
    padding: 14px 20px;
    border: 0;
    background: transparent;
    font-size: var(--font-size-md);
    font-weight: 600;
    text-align: left;
  }
  .advgrid {
    padding: 0 20px 16px;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px;
    font-size: var(--font-size-sm);
  }
  .span {
    grid-column: 1 / -1;
  }
  .ro {
    height: 36px;
    display: flex;
    align-items: center;
    padding: 0 10px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    color: var(--color-text-secondary);
  }
  .mono {
    font-family: var(--font-family-mono);
  }
  .res {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--color-text-secondary);
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .ok {
    color: var(--color-accent-400);
  }
</style>
