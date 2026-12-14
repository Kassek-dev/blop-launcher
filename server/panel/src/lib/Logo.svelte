<script lang="ts">
  let { size = 28 }: { size?: number } = $props();
</script>

<img src="/icon.svg" width={size} height={size} alt="" style="image-rendering: pixelated" />
