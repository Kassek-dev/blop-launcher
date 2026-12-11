<!-- V-02 Login: Blop account (Drasl). Microsoft sign-in comes after the MVP (button shown disabled). -->
<script lang="ts">
  import { account } from "../api/client";
  import Ground from "../components/Ground.svelte";
  import Logo from "../components/Logo.svelte";
  import { t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let username = $state("");
  let password = $state("");
  let busy = $state(false);
  let error = $state("");

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      const s = await account.login(username.trim(), password);
      password = "";
      app.signedIn(s);
    } catch (err) {
      error = describe(err);
    } finally {
      busy = false;
    }
  }
</script>

<main class="login">
  <Ground height={96} />
  <section class="card" aria-labelledby="login-title">
    <button class="link muted back" onclick={() => (app.route = { name: "welcome" })}>← {t("common.back")}</button>
    <div class="head">
      <Logo size={32} />
      <h1 id="login-title" class="t-display-md">{t("login.title")}</h1>
    </div>
    <form onsubmit={submit}>
      <div class="field">
        <label for="ln">{t("account.username")}</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input" id="ln" bind:value={username} autocomplete="username" required maxlength="16" disabled={busy} autofocus />
      </div>
      <div class="field">
        <label for="lp">{t("account.password")}</label>
        <input class="input" id="lp" type="password" bind:value={password} autocomplete="current-password" required disabled={busy} />
      </div>
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
      <button class="btn primary lg" type="submit" disabled={busy}>{busy ? t("common.wait") : t("account.submitLogin")}</button>
    </form>
    <div class="or"><span></span>{t("login.or")}<span></span></div>
    <button class="btn ms" disabled>
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"
        ><path fill="#f25022" d="M0 0h7.5v7.5H0z" /><path fill="#7fba00" d="M8.5 0H16v7.5H8.5z" /><path fill="#00a4ef" d="M0 8.5h7.5V16H0z" /><path
          fill="#ffb900"
          d="M8.5 8.5H16V16H8.5z"
        /></svg
      >
      {t("login.microsoft")} <span class="soon">{t("common.soon")}</span>
    </button>
    <p class="alt">{t("login.noAccount")} <button class="link" onclick={() => (app.route = { name: "register" })}>{t("login.enterInvite")}</button></p>
  </section>
</main>

<style>
  .login {
    position: relative;
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  .card {
    position: relative;
    width: 440px;
    padding: 32px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .back {
    align-self: flex-start;
    text-decoration: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h1 {
    margin: 0;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  form .btn {
    margin-top: 4px;
  }
  .or {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .or span {
    flex: 1;
    height: 1px;
    background: var(--color-border-default);
  }
  .ms {
    height: 44px;
    color: var(--color-text-secondary);
  }
  .soon {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--color-border-default);
    color: var(--color-text-primary);
    font-size: var(--font-size-xs);
    font-weight: 500;
  }
  .alt {
    margin: 0;
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
    text-align: center;
  }
  .alert {
    margin: 0;
  }
</style>
