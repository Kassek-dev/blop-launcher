<!-- Logo A "Kropla" (wiki/05-design/mockups/v2-views/Logo.dc.html). -->
<script lang="ts">
  let { size = 18 }: { size?: number } = $props();
</script>

<svg class="pixel" width={size} height={size} viewBox="0 0 12 12" aria-hidden="true">
  <g fill="var(--color-accent-500)">
    <rect x="5" y="0" width="2" height="1" /><rect x="4" y="1" width="4" height="1" /><rect x="3" y="2" width="6" height="1" />
    <rect x="2" y="3" width="8" height="1" /><rect x="1" y="4" width="10" height="2" /><rect x="0" y="6" width="12" height="4" />
  </g>
  <g fill="var(--color-accent-600)"><rect x="1" y="10" width="10" height="1" /><rect x="2" y="11" width="8" height="1" /></g>
  <g fill="var(--color-accent-300)"><rect x="3" y="3" width="1" height="1" /><rect x="2" y="4" width="1" height="2" /></g>
  <g fill="var(--color-text-on-accent)"><rect x="3" y="6" width="2" height="2" /><rect x="7" y="6" width="2" height="2" /></g>
</svg>
