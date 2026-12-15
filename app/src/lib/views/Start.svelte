<!-- V-10 Start: greeting, recently played (GRAJ) with friends online (F-21), grid of server cards. -->
<script lang="ts">
  import type { LocalSummary, PackSummary } from "../api/client";
  import { loaderName } from "../api/loader";
  import Announcements from "../components/Announcements.svelte";
  import Avatar from "../components/Avatar.svelte";
  import JoinButton from "../components/JoinButton.svelte";
  import LocalIcon from "../components/LocalIcon.svelte";
  import PackArt from "../components/PackArt.svelte";
  import ServerStatus from "../components/ServerStatus.svelte";
  import { formatAgo, formatBytes, t, tx } from "../i18n";
  import { app, friendPack } from "../state/app.svelte";

  const recent = $derived(app.recent);
  // ADR-0015: a local pack played more recently than any server pack takes the "Ostatnio grane" card.
  const recentLocal = $derived.by((): LocalSummary | null => {
    const played = app.locals.filter((l) => l.lastPlayed).sort((a, b) => Date.parse(b.lastPlayed!) - Date.parse(a.lastPlayed!));
    const l = played[0];
    if (!l) return null;
    if (recent?.lastPlayed && Date.parse(recent.lastPlayed) >= Date.parse(l.lastPlayed!)) return null;
    return l;
  });

  function openLocal(l: LocalSummary) {
    app.route = { name: "local", id: l.id, tab: "overview" };
  }
  const updates = $derived((app.catalog?.packs ?? []).filter((p) => p.installedVersion && p.installedVersion !== p.version).length);

  function state(p: PackSummary): { text: string; accent: boolean } {
    if (!p.installedVersion)
      return { text: p.installSize ? t("start.notInstalledSize", { size: formatBytes(p.installSize) }) : t("start.notInstalled"), accent: false };
    if (p.installedVersion !== p.version) return { text: t("start.update"), accent: true };
    return { text: t("start.upToDate"), accent: false };
  }

  function open(p: PackSummary) {
    app.route = { name: "server", id: p.id, tab: "overview" };
  }
</script>

