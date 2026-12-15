<!-- V-12 local pack (ADR-0015, mockups LocalOverview / LocalMods): banner + tabs Przegląd / Zawartość / Ustawienia.
     Every change happens right away; Play only checks files. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { type ItemView, type LocalDetails, local, type SystemInfo, type UpdateView, launcher } from "../api/client";
  import { loaderName } from "../api/loader";
  import LocalBanner from "../components/LocalBanner.svelte";
  import LocalDialogs from "../components/LocalDialogs.svelte";
  import ModBrowser from "../components/ModBrowser.svelte";
  import ModDialog from "../components/ModDialog.svelte";
  import PlayTime from "../components/PlayTime.svelte";
  import ShareDialog from "../components/ShareDialog.svelte";
  import ShareUpdate from "../components/ShareUpdate.svelte";
  import { formatBytes, t, type Key } from "../i18n";
  import { app, describeLocal, type LocalAction, type LocalTab } from "../state/app.svelte";

  let { id, tab }: { id: string; tab: LocalTab } = $props();

  type Kind = "mod" | "resourcepack" | "shader";
  let details = $state<LocalDetails | null>(null);
  let updates = $state<UpdateView[]>([]);
  let error = $state("");
  let info = $state("");
  let menu = $state(false);
  let dialog = $state<"appearance" | "duplicate" | "delete" | null>(null);
  let sharing = $state<"share" | "propose" | null>(null);
  let browseKind = $state<Kind>("mod");
  /** Project whose card is open. */
  let card = $state<{ id: string; title: string; author?: string } | null>(null);
  let filter = $state<"all" | Kind>("all");
  let busyPath = $state<string | null>(null);
  let system = $state<SystemInfo | null>(null);

  // Server and settings (edited copies).
  let address = $state("");
  let autoConnect = $state(true);
  let memoryMb = $state(4096);
  let jvmArgs = $state("");
  let resW = $state("");
  let resH = $state("");
  let saved = $state(false);

  async function load() {
    try {
      const d = await local.get(id);
      details = d;
      address = d.serverHost ? (d.serverPort ? `${d.serverHost}:${d.serverPort}` : d.serverHost) : "";
      autoConnect = d.autoConnect;
      memoryMb = d.settings.memoryMb ?? app.settings?.defaultMemoryMb ?? 4096;
      jvmArgs = (d.settings.jvmArgs ?? []).join(" ");
      resW = d.settings.resolution ? String(d.settings.resolution[0]) : "";
      resH = d.settings.resolution ? String(d.settings.resolution[1]) : "";
    } catch (e) {
      error = describeLocal(e);
    }
  }

  async function loadUpdates() {
    if (!details || !details.items.some((i) => i.projectId)) {
      updates = [];
      return;
    }
    try {
      updates = await local.updates(id);
    } catch {
      updates = []; // offline: no update hints
    }
  }

  $effect(() => {
    void app.localTick;
    void load().then(loadUpdates);
  });
  launcher
    .system()
    .then((s) => (system = s))
    .catch(() => {});

  const vanilla = $derived(!details?.pack.loader);
  const items = $derived(details?.items ?? []);
  const count = (k: Kind) => items.filter((i) => i.kind === k).length;
  const shown = $derived(
    items
      .filter((i) => filter === "all" || i.kind === filter)
      .sort((a, b) => Number(a.dependency) - Number(b.dependency) || a.name.localeCompare(b.name)),
  );
  const nextVersion = (path: string) => updates.find((u) => u.path === path)?.to ?? null;
  const busy = $derived(!!app.job || app.running === `local:${id}`);

  function setTab(next: LocalTab) {
    app.route = { name: "local", id, tab: next };
  }

  function changed(msg: string) {
    info = msg;
    error = "";
    void load().then(loadUpdates);
  }

  async function toggle(i: ItemView) {
    busyPath = i.path;
    try {
      await local.toggle(id, i.path, !i.enabled);
      i.enabled = !i.enabled;
    } catch (e) {
      error = describeLocal(e);
    } finally {
      busyPath = null;
    }
  }

  async function removeItem(i: ItemView) {
    busyPath = i.path;
    try {
      const orphans = await local.removeItem(id, i.path);
      let msg = t("local.removed", { name: i.name });
      // Dependencies nothing needs any more: ask once, remove together.
      if (orphans.length && confirm(t("local.removeOrphans", { names: orphans.map((o) => o.name).join(", ") }))) {
        for (const o of orphans) await local.removeItem(id, o.path);
        msg = t("local.removedWith", { name: i.name, deps: orphans.map((o) => o.name).join(", ") });
      }
      changed(msg);
    } catch (e) {
      error = describeLocal(e);
    } finally {
      busyPath = null;
    }
  }

  async function applyUpdates(only: string[] = []) {
    if (app.job) return;
    app.job = { packId: `local:${id}`, progress: null };
    try {
      const r = await local.applyUpdates(id, only);
      let msg = t("local.updated", { n: r.added.length });
      if (r.missing.length) msg += " " + t("local.missing", { ids: r.missing.join(", ") });
      changed(msg);
    } catch (e) {
      error = describeLocal(e);
    } finally {
      app.job = null;
    }
  }

  function openCard(i: ItemView) {
    if (!i.projectId) return;
    card = { id: i.projectId, title: i.name };
  }

  function openBrowser() {
    browseKind = filter === "all" ? (vanilla ? "resourcepack" : "mod") : filter;
    setTab("add");
  }

  async function saveServer() {
    try {
      await local.setServer(id, address.trim() || null, autoConnect);
      flashSaved();
    } catch (e) {
      error = describeLocal(e);
    }
  }

  async function saveSettings() {
    const w = Number(resW);
    const h = Number(resH);
    try {
      await local.setSettings(id, {
        memoryMb,
        jvmArgs: jvmArgs.trim() ? jvmArgs.trim().split(/\s+/) : null,
        resolution: w >= 320 && h >= 240 ? [w, h] : null,
        autoConnect: null,
      });
      flashSaved();
    } catch (e) {
      error = describeLocal(e);
    }
  }

  function flashSaved() {
    saved = true;
    setTimeout(() => (saved = false), 1500);
  }

  function menuAction(a: LocalAction) {
    menu = false;
    if (a === "share" || a === "propose") sharing = a;
    else if (a === "folder") void local.openFolder(id).catch((e) => (error = describeLocal(e)));
    else if (a === "repair") void app.repair(`local:${id}`);
    else dialog = a;
  }

  $effect(() => {
    if (app.localAction?.id !== id || !details) return;
    const { action } = app.localAction;
    app.localAction = null;
    untrack(() => menuAction(action));
  });

  const totalMb = $derived(system?.totalMemoryMb ?? 16384);
  const maxMb = $derived(Math.max(2048, Math.min(32768, Math.floor((totalMb - 2048) / 512) * 512)));
  const gb = (mb: number) => `${(mb / 1024).toLocaleString(undefined, { maximumFractionDigits: 1 })} GB`;
  const kindKey: Record<string, Key> = { mod: "local.kindMod", resourcepack: "local.kindResourcepack", shader: "local.kindShader" };
  const me = $derived(app.session?.playerName ?? "");
  const pendingShare = $derived(app.shareFor(id));
