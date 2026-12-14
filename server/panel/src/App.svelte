<script lang="ts">
  import { onMount } from "svelte";
  import { get, post, setUnauthorized } from "./lib/api";
  import { ui } from "./lib/ui.svelte";
  import Nav from "./views/Nav.svelte";
  import Login from "./views/Login.svelte";
  import Dashboard from "./views/Dashboard.svelte";
  import Players from "./views/Players.svelte";
  import PackList from "./views/PackList.svelte";
  import Packs from "./views/Packs.svelte";
  import Release from "./views/Release.svelte";
  import Content from "./views/Content.svelte";
  import Games from "./views/Games.svelte";
  import Server from "./views/Server.svelte";
  import Audit from "./views/Audit.svelte";

  let ready = $state(false);

  async function loadSession() {
    try {
      ui.user = await get("/session");
    } catch {
      ui.user = null;
    }
    ready = true;
  }

  async function refreshBadges() {
    if (!ui.user) return;
    try {
      const o = await get("/overview");
      ui.badges.packs = (o.proposals ?? []).length;
      ui.badges.server = (o.reports ?? []).length + (o.status?.backupRemote ? 0 : 1);
    } catch {
      /* the dashboard shows the error */
    }
  }

  onMount(() => {
    setUnauthorized(() => (ui.user = null));
    loadSession().then(refreshBadges);
    const t = setInterval(refreshBadges, 60_000);
    return () => clearInterval(t);
  });

  const parts = $derived(ui.route.split("/").filter(Boolean));
  const section = $derived(parts[0] ?? "");

  async function logout() {
    await post("/logout").catch(() => {});
    ui.user = null;
  }
</script>

{#if !ready}
  <div></div>
{:else if !ui.user}
  <Login onlogin={() => loadSession().then(refreshBadges)} />
{:else}
  <div class="shell">
    <Nav {section} onlogout={logout} />
    <main class="main">
      {#if section === "" }
        <Dashboard />
      {:else if section === "gracze"}
        <Players />
      {:else if section === "paczki" && parts[2] === "wydanie"}
        <Release id={decodeURIComponent(parts[1])} />
      {:else if section === "paczki" && parts[1]}
        <Packs id={decodeURIComponent(parts[1])} tab={parts[2]} />
      {:else if section === "paczki"}
        <PackList />
      {:else if section === "tresci"}
        <Content />
      {:else if section === "serwery"}
        <Games pack={parts[1] ? decodeURIComponent(parts[1]) : undefined} />
      {:else if section === "serwer"}
        <Server />
      {:else if section === "dziennik"}
        <Audit />
      {:else}
        <div class="page"><p class="muted">Nie ma takiej strony. <a href="#/">Pulpit</a></p></div>
      {/if}
    </main>
  </div>
{/if}

{#if ui.toast}
  <div class="toast" class:bad={ui.toast.bad} role="status">{ui.toast.text}</div>
{/if}

<style>
  .shell {
    display: flex;
    min-height: 100vh;
  }
  .main {
    flex: 1;
    min-width: 0;
  }
</style>
