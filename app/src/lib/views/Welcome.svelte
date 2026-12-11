<!-- V-01 Welcome: two paths (invite → register, account → login), language switch, version. -->
<script lang="ts">
  import { appInfo } from "../api/client";
  import Ground from "../components/Ground.svelte";
  import Logo from "../components/Logo.svelte";
  import { lang, setLang, t } from "../i18n";
  import { app } from "../state/app.svelte";

  const info = appInfo();
</script>

<main class="welcome">
  <Ground />
  <div class="brand">
    <Logo size={84} />
    <div class="words">
      <span class="name">Blop</span>
      <span class="sub">LAUNCHER</span>
    </div>
  </div>
  <p class="lead">{t("welcome.lead")}</p>

  <div class="options">
    <button class="opt main" onclick={() => (app.route = { name: "register" })}>
      <span class="ico accent">
        <svg width="20" height="20" viewBox="0 0 10 10" class="pixel" aria-hidden="true"
          ><path fill="currentColor" d="M1 3h8v1H1zM1 4h1v5H1zM8 4h1v5H8zM1 8h8v1H1zM4 1h2v2H4zM2 2h2v1H2zM6 2h2v1H6zM4 4h2v4H4z" /></svg
        >
      </span>
      <span class="title">{t("welcome.invite")}</span>
      <span class="desc">{t("welcome.inviteDesc")}</span>
    </button>
    <button class="opt" onclick={() => (app.route = { name: "login" })}>
      <span class="ico">
        <svg width="20" height="20" viewBox="0 0 10 10" class="pixel" aria-hidden="true"
          ><path fill="currentColor" d="M3 1h4v1H3zM2 2h1v3H2zM7 2h1v3H7zM3 5h4v1H3zM1 7h8v1H1zM1 8h1v1H1zM8 8h1v1H8z" /></svg
        >
      </span>
      <span class="title">{t("welcome.account")}</span>
      <span class="desc">{t("welcome.accountDesc")}</span>
    </button>
  </div>

  <div class="foot">
    <div class="seg lang" role="group" aria-label={t("settings.language")}>
      <button aria-pressed={lang() === "pl"} onclick={() => setLang("pl")}>PL</button>
      <button aria-pressed={lang() === "en"} onclick={() => setLang("en")}>EN</button>
    </div>
    {#await info then i}
      {#if i}<span class="ver">{t("welcome.version", { version: i.version })}</span>{/if}
    {/await}
  </div>
</main>

<style>
  .welcome {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: clamp(32px, 11vh, 88px);
    overflow: hidden;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .words {
    display: flex;
    flex-direction: column;
  }
  .name {
    font-family: var(--font-family-display);
    font-weight: 700;
    font-size: 64px;
    line-height: 64px;
  }
  .sub {
    font-size: var(--font-size-xs);
    font-weight: 600;
    letter-spacing: 0.3em;
    color: var(--color-text-secondary);
    margin-top: 6px;
  }
  .lead {
    margin: 24px 0 0;
    font-size: var(--font-size-lg);
    line-height: 22px;
    color: #c9d0da;
    text-align: center;
  }
  .options {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    width: min(680px, 90%);
    margin-top: 44px;
    position: relative;
  }
  .opt {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 24px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 2px solid var(--color-border-default);
    text-align: left;
    transition: border-color var(--motion-duration-fast), box-shadow var(--motion-duration-fast);
  }
  .opt:hover,
  .opt.main {
    border-color: var(--color-accent-500);
  }
  .opt.main {
    box-shadow: 0 0 24px #2fd66b26;
  }
  .ico {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-strong);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .ico.accent {
    background: var(--color-accent-500);
    border: 0;
    color: var(--color-text-on-accent);
  }
  .title {
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 24px;
    line-height: 28px;
  }
  .desc {
    font-size: var(--font-size-md);
    line-height: 20px;
    color: var(--color-text-secondary);
  }
  .foot {
    position: absolute;
    left: 24px;
    right: 24px;
    bottom: 44px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: var(--font-size-xs);
  }
  .lang {
    background: var(--color-bg-overlay);
  }
  .ver {
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    background: var(--color-bg-overlay);
    color: #c9d0da;
  }
</style>
