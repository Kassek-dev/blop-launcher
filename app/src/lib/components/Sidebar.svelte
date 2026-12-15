<!-- 72 px navigation (mockup Sidebar): Start, one icon per server, settings and avatar at the bottom. -->
<script lang="ts">
  import { t } from "../i18n";
  import { app } from "../state/app.svelte";
  import Avatar from "./Avatar.svelte";
  import LocalIcon from "./LocalIcon.svelte";
  import PackIcon from "./PackIcon.svelte";

  const active = $derived(
    app.creating ? "new" : app.route.name === "server" ? app.route.id : app.route.name === "local" ? `local:${app.route.id}` : app.route.name,
  );
</script>

<nav class="sidebar" aria-label={t("nav.label")}>
  <button class="item" class:active={active === "start"} aria-current={active === "start" ? "page" : undefined} title={t("nav.start")} onclick={() => (app.route = { name: "start" })}>
    <span class="tile start">
      <svg width="22" height="22" viewBox="0 0 11 11" class="pixel" aria-hidden="true"
        ><path fill="currentColor" d="M0 0h5v5H0zM6 0h5v5H6zM0 6h5v5H0zM6 6h5v5H6z" /></svg
      >
    </span>
  </button>
  <div class="sep"></div>
  <div class="packs scroll">
    {#each app.catalog?.packs ?? [] as p (p.id)}
      <button
        class="item"
        data-ctx="server:{p.id}"
        class:active={active === p.id}
        aria-current={active === p.id ? "page" : undefined}
        title={p.name}
        aria-label={p.name}
        onclick={() => (app.route = { name: "server", id: p.id, tab: "overview" })}
      >
        <PackIcon id={p.iconItem ?? p.id} src={app.assets[p.id]?.icon} />
        {#if p.installedVersion && p.installedVersion !== p.version}<span class="badge" title={t("server.updateAvailable")}></span>{/if}
        {#if app.running === p.id || app.job?.packId === p.id}<span class="busy"></span>{/if}
      </button>
    {/each}
    <!-- V-12: the player's own packs below the server packs, then "New pack". -->
    <div class="sep" role="separator"></div>
    {#each app.locals as p (p.id)}
      {@const key = `local:${p.id}`}
      <button
        class="item"
        data-ctx={key}
        class:active={active === key}
        aria-current={active === key ? "page" : undefined}
        title={t("local.sidebarTitle", { name: p.name })}
        aria-label={t("local.sidebarTitle", { name: p.name })}
        onclick={() => (app.route = { name: "local", id: p.id, tab: "overview" })}
      >
        <LocalIcon pack={p} />
        <span class="own" aria-hidden="true"
          ><svg width="8" height="8" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"
            ><circle cx="12" cy="8" r="4" /><path d="M4 22c0-4 4-7 8-7s8 3 8 7" /></svg
          ></span
        >
        {#if app.running === key || app.job?.packId === key}<span class="busy"></span>{/if}
      </button>
    {/each}
    <button class="item" class:active={active === "new"} title={t("local.new")} aria-label={t("local.new")} onclick={() => (app.creating = { mode: "zero" })}>
      <span class="tile new">
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"
          ><path d="M12 5v14M5 12h14" /></svg
        >
      </span>
    </button>
  </div>
  <div class="bottom">
    {#if app.social}
      <button
        class="item"
        class:active={active === "friends"}
        aria-current={active === "friends" ? "page" : undefined}
        title={t("friends.title")}
        aria-label={t("friends.title")}
        onclick={() => (app.route = { name: "friends" })}
      >
        <span class="tile plain">
          <svg width="20" height="20" viewBox="0 0 10 10" class="pixel" aria-hidden="true"
            ><path fill="currentColor" d="M2 1h2v2H2zM1 4h4v1H1zM0 5h6v3H0zM6 1h2v2H6zM6 4h3v1H6zM7 5h3v3H7z" /></svg
          >
        </span>
        {#if app.social.incoming.length + app.shares.length}<span class="badge count">{app.social.incoming.length + app.shares.length}</span>
        {:else if app.friendsOnline.length}<span class="online">{app.friendsOnline.length}</span>{/if}
      </button>
    {/if}
    <button class="item" class:active={active === "settings"} title={t("nav.settings")} aria-label={t("nav.settings")} onclick={() => (app.route = { name: "settings" })}>
      <span class="tile plain">
        <svg width="20" height="20" viewBox="0 0 10 10" class="pixel" aria-hidden="true"
          ><path
            fill="currentColor"
            d="M4 0h2v2H4zM4 8h2v2H4zM0 4h2v2H0zM8 4h2v2H8zM1 1h2v2H1zM7 1h2v2H7zM1 7h2v2H1zM7 7h2v2H7zM3 2h4v1H3zM3 7h4v1H3zM2 3h1v4H2zM7 3h1v4H7z"
          /></svg
        >
      </span>
    </button>
    <button
      class="avatar"
      class:active={active === "account"}
      title={app.session?.playerName}
      aria-label={t("nav.account")}
      onclick={() => (app.route = { name: "account" })}
    >
      <Avatar size={36} />
    </button>
  </div>
</nav>

<style>
  .sidebar {
    width: var(--layout-sidebar-width, 72px);
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 12px 0;
    background: var(--color-bg-sidebar);
    border-right: 1px solid var(--color-border-subtle);
  }
  .packs {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    width: 100%;
    overflow-x: hidden;
  }
  .item {
    position: relative;
    width: 72px;
    display: flex;
    justify-content: center;
    background: none;
    border: 0;
    padding: 0;
    flex-shrink: 0;
  }
  .item::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 4px;
    height: 0;
    border-radius: 0 4px 4px 0;
    background: var(--color-accent-500);
    transform: translateY(-50%);
    transition: height var(--motion-duration-fast) var(--motion-easing-standard);
  }
  .item:hover::before {
    height: 16px;
  }
  .item.active::before {
    height: 32px;
  }
  .item :global(.icon),
  .tile {
    transition: border-radius var(--motion-duration-fast), filter var(--motion-duration-fast);
  }
  .item:not(.active) :global(.icon) {
    filter: saturate(0.75) brightness(0.9);
  }
  .item:hover :global(.icon) {
    filter: none;
  }
  .tile {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-lg);
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--color-bg-elevated);
    color: var(--color-text-secondary);
  }
  .item.active .tile,
  .item:hover .tile {
    color: var(--color-text-primary);
  }
  .item.active .tile.start {
    background: var(--color-accent-500);
    color: var(--color-text-on-accent);
  }
  .tile.plain {
    background: transparent;
  }
  .badge {
    position: absolute;
    top: -2px;
    right: 10px;
    width: 10px;
    height: 10px;
    border-radius: var(--radius-pill);
    background: var(--color-accent-500);
    border: 2px solid var(--color-bg-sidebar);
  }
  .badge.count,
  .online {
    width: auto;
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    top: -4px;
    right: 8px;
    font-size: 11px;
    line-height: 14px;
    font-weight: 700;
    text-align: center;
    color: var(--color-text-on-accent);
  }
  .badge.count {
    background: var(--color-state-danger);
    color: #fff;
  }
  .online {
    position: absolute;
    border-radius: var(--radius-pill);
    background: var(--color-accent-500);
    border: 2px solid var(--color-bg-sidebar);
  }
  .avatar.active {
    border-color: var(--color-accent-500);
  }
  .busy {
    position: absolute;
    bottom: -2px;
    right: 10px;
    width: 12px;
    height: 12px;
    border-radius: var(--radius-pill);
    background: var(--color-state-info);
    border: 2px solid var(--color-bg-sidebar);
  }
  .sep {
    width: 32px;
    height: 1px;
    background: var(--color-border-default);
  }
  .bottom {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .avatar {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    border: 1px solid var(--color-border-strong);
    background: var(--color-bg-elevated);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    overflow: hidden;
  }
  .packs .sep {
    flex-shrink: 0;
  }
  .own {
    position: absolute;
    right: 10px;
    bottom: -2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--color-bg-sidebar);
    border: 1px solid var(--color-border-strong);
    color: var(--color-accent-400);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .tile.new {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-lg);
    border: 1px dashed var(--color-border-strong);
    background: transparent;
    color: var(--color-text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .item:hover .tile.new,
  .item.active .tile.new {
    border-color: var(--color-accent-500);
    color: var(--color-accent-500);
  }
</style>
