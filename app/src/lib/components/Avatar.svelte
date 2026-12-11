<!-- Player avatar: the face (+ hat layer) cut from the player's skin (F-22); default pixel head without one. -->
<script lang="ts">
  import { app } from "../state/app.svelte";

  let { size = 40, id }: { size?: number; id?: string } = $props();

  const pid = $derived(id ?? app.myId);
  const skin = $derived(pid ? app.skins[pid] : null);

  // Face 8×8 at (8,8), hat at (40,8) of a 64-wide skin; a 64×32 legacy skin has the same coordinates.
  let legacy = $state(false);
  $effect(() => {
    if (!skin) return;
    const img = new Image();
    img.onload = () => (legacy = img.naturalHeight === 32);
    img.src = skin;
  });
  const h = $derived(legacy ? 400 : 800);
  const y = $derived(legacy ? 33.333 : 14.2857);
</script>

{#if skin}
  <span class="face" style:width="{size}px" style:height="{size}px" aria-hidden="true">
    <span style:background-image="url({skin})" style:background-size="800% {h}%" style:background-position="14.2857% {y}%"></span>
    <span style:background-image="url({skin})" style:background-size="800% {h}%" style:background-position="71.4286% {y}%"></span>
  </span>
{:else}
  <svg class="pixel" width={size} height={size} viewBox="0 0 8 8" aria-hidden="true">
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
    border-radius: 2px;
    overflow: hidden;
  }
  .face span {
    position: absolute;
    inset: 0;
    background-repeat: no-repeat;
    image-rendering: pixelated;
  }
</style>
