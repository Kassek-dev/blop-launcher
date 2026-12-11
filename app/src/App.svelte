<!-- M0 shell: title bar + diagnostics card. Views from the v2 mockups replace this in M5. -->
<script lang="ts">
  import { appInfo, CoreError } from "./lib/api/client";
  import TitleBar from "./lib/components/TitleBar.svelte";
  import Logo from "./lib/components/Logo.svelte";
  import DevPlay from "./lib/components/DevPlay.svelte";
  import { errorMessage, t } from "./lib/i18n";

  const info = appInfo();
</script>

<div class="window">
  <TitleBar />
  <main>
    <section class="card">
      <div class="head">
        <Logo size={48} />
        <div>
          <h1 class="t-display-lg">{t("m0.title")}</h1>
          <p>{t("m0.lead")}</p>
        </div>
      </div>
      {#await info then i}
        {#if i}
          <dl>
            <dt>{t("m0.version")}</dt>
            <dd>{i.version} · core {i.coreVersion} · {i.os}</dd>
            <dt>{t("m0.dataDir")}</dt>
            <dd class="mono">{i.dataDir ?? "—"}</dd>
            <dt>{t("m0.catalog")}</dt>
            <dd class="mono">{i.catalogUrl}</dd>
            <dt>{t("m0.keys")}</dt>
            <dd class="mono">{i.catalogKeyIds.length ? i.catalogKeyIds.join(", ") : t("m0.noKeys")}</dd>
          </dl>
          <DevPlay />
        {:else}
          <p class="muted">{t("m0.browser")}</p>
        {/if}
      {:catch e}
        <p class="error">{e instanceof CoreError ? errorMessage(e.code) : String(e)}</p>
      {/await}
    </section>
  </main>
</div>

<style>
  .window {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  main {
    flex: 1;
    display: grid;
    place-items: center;
    background: var(--color-bg-surface);
  }
  .card {
    width: min(640px, 90%);
    padding: var(--space-6);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-card);
  }
  .head {
    display: flex;
    gap: var(--space-5);
    align-items: center;
    margin-bottom: var(--space-5);
  }
  h1 {
    margin: 0 0 var(--space-2);
  }
  p {
    margin: 0;
    color: var(--color-text-secondary);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-2) var(--space-5);
    margin: 0;
  }
  dt {
    color: var(--color-text-muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .mono {
    font-family: var(--font-family-mono);
    font-size: var(--font-size-sm);
  }
  .muted {
    color: var(--color-text-muted);
  }
  .error {
    color: var(--color-state-danger);
  }
</style>
