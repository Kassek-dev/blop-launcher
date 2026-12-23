<!-- V-12 "Nowa paczka" (mockup LocalCreate): from scratch (name, icon, loader, Minecraft), a copy of an installed
     server pack (F-33) or a modpack from Modrinth / a .mrpack file (F-47, ModpackImport). Loader and version are fixed afterwards (ADR-0010 point 15). -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { local, type LocalStats } from "../api/client";
  import { loaderName } from "../api/loader";
  import { iconFromFile, randomIconSeed } from "../design/packIcon";
  import { formatBytes, t } from "../i18n";
  import { app, type CreateAsk, describeLocal } from "../state/app.svelte";
  import ModpackImport from "./ModpackImport.svelte";
  import PackIcon from "./PackIcon.svelte";

  let { ask }: { ask: CreateAsk } = $props();

  type LoaderId = "fabric" | "neoforge" | "forge" | "vanilla";
  const loaders: { id: LoaderId; hint: string }[] = [
    { id: "fabric", hint: t("local.loaderFabric") },
    { id: "neoforge", hint: t("local.loaderNeoforge") },
    { id: "forge", hint: t("local.loaderForge") },
    { id: "vanilla", hint: t("local.loaderVanilla") },
  ];

  let mode = $state(untrack(() => ask.mode));
  let name = $state(t("local.defaultName"));
  let seed = $state(randomIconSeed());
  let image = $state<string | null>(null);
  let loader = $state<LoaderId>("fabric");
  let versions = $state<Record<string, string[] | "error">>({});
  let minecraft = $state("");
  let busy = $state(false);
  let error = $state("");
  let fileInput: HTMLInputElement | undefined = $state();
  let dialog: HTMLElement;

  // Copy of a server pack: only installed ones (the copy comes from the files on disk).
  const installed = $derived((app.catalog?.packs ?? []).filter((p) => p.installedVersion));
  let source = $state(untrack(() => ask.packId ?? ""));
  let copyName = $state("");
  let optionsTxt = $state(true);
  let rpShaders = $state(true);
  let worlds = $state(false);
  let stats = $state<LocalStats | null>(null);

  onMount(() => dialog?.focus());

  $effect(() => {
    if (!source && installed[0]) source = installed[0].id;
  });
  $effect(() => {
    const p = app.pack(source);
    copyName = p ? t("local.copyName", { name: p.name }) : "";
    stats = null;
    if (p) local.stats(p.id, true).then((s) => (stats = s)).catch(() => {});
  });

  async function loadVersions(l: LoaderId) {
    if (versions[l]) return;
    try {
      versions[l] = await local.versions(l === "vanilla" ? null : l);
    } catch (e) {
      versions[l] = "error";
      error = describeLocal(e);
    }
  }
  $effect(() => {
    void loadVersions(loader);
  });
  const list = $derived(Array.isArray(versions[loader]) ? (versions[loader] as string[]) : []);
  // Keep the chosen version when it exists for the new loader, otherwise the newest.
  $effect(() => {
    if (list.length && !list.includes(minecraft)) minecraft = list[0];
  });

  function close() {
    if (!busy && !app.job) app.creating = null;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }

  async function pickImage(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    try {
      image = await iconFromFile(f);
    } catch {
      error = t("local.iconBad");
    }
  }

  async function create() {
    busy = true;
    error = "";
    try {
      const p =
        mode === "zero"
          ? await local.create(name.trim(), seed, minecraft, loader === "vanilla" ? null : loader)
          : await local.copyServer(source, copyName.trim(), optionsTxt, rpShaders, worlds);
      if (mode === "zero" && image) await local.setAppearance(p.id, p.name, null, image);
      await app.loadLocals();
      app.creating = null;
      app.route = { name: "local", id: p.id, tab: mode === "zero" && loader !== "vanilla" ? "mods" : "overview" };
    } catch (e) {
      error = describeLocal(e);
    } finally {
      busy = false;
    }
  }

  const valid = $derived(
    mode === "zero" ? name.trim().length > 0 && name.trim().length <= 64 && !!minecraft : !!source && copyName.trim().length > 0 && copyName.trim().length <= 64,
  );
</script>

