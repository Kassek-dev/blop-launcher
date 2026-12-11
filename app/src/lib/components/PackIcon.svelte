<!-- Server icon: catalog icon (pixelated) or a pixel tile with the first letter. -->
<script lang="ts">
  let { name, src = null, size = 48 }: { name: string; src?: string | null; size?: number } = $props();
  const colors = ["#2a5443", "#45304a", "#25495a", "#5a4a2a", "#2a3f5a"];
  const bg = $derived(colors[[...name].reduce((h, c) => h + c.charCodeAt(0), 0) % colors.length]);
</script>

{#if src}
  <img class="icon pixel" {src} alt="" width={size} height={size} />
{:else}
  <span class="icon tile" style:width="{size}px" style:height="{size}px" style:background={bg} style:font-size="{Math.round(size * 0.5)}px"
    >{name.trim().charAt(0).toUpperCase()}</span
  >
{/if}

<style>
  .icon {
    border-radius: var(--radius-lg);
    display: block;
    flex-shrink: 0;
  }
  img {
    image-rendering: pixelated;
    object-fit: cover;
  }
  .tile {
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--font-family-display);
    font-weight: 700;
    color: var(--color-text-primary);
    box-shadow: inset 0 -4px 0 #00000040;
  }
</style>
