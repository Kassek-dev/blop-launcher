<!-- Account and skin (mockup Account, F-22): skin preview, upload PNG, Classic/Slim model, reset; cape; Blop account. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type SkinView, skins } from "../api/client";
  import CapePanel from "../components/CapePanel.svelte";
  import SkinPreview from "../components/SkinPreview.svelte";
  import { t } from "../i18n";
  import { app, describe } from "../state/app.svelte";

  let skin = $state<SkinView | null>(null);
  let loading = $state(true);
  let busy = $state(false);
  let error = $state("");
  let done = $state("");
  let input: HTMLInputElement;

  onMount(() => {
    skins
      .mine()
      .then((s) => (skin = s))
      .catch((e) => (error = describe(e)))
      .finally(() => (loading = false));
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
    await run(() => skins.set(url.slice("data:image/png;base64,".length), skin?.slim ?? false), t("account.skinSaved"));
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
      <div class="figure" class:dim={loading || busy}><SkinPreview src={skin?.image ?? null} slim={skin?.slim ?? false} /></div>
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

<style>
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
  .alert {
    margin: 0;
  }
  .ok {
    margin: 0;
    font-size: var(--font-size-sm);
    color: var(--color-accent-400);
  }
</style>