<div class="start scroll">
  <header>
    <h1 class="t-display-lg">{t("nav.start")}</h1>
    <p>
      {t("start.hello", { name: app.session?.playerName ?? "" })}
      {#if app.catalog}
        {updates ? t("start.updates", { n: updates }) : app.catalog.packs.every((p) => p.installedVersion) ? t("start.allReady") : ""}
      {/if}
    </p>
  </header>

  <Announcements />
  {#if app.catalog?.offline}<p class="alert info">{t("packs.offline")}</p>{/if}
  {#if app.catalogError}
    <p class="alert" role="alert">{app.catalogError} <button class="link" onclick={() => app.loadCatalog()}>{t("common.retry")}</button></p>
  {/if}

  <div class="top" class:solo={!app.social}>
  {#if recentLocal}
    {@const key = `local:${recentLocal.id}`}
    <section class="recent" data-ctx="local:{recentLocal.id}">
      <div class="art"><PackArt id={recentLocal.iconSeed ?? recentLocal.id} /></div>
      <div class="body">
        <div>
          <div class="overline">{t("start.recent")}</div>
          <button class="name t-display-md" onclick={() => openLocal(recentLocal)}>{recentLocal.name} <span class="own">{t("local.ownTag")}</span></button>
        </div>
        <div class="row">
          <button class="play go" disabled={!!app.job || !!app.running} onclick={() => app.playLocal(recentLocal.id)}>
            {app.running === key ? t("packs.running") : app.job?.packId === key ? t("common.wait") : t("server.play")}
          </button>
          <span class="meta">{recentLocal.loader ? loaderName(recentLocal.loader) : "Vanilla"} {recentLocal.minecraft}</span>
        </div>
      </div>
    </section>
  {:else if recent}
    <section class="recent" data-ctx="server:{recent.id}">
      <div class="art"><PackArt id={recent.id} src={app.assets[recent.id]?.banner} /></div>
      <div class="body">
        <div>
          <div class="overline">{recent.lastPlayed ? t("start.recent") : t("start.suggested")}</div>
          <button class="name t-display-md" onclick={() => open(recent)}>{recent.name}</button>
        </div>
        <div class="row">
          <button class="play go" class:words={app.packAction(recent) !== "play"} disabled={!!app.job || !!app.running} onclick={() => app.runPack(recent)}>
            {app.running === recent.id ? t("packs.running") : app.job?.packId === recent.id ? t("common.wait") : app.packActionLabel(recent)}
          </button>
          <span class="meta">
            {#if !recent.installedVersion}
              {t("start.installOnPlay", { version: recent.version })}
            {:else if recent.installedVersion !== recent.version}
              {t("start.updateOnPlay", { version: recent.version })}
            {:else}
              {tx(recent.summary)}
            {/if}
          </span>
        </div>
      </div>
    </section>
  {/if}
  {#if app.social}
    {@const online = app.friendsOnline}
    <aside class="panel friends">
      <div class="fhead">
        <span class="overline">{t("friends.online")}</span>
        <button class="link" onclick={() => (app.route = { name: "friends" })}>
          {app.social.incoming.length ? t("friends.requestsShort", { n: app.social.incoming.length }) : t("friends.all")}
        </button>
      </div>
      {#each online.slice(0, 4) as f (f.id)}
        <div class="friend">
          <Avatar size={20} id={f.id} />
          <span class="fn">{f.name}</span>
          <span class="fp">{f.status === "playing" ? (friendPack(f) ?? t("friends.inGame")) : t("friends.inLauncher")}</span>
          <JoinButton friend={f} small />
        </div>
      {:else}
        <p class="fp wrap">{app.social.friends.length ? t("friends.noneOnline") : t("friends.noFriendsYet")}</p>
      {/each}
      {#if online.length > 4}<span class="fp">{t("friends.more", { n: online.length - 4 })}</span>{/if}
    </aside>
  {/if}
  </div>

  <section class="servers">
    <h2 class="overline">{t("packs.title")}</h2>
    {#if app.catalog && app.catalog.packs.length === 0}
      <p class="muted">{t("packs.empty")}</p>
    {/if}
    <div class="grid">
      {#each app.catalog?.packs ?? [] as p (p.id)}
        {@const s = state(p)}
        <button class="card" data-ctx="server:{p.id}" onclick={() => open(p)}>
          <div class="thumb"><PackArt id={p.id} src={app.assets[p.id]?.banner} sun={false} /></div>
          <div class="info">
            <div class="title">{p.name}</div>
            <div class="chips">
              <span class="chip">{loaderName(p.loader)} {p.minecraft}</span>
              <span class="chip">v{p.version}</span>
            </div>
            <div class="line">
              {#if p.server}<ServerStatus status={app.status[p.id]} />{:else}<span class="muted">{t("status.singleplayer")}</span>{/if}
              <span class:accent={s.accent} class="state">{s.text}</span>
            </div>
          </div>
        </button>
      {:else}
        {#if !app.catalog && !app.catalogError}
          {#each [0, 1, 2] as i (i)}<div class="card skeleton"></div>{/each}
        {/if}
      {/each}
    </div>
  </section>

  <!-- V-12: the player's own packs, and "New pack" (also in the sidebar). -->
  <section class="servers">
    <h2 class="overline">{t("local.yourPacks")}</h2>
    <div class="grid">
      {#each app.locals as l (l.id)}
        <button class="card" data-ctx="local:{l.id}" onclick={() => openLocal(l)}>
          <div class="thumb"><PackArt id={l.iconSeed ?? l.id} sun={false} /><span class="licon"><LocalIcon pack={l} size={40} /></span></div>
          <div class="info">
            <div class="title">{l.name}</div>
            <div class="chips">
              <span class="chip">{l.loader ? loaderName(l.loader) : "Vanilla"} {l.minecraft}</span>
              {#if l.loader}<span class="chip">{t("local.modCount", { n: l.modCount })}</span>{/if}
            </div>
            <div class="line">
              <span class="own">{t("local.ownPack")}</span>
              <span class="state">{l.lastPlayed ? t("server.lastPlayed", { when: formatAgo(l.lastPlayed) }) : t("local.notPlayed")}</span>
            </div>
          </div>
        </button>
      {/each}
      <button class="card newcard" onclick={() => (app.creating = { mode: "zero" })}>
        <span class="plus" aria-hidden="true">+</span>
        <span class="title">{t("local.new")}</span>
        <span class="muted">{t("local.newHint")}</span>
      </button>
    </div>
  </section>
</div>

<style>
  .go.words {
    font-family: var(--font-family-body);
    font-size: var(--font-size-md);
    font-weight: 700;
    letter-spacing: 0;
  }
  .start {
    flex: 1;
    padding: 28px 40px;
    display: flex;
    flex-direction: column;
    gap: 24px;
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
  .top {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: 16px;
  }
  .top.solo {
    grid-template-columns: minmax(0, 1fr);
  }
  .friends {
    height: 148px;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow: hidden;
  }
  .fhead {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .fhead .link {
    font-size: var(--font-size-xs);
  }
  .friend {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: var(--font-size-sm);
    min-width: 0;
  }
  .fn {
    font-weight: 600;
  }
  .fp {
    margin: 0;
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fp.wrap {
    white-space: normal;
  }
  .recent {
    display: flex;
    height: 148px;
    flex-shrink: 0;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    overflow: hidden;
  }
  .recent .art {
    position: relative;
    width: 240px;
    flex-shrink: 0;
  }
  .body {
    flex: 1;
    min-width: 0;
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .name {
    margin-top: 6px;
    background: none;
    border: 0;
    padding: 0;
    text-align: left;
  }
  .name:hover {
    color: var(--color-accent-400);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .go {
    height: 40px;
    padding: 0 20px;
    font-size: 20px;
  }
  .meta {
    font-size: var(--font-size-sm);
    color: #c9d0da;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .servers {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 16px;
  }
  .card {
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    overflow: hidden;
    padding: 0;
    text-align: left;
    transition: border-color var(--motion-duration-fast), transform var(--motion-duration-fast);
  }
  .card:hover {
    border-color: var(--color-border-strong);
    transform: translateY(-1px);
  }
  .thumb {
    position: relative;
    height: 84px;
  }
  .info {
    padding: 14px 16px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .title {
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 20px;
    line-height: 24px;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .line {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--font-size-sm);
    line-height: 18px;
    color: #c9d0da;
  }
  .state {
    color: var(--color-text-secondary);
    text-align: right;
  }
  .state.accent {
    color: var(--color-accent-400);
    font-weight: 600;
  }
  .muted {
    color: var(--color-text-secondary);
  }
  .own {
    color: var(--color-accent-300);
    font-weight: 600;
  }
  .name .own {
    font-family: var(--font-family-body, inherit);
    font-size: var(--font-size-md);
  }
  .licon {
    position: absolute;
    left: 16px;
    bottom: -14px;
  }
  .licon :global(.icon) {
    border: 2px solid var(--color-bg-surface);
  }
  .card:has(.licon) .info {
    padding-top: 22px;
  }
  .newcard {
    min-height: 196px;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border-style: dashed;
    border-color: var(--color-border-strong);
    background: transparent;
    padding: 16px;
    text-align: center;
  }
  .newcard:hover {
    border-color: var(--color-accent-500);
  }
  .plus {
    font-size: 32px;
    line-height: 32px;
    color: var(--color-accent-500);
  }
  .skeleton {
    height: 196px;
    animation: pulse 1.4s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }
</style>
