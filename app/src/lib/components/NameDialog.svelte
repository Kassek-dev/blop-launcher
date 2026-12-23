<!-- F-66 (ADR-0022): a new player name. The server checks the password, the 30-day limit and reserved names; the
     change itself takes a few seconds (the server's agent). Sign-in works with the new name or the account login. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { account } from "../api/client";
  import { formatDate, t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let { onDone, onClose }: { onDone: () => void; onClose: () => void } = $props();

  let name = $state("");
  let password = $state("");
  let busy = $state(false);
  let error = $state("");
  let check = $state<{ ok: boolean; reason: string | null } | null>(null);
  let checking = $state(false);
  let info = $state<Awaited<ReturnType<typeof account.info>> | null>(null);

  onMount(() => {
    account
      .info()
      .then((i) => (info = i))
      .catch(() => {});
  });

  const RULES = /^[A-Za-z0-9_]{3,16}$/;
  const rulesOk = $derived(RULES.test(name));
  const locked = $derived(!!info?.nextRenameAt);
  let seq = 0;
  $effect(() => {
    const n = name;
    check = null;
    if (!RULES.test(n)) return;
    const my = ++seq;
    checking = true;
    const timer = setTimeout(async () => {
      try {
        const r = await account.nameCheck(n);
        if (my === seq) check = r;
      } catch {
        if (my === seq) check = null;
      } finally {
        if (my === seq) checking = false;
      }
    }, 350);
    return () => clearTimeout(timer);
  });
  const reasonText = (r: string | null) =>
    r === "taken" ? t("name.taken") : r === "reserved" ? t("name.reserved") : r === "same" ? t("name.same") : r === "cooldown" ? t("name.cooldown") : r === "pending" ? t("name.pending") : t("name.rules");
  const valid = $derived(rulesOk && !!password && check?.ok === true && !locked);
  const codeOf = (e: unknown) => (e as { code?: string })?.code;

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!valid || busy) return;
    busy = true;
    error = "";
    try {
      app.session = await account.rename(password, name.trim());
      password = "";
      onDone();
    } catch (err) {
      const code = codeOf(err);
      if (code === "hub.bad_password") {
        error = t("password.wrong");
        password = "";
      } else if (code === "busy") error = t("name.playing");
      else error = describe(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="scrim" role="presentation" onkeydown={(e) => e.key === "Escape" && !busy && onClose()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="nm-title">
    <form onsubmit={submit}>
      <h1 id="nm-title">{t("name.title")}</h1>
      <p class="hint">{t("name.now", { name: app.session?.playerName ?? "" })}</p>
      {#if locked && info?.nextRenameAt}
        <p class="alert info">{t("name.locked", { date: formatDate(new Date(info.nextRenameAt * 1000).toISOString()) })}</p>
      {/if}
      <div class="field">
        <label for="nm-new">{t("name.new")}</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="nm-new" class="input" bind:value={name} maxlength="16" autocomplete="off" spellcheck="false" disabled={busy || locked} autofocus aria-invalid={name !== "" && (!rulesOk || check?.ok === false)} />
        <span class="hint" class:bad={name !== "" && (!rulesOk || check?.ok === false)} class:good={check?.ok === true}>
          {#if name === "" || !rulesOk}{t("name.rules")}
          {:else if checking}{t("name.checking")}
          {:else if check?.ok}{t("name.free")}
          {:else if check}{reasonText(check.reason)}
          {:else}{t("name.rules")}{/if}
        </span>
      </div>
      <input type="text" autocomplete="username" value={app.session?.username} readonly hidden />
      <div class="field">
        <label for="nm-pw">{t("password.current")}</label>
        <input id="nm-pw" class="input" type="password" autocomplete="current-password" bind:value={password} disabled={busy || locked} />
      </div>
      <p class="hint">{t("name.effects", { login: info?.login ?? app.session?.username ?? "" })}</p>
      {#if app.running}<p class="alert info">{t("name.playing")}</p>{/if}
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
      <div class="actions">
        <button class="btn" type="button" disabled={busy} onclick={onClose}>{t("common.cancel")}</button>
        <button class="btn primary" type="submit" disabled={busy || !valid || !!app.running || !!app.job}>{busy ? t("name.working") : t("name.go")}</button>
      </div>
      {#if info?.history.length}
        <details class="hist">
          <summary class="hint">{t("name.history", { n: info.history.length })}</summary>
          <ul>{#each info.history as h (h.at)}<li class="hint">{h.from} → {h.to} · {formatDate(new Date((h.at ?? 0) * 1000).toISOString())}{h.byAdmin ? ` (${t("name.byAdmin")})` : ""}</li>{/each}</ul>
        </details>
      {/if}
    </form>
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
    width: 440px;
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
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
  }
  .hint {
    font-size: var(--font-size-xs);
    line-height: 16px;
    color: var(--color-text-secondary);
  }
  .bad {
    color: var(--color-state-danger);
  }
  .good {
    color: var(--color-state-success);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .hist ul {
    margin: 6px 0 0;
    padding-left: 18px;
  }
  .hist summary {
    cursor: pointer;
  }
</style>
