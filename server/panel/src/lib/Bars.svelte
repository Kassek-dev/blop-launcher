<script lang="ts">
  // Bar chart of player counts (samples every 5 min, grouped into `buckets`).
  let { values, height = 180, labels = ["", ""] }: { values: number[]; height?: number; labels?: [string, string] } = $props();
  // An even top so the middle tick is a whole number.
  const max = $derived(Math.max(2, Math.ceil(Math.max(0, ...values) / 2) * 2));
  const ticks = $derived([max, max / 2, 0]);
</script>

<div class="wrap" style="height: {height}px">
  <div class="axis">
    {#each ticks as t}<span>{t}</span>{/each}
  </div>
  <div class="bars" role="img" aria-label="Wykres liczby graczy">
    {#each values as v, i (i)}
      <div class="bar" style="height: {(v / max) * 100}%" title={String(v)}></div>
    {/each}
  </div>
</div>
<div class="lab"><span>{labels[0]}</span><span>{labels[1]}</span></div>

<style>
  .wrap {
    display: flex;
    gap: 10px;
  }
  .axis {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    font-size: 12px;
    color: var(--color-text-secondary);
    width: 20px;
  }
  .bars {
    flex: 1;
    display: flex;
    align-items: flex-end;
    gap: 4px;
    border-top: 1px solid var(--color-border-subtle);
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .bar {
    flex: 1;
    min-height: 2px;
    background: var(--color-accent-500);
    border-radius: 2px 2px 0 0;
  }
  .lab {
    display: flex;
    justify-content: space-between;
    margin-left: 30px;
    font-size: 12px;
    color: var(--color-text-secondary);
    margin-top: 4px;
  }
</style>
