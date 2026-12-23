<!-- V-07 launcher settings: language, after launch, downloads, default RAM, Java, about, account. -->
<script lang="ts">
  import Licenses from "../components/Licenses.svelte";
  import { appInfo, type DataDirInfo, type LauncherSettings, launcher, onDataMoveProgress, openUrl, type SystemInfo, updates } from "../api/client";
  import Avatar from "../components/Avatar.svelte";
  import { setLang, t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  const info = appInfo();
  let error = $state("");
  let saved = $state(false);
  // svelte-ignore state_referenced_locally
  let s = $state<LauncherSettings>(
    app.settings ? { ...app.settings } : { language: "system", afterLaunch: "minimize", onClose: "quit", parallelDownloads: 6, downloadLimitKbps: 0, defaultMemoryMb: null, lastPack: null },
  );

  async function save() {
    error = "";
    try {
      await launcher.saveSettings(s);
      app.settings = { ...s };
      setLang(s.language as "pl" | "en" | "system");
      saved = true;
      setTimeout(() => (saved = false), 1500);
    } catch (e) {
      error = describe(e);
    }
  }

  function language(l: string) {
    s.language = l;
    void save();
  }

  let system = $state<SystemInfo | null>(null);
  launcher
    .system()
    .then((x) => (system = x))
    .catch(() => {});

  let checking = $state(false);
  let upToDateNote = $state(false);
  async function checkNow() {
    checking = true;
    try {
      app.update = await updates.check();
      if (!app.update?.available) {
        upToDateNote = true;
        setTimeout(() => (upToDateNote = false), 2500);
      }
    } catch (e) {
      error = describe(e);
    } finally {
      checking = false;
    }
  }

  // F-40: one data folder (Java, game files, instances) that can be moved elsewhere.
  let dataDir = $state<DataDirInfo | null>(null);
  launcher
    .dataDir()
    .then((d) => (dataDir = d))
    .catch(() => {});
  let pending = $state<{ path: string; kind: string } | null>(null);
  let moving = $state<{ doneMb: number; totalMb: number } | null>(null);

  async function choose(path?: string | null) {
    error = "";
    const picked = path ?? (await launcher.pickFolder().catch((e) => ((error = describe(e)), null)));
    if (!picked) return;
    try {
      pending = { path: picked, kind: await launcher.checkFolder(picked) };
    } catch (e) {
      error = describe(e);
    }
  }

  async function move() {
    if (!pending) return;
    error = "";
    moving = { doneMb: 0, totalMb: 0 };
    const stop = await onDataMoveProgress((p) => (moving = p));
    try {
      await launcher.moveData(pending.path); // restarts the launcher on success
    } catch (e) {
      error = describe(e);
      moving = null;
    } finally {
      stop();
    }
  }

  const speedOptions = [0, 1000, 2000, 5000, 10000, 20000, 50000];
  const ramOptions = [2048, 3072, 4096, 6144, 8192, 10240, 12288, 16384];
</script>

<div class="settings scroll">
  <header>
    <h1 class="t-display-lg">{t("nav.settings")}</h1>
    <p>{t("settings.lead")}</p>
  </header>
  {#if error}<p class="alert" role="alert">{error}</p>{/if}

  <div class="cols">
    <div class="col">
      <section class="grp">
        <h2>{t("settings.general")}</h2>
        <div class="row">
          <div>{t("settings.language")}</div>
          <div class="seg" role="group" aria-label={t("settings.language")}>
            <button aria-pressed={s.language === "pl"} onclick={() => language("pl")}>Polski</button>
            <button aria-pressed={s.language === "en"} onclick={() => language("en")}>English</button>
            <button aria-pressed={s.language === "system"} onclick={() => language("system")}>{t("settings.system")}</button>
          </div>
        </div>
        <div class="row">
          <div>
            <label for="after">{t("settings.afterLaunch")}</label>
            <div class="sub">{t("settings.afterLaunchHint")}</div>
          </div>
          <select id="after" class="input sm sel" bind:value={s.afterLaunch} onchange={save}>
            <option value="minimize">{t("settings.afterMinimize")}</option>
            {#if system?.tray || s.afterLaunch === "hide"}<option value="hide">{t("settings.afterTray")}</option>{/if}
            <option value="keep">{t("settings.afterKeep")}</option>
            <option value="close">{t("settings.afterClose")}</option>
          </select>
        </div>
        {#if system?.tray || s.onClose === "tray"}
          <div class="row">
            <div>
              <label for="close">{t("settings.onClose")}</label>
              <div class="sub">{t("settings.onCloseHint")}</div>
            </div>
            <select id="close" class="input sm sel" bind:value={s.onClose} onchange={save}>
              <option value="quit">{t("settings.closeQuit")}</option>
              <option value="tray">{t("settings.closeTray")}</option>
            </select>
          </div>
        {/if}
      </section>

      <section class="grp">
        <h2>{t("settings.downloads")}</h2>
        <div class="row">
          <div>
            <label for="par">{t("settings.parallel")}</label>
            <div class="sub">{t("settings.parallelHint")}</div>
          </div>
          <select id="par" class="input sm sel num" bind:value={s.parallelDownloads} onchange={save}>
            {#each [1, 2, 4, 6, 8, 12, 16] as n (n)}<option value={n}>{n}</option>{/each}
          </select>
        </div>
        <div class="row">
          <div>
            <label for="speed">{t("settings.speed")}</label>
            <div class="sub">{t("settings.speedHint")}</div>
          </div>
          <select id="speed" class="input sm sel num" bind:value={s.downloadLimitKbps} onchange={save}>
            {#if !speedOptions.includes(s.downloadLimitKbps)}<option value={s.downloadLimitKbps}>{s.downloadLimitKbps / 1000} MB/s</option>{/if}
            {#each speedOptions as k (k)}<option value={k}>{k === 0 ? t("settings.unlimited") : `${k / 1000} MB/s`}</option>{/each}
          </select>
        </div>
      </section>
    </div>

    <div class="col">
      <section class="grp">
        <h2>{t("settings.game")}</h2>
        <div class="row">
          <div>
            <label for="ram">{t("settings.defaultRam")}</label>
            <div class="sub">{t("settings.defaultRamHint")}</div>
          </div>
          <select id="ram" class="input sm sel num" bind:value={s.defaultMemoryMb} onchange={save}>
            <option value={null}>{t("settings.ramPerPack")}</option>
            {#if s.defaultMemoryMb !== null && !ramOptions.includes(s.defaultMemoryMb)}<option value={s.defaultMemoryMb}>{s.defaultMemoryMb / 1024} GB</option>{/if}
            {#each ramOptions as mb (mb)}<option value={mb}>{mb / 1024} GB</option>{/each}
          </select>
        </div>
        <div class="row">
          <div>
            <div>Java</div>
            <div class="sub">{t("settings.javaHint")}</div>
          </div>
          <div class="ro">{t("settings.javaAuto")}</div>
        </div>
        <div class="row">
          <div class="data">
            <div>{t("settings.dataDir")}</div>
            <div class="sub">{t("settings.dataDirHint")}</div>
            <div class="sub mono">{dataDir?.current ?? "—"}</div>
          </div>
          <div class="btns">
            {#if dataDir?.moved}
              <button class="btn sm" disabled={!!app.job || !!moving} onclick={() => choose(dataDir!.defaultDir)}>{t("settings.dataDirDefault")}</button>
            {/if}
            <button class="btn sm" disabled={!!app.job || !!moving} onclick={() => choose()}>{t("settings.dataDirChange")}</button>
          </div>
        </div>
        {#if pending}
          <div class="row confirm" role="group" aria-label={t("settings.dataDir")}>
            <div class="data">
              <div>{pending.kind === "blopData" ? t("settings.dataDirAdopt") : t("settings.dataDirMove")}</div>
              <div class="sub mono">{pending.path}</div>
              {#if moving}
                <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax={moving.totalMb} aria-valuenow={moving.doneMb}>
                  <span style:width={`${moving.totalMb ? Math.min(100, (moving.doneMb / moving.totalMb) * 100) : 5}%`}></span>
                </div>
                <div class="sub num">{moving.totalMb ? `${moving.doneMb} / ${moving.totalMb} MB` : t("common.wait")}</div>
              {:else}
                <div class="sub">{t("settings.dataDirRestart")}</div>
              {/if}
            </div>
            <div class="btns">
              <button class="btn sm" disabled={!!moving} onclick={() => (pending = null)}>{t("common.cancel")}</button>
              <button class="btn sm primary" disabled={!!moving || !!app.job} onclick={move}>
                {pending.kind === "blopData" ? t("settings.dataDirAdoptGo") : t("settings.dataDirMoveGo")}
              </button>
            </div>
          </div>
        {/if}
      </section>

      <section class="grp">
        <h2>{t("settings.account")}</h2>
        <div class="row">
          <div class="who">
            <Avatar size={36} />
            <div>
              <div class="name">{app.session?.playerName}</div>
              <div class="sub">{t("settings.blopAccount")}{app.session?.offline ? ` · ${t("settings.offline")}` : ""}</div>
            </div>
          </div>
          <button class="btn sm danger" onclick={() => app.logout()}>{t("account.logout")}</button>
        </div>
      </section>

      <section class="grp">
        <h2>{t("settings.about")}</h2>
        {#await info then i}
          {#if i}
            <div class="row">
              <div>
                <div>Blop Launcher {i.version}</div>
                {#if app.update?.available}
                  <div class="sub accent">
                    {app.update.ready
                      ? t("update.readyShort", { version: app.update.available })
                      : app.update.downloading
                        ? t("update.downloadingShort", { version: app.update.available })
                        : t("update.availableShort", { version: app.update.available })}
                    · <button class="link" onclick={() => (app.updateNotes = true)}>{t("update.whatsNew")}</button>
                  </div>
                {:else if app.update && app.update.kind !== "dev"}
                  <div class="sub">{t("update.upToDate")}</div>
                {:else}
                  <div class="sub">core {i.coreVersion} · {i.os}{app.update?.kind === "dev" ? ` · ${t("update.dev")}` : ""}</div>
                {/if}
              </div>
              {#if app.update?.ready}
                <button class="btn sm" disabled={!!app.job} onclick={() => updates.restart().catch((e) => (error = describe(e)))}>{t("update.restart")}</button>
              {:else if app.update?.downloading}
                <button class="btn sm" disabled>{t("common.wait")}</button>
              {:else if app.update?.available}
                <button class="btn sm" onclick={() => openUrl(`${app.update!.releasesUrl}/tag/v${app.update!.available}`)}>{t("update.download")}</button>
              {:else if app.update && app.update.kind !== "dev"}
                <button class="btn sm" disabled={checking} onclick={checkNow}>{checking ? t("common.wait") : t("update.check")}</button>
              {/if}
            </div>
            <div class="row">
              <div class="data">
                <div>{t("m0.dataDir")}</div>
                <div class="sub mono">{i.dataDir ?? "—"}</div>
              </div>
            </div>
          {/if}
        {/await}
        <Licenses />
      </section>
    </div>
  </div>
  {#if saved}<p class="saved" role="status">{t("common.saved")}</p>{/if}
  {#if upToDateNote}<p class="saved" role="status">{t("update.checkedUpToDate")}</p>{/if}
</div>

<style>
  .settings {
    flex: 1;
    padding: 28px 40px;
    display: flex;
    flex-direction: column;
    gap: 20px;
    position: relative;
  }
  header h1 {
    margin: 0;
  }
  header p {
    margin: 4px 0 0;
    color: var(--color-text-secondary);
  }
  .alert {
    margin: 0;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .grp {
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-lg);
  }
  .grp h2 {
    margin: 0;
    padding: 16px 20px 4px;
    font-size: var(--font-size-lg);
    font-weight: 600;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 20px;
    border-top: 1px solid var(--color-border-subtle);
    font-size: var(--font-size-md);
  }
  h2 + .row {
    border-top: 0;
  }
  .sub {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
    margin-top: 2px;
  }
  .accent {
    color: var(--color-accent-400);
  }
  .sel {
    width: auto;
    min-width: 160px;
  }
  .ro {
    min-width: 160px;
    height: 36px;
    display: flex;
    align-items: center;
    padding: 0 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    color: var(--color-text-secondary);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .name {
    font-weight: 600;
  }
  .data {
    min-width: 0;
  }
  .btns {
    display: flex;
    gap: 8px;
    flex-shrink: 0;
  }
  .confirm {
    background: var(--color-bg-elevated);
  }
  .bar {
    margin-top: 8px;
    height: 6px;
    border-radius: 3px;
    background: var(--color-bg-surface);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--color-accent-500);
    transition: width 0.2s;
  }
  .mono {
    font-family: var(--font-family-mono);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .saved {
    position: fixed;
    right: 24px;
    bottom: 24px;
    margin: 0;
    padding: 8px 14px;
    border-radius: var(--radius-md);
    background: #13241a;
    border: 1px solid #1f4230;
    color: var(--color-accent-400);
    font-size: var(--font-size-sm);
  }
</style>
