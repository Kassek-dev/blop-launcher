<!-- Server banner / card art: the catalog banner (verified by sha256) or a drawn pixel landscape seeded by the id. -->
<script lang="ts">
  let { id, src = null, sun = true }: { id: string; src?: string | null; sun?: boolean } = $props();

  // Palettes from the v2 mockups (Survival, Przygoda, Kreatywny).
  const palettes = [
    { sky: "#1d3346", far: "#24493a", near: "#2a5443", grass: "#4cb944", dirt: "#6b4a2f", sun: "#f5d76e" },
    { sky: "#2a1d2e", far: "#3a2a3a", near: "#45304a", grass: "#8a5a36", dirt: "#3a2a22", sun: "#f5b83d" },
    { sky: "#1a2f3a", far: "#1f3d4a", near: "#25495a", grass: "#3f8f8a", dirt: "#3f4855", sun: "#8af0ac" },
  ];
  const hash = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7);
  const seed = $derived(hash(id));
  const p = $derived(palettes[seed % palettes.length]);
  // Hills: [left%, width%, height%] from the seed.
  const hills = $derived(
    Array.from({ length: 5 }, (_, i) => {
      const r = (seed >>> (i * 3)) & 7;
      return { left: i * 22 - 4, width: 26 + r, height: 46 + r * 6, near: i % 2 === 1 };
    }),
  );
</script>

<div class="art" aria-hidden="true" style:background={p.sky}>
  {#if src}
    <img {src} alt="" />
  {:else}
    {#if sun}<div class="sun" style:background={p.sun} style:left="{70 + (seed % 12)}%"></div>{/if}
    {#each hills as h, i (i)}
      <div class="hill" style:left="{h.left}%" style:width="{h.width}%" style:height="{h.height}%" style:background={h.near ? p.near : p.far}></div>
    {/each}
    <div class="ground" style:background={p.dirt}><div class="grass" style:background={p.grass}></div></div>
  {/if}
</div>

<style>
  .art {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .sun {
    position: absolute;
    top: 12%;
    width: max(16px, 3.5%);
    aspect-ratio: 1;
  }
  .hill {
    position: absolute;
    bottom: 0;
  }
  .ground {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 28%;
  }
  .grass {
    height: max(6px, 14%);
  }
</style>
