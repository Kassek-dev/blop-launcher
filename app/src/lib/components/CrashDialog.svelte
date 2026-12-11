<!-- V-09 crash dialog (mockup Crash): what happened, likely cause, log tail, next steps. Log upload (F-26) after the MVP. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type GameExited, type PackDetails, packs } from "../api/client";
  import { t, type Key } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let { exit }: { exit: GameExited } = $props();

  let details = $state<PackDetails | null>(null);
  let showLog = $state(false);
  let copied = $state(false);
  let error = $state("");
  let dialog: HTMLElement;

  const crash = $derived(exit.crash!);
  const name = $derived(app.pack(exit.packId)?.name ?? exit.packId);
  const hint = $derived(crash.hint);
  const gb = (mb: number) => `${(mb / 1024).toLocaleString(undefined, { maximumFractionDigits: 1 })} GB`;
  const memory = $derived(details ? (details.settings.memoryMb ?? details.memoryRecommendedMb) : null);
  const duration = $derived(
    exit.seconds < 60 ? t("crash.seconds", { n: exit.seconds }) : t("crash.minutes", { n: Math.round(exit.seconds / 60) }),
  );

  onMount(() => {
    dialog?.focus();
    packs
      .details(exit.packId)
      .then((d) => (details = d))
      .catch(() => {});
  });

  function close() {
    app.crash = null;
  }

  function changeRam() {
    close();
    app.route = { name: "server", id: exit.packId, tab: "settings" };
  }

  async function copyLog() {
    await navigator.clipboard.writeText(crash.tail.join("\n"));
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }
</script>

<div class="scrim" role="presentation" onkeydown={onKey}>
  <div class="dialog" bind:this={dialog} role="alertdialog" aria-modal="true" aria-labelledby="crash-title" aria-describedby="crash-desc" tabindex="-1">
    <div class="head">
      <span class="ico" aria-hidden="true">!</span>
      <h1 id="crash-title">{t("crash.title")}</h1>
      <button class="btn sm icon x" aria-label={t("common.close")} onclick={close}>✕</button>
    </div>
    <p id="crash-desc">
      {t("crash.lead", { name, duration })}
      {#if exit.code !== null}<span class="code">({t("crash.code", { code: exit.code })})</span>{/if}
    </p>

    {#if hint}
      <div class="tip">
        {t(`crash.hint.${hint}` as Key)}
        {#if hint === "memory" && details && memory !== null && memory < details.memoryRecommendedMb}
          {t("crash.memoryCompare", { have: gb(memory), rec: gb(details.memoryRecommendedMb) })}
        {/if}
      </div>
    {:else}
      <div class="tip neutral">{t("crash.hint.none")}</div>
    {/if}

    {#if crash.crashReport}
      <div class="report">
        <span class="hint">{t("crash.report")}</span>
        <code>{crash.crashReport}</code>
      </div>
    {/if}

    {#if showLog}
      <pre class="log scroll" aria-label={t("crash.log")}>{crash.tail.join("\n") || "—"}</pre>
    {/if}
    {#if error}<p class="alert">{error}</p>{/if}

    <div class="actions">
      <button class="btn" onclick={() => (showLog = !showLog)}>{showLog ? t("crash.hideLog") : t("crash.showLog")}</button>
      {#if showLog}<button class="btn" onclick={copyLog}>{copied ? t("server.copied") : t("crash.copyLog")}</button>{/if}
      <button class="btn" onclick={() => packs.openCrashReports(exit.packId).catch((e) => (error = describe(e)))}>{t("crash.openFolder")}</button>
      <span class="grow"></span>
      {#if hint === "memory"}
        <button class="btn primary" onclick={changeRam}>{t("crash.changeRam")}</button>
      {:else if hint === "mods" || hint === "java"}
        <button
          class="btn primary"
          disabled={!!app.job || !!app.running}
          onclick={() => {
            close();
            void app.play(exit.packId, true);
          }}>{t("crash.repairPlay")}</button
        >
      {:else}
        <button
          class="btn primary"
          disabled={!!app.job || !!app.running}
          onclick={() => {
            close();
            void app.play(exit.packId);
          }}>{t("crash.playAgain")}</button
        >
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
    width: 600px;
    max-height: calc(100% - 48px);
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 16px;
    outline: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .ico {
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    background: #2a1517;
    color: var(--color-state-danger);
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--font-family-display);
    font-size: 24px;
    font-weight: 700;
  }
  h1 {
    margin: 0;
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 24px;
    line-height: 28px;
    letter-spacing: 0.02em;
  }
  .x {
    margin-left: auto;
    border-color: transparent;
    background: transparent;
  }
  p {
    margin: 0;
    font-size: var(--font-size-md);
    line-height: 20px;
    color: #c9d0da;
  }
  .code {
    color: var(--color-text-secondary);
  }
  .tip {
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: #2a2210;
    border: 1px solid #4a3a14;
    font-size: var(--font-size-sm);
    line-height: 18px;
    color: #f5d38a;
  }
  .tip.neutral {
    background: var(--color-bg-elevated);
    border-color: var(--color-border-default);
    color: #c9d0da;
  }
  .report {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  code {
    padding: 8px 10px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    font-family: var(--font-family-mono);
    font-size: var(--font-size-sm);
    user-select: text;
    overflow-wrap: anywhere;
  }
  .log {
    margin: 0;
    max-height: 220px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-base);
    border: 1px solid var(--color-border-default);
    font-family: var(--font-family-mono);
    font-size: 11px;
    line-height: 16px;
    color: #c9d0da;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .actions {
    display: flex;
    gap: 10px;
    align-items: center;
    flex-wrap: wrap;
    margin-top: 4px;
  }
  .grow {
    flex: 1;
  }
  .alert {
    margin: 0;
  }
</style>
