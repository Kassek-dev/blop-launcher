<!-- ADR-0013 "Dołącz": next to a friend who plays; active only when they are on their pack's server and we are not playing. -->
<script lang="ts">
  import type { FriendView } from "../api/client";
  import { t, type Key } from "../i18n";
  import { app } from "../state/app.svelte";

  let { friend, small = false }: { friend: FriendView; small?: boolean } = $props();

  const reason = $derived.by((): string | null => {
    if (app.running || app.job) return t("join.closeGame");
    if (!friend.packId || !app.pack(friend.packId)) return t("join.notInCatalog");
    if (friend.join && friend.join !== "ok") return t(`join.state.${friend.join}` as Key);
    if (!friend.join) return t("join.state.unknown");
    return null;
  });
</script>

{#if friend.status === "playing"}
  <button
    class="btn sm"
    class:primary={!reason}
    class:tiny={small}
    disabled={!!reason}
    title={reason ?? t("join.title", { name: friend.name })}
    aria-label={t("join.title", { name: friend.name })}
    onclick={() => app.join(friend.packId!)}>{t("join.button")}</button
  >
{/if}

<style>
  .tiny {
    height: 24px;
    padding: 0 8px;
    font-size: var(--font-size-xs);
  }
</style>
