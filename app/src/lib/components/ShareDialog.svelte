<!-- F-37 / F-31 (ADR-0016, mockups ShareDialog / ProposeAdmin): share a local pack with friends or propose it to the
     admin. Shows what goes (Modrinth items, configs) and what does not (disabled mods, files from outside Modrinth). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type LocalDetails, type ShareInfo, local } from "../api/client";
  import { formatBytes, t } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";
  import Avatar from "./Avatar.svelte";

  let { mode, details, onClose }: { mode: "share" | "propose"; details: LocalDetails; onClose: () => void } = $props();

  let info = $state<ShareInfo | null>(null);
  let picked = $state<Record<string, boolean>>({});
  let comment = $state("");
  let busy = $state(false);
  let error = $state("");
  let done = $state("");
  let dialog: HTMLElement;

  const friends = $derived(app.social?.friends ?? []);
  const chosen = $derived(friends.filter((f) => picked[f.id]).map((f) => f.id));

  onMount(() => {
    dialog?.focus();
    local
      .shareInfo(details.pack.id)
      .then((i) => (info = i))
      .catch((e) => (error = describeLocal(e)));
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && !busy) onClose();
  }

  async function send() {
    busy = true;
    error = "";
    try {
      if (mode === "share") {
        const n = await local.share(details.pack.id, chosen);
        done = t("share.sent", { n });
      } else {
        await local.propose(details.pack.id, comment.trim());
        done = t("share.proposed");
      }
    } catch (e) {
      error = describeLocal(e);
    } finally {
      busy = false;
    }
  }

  const status = (s: string) => (s === "playing" ? t("friends.inGame") : s === "online" ? t("friends.inLauncher") : t("friends.offline"));
  const canSend = $derived(!!info && !busy && !done && (mode === "propose" ? !info.vanilla : chosen.length > 0));
</script>

<div class="scrim" role="presentation" onkeydown={onKey}>
  <div class="dialog" bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="sd-title" tabindex="-1">
    <h1 id="sd-title">{t(mode === "share" ? "share.title" : "share.proposeTitle", { name: details.pack.name })}</h1>
    <p>{t(mode === "share" ? "share.lead" : "share.proposeLead")}</p>

    {#if mode === "share"}
      <div class="field">
        <span class="label">{t("share.to")}</span>
        <div class="people">
          {#each friends as f (f.id)}
            <label class="person">
              <input type="checkbox" bind:checked={picked[f.id]} disabled={busy || !!done} />
              <Avatar size={28} id={f.id} />
              <span class="who"><span class="nm">{f.name}</span><span class="st">{status(f.status)}</span></span>
            </label>
          {:else}
            <p class="muted">{t("share.noFriends")}</p>
          {/each}
        </div>
      </div>
    {/if}

    <div class="field">
      <span class="label">{t(mode === "share" ? "share.what" : "share.whatAdmin")}</span>
      {#if info}
        <div class="box">
          <div>{t("share.items", { mods: info.mods, others: info.others })}</div>
          {#if info.configsSize}
            <div class="muted">{t("share.configs", { size: formatBytes(info.configsSize) })}</div>
          {:else if info.configsTooBig}
            <div class="warn">{t("share.configsTooBig")}</div>
          {/if}
          <div class="hint">{t("share.notSent")}</div>
        </div>
        {#if info.skipped.length}
          <p class="warn">{t("share.skipped", { n: info.skipped.length, names: info.skipped.slice(0, 3).join(", ") })}</p>
        {/if}
        {#if mode === "propose" && info.vanilla}<p class="warn">{t("error.hub.vanilla")}</p>{/if}
      {:else if !error}
        <div class="muted">{t("common.loading")}</div>
      {/if}
    </div>

    {#if mode === "propose"}
      <div class="field">
        <label class="label" for="sd-comment">{t("share.comment")}</label>
        <textarea id="sd-comment" class="input" rows="3" maxlength="500" bind:value={comment} disabled={busy || !!done}></textarea>
      </div>
    {/if}

    {#if error}<p class="alert" role="alert">{error}</p>{/if}
    {#if done}<p class="alert info" role="status">{done}</p>{/if}

    <div class="actions">
      <span class="hint grow">{mode === "share" ? t("share.valid") : ""}</span>
      {#if done}
        <button class="btn primary" onclick={onClose}>{t("common.close")}</button>
      {:else}
        <button class="btn" disabled={busy} onclick={onClose}>{t("common.cancel")}</button>
        <button class="btn primary" disabled={!canSend} onclick={send}>
          {#if mode === "share"}{chosen.length ? t("share.sendN", { n: chosen.length }) : t("share.send")}{:else}{t("share.proposeGo")}{/if}
        </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: var(--layout-titlebar-height) 0 0 0;
    background: #0c0e11b3;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 10;
  }
  .dialog {
    width: 500px;
    max-height: calc(100vh - 80px);
    overflow-y: auto;
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 14px;
    outline: none;
  }
  h1 {
    margin: 0;
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 22px;
    line-height: 28px;
  }
  p {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .label {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .people {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 220px;
    overflow-y: auto;
  }
  .person {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 0 8px;
    border-radius: var(--radius-md);
    cursor: pointer;
  }
  .person:hover {
    background: var(--color-bg-elevated);
  }
  .person input,
  textarea {
    accent-color: var(--color-accent-500);
  }
  .who {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .nm {
    font-weight: 600;
  }
  .st,
  .hint {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .box {
    background: var(--color-bg-elevated);
    border-radius: var(--radius-md);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: var(--font-size-sm);
  }
  textarea {
    resize: vertical;
    min-height: 64px;
    font: inherit;
  }
  .muted {
    color: var(--color-text-muted);
  }
  .warn {
    color: var(--color-state-warning);
    font-size: var(--font-size-sm);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
</style>
