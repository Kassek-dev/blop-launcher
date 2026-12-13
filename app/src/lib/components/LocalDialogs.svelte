<!-- V-12 dialogs (mockup LocalDialogs): rename + icon (F-44), duplicate (F-42), delete with what is lost (ADR-0010 p. 19). -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { type LocalDetails, type LocalStats, local } from "../api/client";
  import { iconFromFile, randomIconSeed } from "../design/packIcon";
  import { formatBytes, t } from "../i18n";
  import { app, describeLocal } from "../state/app.svelte";
  import PackIcon from "./PackIcon.svelte";

  let { which, details, onClose }: { which: "appearance" | "duplicate" | "delete"; details: LocalDetails; onClose: (changed: boolean) => void } = $props();

  const pack = $derived(details.pack);
  // Initial values from the pack when the dialog opens (it is recreated for every opening).
  const init = untrack(() => ({ which, pack: details.pack }));
  let name = $state(init.which === "duplicate" ? t("local.copyName", { name: init.pack.name }) : init.pack.name);
  // Eight icons to pick from: the current one first, then random ones (dice = a new set).
  const first = init.pack.iconSeed ?? randomIconSeed();
  let seeds = $state<string[]>([first, ...Array.from({ length: 7 }, randomIconSeed)]);
  let seed = $state<string | null>(init.pack.iconImage ? null : first);
  let image = $state<string | null>(null);
  let worlds = $state(false);
  let stats = $state<LocalStats | null>(null);
  let busy = $state(false);
  let error = $state("");
  let fileInput: HTMLInputElement | undefined = $state();
  let dialog: HTMLElement;

  onMount(() => {
    dialog?.focus();
    if (which !== "appearance") local.stats(pack.id).then((s) => (stats = s)).catch(() => {});
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && !busy) onClose(false);
  }

  async function pickImage(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    try {
      image = await iconFromFile(f);
      seed = null;
    } catch {
      error = t("local.iconBad");
    }
  }

  async function run(f: () => Promise<void>) {
    busy = true;
    error = "";
    try {
      await f();
      await app.loadLocals();
      onClose(true);
    } catch (e) {
      error = describeLocal(e);
    } finally {
      busy = false;
    }
  }

  const save = () =>
    run(async () => {
      // Unchanged PNG icon: keep it (no seed, no new image).
      await local.setAppearance(pack.id, name.trim(), seed, seed ? null : image);
    });
  const duplicate = () =>
    run(async () => {
      const p = await local.duplicate(pack.id, name.trim(), worlds);
      app.route = { name: "local", id: p.id, tab: "overview" };
    });
  const remove = () =>
    run(async () => {
      await local.remove(pack.id);
      app.route = { name: "start" };
    });

  const nameOk = $derived(name.trim().length > 0 && name.trim().length <= 64);
</script>

<div class="scrim" role="presentation" onkeydown={onKey}>
  <div
    class="dialog"
    bind:this={dialog}
    role={which === "delete" ? "alertdialog" : "dialog"}
    aria-modal="true"
    aria-labelledby="ld-title"
    tabindex="-1"
  >
    {#if which === "delete"}
      <h1 id="ld-title">{t("local.deleteTitle", { name: pack.name })}</h1>
      <p>{t("local.deleteLead")}</p>
      {#if stats}
        <div class="stats num">
          <div class="stat"><div class="sl">{t("local.worlds")}</div><div class="sv">{stats.worlds.length}</div></div>
          <div class="stat"><div class="sl">{t("local.size")}</div><div class="sv">{formatBytes(stats.size ?? 0)}</div></div>
        </div>
        <p class="hint">
          {#if stats.worlds.length}{t("local.deleteWorlds", { names: stats.worlds.map((w) => `„${w}”`).join(", ") })}{/if}
          {t("local.deleteShared")}
        </p>
      {/if}
    {:else if which === "duplicate"}
      <h1 id="ld-title">{t("local.duplicateTitle")}</h1>
      <div class="field">
        <label for="dn">{t("local.name")}</label>
        <input id="dn" class="input" bind:value={name} maxlength="64" />
      </div>
      <label class="ck"
        ><input type="checkbox" bind:checked={worlds} disabled={stats?.worlds.length === 0} />
        {t("local.copyWorlds")}
        {#if stats}<span class="muted">{t("local.worldsNote", { n: stats.worlds.length, size: formatBytes(stats.size ?? 0) })}</span>{/if}</label
      >
      <p class="hint">{t("local.duplicateHint")}</p>
    {:else}
      <h1 id="ld-title">{t("local.appearanceTitle")}</h1>
      <div class="field">
        <label for="an">{t("local.name")}</label>
        <input id="an" class="input" bind:value={name} maxlength="64" />
      </div>
      <div class="field">
        <span class="label" id="il">{t("local.icon")}</span>
        <div class="icons" role="radiogroup" aria-labelledby="il">
          {#if pack.iconImage || image}
            <button role="radio" aria-checked={seed === null} aria-label={t("local.iconOwn")} class="tile" class:sel={seed === null} onclick={() => (seed = null)}>
              <PackIcon id={pack.id} src={image ?? pack.iconImage} size={40} />
            </button>
          {/if}
          {#each seeds as s, i (s)}
            <button role="radio" aria-checked={seed === s} aria-label={t("local.iconN", { n: i + 1 })} class="tile" class:sel={seed === s} onclick={() => (seed = s)}>
              <PackIcon id={s} size={40} />
            </button>
          {/each}
        </div>
        <div class="row">
          <button class="btn sm" onclick={() => (seeds = [seeds[0], ...Array.from({ length: 7 }, randomIconSeed)])}>{t("local.iconMore")}</button>
          <button class="btn sm" onclick={() => fileInput?.click()}>{t("local.iconImageLong")}</button>
          <input bind:this={fileInput} type="file" accept="image/png,image/jpeg,image/webp" hidden onchange={pickImage} />
        </div>
      </div>
    {/if}

    {#if error}<p class="alert" role="alert">{error}</p>{/if}

    <div class="actions">
      <button class="btn" disabled={busy} onclick={() => onClose(false)}>{t("common.cancel")}</button>
      {#if which === "delete"}
        <button class="btn danger" disabled={busy || !stats} onclick={remove}>{t("local.deleteGo")}</button>
      {:else if which === "duplicate"}
        <button class="btn primary" disabled={busy || !nameOk} onclick={duplicate}>{busy ? t("local.creating") : t("local.duplicateGo")}</button>
      {:else}
        <button class="btn primary" disabled={busy || !nameOk} onclick={save}>{t("common.save")}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: var(--layout-titlebar-height) 0 0 0;
    background: #0c0e11b3;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 10;
  }
  .dialog {
    width: 460px;
    padding: 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 14px;
    outline: none;
  }
  h1 {
    margin: 0;
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 22px;
    line-height: 28px;
  }
  p {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .stats {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .stat {
    background: var(--color-bg-elevated);
    border-radius: var(--radius-md);
    padding: 10px 14px;
  }
  .sl {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
  }
  .sv {
    font-size: 20px;
    font-weight: 600;
  }
  .label {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .icons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .tile {
    padding: 3px;
    border-radius: var(--radius-lg);
    border: 2px solid transparent;
    background: none;
  }
  .tile.sel {
    border-color: var(--color-accent-500);
  }
  .row {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .ck {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--font-size-sm);
  }
  .ck input {
    accent-color: var(--color-accent-500);
  }
  .muted {
    color: var(--color-text-muted);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
