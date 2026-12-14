<!-- ADR-0013 "Zaproś" without a system tray (the tray menu is the usual place): next to an online friend while we
     play (a server pack, or since 0.7.0 a local pack with a server address), unless they already play with us. -->
<script lang="ts">
  import type { FriendView } from "../api/client";
  import { t } from "../i18n";
  import { app } from "../state/app.svelte";

  let { friend }: { friend: FriendView } = $props();
  let sending = $state(false);

  const show = $derived(
    !app.tray &&
      !!app.running &&
      friend.status !== "offline" &&
      !(friend.packId === app.running && friend.join === "ok") &&
      // A local pack (0.7.0): not a friend who already plays the same mods.
      !(friend.local && friend.matchingLocal && app.running === `local:${friend.matchingLocal}`),
  );

  async function send() {
    sending = true;
    try {
      await app.inviteFriend(friend);
    } finally {
      sending = false;
    }
  }
</script>

{#if show}
  <button
    class="btn sm"
    disabled={sending}
    title={t("join.inviteTitle", { name: friend.name })}
    aria-label={t("join.inviteTitle", { name: friend.name })}
    onclick={send}>{t("join.invite")}</button
  >
{/if}
