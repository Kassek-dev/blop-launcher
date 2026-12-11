<!-- Developer panel (M1–M2): run vanilla as the signed-in player, optionally joining a server; replaced by GRAJ in M3/M5. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { JobProgress } from "../api/bindings";
  import { CoreError, devPlayVanilla, inTauri, jobCancel, onJobProgress } from "../api/client";
  import { errorMessage, t, type Key } from "../i18n";

  let server = $state("localhost:25565");
  let busy = $state(false);
  let progress = $state<JobProgress | null>(null);
  let message = $state("");
  let failed = $state(false);

  const unlisten = onJobProgress((p) => (progress = p));
  onDestroy(() => void unlisten.then((u) => u()));

  const percent = $derived(progress && progress.total ? Math.round((progress.done / progress.total) * 100) : 0);
  const speed = $derived(((progress?.bytesPerSec ?? 0) / 1e6).toFixed(1));

  async function play() {
    busy = true;
    failed = false;
    message = "";
    progress = null;
    try {
      const run = devPlayVanilla("1.21.4", server.trim() || null);
      const code = await run;
      message = `${t("dev.exited")}: ${code ?? "—"}`;
    } catch (e) {
      failed = true;
      message = e instanceof CoreError ? `${errorMessage(e.code)} (${e.message})` : String(e);
    } finally {
      busy = false;
      progress = null;
    }
  }
</script>

<section class="dev">
  <div class="row">
    <label>
      <span>{t("dev.server")}</span>
      <input bind:value={server} disabled={busy} />
    </label>
    <button class="play t-display-md" onclick={play} disabled={busy || !inTauri}>{t("dev.play")}</button>
    {#if busy && progress?.phase !== "launch"}
      <button class="ghost" onclick={() => jobCancel()}>{t("dev.cancel")}</button>
    {/if}
  </div>
  {#if busy && progress}
    <div class="status">
      <span>{t(`phase.${progress.phase}` as Key)}</span>
      {#if progress.phase === "launch" && progress.done === 1}
        <span>{t("dev.running")}</span>
      {:else}
        <span class="mono">{progress.done}/{progress.total} · {speed} MB/s</span>
      {/if}
    </div>
    <div class="bar"><div class="fill" style:width="{percent}%"></div></div>
  {/if}
  {#if message}
    <p class:error={failed}>{message}</p>
  {/if}
</section>

<style>
  .dev {
    margin-top: var(--space-5);
    padding-top: var(--space-5);
    border-top: 1px solid var(--color-border-subtle);
    display: grid;
    gap: var(--space-3);
  }
  .row {
    display: flex;
    gap: var(--space-3);
    align-items: end;
  }
  label {
    display: grid;
    gap: var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }
  input {
    width: 160px;
    height: 40px;
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border-default);
    border-radius: var(--radius-md);
    background: var(--color-bg-surface);
    color: var(--color-text-primary);
    font: inherit;
    user-select: text;
  }
  button {
    height: 40px;
    padding: 0 var(--space-4);
    border-radius: var(--radius-md);
    border: 0;
    cursor: pointer;
  }
  .play {
    flex: 1;
    font-size: 18px;
    background: var(--color-accent-500);
    color: var(--color-text-on-accent);
    box-shadow: var(--shadow-play-glow);
  }
  .play:hover:not(:disabled) {
    background: var(--color-accent-400);
  }
  .play:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .ghost {
    background: transparent;
    border: 1px solid var(--color-border-strong);
    color: var(--color-text-secondary);
  }
  .status {
    display: flex;
    justify-content: space-between;
    color: var(--color-text-secondary);
    font-size: var(--font-size-sm);
  }
  .mono {
    font-family: var(--font-family-mono);
  }
  .bar {
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--color-bg-surface);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--color-accent-500);
    transition: width var(--motion-duration-fast) linear;
  }
  p {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .error {
    color: var(--color-state-danger);
  }
</style>