<div class="scrim" role="presentation" onkeydown={onKey}>
  <div class="dialog" class:wide={mode === "modpack"} bind:this={dialog} role="dialog" aria-modal="true" aria-labelledby="new-title" tabindex="-1">
    <div class="head">
      <h1 id="new-title">{t("local.new")}</h1>
      <button class="btn sm icon" aria-label={t("common.close")} onclick={close}>✕</button>
    </div>

    <div class="tabs" role="tablist" aria-label={t("local.howToCreate")}>
      <button role="tab" aria-selected={mode === "zero"} onclick={() => (mode = "zero")}>{t("local.fromScratch")}</button>
      <button role="tab" aria-selected={mode === "copy"} onclick={() => (mode = "copy")}>{t("local.fromServer")}</button>
      <button role="tab" aria-selected={mode === "modpack"} onclick={() => (mode = "modpack")} disabled={busy || !!app.job}>{t("local.fromModpack")}</button>
    </div>

    {#if mode === "modpack"}
      <ModpackImport onClose={() => (app.creating = null)} />
    {:else if mode === "zero"}
      <div class="row2">
        <div class="field grow">
          <label for="nm">{t("local.name")}</label>
          <input id="nm" class="input" bind:value={name} maxlength="64" />
        </div>
        <div class="field">
          <span class="label">{t("local.icon")}</span>
          <div class="iconpick">
            <PackIcon id={seed} src={image} size={40} />
            <button class="btn sm icon" aria-label={t("local.iconRandom")} title={t("local.iconRandom")} onclick={() => ((seed = randomIconSeed()), (image = null))}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"
                ><rect x="3" y="3" width="18" height="18" rx="3" /><circle cx="8" cy="8" r="1.4" fill="currentColor" /><circle cx="16" cy="16" r="1.4" fill="currentColor" /><circle
                  cx="12"
                  cy="12"
                  r="1.4"
                  fill="currentColor"
                /></svg
              >
            </button>
            <button class="btn sm" onclick={() => fileInput?.click()}>{t("local.iconImage")}</button>
            <input bind:this={fileInput} type="file" accept="image/png,image/jpeg,image/webp" hidden onchange={pickImage} />
          </div>
        </div>
      </div>

      <div class="field">
        <span class="label" id="ld">{t("local.loader")}</span>
        <div class="loaders" role="radiogroup" aria-labelledby="ld">
          {#each loaders as l (l.id)}
            <button role="radio" aria-checked={loader === l.id} class:sel={loader === l.id} onclick={() => (loader = l.id)}>
              <span class="ln">{l.id === "vanilla" ? "Vanilla" : loaderName(l.id)}</span>
              <span class="lh">{l.hint}</span>
            </button>
          {/each}
        </div>
      </div>

      <div class="field">
        <label for="ver">{t("local.minecraft")}</label>
        <select id="ver" class="input" bind:value={minecraft} disabled={!list.length}>
          {#if !versions[loader]}<option value="">{t("common.loading")}</option>{/if}
          {#each list as v, i (v)}
            <option value={v}>{i === 0 ? t("local.newestSupported", { version: v }) : v}</option>
          {/each}
        </select>
        <p class="hint">{t("local.versionFixed")}</p>
      </div>
    {:else if !installed.length}
      <p class="alert info">{t("local.noInstalledServer")}</p>
    {:else}
      <div class="field">
        <label for="src">{t("local.serverPack")}</label>
        <select id="src" class="input" bind:value={source}>
          {#each installed as p (p.id)}
            <option value={p.id}>{p.name} · {loaderName(p.loader)} {p.minecraft} · v{p.installedVersion}</option>
          {/each}
        </select>
      </div>
      <div class="field">
        <label for="nm2">{t("local.copyNameLabel")}</label>
        <input id="nm2" class="input" bind:value={copyName} maxlength="64" />
      </div>
      <div class="field">
        <span class="label">{t("local.whatToCopy")}</span>
        <label class="ck"><input type="checkbox" checked disabled /> {t("local.copyMods")} <span class="muted">{t("local.always")}</span></label>
        <label class="ck"><input type="checkbox" bind:checked={optionsTxt} /> {t("local.copyOptions")} <span class="muted">{t("local.copyOptionsNote")}</span></label>
        <label class="ck"><input type="checkbox" bind:checked={rpShaders} /> {t("local.copyRp")}</label>
        <label class="ck"
          ><input type="checkbox" bind:checked={worlds} disabled={stats?.worlds.length === 0} />
          {t("local.copyWorlds")}
          {#if stats}<span class="muted">{t("local.worldsNote", { n: stats.worlds.length, size: formatBytes(stats.size ?? 0) })}</span>{/if}</label
        >
      </div>
      <p class="hint">{t("local.copyHint")}</p>
    {/if}

    {#if mode !== "modpack"}
    {#if error}<p class="alert" role="alert">{error}</p>{/if}

    <div class="actions">
      <button class="btn" onclick={close} disabled={busy}>{t("common.cancel")}</button>
      <button class="btn primary" onclick={create} disabled={busy || !valid || (mode === "copy" && !installed.length)}>
        {busy ? t("local.creating") : mode === "zero" ? t("local.create") : t("local.createCopy")}
      </button>
    </div>
    {/if}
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
    width: 560px;
    max-height: calc(100% - 48px);
    overflow-y: auto;
    padding: 24px 28px;
    border-radius: var(--radius-lg);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 16px;
    outline: none;
  }
  .dialog.wide {
    width: min(1080px, calc(100% - 48px));
    height: calc(100% - 48px);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    margin: 0;
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 22px;
    line-height: 28px;
  }
  .tabs {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
  }
  .tabs button {
    flex: 1;
    height: 32px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-text-secondary);
    font-weight: 600;
  }
  .tabs button[aria-selected="true"] {
    background: var(--color-border-default);
    color: var(--color-text-primary);
  }
  .row2 {
    display: flex;
    gap: 16px;
    align-items: flex-end;
  }
  .grow {
    flex: 1;
  }
  .iconpick {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .label {
    font-size: var(--font-size-sm);
    color: var(--color-text-secondary);
  }
  .loaders {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  .loaders button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--color-border-strong);
    background: var(--color-bg-elevated);
    text-align: left;
  }
  .loaders button.sel {
    border: 2px solid var(--color-accent-500);
    padding: 9px 11px;
    background: color-mix(in srgb, var(--color-accent-500) 8%, var(--color-bg-elevated));
  }
  .ln {
    font-weight: 600;
  }
  .lh {
    font-size: var(--font-size-xs);
    color: var(--color-text-secondary);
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
  .hint {
    margin: 0;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
