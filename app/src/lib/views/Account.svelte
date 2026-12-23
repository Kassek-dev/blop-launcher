<!-- Account and skin (mockup Account, F-22): skin preview, upload PNG, Classic/Slim model, reset; cape; Blop account. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type GalleryItemView, type SkinView, skins } from "../api/client";
  import CapePanel from "../components/CapePanel.svelte";
  import NameDialog from "../components/NameDialog.svelte";
  import PasswordDialog from "../components/PasswordDialog.svelte";
  import type { Pose } from "../components/Skin3D.svelte";
  // three.js only for this view (it is most of the 3D viewer's size).
  const skin3d = import("../components/Skin3D.svelte");
  import SkinPreview from "../components/SkinPreview.svelte";
  import { t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let skin = $state<SkinView | null>(null);
  let gallery = $state<GalleryItemView[]>([]);
  const b64 = (url: string) => url.slice(url.indexOf(",") + 1);
  let loading = $state(true);
  let busy = $state(false);
  let error = $state("");
  let done = $state("");
  let input: HTMLInputElement;
  let changing = $state(false);
  let passwordDone = $state(false);
  let renaming = $state(false);

  // ---- F-62: 3D view and a preview before saving (gallery or file) ----
  let pose = $state<Pose>("idle");
  let elytra = $state(false);
  let preview = $state<{ src: string; slim: boolean; name: string; gallery: boolean } | null>(null);
  const poses: { id: Pose; key: "skin3d.idle" | "skin3d.walk" | "skin3d.run" | "skin3d.still" }[] = [
    { id: "idle", key: "skin3d.idle" },
    { id: "walk", key: "skin3d.walk" },
    { id: "run", key: "skin3d.run" },
    { id: "still", key: "skin3d.still" },
  ];
  async function savePreview() {
    if (!preview) return;
    const p = preview;
    await run(() => skins.set(b64(p.src), p.slim), t("account.skinSaved"));
    if (!error) preview = null;
  }
  let nameDone = $state(false);

  onMount(() => {
    skins
      .mine()
      .then((s) => (skin = s))
      .catch((e) => (error = describe(e)))
      .finally(() => (loading = false));
    skins
      .gallery("skins")
      .then((g) => (gallery = g))
      .catch(() => {});
  });

  async function run(fn: () => Promise<SkinView>, ok: string) {
    busy = true;
    error = "";
    done = "";
    try {
      skin = await fn();
      done = ok;
      app.skins[app.myId] = skin.image;
    } catch (e) {
      error = describe(e);
    } finally {
      busy = false;
    }
  }

  /** Checks the size in the browser first (64×64 or 64×32), then uploads with the current model. */
  async function picked() {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (file.size > 64 * 1024) return void (error = t("account.skinTooBig"));
    const url = await new Promise<string>((res, rej) => {
      const r = new FileReader();
      r.onload = () => res(String(r.result));
      r.onerror = () => rej(r.error);
      r.readAsDataURL(file);
    });
    const ok = await new Promise<boolean>((res) => {
      const img = new Image();
      img.onload = () => res(img.naturalWidth === 64 && (img.naturalHeight === 64 || img.naturalHeight === 32));
      img.onerror = () => res(false);
      img.src = url;
    });
    if (!url.startsWith("data:image/png;base64,") || !ok) return void (error = t("account.skinBadFile"));
    error = done = "";
    preview = { src: url, slim: skin?.slim ?? false, name: file.name, gallery: false };
  }

  /** Model change re-uploads the current image with the other arm width. */
  async function setModel(slim: boolean) {
    if (!skin?.image || skin.slim === slim) return;
    const b64 = skin.image.slice(skin.image.indexOf(",") + 1);
    await run(() => skins.set(b64, slim), t("account.skinSaved"));
  }
</script>

<div class="account scroll">
  <header><h1 class="t-display-lg">{t("account.title")}</h1></header>

  <div class="cols">
    <section class="panel skin">
      <div class="figure" class:dim={loading || busy}>
        {#await skin3d}
          <SkinPreview src={preview?.src ?? skin?.image ?? null} slim={preview?.slim ?? skin?.slim ?? false} />
        {:then { default: Skin3D }}
          <Skin3D src={preview?.src ?? skin?.image ?? null} slim={preview?.slim ?? skin?.slim ?? false} cape={skin?.cape ?? null} {elytra} {pose} label={t("skin3d.label")}>
            {#snippet fallback()}<SkinPreview src={preview?.src ?? skin?.image ?? null} slim={preview?.slim ?? skin?.slim ?? false} />{/snippet}
          </Skin3D>
        {/await}
      </div>
      <div class="seg small3d" role="group" aria-label={t("skin3d.pose")}>
        {#each poses as p (p.id)}<button aria-pressed={pose === p.id} onclick={() => (pose = p.id)}>{t(p.key)}</button>{/each}
      </div>
      {#if skin?.cape}
        <div class="seg small3d" role="group" aria-label={t("skin3d.back")}>
          <button aria-pressed={!elytra} onclick={() => (elytra = false)}>{t("skin3d.cape")}</button>
          <button aria-pressed={elytra} onclick={() => (elytra = true)}>{t("skin3d.elytra")}</button>
        </div>
      {/if}
      {#if preview}
        <div class="previewbar" role="status">
          <span>{t("skin3d.preview", { name: preview.name })}</span>
          {#if !preview.gallery}
            <div class="seg" role="group" aria-label={t("account.model")}>
              <button aria-pressed={!preview.slim} disabled={busy} onclick={() => preview && (preview.slim = false)}>{t("account.classic")}</button>
              <button aria-pressed={preview.slim} disabled={busy} onclick={() => preview && (preview.slim = true)}>{t("account.slim")}</button>
            </div>
          {/if}
          <div class="row">
            <button class="btn primary sm" disabled={busy} onclick={savePreview}>{t("skin3d.save")}</button>
            <button class="btn sm" disabled={busy} onclick={() => (preview = null)}>{t("common.cancel")}</button>
          </div>
        </div>
      {/if}
      <div class="name">{app.session?.playerName}</div>
      <input bind:this={input} type="file" accept="image/png" hidden onchange={picked} />
      <div class="row">
        <button class="btn primary" disabled={busy || loading} onclick={() => input.click()}>{t("account.uploadSkin")}</button>
        {#if skin?.image}
          <button class="btn" disabled={busy} onclick={() => run(() => skins.reset(), t("account.skinResetDone"))}>{t("account.resetSkin")}</button>
        {/if}
      </div>
      {#if skin?.image}
        <div class="seg" role="group" aria-label={t("account.model")}>
          <button aria-pressed={!skin.slim} disabled={busy} onclick={() => setModel(false)}>{t("account.classic")}</button>
          <button aria-pressed={skin.slim} disabled={busy} onclick={() => setModel(true)}>{t("account.slim")}</button>
        </div>
      {/if}
      {#if gallery.length}
        <div class="overline">{t("account.skinGallery")}</div>
        <div class="gallery">
          {#each gallery as g (g.id)}
            {@const current = !!skin?.image && b64(skin.image) === b64(g.image) && skin.slim === g.slim}
            <button
              class="pick"
              class:current
              title={g.name}
              aria-label={g.name}
              aria-pressed={current}
              disabled={busy || loading || current}
              onclick={() => ((error = done = ""), (preview = { src: g.image, slim: g.slim, name: g.name, gallery: true }))}
            >
              <SkinPreview src={g.image} slim={g.slim} scale={2} />
              <span>{g.name}</span>
            </button>
          {/each}
        </div>
      {/if}
      <p class="hint">{t("account.skinHint")}</p>
      {#if error}<p class="alert" role="alert">{error}</p>{/if}
      {#if done}<p class="ok" role="status">{done}</p>{/if}
    </section>

    <div class="side">
      <CapePanel {skin} onchange={(s) => (skin = s)} />
      <section class="panel">
        <h2>{t("account.blop")}</h2>
        <div class="line">
          <div>
            <div>{t("account.playerName")}</div>
            <div class="hint">{app.session?.playerName}{app.session?.offline ? ` · ${t("settings.offline")}` : ""}</div>
          </div>
          <button class="btn sm danger" onclick={() => app.logout()}>{t("account.logout")}</button>
        </div>
        <div class="line">
          <div>
            <div>{t("name.label")}</div>
            {#if nameDone}<div class="ok" role="status">{t("name.done")}</div>{:else}<div class="hint">{t("name.hint")}</div>{/if}
          </div>
          <button class="btn sm" disabled={app.session?.offline} onclick={() => ((renaming = true), (nameDone = false))}>{t("name.open")}</button>
        </div>
        <div class="line">
          <div>
            <div>{t("account.password")}</div>
            {#if passwordDone}<div class="ok" role="status">{t("password.done")}</div>{:else}<div class="hint">{t("password.hint")}</div>{/if}
          </div>
          <button class="btn sm" disabled={app.session?.offline} onclick={() => ((changing = true), (passwordDone = false))}>{t("password.open")}</button>
        </div>
      </section>
      <section class="panel">
        <h2>{t("friends.title")}</h2>
        <div class="line">
          <span class="hint">{t("account.friendsHint")}</span>
          <button class="btn sm" onclick={() => (app.route = { name: "friends" })}>{t("account.openFriends")}</button>
        </div>
      </section>
    </div>
  </div>
</div>

{#if renaming}
  <NameDialog onClose={() => (renaming = false)} onDone={() => ((renaming = false), (nameDone = true))} />
{/if}
{#if changing}
  <PasswordDialog onClose={() => (changing = false)} onDone={() => ((changing = false), (passwordDone = true))} />
{/if}

<style>
  .small3d {
    align-self: center;
  }
  .previewbar {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-accent-500);
    font-size: var(--font-size-sm);
  }
  .account {
    flex: 1;
    padding: 28px 40px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  h1 {
    margin: 0;
  }
  .cols {
    display: grid;
    grid-template-columns: 340px minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .panel {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .skin {
    align-items: center;
    padding: 28px 20px;
  }
  .figure {
    transition: opacity var(--motion-duration-fast);
  }
  .figure.dim {
    opacity: 0.5;
  }
  .name {
    font-family: var(--font-family-display);
    font-weight: 600;
    font-size: 20px;
    line-height: 24px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
  .row .btn {
    white-space: nowrap;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  h2 {
    margin: 0;
    font-size: 16px;
    line-height: 22px;
    font-weight: 600;
  }
  .line {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    font-size: var(--font-size-md);
  }
  .hint {
    margin: 0;
    font-size: var(--font-size-xs);
    line-height: 16px;
    color: var(--color-text-secondary);
    text-align: inherit;
  }
  .skin .hint {
    text-align: center;
  }
  .gallery {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
  .pick {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    width: 76px;
    padding: 8px 4px;
    border-radius: var(--radius-md);
    border: 1px solid transparent;
    background: var(--color-bg-base);
    color: inherit;
    font: inherit;
    font-size: var(--font-size-xs);
    cursor: pointer;
  }
  .pick:hover:not(:disabled) {
    border-color: var(--color-border-strong);
  }
  .pick.current {
    border-color: var(--color-accent-400);
    cursor: default;
  }
  .pick span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .alert {
    margin: 0;
  }
  .ok {
    margin: 0;
    font-size: var(--font-size-sm);
    color: var(--color-accent-400);
  }
</style>
