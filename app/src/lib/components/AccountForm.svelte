<!-- M2 sign-in / registration (Drasl, ADR-0003). Full Welcome/Login/Register views from the v2 mockups come in M5. -->
<script lang="ts">
  import { account, CoreError, type SessionInfo } from "../api/client";
  import { errorMessage, t } from "../i18n";

  let { onSignedIn }: { onSignedIn: (s: SessionInfo) => void } = $props();

  let mode = $state<"login" | "register">("login");
  let username = $state("");
  let password = $state("");
  let invite = $state("");
  let busy = $state(false);
  let error = $state("");

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      const s =
        mode === "login" ? await account.login(username, password) : await account.register(username, password, invite);
      password = "";
      onSignedIn(s);
    } catch (err) {
      error = err instanceof CoreError ? errorMessage(err.code) : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<form class="account" onsubmit={submit}>
  <div class="tabs" role="tablist">
    <button type="button" role="tab" aria-selected={mode === "login"} class:active={mode === "login"} onclick={() => (mode = "login")}>
      {t("account.login")}
    </button>
    <button type="button" role="tab" aria-selected={mode === "register"} class:active={mode === "register"} onclick={() => (mode = "register")}>
      {t("account.register")}
    </button>
  </div>
  <label>
    <span>{t("account.username")}</span>
    <input bind:value={username} autocomplete="username" required maxlength="16" disabled={busy} />
  </label>
  <label>
    <span>{t("account.password")}</span>
    <input type="password" bind:value={password} autocomplete={mode === "login" ? "current-password" : "new-password"} required disabled={busy} />
  </label>
  {#if mode === "register"}
    <label>
      <span>{t("account.invite")}</span>
      <input bind:value={invite} required disabled={busy} />
      <small>{t("account.registerHint")}</small>
    </label>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  <button class="primary" type="submit" disabled={busy}>
    {mode === "login" ? t("account.submitLogin") : t("account.submitRegister")}
  </button>
</form>

<style>
  .account {
    display: grid;
    gap: var(--space-3);
  }
  .tabs {
    display: flex;
    gap: var(--space-2);
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .tabs button {
    background: none;
    border: 0;
    border-bottom: 2px solid transparent;
    padding: var(--space-2) var(--space-3);
    color: var(--color-text-secondary);
    cursor: pointer;
    font: inherit;
  }
  .tabs button.active {
    color: var(--color-text-primary);
    border-bottom-color: var(--color-accent-500);
  }
  label {
    display: grid;
    gap: var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }
  input {
    height: 40px;
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border-default);
    border-radius: var(--radius-md);
    background: var(--color-bg-surface);
    color: var(--color-text-primary);
    font: inherit;
    user-select: text;
  }
  small {
    color: var(--color-text-muted);
  }
  .primary {
    height: 40px;
    border: 0;
    border-radius: var(--radius-md);
    background: var(--color-accent-500);
    color: var(--color-text-on-accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .primary:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .error {
    margin: 0;
    color: var(--color-state-danger);
  }
</style>
