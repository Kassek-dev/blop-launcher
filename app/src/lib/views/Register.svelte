<!-- V-01b Register with an invite code (F-18: prefilled from a blop://invite/… link). -->
<script lang="ts">
  import { account } from "../api/client";
  import Avatar from "../components/Avatar.svelte";
  import { t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let { invite: initial = "" }: { invite?: string } = $props();

  // svelte-ignore state_referenced_locally
  let invite = $state(initial);
  let username = $state("");
  let password = $state("");
  let password2 = $state("");
  let busy = $state(false);
  let error = $state("");

  const nameOk = $derived(/^[A-Za-z0-9_]{3,16}$/.test(username));
  const passOk = $derived(password.length >= 8);
  const sameOk = $derived(password === password2);
  const valid = $derived(invite.trim() !== "" && nameOk && passOk && sameOk);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!valid) return;
    busy = true;
    error = "";
    try {
      const s = await account.register(username, password, invite.trim());
      password = password2 = "";
      app.signedIn(s);
    } catch (err) {
      error = describe(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="register">
  <main>
    <div>
      <button class="link muted back" onclick={() => (app.route = { name: "welcome" })}>← {t("common.back")}</button>
      <h1 class="t-display-md">{t("register.title")}</h1>
      <p class="lead">{t("register.lead")}</p>
    </div>
    <form id="reg" onsubmit={submit}>
      <div class="field">
        <label for="code">{t("register.invite")}</label>
        <input class="input code" id="code" bind:value={invite} required disabled={busy} placeholder="BLOP-XXXX-XXXX" />
        <span class="hint">{t("account.registerHint")}</span>
      </div>
      <div class="field">
        <label for="nick">{t("register.username")}</label>
        <input
          class="input"
          id="nick"
          bind:value={username}
          autocomplete="username"
          required
          maxlength="16"
          disabled={busy}
          placeholder="Steve_2027"
          aria-invalid={username !== "" && !nameOk}
        />
        <span class="hint">{t("register.usernameHint")}</span>
      </div>
      <div class="field">
        <label for="pw">{t("account.password")}</label>
        <input
          class="input"
          id="pw"
          type="password"
          bind:value={password}
          autocomplete="new-password"
          required
          disabled={busy}
          aria-invalid={password !== "" && !passOk}
        />
        <span class="hint">{t("register.passwordHint")}</span>
      </div>
      <div class="field">
        <label for="pw2">{t("register.password2")}</label>
        <input
          class="input"
          id="pw2"
          type="password"
          bind:value={password2}
          autocomplete="new-password"
          required
          disabled={busy}
          aria-invalid={password2 !== "" && !sameOk}
        />
        {#if password2 !== "" && !sameOk}<span class="hint bad">{t("register.mismatch")}</span>{/if}
      </div>
    </form>
    {#if error}<p class="alert" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn primary lg" type="submit" form="reg" disabled={busy || !valid}>
        {busy ? t("common.wait") : t("account.submitRegister")}
      </button>
      <button class="link muted" onclick={() => (app.route = { name: "login" })}>{t("welcome.account")}</button>
    </div>
  </main>
  <aside>
    <Avatar size={128} />
    <div class="nick">{username || "Steve_2027"}</div>
    <div class="note">{t("register.skinNote")}</div>
  </aside>
</div>

<style>
  .register {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    width: 560px;
    flex-shrink: 0;
    padding: 32px 56px;
    display: flex;
    flex-direction: column;
    gap: 20px;
    background: var(--color-bg-surface);
    border-right: 1px solid var(--color-border-subtle);
    overflow-y: auto;
  }
  .back {
    text-decoration: none;
  }
  h1 {
    margin: 12px 0 0;
  }
  .lead {
    margin: 6px 0 0;
    font-size: var(--font-size-md);
    color: var(--color-text-secondary);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .code {
    letter-spacing: 0.04em;
    font-family: var(--font-family-mono);
  }
  .bad {
    color: var(--color-state-danger);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .alert {
    margin: 0;
  }
  aside {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    background: var(--color-bg-sidebar);
  }
  .nick {
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 20px;
  }
  .note {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
    text-align: center;
    max-width: 320px;
  }
</style>
