<!-- Cape (F-22, ADR-0014): preview of the outer face, own PNG, the admin's gallery, remove. Each change asks for the
     account password (Drasl needs it for its API; nothing is stored). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { type GalleryItemView, type SkinView, skins } from "../api/client";
  import { t } from "../i18n";
  import { describe } from "../state/app.svelte";

  let { skin, onchange }: { skin: SkinView | null; onchange: (s: SkinView) => void } = $props();

  let gallery = $state<GalleryItemView[]>([]);
  /** Change waiting for the password: image (base64 PNG) or null = remove. */
  let pending = $state<{ png: string | null; question: string } | null>(null);
  let password = $state("");
  let busy = $state(false);
  let error = $state("");
  let done = $state("");
  let input: HTMLInputElement;

  onMount(() => {
    skins
      .gallery("capes")
      .then((g) => (gallery = g))
      .catch(() => {});
  });

  const b64 = (url: string) => url.slice(url.indexOf(",") + 1);

  function ask(png: string | null, question: string) {
    pending = { png, question };
    password = "";
    error = "";
    done = "";
  }

  async function save(e: Event) {
    e.preventDefault();
    if (!pending || !password) return;
    busy = true;
    error = "";
    try {
      const removing = pending.png === null;
      onchange(await skins.setCape(pending.png, password));
      done = removing ? t("account.capeRemoved") : t("account.capeSaved");
      pending = null;
    } catch (err) {
      error = describe(err);
    } finally {
      password = "";
      busy = false;
    }
  }

  async function picked() {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (file.size > 64 * 1024) return void (error = t("error.cape.badFile"));
    const url = await new Promise<string>((res, rej) => {
      const r = new FileReader();
      r.onload = () => res(String(r.result));
      r.onerror = () => rej(r.error);
      r.readAsDataURL(file);
    });
    const ok = await new Promise<boolean>((res) => {
      const img = new Image();
      img.onload = () => res(img.naturalWidth === 64 && img.naturalHeight === 32);
      img.onerror = () => res(false);
      img.src = url;
    });
    if (!url.startsWith("data:image/png;base64,") || !ok) return void (error = t("error.cape.badFile"));
    ask(b64(url), t("account.capeConfirmFile"));
  }

  /** Outer face of the cape: 10×16 px at (1, 1) of the 64×32 texture. */
  function face(canvas: HTMLCanvasElement, src: string | null) {
    const draw = (url: string | null) => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.clearRect(0, 0, 10, 16);
      if (!url) return;
      const img = new Image();
      img.onload = () => ctx.drawImage(img, 1, 1, 10, 16, 0, 0, 10, 16);
      img.src = url;
    };
    draw(src);
    return { update: draw };
  }
</script>

<section class="panel">
  <h2>{t("account.cape")}</h2>
  <div class="current">
    <div class="frame" class:empty={!skin?.cape}>
      {#if skin?.cape}
        <canvas width="10" height="16" use:face={skin.cape} aria-label={t("account.cape")}></canvas>
      {:else}
        <span class="hint">{t("account.capeNone")}</span>
      {/if}
    </div>
    <div class="actions">
      <input bind:this={input} type="file" accept="image/png" hidden onchange={picked} />
      <button class="btn sm" disabled={busy || !skin} onclick={() => input.click()}>{t("account.uploadCape")}</button>
      {#if skin?.cape}
        <button class="btn sm" disabled={busy} onclick={() => ask(null, t("account.capeConfirmRemove"))}>{t("account.removeCape")}</button>
      {/if}
    </div>
  </div>

  {#if gallery.length}
    <div class="overline">{t("account.capeGallery")}</div>
    <div class="gallery">
      {#each gallery as c (c.id)}
        {@const current = !!skin?.cape && b64(skin.cape) === b64(c.image)}
        <button
          class="pick"
          class:current
          title={c.name}
          aria-label={c.name}
          aria-pressed={current}
          disabled={busy || current || !skin}
          onclick={() => ask(b64(c.image), t("account.capeConfirmSet", { name: c.name }))}
        >
          <canvas width="10" height="16" use:face={c.image}></canvas>
          <span>{c.name}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if pending}
    <form class="confirm" onsubmit={save}>
      <div>{pending.question}</div>
      <label class="field">
        <span class="hint">{t("account.capePassword")}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input" type="password" autocomplete="current-password" bind:value={password} disabled={busy} autofocus />
      </label>
      <div class="actions">
        <button class="btn sm primary" type="submit" disabled={busy || !password}>{t("account.capeSave")}</button>
        <button class="btn sm" type="button" disabled={busy} onclick={() => ((pending = null), (password = ""))}>{t("common.cancel")}</button>
      </div>
    </form>
  {/if}

  <p class="hint">{t("account.capeHint")}</p>
  {#if error}<p class="alert" role="alert">{error}</p>{/if}
  {#if done}<p class="ok" role="status">{done}</p>{/if}
</section>

<style>
  .panel {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font-size: 16px;
    line-height: 22px;
    font-weight: 600;
  }
  .current {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .frame {
    width: 64px;
    height: 96px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-md);
    background: var(--color-bg-base);
    flex-shrink: 0;
  }
  .frame.empty {
    border: 1px dashed var(--color-border-default);
    text-align: center;
    padding: 4px;
  }
  .frame canvas {
    width: 50px;
    height: 80px;
  }
  canvas {
    image-rendering: pixelated;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .gallery {
    display: flex;
    flex-wrap: wrap;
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
  .pick canvas {
    width: 30px;
    height: 48px;
  }
  .pick span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .confirm {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-base);
    font-size: var(--font-size-md);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .hint {
    margin: 0;
    font-size: var(--font-size-xs);
    line-height: 16px;
    color: var(--color-text-secondary);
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
