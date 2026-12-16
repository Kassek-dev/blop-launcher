<!-- F-59: change the Blop account's password. The launcher stays signed in; other computers are signed out. -->
<script lang="ts">
  import { account } from "../api/client";
  import { t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let { onDone, onClose }: { onDone: () => void; onClose: () => void } = $props();

  let current = $state("");
  let next = $state("");
  let repeat = $state("");
  let busy = $state(false);
  let error = $state("");
  /** Changed on the admin's account: says how to replace the API token on the server. */
  let admin = $state(false);

  const lengthOk = $derived(next.length >= 8);
  const differs = $derived(next !== current);
  const same = $derived(next === repeat);
  const valid = $derived(!!current && lengthOk && differs && same);

  const codeOf = (e: unknown) => (e as { code?: string })?.code;

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!valid || busy) return;
    busy = true;
    error = "";
    try {
      const r = await account.changePassword(current, next);
      app.session = r.session;
      current = next = repeat = "";
      if (r.admin) admin = true;
      else onDone();
    } catch (err) {
      const code = codeOf(err);
      if (code === "auth.expired") {
        // The password is changed, only signing in again failed (connection lost in between).
        onClose();
        app.session = null;
        app.route = { name: "login" };
        return;
      }
      if (code === "auth.invalid") {
        error = t("password.wrong");
        current = "";
      } else error = code === "busy" ? t("password.playing") : describe(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="scrim" role="presentation" onkeydown={(e) => e.key === "Escape" && !busy && (admin ? onDone() : onClose())}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="pw-title">
  {#if admin}
    <div class="body">
      <h1 id="pw-title">{t("password.done")}</h1>
      <p>{t("password.admin")}</p>
      <code>sudo blopctl admin rotate-token</code>
      <div class="actions">
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn primary" type="button" onclick={onDone} autofocus>{t("common.close")}</button>
      </div>
    </div>
  {:else}
  <form onsubmit={submit}>
    <h1 id="pw-title">{t("password.title")}</h1>
    <!-- For password managers: which account this is. -->
    <input type="text" autocomplete="username" value={app.session?.username} readonly hidden />
    <div class="field">
      <label for="pw-current">{t("password.current")}</label>
      <!-- svelte-ignore a11y_autofocus -->
      <input id="pw-current" class="input" type="password" autocomplete="current-password" bind:value={current} disabled={busy} autofocus />
    </div>
    <div class="field">
      <label for="pw-new">{t("password.new")}</label>
      <input id="pw-new" class="input" type="password" autocomplete="new-password" bind:value={next} disabled={busy} aria-invalid={next !== "" && !(lengthOk && differs)} />
      <span class="hint" class:bad={next !== "" && !differs}>{next !== "" && !differs ? t("password.sameAsOld") : t("register.passwordHint")}</span>
    </div>
    <div class="field">
      <label for="pw-repeat">{t("password.repeat")}</label>
      <input id="pw-repeat" class="input" type="password" autocomplete="new-password" bind:value={repeat} disabled={busy} aria-invalid={repeat !== "" && !same} />
      {#if repeat !== "" && !same}<span class="hint bad">{t("register.mismatch")}</span>{/if}
    </div>
    <p class="hint">{t("password.others")}</p>
    {#if app.running}<p class="alert info">{t("password.playing")}</p>{/if}
    {#if error}<p class="alert" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" disabled={busy} onclick={onClose}>{t("common.cancel")}</button>
      <button class="btn primary" type="submit" disabled={busy || !valid || !!app.running || !!app.job}>{busy ? t("common.wait") : t("password.go")}</button>
    </div>
  </form>
  {/if}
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
    width: 420px;
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
  }
  form,
  .body {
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
  .body p {
    font-size: var(--font-size-md);
    line-height: 20px;
  }
  code {
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-base);
    font-size: var(--font-size-sm);
    user-select: all;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
