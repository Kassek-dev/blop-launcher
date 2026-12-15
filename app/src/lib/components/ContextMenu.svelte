<!-- The launcher's own right-click menu instead of the web view's (Back, Reload, Inspect…). What it offers depends on the
     place: a text field, selected text, a pack (`data-ctx="server:<id>" | "local:<id>"`), or anywhere else. -->
<script lang="ts">
  import { tick } from "svelte";
  import { clipboardRead, local, packs } from "../api/client";
  import { t } from "../i18n";
  import { app, describe, type LocalAction } from "../state/app.svelte";

  let { signedIn }: { signedIn: boolean } = $props();

  type Item = { label: string; run: () => unknown; disabled?: boolean; danger?: boolean } | null; // null = separator
  type Field = HTMLInputElement | HTMLTextAreaElement;

  let items = $state<Item[]>([]);
  let x = $state(0);
  let y = $state(0);
  let menu = $state<HTMLElement | null>(null);
  let before: HTMLElement | null = null;

  const NOT_TEXT = ["checkbox", "radio", "range", "button", "submit", "file", "color"];
  const fail = (e: unknown) => (app.notice = { text: describe(e), kind: "error" });

  function fieldItems(f: Field): Item[] {
    const locked = f.readOnly || f.disabled;
    // Number fields do not tell what is selected: offer the actions anyway.
    const some = f.selectionStart === null ? f.value !== "" : f.selectionStart !== f.selectionEnd;
    const secret = f.type === "password";
    const exec = (cmd: string, text?: string) => {
      f.focus();
      document.execCommand(cmd, false, text);
    };
    return [
      { label: t("ctx.cut"), disabled: locked || secret || !some, run: () => exec("cut") },
      { label: t("ctx.copy"), disabled: secret || !some, run: () => exec("copy") },
      {
        label: t("ctx.paste"),
        disabled: locked,
        run: async () => {
          const text = await clipboardRead().catch(() => null);
          // insertText: goes through the field's normal input event and Ctrl+Z.
          if (text) exec("insertText", f instanceof HTMLInputElement ? text.replace(/[\r\n]+/g, " ").trim() : text);
        },
      },
      null,
      { label: t("ctx.selectAll"), disabled: !f.value, run: () => (f.focus(), f.select()) },
    ];
  }

  function serverItems(id: string): Item[] {
    const p = app.pack(id);
    if (!p) return [];
    const busy = !!app.job || !!app.running;
    const go = (tab: "overview" | "settings") => (app.route = { name: "server", id, tab });
    return [
      { label: t(`ctx.${app.packAction(p)}`), disabled: busy, run: () => app.runPack(p) },
      { label: t("ctx.open"), run: () => go("overview") },
      null,
      ...(p.server ? [{ label: t("server.copy"), run: () => navigator.clipboard.writeText(p.server!.replace(/:25565$/, "")) }] : []),
      { label: t("server.openFolder"), disabled: !p.installedVersion, run: () => packs.openFolder(id) },
      { label: t("packs.repair"), disabled: busy || !p.installedVersion, run: () => app.repair(id) },
      { label: t("server.tabSettings"), run: () => go("settings") },
      ...(p.installedVersion
        ? [null, { label: t("uninstall.menu"), disabled: busy, danger: true, run: () => (app.uninstalling = { id, name: p.name }) }]
        : []),
    ];
  }

  function localItems(id: string): Item[] {
    const p = app.localPack(id);
    if (!p) return [];
    const busy = !!app.job || !!app.running;
    const go = (tab: "overview" | "settings") => (app.route = { name: "local", id, tab });
    // The dialogs live in the pack's own view.
    const there = (action: LocalAction) => () => {
      if (app.route.name !== "local" || app.route.id !== id) go("overview");
      app.localAction = { id, action };
    };
    return [
      { label: t("ctx.play"), disabled: busy, run: () => app.playLocal(id) },
      { label: t("ctx.open"), run: () => go("overview") },
      null,
      ...(app.social ? [{ label: t("share.menu"), run: there("share") }] : []),
      { label: t("local.menuDuplicate"), run: there("duplicate") },
      { label: t("local.menuAppearance"), run: there("appearance") },
      { label: t("server.openFolder"), run: () => local.openFolder(id) },
      { label: t("packs.repair"), disabled: busy, run: () => app.repair(`local:${id}`) },
      { label: t("server.tabSettings"), run: () => go("settings") },
      null,
      { label: t("local.menuDelete"), disabled: busy, danger: true, run: there("delete") },
    ];
  }

  function generalItems(): Item[] {
    return [
      { label: t("ctx.refresh"), run: () => app.loadCatalog() },
      null,
      { label: t("nav.start"), run: () => (app.route = { name: "start" }) },
      ...(app.social ? [{ label: t("nav.friends"), run: () => (app.route = { name: "friends" }) }] : []),
      { label: t("nav.account"), run: () => (app.route = { name: "account" }) },
      { label: t("nav.settings"), run: () => (app.route = { name: "settings" }) },
    ];
  }

  /** Selected page text, only when the click is on it (a selection left elsewhere does not count). */
  function selectedAt(px: number, py: number): string {
    const sel = window.getSelection();
    if (!sel || sel.isCollapsed || !sel.rangeCount) return "";
    const rects = [...sel.getRangeAt(0).getClientRects()];
    const hit = rects.some((r) => px >= r.left && px <= r.right && py >= r.top && py <= r.bottom);
    return hit ? sel.toString().trim() : "";
  }

  function itemsFor(el: Element, px: number, py: number): Item[] {
    const field = el.closest<Field>("input, textarea");
    if (field && !NOT_TEXT.includes(field.type)) return fieldItems(field);
    const text = selectedAt(px, py);
    if (text) return [{ label: t("ctx.copy"), run: () => navigator.clipboard.writeText(text) }];
    // Login screens and open dialogs: nothing to navigate to.
    if (!signedIn || document.querySelector('[aria-modal="true"]')) return [];
    const ctx = el.closest<HTMLElement>("[data-ctx]")?.dataset.ctx ?? "";
    const id = ctx.slice(ctx.indexOf(":") + 1);
    const pack = ctx.startsWith("server:") ? serverItems(id) : ctx.startsWith("local:") ? localItems(id) : [];
    return pack.length ? pack : generalItems();
  }

  async function open(e: MouseEvent) {
    const el = e.target instanceof Element ? e.target : document.body;
    // Developers keep the web view's menu (Inspect) with Shift.
    if (import.meta.env.DEV && e.shiftKey) return;
    e.preventDefault();
    if (menu?.contains(el)) return;
    const list = itemsFor(el, e.clientX, e.clientY);
    if (!list.length) return close();
    before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    items = list;
    // Opened from the keyboard (Menu key): next to the focused element.
    const r = el.getBoundingClientRect();
    const key = e.clientX === 0 && e.clientY === 0;
    const px = key ? r.left + 8 : e.clientX;
    const py = key ? r.bottom : e.clientY;
    x = px;
    y = py;
    await tick();
    if (!menu) return;
    x = Math.max(4, Math.min(px, window.innerWidth - menu.offsetWidth - 4));
    y = Math.max(4, Math.min(py, window.innerHeight - menu.offsetHeight - 4));
    menu.focus({ preventScroll: true });
  }

  function close() {
    items = [];
  }

  async function pick(i: Item) {
    if (!i || i.disabled) return;
    close();
    try {
      await i.run();
    } catch (e) {
      fail(e);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (!items.length) return;
    if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      e.stopPropagation();
      close();
      before?.focus();
    } else if (["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) {
      e.preventDefault();
      const all = [...(menu?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? [])];
      const at = all.indexOf(document.activeElement as HTMLElement);
      const down = at < 0 ? 0 : (at + 1) % all.length;
      const up = at <= 0 ? all.length - 1 : at - 1;
      all[e.key === "Home" ? 0 : e.key === "End" ? all.length - 1 : e.key === "ArrowDown" ? down : up]?.focus();
    }
  }
</script>

<svelte:window
  oncontextmenu={open}
  onkeydowncapture={onKey}
  onpointerdowncapture={(e) => items.length && !menu?.contains(e.target as Node) && close()}
  onwheel={close}
  onblur={close}
  onresize={close}
/>

{#if items.length}
  <div class="ctx" bind:this={menu} role="menu" aria-label={t("ctx.label")} tabindex="-1" style:left="{x}px" style:top="{y}px">
    {#each items as i, n (n)}
      {#if i}
        <button role="menuitem" class:danger={i.danger} disabled={i.disabled} onclick={() => pick(i)}>{i.label}</button>
      {:else}
        <div class="msep" role="separator"></div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .ctx {
    position: fixed;
    z-index: 100;
    min-width: 200px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-strong);
    box-shadow: var(--shadow-modal);
    outline: none;
  }
  button {
    height: 32px;
    padding: 0 12px;
    text-align: left;
    background: none;
    border: 0;
    border-radius: var(--radius-sm, 4px);
    color: var(--color-text-primary);
    font-size: var(--font-size-sm);
  }
  button:hover:not(:disabled),
  button:focus-visible {
    background: color-mix(in srgb, var(--color-accent-500) 14%, transparent);
  }
  button:disabled {
    opacity: 0.4;
  }
  .danger {
    color: var(--color-state-danger);
  }
  .msep {
    height: 1px;
    margin: 6px 4px;
    background: var(--color-border-default);
  }
</style>
