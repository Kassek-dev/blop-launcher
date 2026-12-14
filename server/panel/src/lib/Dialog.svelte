<script lang="ts">
  import type { Snippet } from "svelte";
  // A modal on <dialog>: open while `open` is true; Esc or the backdrop closes it.
  let { open = $bindable(false), title, children }: { open?: boolean; title: string; children: Snippet } = $props();
  let el: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (!el) return;
    if (open && !el.open) el.showModal();
    if (!open && el.open) el.close();
  });
</script>

<dialog bind:this={el} onclose={() => (open = false)} onclick={(e) => e.target === el && (open = false)}>
  <h3>{title}</h3>
  {@render children()}
</dialog>
