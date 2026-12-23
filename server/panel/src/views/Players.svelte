<script lang="ts">
  import Head from "../lib/Head.svelte";
  import { onMount } from "svelte";
  import { del, enc, get, post } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { ago, when } from "../lib/format";
  import { act, toast } from "../lib/ui.svelte";

  let users: any[] = $state([]);
  let invites: any[] = $state([]);
  let error = $state("");
  let menu: string | null = $state(null);
  let count = $state(1);
  let created: any[] = $state([]);
  let pwOpen = $state(false);
  let tempPw = $state({ user: "", password: "" });
  let delOpen = $state(false);
  let delUser = $state("");
  let delPassword = $state("");
  let delError = $state("");

  // ---- F-66: player name ----
  let renOpen = $state(false);
  let renUser: any = $state(null);
  let renName = $state("");
  let renBusy = $state(false);
  const NICK = /^[A-Za-z0-9_]{3,16}$/;
  const nick = (u: any): string => u.players?.[0] ?? u.username;
  function openRename(u: any) {
    menu = null;
    renUser = u;
    renName = nick(u);
    renOpen = true;
  }
  async function rename(e: SubmitEvent) {
    e.preventDefault();
    renBusy = true;
    const r = await act(() => post(`/players/${enc(renUser.username)}/rename`, { name: renName }));
    renBusy = false;
    if (r) {
      toast(`${r.old} → ${r.new}. Gracz loguje się nowym nickiem albo dotychczasowym loginem.`);
      renOpen = false;
      load();
    }
  }
  const formerOf = (u: any) => (u.names ?? []).find((h: any) => Date.now() - h.at < 14 * 86_400_000)?.from ?? null;

  async function load() {
    try {
      [users, invites] = await Promise.all([get("/players"), get("/invites")]);
      error = "";
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(() => {
    load();
    const close = () => (menu = null);
    window.addEventListener("click", close);
    return () => window.removeEventListener("click", close);
  });

  function now(u: any): string {
    const p = u.presence;
    if (!p) return "jeszcze nie grał";
    if (p.state === "playing") return p.pack ?? "w grze";
    if (p.state === "online") return "w launcherze";
    return p.lastSeen ? ago(p.lastSeen) : "—";
  }

  async function action(u: any, a: "ban" | "unban" | "password") {
    menu = null;
    if (a === "ban" && !confirm(`Zablokować ${u.username}? Nie zaloguje się, dopóki nie odblokujesz.`)) return;
    const r = await act(() => post(`/players/${enc(u.username)}/${a}`), a === "ban" ? `${u.username} zablokowany` : a === "unban" ? `${u.username} odblokowany` : undefined);
    if (r && a === "password") {
      tempPw = { user: u.username, password: r.password };
      pwOpen = true;
    }
    load();
  }

  async function remove(e: SubmitEvent) {
    e.preventDefault();
    delError = "";
    try {
      await post(`/players/${enc(delUser)}/delete`, { password: delPassword });
      delOpen = false;
      toast(`Konto ${delUser} usunięte`);
      load();
    } catch (err) {
      delError = (err as Error).message;
    }
    delPassword = "";
  }

  async function createInvites() {
    const r = await act(() => post("/invites", { count }));
    if (r) {
      created = r;
      load();
    }
  }
  async function revoke(code: string) {
    if (!confirm(`Cofnąć zaproszenie ${code}?`)) return;
    await act(() => del(`/invites/${enc(code)}`), "Zaproszenie cofnięte");
    created = created.filter((c) => c.code !== code);
    load();
  }
  const copy = (t: string) => navigator.clipboard?.writeText(t).then(() => toast("Skopiowano"));
</script>

<div class="page">
  <div class="head">
    <div>
      <h1>Gracze i zaproszenia</h1>
      <p class="sub">Konta z serwera kont Blop. Obecność z launchera (hub).</p>
    </div>
  </div>
  {#if error}<p class="err">{error}</p>{/if}

  <div class="grid g-wide">
    <div class="card" style="padding: 8px 12px">
      <table class="t">
        <thead><tr><th>Gracz</th><th>Teraz</th><th class="hide-m">Postacie</th><th>Stan</th><th></th></tr></thead>
        <tbody>
          {#each users as u (u.uuid)}
            <tr>
              <th scope="row">
                <span class="row" style="flex-wrap: nowrap"><Head name={nick(u)} /><span>
                  <b>{nick(u)}</b>
                  {#if nick(u).toLowerCase() !== u.username.toLowerCase()}<span class="small faint"> · login {u.username}</span>{/if}
                  {#if formerOf(u)}<span class="small faint"> · dawniej {formerOf(u)}</span>{/if}
                  {#if u.names?.length}<details class="hist"><summary class="small muted">Historia nicków ({u.names.length})</summary>
                    <ul class="small muted">{#each u.names as h}<li>{h.from} → {h.to} · {when(h.at)}{h.by === "admin" ? " (admin)" : ""}</li>{/each}</ul></details>{/if}
                </span></span>
              </th>
              <td>
                {#if u.presence?.state === "playing" || u.presence?.state === "online"}<span class="dotc ok"></span>{/if}
                {now(u)}
              </td>
              <td class="hide-m muted small">{u.players.join(", ")}</td>
              <td>
                {#if u.admin}<span class="tag ok">admin</span>
                {:else if u.locked}<span class="tag bad">zablokowany</span>
                {:else if !u.presence}<span class="tag info">nowe</span>
                {:else}<span class="tag">aktywne</span>{/if}
              </td>
              <td class="r" style="position: relative">
                  <button class="btn sm icon" aria-label="Akcje: {u.username}" aria-expanded={menu === u.uuid} onclick={(e) => (e.stopPropagation(), (menu = menu === u.uuid ? null : u.uuid))}>⋯</button>
                  {#if menu === u.uuid}
                    <div class="menu" role="menu">
                      <button role="menuitem" onclick={() => openRename(u)}>Zmień nick…</button>
                      {#if !u.admin && !u.protected}
                      <button role="menuitem" onclick={() => action(u, "password")}>Ustaw nowe hasło…</button>
                      {#if u.locked}
                        <button role="menuitem" onclick={() => action(u, "unban")}>Odblokuj</button>
                      {:else}
                        <button role="menuitem" onclick={() => action(u, "ban")}>Zablokuj…</button>
                      {/if}
                      <button role="menuitem" class="danger" onclick={() => ((menu = null), (delUser = u.username), (delError = ""), (delOpen = true))}>Usuń konto…</button>
                      {/if}
                    </div>
                  {/if}
              </td>
            </tr>
          {:else}
            <tr><td colspan="5" class="empty">{error ? "" : "Wczytywanie…"}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>

    <div class="stack">
      <div class="card">
        <div class="ch"><h2>Nowe zaproszenie</h2></div>
        <p class="small muted" style="margin-top: 0">Link otwiera launcher z wpisanym kodem. Każdy kod działa raz.</p>
        <div class="row">
          <label class="small muted" for="cnt">Ile</label>
          <input id="cnt" class="input sm" type="number" min="1" max="10" bind:value={count} style="width: 72px" />
          <button class="btn primary" onclick={createInvites}>Utwórz</button>
        </div>
        {#each created as c}
          <div class="item" style="margin-top: 10px">
            <div class="grow"><code>{c.code}</code><div class="small muted" style="word-break: break-all">{c.link}</div></div>
            <button class="btn sm" onclick={() => copy(c.link)}>Kopiuj</button>
          </div>
        {/each}
      </div>
      <div class="card">
        <div class="ch"><h2>Aktywne zaproszenia</h2><span class="meta">{invites.length}</span></div>
        {#each invites as i (i.code)}
          <div class="row" style="padding: 8px 0; border-top: 1px solid var(--color-border-subtle); flex-wrap: nowrap">
            <div class="grow"><code>{i.code}</code><div class="small muted">{i.createdAt ? when(Date.parse(i.createdAt)) : ""}</div></div>
            <button class="btn sm" onclick={() => copy(i.link)}>Kopiuj link</button>
            <button class="btn sm danger" onclick={() => revoke(i.code)}>Cofnij</button>
          </div>
        {:else}
          <p class="empty">Brak — utwórz nowe obok.</p>
        {/each}
      </div>
    </div>
  </div>
</div>

<Dialog bind:open={pwOpen} title="Nowe hasło tymczasowe">
  <div class="stack">
    <p style="margin: 0">Przekaż je graczowi <b>{tempPw.user}</b> — zmieni je w launcherze (Konto → Hasło).</p>
    <code style="font-size: 20px">{tempPw.password}</code>
    <div class="row"><button class="btn primary" onclick={() => copy(tempPw.password)}>Kopiuj</button><button class="btn" onclick={() => (pwOpen = false)}>Zamknij</button></div>
  </div>
</Dialog>

<Dialog bind:open={delOpen} title="Usuń konto {delUser}">
  <form class="stack" onsubmit={remove}>
    <p style="margin: 0">Konto, postacie i skiny znikną z serwera kont. Tego nie da się cofnąć (poza kopią zapasową).</p>
    <div class="field">
      <label for="dp">Twoje hasło (potwierdzenie)</label>
      <input id="dp" class="input" type="password" autocomplete="current-password" bind:value={delPassword} required />
    </div>
    {#if delError}<div class="err">{delError}</div>{/if}
    <div class="row"><button class="btn danger">Usuń konto</button><button type="button" class="btn" onclick={() => (delOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

<Dialog bind:open={renOpen} title="Zmień nick: {renUser ? nick(renUser) : ''}">
  <form class="stack" onsubmit={rename}>
    <div class="field">
      <label for="rn">Nowy nick</label>
      <input id="rn" class="input mono" bind:value={renName} required pattern="[A-Za-z0-9_]{'{'}3,16{'}'}" autocomplete="off" spellcheck="false" />
      <span class="hint">3–16 znaków: litery, cyfry i _. Login konta ({renUser?.username}) się nie zmienia; gracz zaloguje się nowym nickiem albo loginem. Znajomi przez 14 dni widzą „dawniej: …”. Bez limitu 30 dni, który ma gracz.</span>
    </div>
    <div class="row"><button class="btn primary" disabled={renBusy || !NICK.test(renName) || renName === (renUser ? nick(renUser) : "")}>{renBusy ? "Zmieniam…" : "Zmień nick"}</button><button type="button" class="btn" onclick={() => (renOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

<style>
  .hist summary {
    cursor: pointer;
    margin-top: 2px;
  }
  .hist ul {
    margin: 4px 0 0;
    padding-left: 16px;
  }
  .menu {
    position: absolute;
    right: 0;
    top: 100%;
    z-index: 10;
    background: var(--color-bg-elevated);
    border: 1px solid var(--color-border-default);
    border-radius: 8px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    min-width: 200px;
    box-shadow: var(--shadow-modal);
  }
  .menu button {
    background: none;
    border: 0;
    text-align: left;
    padding: 10px 12px;
    border-radius: 6px;
    font-weight: 500;
  }
  .menu button:hover {
    background: var(--color-border-default);
  }
  .menu .danger {
    color: #ff8a87;
  }
</style>
