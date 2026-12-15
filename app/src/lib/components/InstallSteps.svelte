<!-- V-05 details: steps of preparing a server (phases from JobProgress) with cancel. -->
<script lang="ts">
  import type { PackDetails } from "../api/client";
  import { t, type Key } from "../i18n";
  import { app } from "../state/app.svelte";

  let { details }: { details: PackDetails } = $props();

  const all = ["catalog", "java", "game", "loader", "mods", "launch"] as const;
  const phases = $derived(app.job?.filesOnly ? all.slice(0, -1) : all);
  const progress = $derived(app.job?.progress ?? null);
  const current = $derived(progress ? all.indexOf(progress.phase as (typeof all)[number]) : 0);
  const title = $derived(
    !details.installedVersion
      ? t("install.installing", { version: details.version })
      : details.installedVersion !== details.version
        ? t("install.updating", { version: details.version })
        : t("install.checking"),
  );
</script>

<section class="panel steps" aria-live="polite">
  <h2>{title}</h2>
  {#each phases as ph, i (ph)}
    {@const state = i < current ? "done" : i === current ? "now" : "todo"}
    <div class="step {state}">
      <span class="mark">
        {#if state === "done"}✓{:else if state === "now"}<span class="pulse"></span>{/if}
      </span>
      <span>{t(`phase.${ph}` as Key)}</span>
      {#if state === "now" && progress && progress.total > 1}
        <span class="num count">{progress.done} / {progress.total}</span>
      {/if}
    </div>
  {/each}
  {#if progress?.phase !== "launch"}
    <div><button class="btn" onclick={() => app.cancel()}>{t("packs.cancel")}</button></div>
  {/if}
</section>

<style>
  .steps {
    max-width: 560px;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font-size: var(--font-size-lg);
    font-weight: 600;
  }
  .step {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: var(--font-size-md);
  }
  .step.todo {
    color: var(--color-text-secondary);
  }
  .step.now {
    font-weight: 600;
  }
  .mark {
    width: 20px;
    height: 20px;
    border-radius: var(--radius-pill);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    border: 2px solid var(--color-border-strong);
    font-size: 12px;
    font-weight: 700;
  }
  .done .mark {
    border: 0;
    background: var(--color-accent-500);
    color: var(--color-text-on-accent);
  }
  .now .mark {
    border-color: var(--color-accent-500);
  }
  .pulse {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--color-accent-500);
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }
  .count {
    margin-left: auto;
    color: var(--color-text-secondary);
    font-weight: 400;
  }
</style>
