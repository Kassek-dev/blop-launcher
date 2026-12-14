<!-- Player head: the face (+ hat layer) from the player's skin (served by /api/head), as the launcher's Avatar;
     the default pixel head without a skin. -->
<script lang="ts">
  import { enc } from "./api";

  let { name, size = 28 }: { name: string; size?: number } = $props();

  let skin = $state<string | null>(null);
  let legacy = $state(false);
  $effect(() => {
    skin = null;
    if (!name) return;
    const url = `/api/head/${enc(name)}`;
    const img = new Image();
    img.onload = () => {
      legacy = img.naturalHeight === 32;
      skin = url;
    };
    img.src = url;
  });
  // Face 8×8 at (8,8), hat at (40,8) of a 64-wide skin; a 64×32 legacy skin has the same coordinates.
  const h = $derived(legacy ? 400 : 800);
  const y = $derived(legacy ? 33.333 : 14.2857);
</script>

{#if skin}
  <span class="face" style:width="{size}px" style:height="{size}px" aria-hidden="true">
    <span style:background-image="url({skin})" style:background-size="800% {h}%" style:background-position="14.2857% {y}%"></span>
    <span style:background-image="url({skin})" style:background-size="800% {h}%" style:background-position="71.4286% {y}%"></span>
  </span>
{:else}
  <svg class="face" width={size} height={size} viewBox="0 0 8 8" aria-hidden="true" shape-rendering="crispEdges">
    <rect width="8" height="8" fill="#5a3d2b" />
    <rect y="2" width="8" height="6" fill="#c69a7a" />
    <rect x="1" y="4" width="2" height="1" fill="#e9edf2" /><rect x="2" y="4" width="1" height="1" fill="#2f4a8a" />
    <rect x="5" y="4" width="2" height="1" fill="#e9edf2" /><rect x="5" y="4" width="1" height="1" fill="#2f4a8a" />
    <rect x="3" y="5" width="2" height="1" fill="#9a6a50" /><rect x="2" y="6" width="4" height="1" fill="#7a4a35" />
  </svg>
{/if}

<style>
  .face {
    position: relative;
    display: inline-block;
    flex-shrink: 0;
    border-radius: 3px;
    overflow: hidden;
  }
  .face span {
    position: absolute;
    inset: 0;
    background-repeat: no-repeat;
    image-rendering: pixelated;
  }
</style>
