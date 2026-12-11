<!-- Pixel ground strip at the bottom of the Welcome / Login screens (mockups v2). -->
<script lang="ts">
  let { height = 120 }: { height?: number } = $props();
</script>

<div class="ground" aria-hidden="true" style:height="{height}px">
  <div style="left: 0; width: 27%; height: 60%; background: #1b3a2a"></div>
  <div style="left: 23%; width: 30%; height: 80%; background: #1f4230"></div>
  <div style="left: 50%; width: 25%; height: 53%; background: #1b3a2a"></div>
  <div style="left: 72%; width: 28%; height: 73%; background: #1f4230"></div>
  <div style="left: 0; right: 0; height: 27%; background: #241a12"></div>
  <div style="left: 0; right: 0; bottom: 27%; height: 8px; background: #2a6b2c"></div>
</div>

<style>
  .ground {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    pointer-events: none;
  }
  .ground > div {
    position: absolute;
    bottom: 0;
  }
</style>
