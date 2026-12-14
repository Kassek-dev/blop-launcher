<script lang="ts">
  import Logo from "../lib/Logo.svelte";
  import { ui } from "../lib/ui.svelte";
  import { nickColor } from "../lib/format";

  let { section, onlogout }: { section: string; onlogout: () => void } = $props();

  const items = [
    { id: "", label: "Pulpit", short: "Pulpit", d: "M3 12l9-8 9 8M5 10v10h14V10", m: true },
    { id: "gracze", label: "Gracze i zaproszenia", short: "Gracze", d: "M16 20v-2a4 4 0 0 0-8 0v2M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8", m: true },
    { id: "paczki", label: "Paczki", short: "Paczki", d: "M21 8l-9-5-9 5 9 5 9-5zM3 8v8l9 5 9-5V8M12 13v8", badge: "packs" as const },
    { id: "tresci", label: "Ogłoszenia i galeria", short: "Treści", d: "M3 11v2a1 1 0 0 0 1 1h3l5 4V6L7 10H4a1 1 0 0 0-1 1zM16 8a5 5 0 0 1 0 8" },
    { id: "serwery", label: "Serwery gry", short: "Serwer gry", d: "M4 4h16v6H4zM4 14h16v6H4zM8 7h.01M8 17h.01", m: true },
    { id: "serwer", label: "Serwer i kopie", short: "Serwer", d: "M12 3v4M12 17v4M3 12h4M17 12h4M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8", badge: "server" as const },
    { id: "dziennik", label: "Dziennik", short: "Dziennik", d: "M6 3h12v18H6zM9 8h6M9 12h6M9 16h4" },
  ];
  let more = $state(false);
  const left = $derived(ui.user ? Math.max(0, Math.round((ui.user.expiresAt - Date.now()) / 3_600_000)) : 0);
  const domain = location.hostname;
</script>

<nav class="side" aria-label="Panel admina">
  <div class="brand">
    <Logo />
    <div>
      <div class="name">Blop</div>
      <div class="dom">{domain}</div>
    </div>
  </div>
  {#each items as it}
    <a href="#/{it.id}" class="ni" class:on={section === it.id} aria-current={section === it.id ? "page" : undefined}>
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={it.d} /></svg>
      <span>{it.label}</span>
      {#if it.badge && ui.badges[it.badge] > 0}<span class="bd">{ui.badges[it.badge]}</span>{/if}
    </a>
  {/each}
  <div class="me">
    <div class="row">
      <span class="sq" style="background: {nickColor(ui.user?.user ?? '')}"></span>
      <div>
        <div class="u">{ui.user?.user}</div>
        <div class="small muted">sesja jeszcze {left} h</div>
      </div>
    </div>
    {#if ui.user && ui.user.backupCodesLeft < 3}
      <div class="small" style="color: var(--color-state-warning)">Zostało {ui.user.backupCodesLeft} kodów zapasowych</div>
    {/if}
    <button class="link muted small" onclick={onlogout}>Wyloguj</button>
  </div>
</nav>

<nav class="bottom" aria-label="Panel admina (telefon)">
  {#each items.filter((i) => i.m) as it}
    <a href="#/{it.id}" class:on={section === it.id} aria-current={section === it.id ? "page" : undefined}>
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={it.d} /></svg>
      <span>{it.short}</span>
    </a>
  {/each}
  <button class:on={more} onclick={() => (more = !more)} aria-expanded={more}>
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16" /></svg>
    <span>Więcej</span>
  </button>
  {#if more}
    <div class="more">
      {#each items.filter((i) => !i.m) as it}
        <a href="#/{it.id}" onclick={() => (more = false)}>{it.label}{#if it.badge && ui.badges[it.badge] > 0} <span class="bd">{ui.badges[it.badge]}</span>{/if}</a>
      {/each}
      <button class="link muted" onclick={onlogout}>Wyloguj ({ui.user?.user})</button>
    </div>
  {/if}
</nav>

<style>
  .side {
    width: 232px;
    flex-shrink: 0;
    min-height: 100vh;
    position: sticky;
    top: 0;
    align-self: flex-start;
    height: 100vh;
    padding: 20px 12px;
    background: var(--color-bg-sidebar);
    border-right: 1px solid var(--color-border-subtle);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 20px;
  }
  .name {
    font-family: var(--font-family-display);
    font-weight: 700;
    font-size: 20px;
    line-height: 22px;
  }
  .dom {
    font-size: 12px;
    color: var(--color-text-secondary);
  }
  .ni {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 40px;
    padding: 0 12px;
    border-radius: 6px;
    color: var(--color-text-secondary);
    text-decoration: none;
    font-weight: 500;
  }
  .ni:hover {
    background: var(--color-bg-elevated);
    color: var(--color-text-primary);
  }
  .ni.on {
    background: #13241a;
    color: var(--color-text-primary);
    box-shadow: inset 0 0 0 1px #1f4230;
  }
  .bd {
    margin-left: auto;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--color-state-warning);
    color: #1a1200;
    font-size: 12px;
    line-height: 20px;
    font-weight: 700;
    text-align: center;
  }
  .me {
    margin-top: auto;
    padding: 12px;
    border-radius: 8px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .u {
    font-weight: 600;
  }
  .bottom {
    display: none;
  }
  @media (max-width: 760px) {
    .side {
      display: none;
    }
    .bottom {
      display: flex;
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 20;
      background: var(--color-bg-sidebar);
      border-top: 1px solid var(--color-border-subtle);
      padding: 8px 0 calc(8px + env(safe-area-inset-bottom));
    }
    .bottom > a,
    .bottom > button {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 4px;
      font-size: 12px;
      font-weight: 600;
      color: var(--color-text-secondary);
      text-decoration: none;
      background: none;
      border: 0;
    }
    .bottom .on {
      color: var(--color-accent-400);
    }
    .more {
      position: absolute;
      bottom: 100%;
      right: 8px;
      background: var(--color-bg-elevated);
      border: 1px solid var(--color-border-default);
      border-radius: 8px;
      padding: 8px;
      display: flex;
      flex-direction: column;
      min-width: 220px;
    }
    .more a,
    .more button {
      padding: 10px 12px;
      color: var(--color-text-primary);
      text-decoration: none;
      text-align: left;
      display: flex;
      align-items: center;
    }
  }
</style>
