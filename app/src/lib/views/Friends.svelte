<!-- F-21 Friends (ADR-0009): add by name, requests, friends with what they play, everyone online now. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type FriendView, type ShareView, shares, social } from "../api/client";
  import { loaderName } from "../api/loader";
  import Avatar from "../components/Avatar.svelte";
  import InviteButton from "../components/InviteButton.svelte";
  import JoinButton from "../components/JoinButton.svelte";
  import LocalIcon from "../components/LocalIcon.svelte";
  import ShareAccept from "../components/ShareAccept.svelte";
  import { formatAgo, t } from "../i18n";
  import { app, describe, friendPack } from "../state/app.svelte";

  let name = $state("");
  let busy = $state(false);
  let message = $state<{ text: string; ok: boolean } | null>(null);
  let accepting = $state<ShareView | null>(null);

  const s = $derived(app.social);
  const friends = $derived(s?.friends ?? []);
  const others = $derived((s?.online ?? []).filter((p) => !p.friend));
  const pendingIds = $derived(new Set((s?.outgoing ?? []).map((r) => r.id)));
  const onlineCount = $derived(friends.filter((f) => f.status !== "offline").length);

  onMount(() => {
    void app.refreshSocial();
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") void app.refreshSocial();
    }, 20_000);
    return () => clearInterval(timer);
  });

  async function act(fn: () => Promise<unknown>) {
    busy = true;
    message = null;
    try {
      await fn();
      await app.refreshSocial();
    } catch (e) {
      message = { text: describe(e), ok: false };
    } finally {
      busy = false;
    }
  }

  async function add(target = name) {
    const n = target.trim();
    if (!n) return;
    await act(async () => {
      const r = await social.request(n);
      message = { text: t(`friends.result.${r}` as "friends.result.sent", { name: n }), ok: true };
      if (target === name) name = "";
    });
  }

  function remove(f: FriendView) {
    if (confirm(t("friends.removeConfirm", { name: f.name }))) void act(() => social.remove(f.id));
  }

  function declineShare(sh: ShareView) {
    void act(() => shares.decline(sh.id));
  }

  function openCopy(sh: ShareView) {
    if (!sh.copyId) return;
    app.sharesLater.delete(sh.id);
    app.route = { name: "local", id: sh.copyId, tab: "overview" };
  }

  const daysLeft = (sh: ShareView) => Math.max(1, Math.ceil((sh.expires * 1000 - app.clock) / 86_400_000));

  function status(f: FriendView) {
    if (f.status === "playing") return f.packName ? t("friends.playing", { pack: friendPack(f)! }) : t("friends.inGame");
    if (f.status === "online") return t("friends.inLauncher");
    return f.lastSeen ? t("friends.lastSeen", { ago: formatAgo(new Date(f.lastSeen * 1000).toISOString()) }) : t("friends.offline");
  }
</script>

