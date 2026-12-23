<!-- Copy of app/src/lib/components/Skin3D.svelte (the panel is built without the launcher's node_modules).
     F-62: the player in 3D (skinview3d, MIT): drag to turn, an animation to choose, cape or elytra. Without a skin a
     plain figure in the launcher's colours (as SkinPreview). "Reduce motion" stops the animation. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { IdleAnimation, type PlayerAnimation, RunningAnimation, SkinViewer, WalkingAnimation } from "skinview3d";

  export type Pose = "idle" | "walk" | "run" | "still";

  let {
    src,
    slim = false,
    cape = null,
    elytra = false,
    pose = "idle",
    width = 260,
    height = 360,
    label = "",
    fallback,
  }: {
    src: string | null;
    slim?: boolean;
    cape?: string | null;
    elytra?: boolean;
    pose?: Pose;
    width?: number;
    height?: number;
    label?: string;
    /** Shown without WebGL. */
    fallback?: Snippet;
  } = $props();

  let canvas: HTMLCanvasElement;
  let viewer: SkinViewer | null = $state(null);
  let failed = $state(false);
  const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  /** 64×64 texture of the default look: skin-coloured head and hands, green shirt, blue trousers. */
  function defaultSkin(): string {
    const c = document.createElement("canvas");
    c.width = c.height = 64;
    const x = c.getContext("2d")!;
    const fill = (col: string, a: number, b: number, w: number, h: number) => ((x.fillStyle = col), x.fillRect(a, b, w, h));
    fill("#c58c5f", 0, 0, 32, 16); // head
    fill("#4a3021", 8, 0, 16, 8); // hair on top
    fill("#4a3021", 0, 8, 32, 2);
    fill("#ffffff", 9, 12, 2, 1);
    fill("#2a4fa8", 10, 12, 1, 1);
    fill("#ffffff", 13, 12, 2, 1);
    fill("#2a4fa8", 13, 12, 1, 1);
    fill("#8e5a3c", 11, 14, 2, 1);
    fill("#1f8f4e", 16, 16, 24, 16); // body
    fill("#1f8f4e", 40, 16, 16, 7); // right arm sleeve
    fill("#c58c5f", 40, 23, 16, 9);
    fill("#1f8f4e", 32, 48, 16, 7); // left arm
    fill("#c58c5f", 32, 55, 16, 9);
    fill("#2c3a66", 0, 16, 16, 16); // right leg
    fill("#2c3a66", 16, 48, 16, 16); // left leg
    return c.toDataURL("image/png");
  }

  function animation(p: Pose): PlayerAnimation | null {
    if (reduced || p === "still") return null;
    if (p === "walk") return new WalkingAnimation();
    if (p === "run") return new RunningAnimation();
    return new IdleAnimation();
  }

  onMount(() => {
    try {
      const v = new SkinViewer({ canvas, width, height, zoom: 0.85 });
      v.controls.enableZoom = false;
      v.controls.enablePan = false;
      v.fov = 40;
      // Slightly turned, so it reads as 3D at first sight.
      v.playerObject.rotation.y = -0.45;
      viewer = v;
    } catch {
      failed = true; // no WebGL
    }
    return () => viewer?.dispose();
  });

  $effect(() => {
    const v = viewer;
    if (!v) return;
    const url = src ?? defaultSkin();
    void v.loadSkin(url, { model: slim ? "slim" : "default" });
  });
  $effect(() => {
    const v = viewer;
    if (!v) return;
    if (cape) void v.loadCape(cape, { backEquipment: elytra ? "elytra" : "cape" });
    else v.resetCape();
  });
  $effect(() => {
    const v = viewer;
    if (v) v.animation = animation(pose);
  });
  $effect(() => {
    viewer?.setSize(width, height);
  });
</script>

{#if failed}{@render fallback?.()}{/if}
<canvas bind:this={canvas} class:hidden={failed} title={label} aria-hidden="true" style:width="{width}px" style:height="{height}px"></canvas>

<style>
  canvas {
    cursor: grab;
    touch-action: none;
    display: block;
  }
  canvas:active {
    cursor: grabbing;
  }
  .hidden {
    display: none;
  }
</style>
