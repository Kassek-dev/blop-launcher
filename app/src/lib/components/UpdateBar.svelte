<!-- Launcher update strip on Start (mockup Start): downloading → info; ready → restart; .deb/AUR → link to the release. -->
<script lang="ts">
  import { openUrl, updates } from "../api/client";
  import { t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let busy = $state(false);
  const u = $derived(app.update);

  async function restart() {
    busy = true;
    try {
      await updates.restart();
    } catch (e) {
      app.notice = { text: describe(e), kind: "error" };
      busy = false;
    }
  }
</script>

{#if u?.available && (u.ready || u.downloading || u.kind === "system")}
  <div class="bar" role="status">
    <svg width="16" height="16" viewBox="0 0 8 8" class="pixel" aria-hidden="true"
      ><path fill="var(--color-accent-500)" d="M3 0h2v4h2v1H6v1H5v1H3V6H2V5H1V4h2z" /><path fill="var(--color-accent-500)" d="M0 7h8v1H0z" /></svg
    >
    <span>
      <strong>Blop Launcher {u.available}</strong>
      {u.ready ? t("update.ready") : u.downloading ? t("update.downloading") : t("update.system")}
    </span>
    <span class="grow"></span>
    <button class="link muted" onclick={() => openUrl(`${u.releasesUrl}/tag/v${u.available}`)}>{t("update.whatsNew")}</button>
    {#if u.ready}
      <button class="btn sm primary" disabled={busy || !!app.job} onclick={restart}>{t("update.restart")}</button>
    {/if}
  </div>
{/if}

<style>
  .bar {
    height: 40px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 40px;
    background: #13241a;
    border-bottom: 1px solid #1f4230;
    font-size: var(--font-size-sm);
  }
  strong {
    font-weight: 600;
  }
  .grow {
    flex: 1;
  }
  .btn.sm {
    height: 28px;
  }
</style>
