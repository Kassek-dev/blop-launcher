<!-- Player avatar: default pixel head (skins come with the account view after the MVP). -->
<script lang="ts">
  let { size = 40 }: { size?: number } = $props();
</script>

<svg class="pixel" width={size} height={size} viewBox="0 0 8 8" aria-hidden="true">
  <rect width="8" height="8" fill="#5a3d2b" />
  <rect y="2" width="8" height="6" fill="#c69a7a" />
  <rect x="1" y="4" width="2" height="1" fill="#e9edf2" /><rect x="2" y="4" width="1" height="1" fill="#2f4a8a" />
  <rect x="5" y="4" width="2" height="1" fill="#e9edf2" /><rect x="5" y="4" width="1" height="1" fill="#2f4a8a" />
  <rect x="3" y="5" width="2" height="1" fill="#9a6a50" /><rect x="2" y="6" width="4" height="1" fill="#7a4a35" />
</svg>
