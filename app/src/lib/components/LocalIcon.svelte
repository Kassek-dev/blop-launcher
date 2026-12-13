<!-- Local pack icon (F-44): the player's PNG, or a generated item from its seed (same art as F-41 server icons). -->
<script lang="ts">
  import type { LocalSummary } from "../api/client";
  import PackIcon from "./PackIcon.svelte";

  let { pack, size = 48 }: { pack: Pick<LocalSummary, "id" | "iconSeed" | "iconImage">; size?: number } = $props();
</script>

<PackIcon id={pack.iconSeed ?? pack.id} src={pack.iconImage} {size} />
