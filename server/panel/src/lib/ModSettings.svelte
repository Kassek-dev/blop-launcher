<!-- Where a mod goes (players, game server, both) and whether players may turn it off: adding and changing a mod. -->
<script lang="ts">
  let {
    side = $bindable(""),
    optional = $bindable(false),
    off = $bindable(false),
    description = $bindable(""),
    auto,
    autoFrom = "Modrinth",
    id = "side",
  }: {
    /** "" = Modrinth's. */
    side?: string;
    optional?: boolean;
    off?: boolean;
    description?: string;
    /** Modrinth's side (or what the mod file says); null = nothing known. */
    auto: string | null;
    /** Where `auto` comes from, for the first option. */
    autoFrom?: string;
    id?: string;
  } = $props();

  const NAMES: Record<string, string> = { both: "gracze i serwer gry", client: "tylko gracze", server: "tylko serwer gry" };
  const effective = $derived(side || auto || "both");
  $effect(() => {
    if (effective === "server") optional = false;
  });
</script>

<div class="field">
  <label for={id}>Gdzie</label>
  <select {id} class="input" bind:value={side}>
    {#if auto}<option value="">Według {autoFrom} ({NAMES[auto]})</option>{/if}
    <option value="both">Gracze i serwer gry</option>
    <option value="client">Tylko gracze</option>
    <option value="server">Tylko serwer gry</option>
  </select>
</div>
{#if effective !== "server"}
  <label class="row"><input type="checkbox" bind:checked={optional} /> Gracz może go wyłączyć</label>
  {#if optional}
    <label class="row"><input type="checkbox" bind:checked={off} /> Domyślnie wyłączony</label>
    {#if off && effective === "both"}<span class="small muted">Domyślnie wyłączonego moda nie dostaje też serwer gry.</span>{/if}
    <input class="input" placeholder="Opis dla graczy (opcjonalnie)" aria-label="Opis dla graczy" bind:value={description} maxlength="200" />
  {/if}
{/if}
