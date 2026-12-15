<!-- Window shell: custom title bar + the current view (M5, v2 mockups). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { inTauri } from "./lib/api/client";
  import ContextMenu from "./lib/components/ContextMenu.svelte";
  import CrashDialog from "./lib/components/CrashDialog.svelte";
  import JoinDialog from "./lib/components/JoinDialog.svelte";
  import LocalCreate from "./lib/components/LocalCreate.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import TitleBar from "./lib/components/TitleBar.svelte";
  import UninstallDialog from "./lib/components/UninstallDialog.svelte";
  import UpdateBar from "./lib/components/UpdateBar.svelte";
  import UpdateNotes from "./lib/components/UpdateNotes.svelte";
  import { t } from "./lib/i18n";
  import { app } from "./lib/state/app.svelte";
  import Account from "./lib/views/Account.svelte";
  import Friends from "./lib/views/Friends.svelte";
  import Local from "./lib/views/Local.svelte";
  import Login from "./lib/views/Login.svelte";
  import Register from "./lib/views/Register.svelte";
  import Server from "./lib/views/Server.svelte";
  import Settings from "./lib/views/Settings.svelte";
  import Start from "./lib/views/Start.svelte";
  import Welcome from "./lib/views/Welcome.svelte";

  onMount(() => {
    void app.init();
    // F-19: refresh server status every 30 s while the window is visible.
    let ticks = 0;
    const timer = setInterval(() => {
      app.clock = Date.now(); // announcements expire on time (F-34)
      ticks++;
      if (app.session && document.visibilityState === "visible") {
        // F-34: new announcements and pack versions show up without a restart (every 10 min, not during a job).
        if (ticks % 20 === 0 && !app.job) void app.loadCatalog();
        void app.refreshStatus();
        // F-21: friends online on Start and the sidebar badge (the Friends view polls faster).
        if (app.route.name !== "friends") void app.refreshSocial();
      }
    }, 30_000);
    return () => clearInterval(timer);
  });

  const route = $derived(app.route);
  const signedIn = $derived(!!app.session && !["welcome", "login", "register"].includes(route.name));
  const notice = $derived.by(() => {
    const n = app.notice;
    if (!n) return null;
    const name = n.packId ? app.packName(n.packId) : "";
    return { ...n, text: name ? `${name}: ${n.text}` : n.text };
  });
</script>

<div class="window">
  <TitleBar />
  {#if !app.ready}
    <div class="boot"></div>
  {:else if signedIn}
    <div class="shell">
      <Sidebar />
      <main>
        {#if route.name === "start"}<UpdateBar />{/if}
        {#each app.invites.slice(0, 1) as inv (inv.fromId)}
          {@const why = app.running || app.job ? t("join.closeGame") : inv.local && !inv.matchingLocal ? t("join.localNoMatchShare") : undefined}
          <div class="notice invite" role="status" aria-live="polite">
            <span
              >{t("join.invited", { name: inv.fromName, pack: inv.packName ?? app.pack(inv.packId)?.name ?? inv.packId })}{#if inv.local}&nbsp;<span class="muted"
                  >{t("local.ownTag")}{inv.server ? ` · ${inv.server}` : ""}</span
                >{/if}</span
            >
            <span class="grow"></span>
            <button class="btn sm primary" disabled={!!why} title={why} onclick={() => app.acceptInvite(inv)}>{t("join.button")}</button>
            <button class="btn sm" onclick={() => app.declineInvite(inv)}>{t("join.decline")}</button>
          </div>
        {/each}
        {#if notice}
          <div class="notice alert" class:info={notice.kind === "info"} role="alert">
            <span>{notice.text}</span>
            <span class="grow"></span>
            {#if notice.packId && notice.kind === "error"}
              <button class="btn sm" onclick={() => app.repair(notice.packId!)} disabled={!!app.job || !!app.running}>{t("packs.repair")}</button>
            {/if}
            <button class="btn sm icon" aria-label={t("common.close")} onclick={() => (app.notice = null)}>✕</button>
          </div>
        {/if}
        {#if route.name === "server"}
          {#key route.id}<Server id={route.id} tab={route.tab} />{/key}
        {:else if route.name === "local"}
          {#key route.id}<Local id={route.id} tab={route.tab} />{/key}
        {:else if route.name === "settings"}
          <Settings />
        {:else if route.name === "friends"}
          <Friends />
        {:else if route.name === "account"}
          <Account />
        {:else}
          <Start />
        {/if}
      </main>
    </div>
  {:else if route.name === "login"}
    <Login />
  {:else if route.name === "register"}
    <Register invite={route.invite} />
  {:else}
    <Welcome />
  {/if}
  {#if app.crash && signedIn}<CrashDialog exit={app.crash} />{/if}
  {#if app.joinAsk && signedIn}<JoinDialog ask={app.joinAsk} />{/if}
  {#if app.updateNotes && app.update?.available && signedIn}<UpdateNotes update={app.update} onClose={() => (app.updateNotes = false)} />{/if}
  {#if app.uninstalling && signedIn}<UninstallDialog pack={app.uninstalling} />{/if}
  {#if app.creating && signedIn}<LocalCreate ask={app.creating} />{/if}
  <ContextMenu {signedIn} />
  {#if !inTauri}<p class="preview">{t("m0.browser")}</p>{/if}
</div>

<style>
  .window {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .boot {
    flex: 1;
  }
  .shell {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    position: relative;
  }
  .notice {
    margin: 0;
    border-radius: 0;
    border-width: 0 0 1px;
    padding: 8px 40px;
  }
  .invite {
    display: flex;
    align-items: center;
    gap: 8px;
    background: color-mix(in srgb, var(--color-accent-500) 12%, var(--color-bg-surface));
    border-bottom: 1px solid color-mix(in srgb, var(--color-accent-500) 40%, transparent);
    font-weight: 600;
  }
  .grow {
    flex: 1;
  }
  .preview {
    position: fixed;
    left: 50%;
    bottom: 8px;
    transform: translateX(-50%);
    margin: 0;
    padding: 4px 10px;
    border-radius: var(--radius-sm);
    background: var(--color-bg-overlay);
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
  }
</style>
