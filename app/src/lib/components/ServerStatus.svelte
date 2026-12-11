<!-- F-19 status line: dot + "5/20 online" / "Offline" / "…". -->
<script lang="ts">
  import { t } from "../i18n";
  import type { Status } from "../state/app.svelte";

  let { status, long = false }: { status: Status | undefined; long?: boolean } = $props();
</script>

{#if status === "loading" || status === undefined}
  <span class="st muted"><span class="dot"></span>{t("status.checking")}</span>
{:else if status === null}
  <span class="st muted"><span class="dot"></span>{t("status.noServer")}</span>
{:else if status.online}
  <span class="st"
    ><span class="dot on"></span>{long
      ? t("status.onlineLong", { n: status.players, max: status.maxPlayers })
      : t("status.online", { n: status.players, max: status.maxPlayers })}</span
  >
{:else}
  <span class="st muted"><span class="dot"></span>{t("status.offline")}</span>
{/if}

<style>
  .st {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-variant-numeric: tabular-nums;
  }
  .muted {
    color: var(--color-text-secondary);
  }
</style>
