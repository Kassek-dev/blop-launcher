<!-- Front view of a skin (F-22): head, body, arms, legs and their overlay layers, drawn pixel by pixel. -->
<script lang="ts">
  let { src, slim = false, scale = 8 }: { src: string | null; slim?: boolean; scale?: number } = $props();

  let canvas: HTMLCanvasElement;

  // [sx, sy, w, h, dx, dy]; arm width 3 for slim models. Legacy 64×32 skins mirror the right limbs.
  function parts(legacy: boolean, arm: number) {
    const base = [
      [8, 8, 8, 8, 4, 0],
      [20, 20, 8, 12, 4, 8],
      [44, 20, arm, 12, 4 - arm, 8],
      [4, 20, 4, 12, 4, 20],
      ...(legacy ? [] : [[36, 52, arm, 12, 12, 8], [20, 52, 4, 12, 8, 20]]),
    ];
    const over = [
      [40, 8, 8, 8, 4, 0],
      ...(legacy ? [] : [[20, 36, 8, 12, 4, 8], [44, 36, arm, 12, 4 - arm, 8], [52, 52, arm, 12, 12, 8], [4, 36, 4, 12, 4, 20], [4, 52, 4, 12, 8, 20]]),
    ];
    return { base, over };
  }

  $effect(() => {
    // Read the props synchronously: values used only inside img.onload would not be tracked, so switching
    // classic ↔ slim with the same texture URL would not redraw.
    const arm = slim ? 3 : 4;
    const url = src;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, 16, 32);
    if (!url) {
      // Default look (no skin uploaded): a plain figure in launcher colours, same as the Account mockup.
      const fill = (c: string, x: number, y: number, w: number, h: number) => ((ctx.fillStyle = c), ctx.fillRect(x, y, w, h));
      fill("#c58c5f", 4, 0, 8, 8);
      fill("#4a3021", 4, 0, 8, 2);
      fill("#ffffff", 5, 4, 2, 1);
      fill("#2a4fa8", 6, 4, 1, 1);
      fill("#ffffff", 9, 4, 2, 1);
      fill("#2a4fa8", 9, 4, 1, 1);
      fill("#8e5a3c", 7, 6, 2, 1);
      fill("#2fd66b", 4, 8, 8, 12);
      fill("#2fd66b", 0, 8, 4, 4);
      fill("#2fd66b", 12, 8, 4, 4);
      fill("#c58c5f", 0, 12, 4, 8);
      fill("#c58c5f", 12, 12, 4, 8);
      fill("#2e3540", 4, 20, 4, 12);
      fill("#232932", 8, 20, 4, 12);
      return;
    }
    const img = new Image();
    let stale = false;
    img.onload = () => {
      if (stale) return; // a newer skin or model was chosen meanwhile
      const legacy = img.naturalHeight === 32;
      const { base, over } = parts(legacy, arm);
      ctx.clearRect(0, 0, 16, 32);
      for (const [sx, sy, w, h, dx, dy] of [...base, ...over]) ctx.drawImage(img, sx, sy, w, h, dx, dy, w, h);
      if (legacy) {
        // Left arm and leg = mirrored right ones.
        for (const [sx, sy, w, h, dx, dy] of [
          [44, 20, arm, 12, 12, 8],
          [4, 20, 4, 12, 8, 20],
        ]) {
          ctx.save();
          ctx.translate(dx + w, dy);
          ctx.scale(-1, 1);
          ctx.drawImage(img, sx, sy, w, h, 0, 0, w, h);
          ctx.restore();
        }
      }
    };
    img.src = url;
    return () => (stale = true);
  });
</script>

<canvas bind:this={canvas} width="16" height="32" class="pixel" style:width="{16 * scale}px" style:height="{32 * scale}px" aria-hidden="true"></canvas>

<style>
  canvas {
    image-rendering: pixelated;
  }
</style>