<div class="friends scroll">
  <header>
    <h1 class="t-display-lg">{t("friends.title")}</h1>
    <p>{s ? t("friends.lead", { n: onlineCount }) : ""}</p>
  </header>

  {#if app.socialError && !s}
    <p class="alert" role="alert">{app.socialError} <button class="link" onclick={() => app.refreshSocial()}>{t("common.retry")}</button></p>
  {:else if !s}
    <p class="muted">{app.catalog ? t("friends.disabled") : t("common.loading")}</p>
  {:else}
    <div class="cols">
      <div class="main">
        <form class="panel add" onsubmit={(e) => (e.preventDefault(), add())}>
          <label class="overline" for="friend-name">{t("friends.add")}</label>
          <div class="row">
            <input id="friend-name" class="input" bind:value={name} maxlength="16" placeholder={t("friends.addPlaceholder")} autocomplete="off" spellcheck="false" />
            <button class="btn primary" disabled={busy || !name.trim()}>{t("friends.send")}</button>
          </div>
          {#if message}<p class="msg" class:ok={message.ok} role="status">{message.text}</p>{/if}
        </form>

        {#if app.shares.length}
          <section class="panel" aria-labelledby="shares-title">
            <h2 class="overline" id="shares-title">{t("shares.title")}</h2>
            {#each app.shares as sh (sh.id)}
              <div class="person share">
                <LocalIcon pack={{ id: sh.id, iconSeed: sh.iconSeed, iconImage: null }} size={40} />
                <div class="who">
                  <div class="nm">{t(sh.copyId ? "shares.rowUpdate" : "shares.row", { from: sh.fromName, name: sh.name })}</div>
                  <div class="st">
                    {#if sh.copyId}{t("shares.haveCopy")}{:else}{sh.loader ? loaderName(sh.loader) : "Vanilla"}
                      {sh.minecraft} · {t("share.items", { mods: sh.mods, others: sh.others })}{/if}
                    · {formatAgo(new Date(sh.created * 1000).toISOString())} · {t("shares.validDays", { n: daysLeft(sh) })}
                  </div>
                </div>
                <button class="btn sm" disabled={busy} onclick={() => declineShare(sh)}>{t("shares.decline")}</button>
                {#if sh.copyId}
                  <button class="btn sm primary" onclick={() => openCopy(sh)}>{t("shares.showChanges")}</button>
                {:else}
                  <button class="btn sm primary" disabled={!!app.job} onclick={() => (accepting = sh)}>{t("shares.previewAdd")}</button>
                {/if}
              </div>
            {/each}
          </section>
        {/if}

        {#if s.incoming.length}
          <section class="panel">
            <h2 class="overline">{t("friends.incoming", { n: s.incoming.length })}</h2>
            {#each s.incoming as r (r.id)}
              <div class="person">
                <Avatar size={32} id={r.id} />
                <span class="who">{r.name}</span>
                <button class="btn sm primary" disabled={busy} onclick={() => act(() => social.accept(r.id))}>{t("friends.accept")}</button>
                <button class="btn sm" disabled={busy} onclick={() => act(() => social.decline(r.id))}>{t("friends.decline")}</button>
              </div>
            {/each}
          </section>
        {/if}

        <section class="panel">
          <h2 class="overline">{t("friends.list", { n: friends.length })}</h2>
          {#each friends as f (f.id)}
            <div class="person" class:off={f.status === "offline"}>
              <span class="av"><Avatar size={32} id={f.id} /><span class="dot {f.status}"></span></span>
              <div class="who">
                <div class="nm">{f.name}{#if f.formerName}<span class="former"> · {t("friends.formerly", { name: f.formerName })}</span>{/if}</div>
                <div class="st">{status(f)}</div>
              </div>
              <JoinButton friend={f} />
              <InviteButton friend={f} />
              <button class="btn sm icon ghost" title={t("friends.remove")} aria-label={t("friends.remove")} disabled={busy} onclick={() => remove(f)}>✕</button>
            </div>
          {:else}
            <p class="muted">{t("friends.none")}</p>
          {/each}
        </section>

        {#if s.outgoing.length}
          <section class="panel">
            <h2 class="overline">{t("friends.outgoing")}</h2>
            {#each s.outgoing as r (r.id)}
              <div class="person">
                <Avatar size={28} id={r.id} />
                <span class="who">{r.name}</span>
                <button class="btn sm" disabled={busy} onclick={() => act(() => social.decline(r.id))}>{t("friends.cancel")}</button>
              </div>
            {/each}
          </section>
        {/if}
      </div>

      <aside class="panel side">
        <h2 class="overline">{t("friends.onlineNow")}</h2>
        {#each others as p (p.id)}
          <div class="person">
            <span class="av"><Avatar size={28} id={p.id} /><span class="dot {p.status}"></span></span>
            <div class="who">
              <div class="nm">{p.name}</div>
              <div class="st">{p.status === "playing" ? t("friends.inGame") : t("friends.inLauncher")}</div>
            </div>
            {#if pendingIds.has(p.id)}
              <span class="st">{t("friends.pending")}</span>
            {:else}
              <button class="btn sm" disabled={busy} onclick={() => add(p.name)}>{t("friends.addShort")}</button>
            {/if}
          </div>
        {:else}
          <p class="muted">{t("friends.nobodyElse")}</p>
        {/each}
        <div class="vis">
          <span>
            <span id="vis-label">{t("friends.visible")}</span>
            <span class="st">{t("friends.visibleHint")}</span>
          </span>
          <button
            class="switch"
            role="switch"
            aria-checked={s.visibleToAll}
            aria-labelledby="vis-label"
            disabled={busy}
            onclick={() => act(() => social.setVisibility(!s.visibleToAll))}
          ></button>
        </div>
      </aside>
    </div>
  {/if}
</div>

{#if accepting}
  <ShareAccept share={accepting} onClose={() => (accepting = null)} />
{/if}

<style>
  .former {
    font-weight: 400;
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
  }
  .person.share {
    min-height: 48px;
  }
  .friends {
    flex: 1;
    padding: 28px 40px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  header h1 {
    margin: 0;
  }
  header p {
    margin: 4px 0 0;
    color: var(--color-text-secondary);
    min-height: 20px;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 16px;
    align-items: start;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .panel {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h2 {
    margin: 0 0 2px;
  }
  .row {
    display: flex;
    gap: 10px;
  }
  .row .input {
    flex: 1;
  }
  .msg {
    margin: 0;
    font-size: var(--font-size-sm);
    color: var(--color-state-danger);
  }
  .msg.ok {
    color: var(--color-accent-400);
  }
  .person {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 36px;
  }
  .person.off {
    opacity: 0.6;
  }
  .av {
    position: relative;
    display: flex;
  }
  .av .dot {
    position: absolute;
    right: -3px;
    bottom: -3px;
    width: 10px;
    height: 10px;
    border-radius: 999px;
    border: 2px solid var(--color-bg-surface);
    background: var(--color-text-muted);
  }
  /* Like the Start mockup: green = in game; blue = in the launcher. */
  .dot.online {
    background: var(--color-state-info);
  }
  .dot.playing {
    background: var(--color-accent-500);
  }
  .who {
    flex: 1;
    min-width: 0;
    font-weight: 600;
  }
  .nm {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .st {
    font-size: var(--font-size-xs);
    font-weight: 400;
    color: var(--color-text-secondary);
  }
  .ghost {
    border-color: transparent;
    background: transparent;
  }
  .side {
    position: sticky;
    top: 0;
  }
  .vis {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    margin-top: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--color-border-subtle);
    font-size: var(--font-size-sm);
  }
  .vis > span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .muted {
    margin: 0;
    color: var(--color-text-secondary);
    font-size: var(--font-size-sm);
  }
</style>
