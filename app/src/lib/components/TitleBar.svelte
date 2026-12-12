<!-- Custom title bar (V-xx TitleBar, mockup TitleBar.dc.html): drag region + window buttons. -->
<script lang="ts">
  import { windowControls } from "../api/client";
  import { t } from "../i18n";
  import Logo from "./Logo.svelte";
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <Logo size={18} />
    <span class="word">Blop</span>
    <span class="sub">Launcher{import.meta.env.DEV ? " · DEV" : ""}</span>
  </div>
  <div class="controls">
    <button aria-label={t("titlebar.minimize")} onclick={windowControls.minimize}>
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6h8" stroke="currentColor" stroke-width="1.2" /></svg>
    </button>
    <button aria-label={t("titlebar.maximize")} onclick={windowControls.toggleMaximize}>
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"
        ><rect x="2.5" y="2.5" width="7" height="7" fill="none" stroke="currentColor" stroke-width="1.2" /></svg
      >
    </button>
    <button class="close" aria-label={t("titlebar.close")} onclick={windowControls.close}>
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"
        ><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.2" /></svg
      >
    </button>
  </div>
</header>

<style>
  .titlebar {
    height: var(--layout-titlebar-height);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--space-3);
    background: var(--color-bg-base);
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .word {
    font-family: var(--font-family-display);
    font-weight: 700;
    font-size: 15px;
    letter-spacing: 0.5px;
  }
  .sub {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .controls {
    display: flex;
    height: 100%;
  }
  button {
    width: 46px;
    height: 100%;
    border: 0;
    background: transparent;
    color: var(--color-text-secondary);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: background var(--motion-duration-fast) var(--motion-easing-standard);
  }
  button:hover {
    background: var(--color-bg-elevated);
    color: var(--color-text-primary);
  }
  button.close:hover {
    background: var(--color-state-danger);
  }
</style>
