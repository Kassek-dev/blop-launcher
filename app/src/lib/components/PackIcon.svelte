<!-- Pack icon: the catalog's (pixelated), otherwise a pixel ore block generated from the pack id (F-41). -->
<script lang="ts">
  import { packIcon } from "../design/packIcon";

  let { id, src = null, size = 48 }: { id: string; src?: string | null; size?: number } = $props();
  const url = $derived(src ?? packIcon(id));
</script>

<img class="icon" src={url} alt="" width={size} height={size} />

<style>
  .icon {
    border-radius: var(--radius-lg);
    display: block;
    flex-shrink: 0;
    image-rendering: pixelated;
    object-fit: cover;
  }
</style>
