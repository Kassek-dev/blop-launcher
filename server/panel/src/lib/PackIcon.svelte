<!-- Copy of app/src/lib/components/PackIcon.svelte (only the import path differs; PackIcon.test.ts keeps them equal):
     importing the launcher's .svelte would make svelte-check load the launcher's svelte.config.js. -->
<!-- Pack icon: the catalog's (pixelated), otherwise a pixel item generated from the pack id (F-41) on a tinted tile.
     The item hops and glints when the icon or its parent (the sidebar button) is hovered. -->
<script lang="ts">
  import { packIcon } from "../../../../app/src/lib/design/packIcon";

  let { id, src = null, size = 48 }: { id: string; src?: string | null; size?: number } = $props();
  const art = $derived(packIcon(id));
  // 40 px item in a 48 px tile (2.5 px per art pixel; the SVG keeps edges crisp).
  const itemSize = $derived(Math.max(16, Math.floor((size * 0.85) / 8) * 8));
</script>

{#if src}
  <img class="icon" {src} alt="" width={size} height={size} />
{:else}
  <div
    class="icon generated"
    style:width="{size}px"
    style:height="{size}px"
    style:--tint={art.tint}
    style:--item="url(&quot;{art.url}&quot;)"
    style:--px="{itemSize / 16}px"
  >
    <div class="art" style:width="{itemSize}px" style:height="{itemSize}px">
      <img src={art.url} alt="" width={itemSize} height={itemSize} />
      <span class="shine"></span>
    </div>
  </div>
{/if}

<style>
  .icon {
    border-radius: var(--radius-lg);
    display: block;
    flex-shrink: 0;
    image-rendering: pixelated;
    object-fit: cover;
  }
  .generated {
    display: flex;
    align-items: center;
    justify-content: center;
    background:
      radial-gradient(circle at 30% 25%, color-mix(in srgb, var(--tint) 28%, transparent), transparent 70%),
      var(--color-bg-elevated);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--tint) 18%, transparent);
  }
  .art {
    position: relative;
    transition: transform 160ms steps(2, end);
  }
  .art img {
    display: block;
    image-rendering: pixelated;
    filter: drop-shadow(var(--px) var(--px) 0 #0000004d);
  }
  /* A light band sweeping across the item's own shape. */
  .shine {
    position: absolute;
    inset: 0;
    mask: var(--item) center / 100% 100% no-repeat;
    -webkit-mask: var(--item) center / 100% 100% no-repeat;
    background: linear-gradient(115deg, transparent 40%, #ffffff80 50%, transparent 60%) 150% 0 / 250% 100% no-repeat;
    opacity: 0;
    pointer-events: none;
  }
  .generated:hover .art,
  :global(:hover) > .generated .art {
    transform: translateY(calc(-1 * var(--px))) rotate(-8deg);
  }
  .generated:hover .shine,
  :global(:hover) > .generated .shine {
    animation: glint 650ms ease-out 60ms 1;
  }
  @keyframes glint {
    0% {
      opacity: 1;
      background-position: 150% 0;
    }
    100% {
      opacity: 1;
      background-position: -50% 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .art {
      transition: none;
    }
    .generated:hover .art,
    :global(:hover) > .generated .art {
      transform: none;
    }
    .generated:hover .shine,
    :global(:hover) > .generated .shine {
      animation: none;
    }
  }
</style>
