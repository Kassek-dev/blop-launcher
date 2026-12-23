<script lang="ts">
  import type { Snippet } from "svelte";
  // A modal on <dialog>: open while `open` is true; Esc or the backdrop closes it.
  let { open = $bindable(false), title, wide = false, children }: { open?: boolean; title: string; wide?: boolean; children: Snippet } = $props();
  let el: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (!el) return;
    if (open && !el.open) el.showModal();
    if (!open && el.open) el.close();
  });
</script>

<dialog bind:this={el} class:wide onclose={() => (open = false)} onclick={(e) => e.target === el && (open = false)}>
  <h3>{title}</h3>
  {@render children()}
</dialog>