</script>

<div class="local scroll" data-ctx="local:{id}">
  {#if details}
    <LocalBanner {details} {tab} onTab={setTab} updates={updates.length} bind:menu />
  {:else}
    <div class="banner-skeleton"></div>
  {/if}

  {#if menu && details}
    <div class="menu" role="menu" aria-label={t("local.menu")}>
      {#if app.social}
        <button role="menuitem" onclick={() => menuAction("share")}>{t("share.menu")}</button>
        <button role="menuitem" disabled={vanilla} onclick={() => menuAction("propose")}>{t("share.menuPropose")}</button>
        <div class="msep"></div>
      {/if}
      <button role="menuitem" onclick={() => menuAction("duplicate")}>{t("local.menuDuplicate")}</button>
      <button role="menuitem" onclick={() => menuAction("appearance")}>{t("local.menuAppearance")}</button>
      <button role="menuitem" onclick={() => menuAction("folder")}>{t("server.openFolder")}</button>
      <button role="menuitem" disabled={busy} onclick={() => menuAction("repair")}>{t("packs.repair")}</button>
      <div class="msep"></div>
      <button role="menuitem" class="danger" disabled={busy} onclick={() => menuAction("delete")}>{t("local.menuDelete")}</button>
    </div>
  {/if}

  <div class="content">
    {#if error}<p class="alert" role="alert">{error}</p>{/if}
    {#if info}<p class="alert info" class:note={tab === "add"} role="status">{info} <button class="btn sm icon" aria-label={t("common.close")} onclick={() => (info = "")}>✕</button></p>{/if}
    {#if !details}
      {#if !error}<p class="muted">{t("common.loading")}</p>{/if}
    {:else if tab === "overview"}
      {#if pendingShare}
        <ShareUpdate share={pendingShare} onDone={(msg) => (msg ? changed(msg) : null)} />
      {/if}
      <div class="grid3">
        <section class="panel">
          <h2 class="overline">{t("local.contents")}</h2>
          <div class="stats num">
            <div class="stat"><div class="sl">{t("local.kindMods")}</div><div class="sv">{count("mod")}</div></div>
            <div class="stat"><div class="sl">{t("local.disabled")}</div><div class="sv">{items.filter((i) => !i.enabled).length}</div></div>
            <div class="stat"><div class="sl">{t("local.rpAndShaders")}</div><div class="sv">{count("resourcepack") + count("shader")}</div></div>
            <div class="stat"><div class="sl">{t("local.size")}</div><div class="sv">{formatBytes(items.reduce((s, i) => s + (i.size ?? 0), 0))}</div></div>
          </div>
          <p class="hint">
            {t("local.fixedNote", { loader: details.pack.loader ? loaderName(details.pack.loader) : "Vanilla", version: details.pack.minecraft })}
          </p>
        </section>

        <section class="panel">
          <h2 class="overline">{t("local.updatesTitle", { n: updates.length })}</h2>
          {#if updates.length}
            <ul class="ups num">
              {#each updates.slice(0, 5) as u (u.path)}
                <li><span>{u.name}</span><span class="muted">{u.from ?? "?"} → <b>{u.to}</b></span></li>
              {/each}
            </ul>
            <button class="btn sm warnbtn" onclick={() => setTab("mods")}>{t("local.reviewUpdates")}</button>
          {:else}
            <p class="muted">{t("local.noUpdates")}</p>
          {/if}
          <p class="hint">{t("local.updatesHint")}</p>
        </section>

        <section class="panel">
          <h2 class="overline">{t("local.multiplayer")}</h2>
          <div class="field">
            <label for="srv">{t("local.serverAddress")}</label>
            <input id="srv" class="input mono" bind:value={address} onchange={saveServer} placeholder="mc.example.com" spellcheck="false" />
          </div>
          {#if address.trim()}
            <label class="ck"><input type="checkbox" bind:checked={autoConnect} onchange={saveServer} /> {t("server.autoConnect")}</label>
          {/if}
          <div class="seen">
            <div class="hint">{t("local.friendsSee")}</div>
            <div><b>{me}</b> · {details.pack.name} <span class="own">{t("local.ownTag")}</span>{#if address.trim()}&nbsp;· {address.trim()}{/if}</div>
          </div>
          <p class="hint">{t("local.joinHint")}</p>
          {#if saved}<span class="hint ok">{t("common.saved")}</span>{/if}
        </section>
      </div>
      <PlayTime time={details.playTime} />
    {:else if tab === "mods"}
      <div class="bar-top">
        <div class="pills" role="tablist" aria-label={t("local.kind")}>
          <button class="pill" role="tab" aria-selected={filter === "all"} onclick={() => (filter = "all")}>{t("local.all")} · {items.length}</button>
          <button class="pill" role="tab" aria-selected={filter === "mod"} onclick={() => (filter = "mod")}>{t("local.kindMods")} · {count("mod")}</button>
          <button class="pill" role="tab" aria-selected={filter === "resourcepack"} onclick={() => (filter = "resourcepack")}>{t("local.kindRp")} · {count("resourcepack")}</button>
          <button class="pill" role="tab" aria-selected={filter === "shader"} onclick={() => (filter = "shader")}>{t("local.kindShaders")} · {count("shader")}</button>
        </div>
        <span class="grow"></span>
        <button class="btn primary" onclick={openBrowser}>{t("local.tabAdd")}</button>
      </div>

      {#if updates.length}
        <div class="upbar">
          <span><b>{t("local.updatesTitle", { n: updates.length })}</b> <span class="muted">· {updates.map((u) => u.name).join(", ")}</span></span>
          <span class="grow"></span>
          <button class="btn sm warnbtn" disabled={!!app.job || !!app.running} onclick={() => applyUpdates()}>{t("local.updateAll")}</button>
        </div>
      {/if}

      {#if vanilla && (filter === "mod" || filter === "shader")}
        <p class="alert info">{filter === "mod" ? t("local.vanillaNoMods") : t("local.vanillaNoShaders")}</p>
      {:else if filter === "shader" && details.shaderMod}
        <p class="hint">{t("local.shaderNeeds", { mod: details.shaderMod === "oculus" ? "Oculus" : "Iris" })}</p>
      {/if}

      <ul class="items" aria-label={t("local.installed")}>
        {#each shown as i (i.path)}
          {@const next = nextVersion(i.path)}
          <li class:off={!i.enabled}>
            {#if i.iconUrl}<img class="ic" src={i.iconUrl} alt="" loading="lazy" />{:else}<span class="ic letter">{i.name[0]}</span>{/if}
            <div class="itext">
              <div>
                {#if i.projectId}<button class="link name" title={t("local.details", { name: i.name })} onclick={() => openCard(i)}>{i.name}</button>
                {:else}<span class="name">{i.name}</span>{/if}
                <span class="muted">· {t(kindKey[i.kind] ?? "local.kindMod")}{#if i.dependency}&nbsp;· {t("local.dependency")}{/if}</span>
              </div>
              <div class="ver num">
                {i.version ?? t("local.fromFile")}{#if i.pinned}&nbsp;<span class="muted">· {t("local.pinned")}</span>{/if}
                {#if next}<button class="link upd" disabled={!!app.job} onclick={() => applyUpdates([i.path])}>→ {next}</button>{/if}
              </div>
            </div>
            {#if !i.enabled}<span class="muted state">{t("local.off")}</span>{/if}
            <button class="switch" role="switch" aria-checked={i.enabled} aria-label={t("local.enabled", { name: i.name })} disabled={busyPath === i.path || busy} onclick={() => toggle(i)}></button>
            <button class="btn sm icon" aria-label={t("local.remove", { name: i.name })} title={t("local.remove", { name: i.name })} disabled={busyPath === i.path || busy} onclick={() => removeItem(i)}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
                ><path d="M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6" /></svg
              >
            </button>
          </li>
        {:else}
          {#if !(vanilla && (filter === "mod" || filter === "shader"))}<li class="empty muted">{t("local.empty")}</li>{/if}
        {/each}
      </ul>
    {:else if tab === "add"}
      <ModBrowser {details} bind:kind={browseKind} onOpen={(h) => (card = { id: h.projectId, title: h.title, author: h.author })} />
    {:else}
      <div class="settings">
        <section class="panel">
          <h2 class="overline">{t("server.ram")}</h2>
          <div class="ramline num"><span class="ramval">{gb(memoryMb)}</span></div>
          <input type="range" min="1024" max={maxMb} step="512" bind:value={memoryMb} onchange={saveSettings} aria-label={t("server.ram")} aria-valuetext={gb(memoryMb)} />
          {#if system}<div class="hint">{t("server.ramSystem", { total: gb(system.totalMemoryMb) })}</div>{/if}
        </section>
        <section class="panel">
          <h2 class="overline">{t("server.advanced")}</h2>
          <div class="field">
            <label for="jvm">{t("server.jvmArgs")}</label>
            <input id="jvm" class="input sm mono" bind:value={jvmArgs} onchange={saveSettings} placeholder="-XX:+UseG1GC" spellcheck="false" />
          </div>
          <div class="field">
            <span class="label">{t("server.resolution")}</span>
            <div class="res">
              <input class="input sm num" inputmode="numeric" bind:value={resW} onchange={saveSettings} placeholder="1280" aria-label={t("server.width")} />
              ×
              <input class="input sm num" inputmode="numeric" bind:value={resH} onchange={saveSettings} placeholder="720" aria-label={t("server.height")} />
            </div>
          </div>
          <div class="tools">
            <button class="btn sm" onclick={() => local.openFolder(id).catch((e) => (error = describeLocal(e)))}>{t("server.openFolder")}</button>
            <button class="btn sm" disabled={busy || !!app.running} onclick={() => app.repair(`local:${id}`)}>{t("packs.repair")}</button>
            {#if saved}<span class="hint ok">{t("common.saved")}</span>{/if}
          </div>
        </section>
      </div>
    {/if}
  </div>

</div>

{#if card && details}
  <ModDialog {details} project={card} onChanged={changed} onClose={() => (card = null)} />
{/if}

{#if sharing && details}
  <ShareDialog mode={sharing} {details} onClose={() => (sharing = null)} />
{/if}

{#if dialog && details}
  <LocalDialogs
    which={dialog}
    {details}
    onClose={(ok) => {
      dialog = null;
      if (ok) void load();
    }}
  />
{/if}

<style>
  .local {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .banner-skeleton {
    height: 240px;
    flex-shrink: 0;
    background: var(--color-bg-surface);
  }
  .content {
    padding: 24px 40px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  /* In the browser: seen also when the list is scrolled down, without covering the filters. */
  .note {
    position: fixed;
    right: 40px;
    bottom: 24px;
    max-width: 560px;
    z-index: 4;
    box-shadow: var(--shadow-modal);
  }
  .menu {
    position: absolute;
    right: 40px;
    top: 124px;
    width: 248px;
    padding: 6px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-strong);
    box-shadow: 0 12px 32px #00000099;
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 6;
  }
  .menu button {
    height: 40px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    text-align: left;
    color: var(--color-text-primary);
  }
  .menu button:hover:not(:disabled) {
    background: var(--color-bg-elevated);
  }
  .menu .danger {
    color: #ff8a80;
  }
  .msep {
    height: 1px;
    background: var(--color-border-default);
    margin: 4px 6px;
  }
  .grid3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .stats {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .stat {
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-lg);
    padding: 10px 14px;
  }
  .sl {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .sv {
    font-size: 20px;
    line-height: 26px;
    font-weight: 600;
  }
  .ups {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ups li {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .warnbtn {
    align-self: flex-start;
    border-color: color-mix(in srgb, var(--color-state-warning) 50%, transparent);
    color: var(--color-state-warning);
  }
  .seen {
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    font-size: var(--font-size-sm);
    overflow-wrap: anywhere;
  }
  .own {
    color: var(--color-accent-300);
  }
  .ck {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--font-size-sm);
  }
  .ck input {
    accent-color: var(--color-accent-500);
  }
  .mono {
    font-family: var(--font-family-mono);
  }
  .bar-top {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .pill {
    height: 32px;
    padding: 0 14px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--color-border-strong);
    background: transparent;
    color: var(--color-text-secondary);
    font-weight: 600;
    font-size: var(--font-size-sm);
  }
  .pill[aria-selected="true"] {
    background: var(--color-bg-elevated);
    border-color: var(--color-accent-500);
    color: var(--color-text-primary);
  }
  .grow {
    flex: 1;
  }
  .upbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--color-state-warning) 8%, var(--color-bg-surface));
    border: 1px solid color-mix(in srgb, var(--color-state-warning) 35%, transparent);
    font-size: var(--font-size-sm);
  }
  .items {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .items li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
  }
  .items li.off {
    opacity: 0.6;
  }
  .items li.empty {
    justify-content: center;
    padding: 24px;
  }
  .ic {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    flex-shrink: 0;
    object-fit: cover;
    background: var(--color-bg-elevated);
  }
  .letter {
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: var(--color-text-secondary);
  }
  .itext {
    flex: 1;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    color: var(--color-text-primary);
  }
  .ver {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .upd {
    color: var(--color-state-warning);
    font-weight: 600;
  }
  .state {
    font-size: var(--font-size-sm);
  }
  .settings {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .ramval {
    font-size: 20px;
    font-weight: 600;
  }
  .res {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .res input {
    width: 96px;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .label {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .muted {
    color: var(--color-text-muted);
  }
  .ok {
    color: var(--color-accent-300);
  }
</style>
