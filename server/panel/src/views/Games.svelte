<script lang="ts">
  import { onMount, tick } from "svelte";
  import { enc, get, post, waitJob } from "../lib/api";
  import { duration, nickColor } from "../lib/format";
  import { act, go, toast } from "../lib/ui.svelte";

  let { pack }: { pack?: string } = $props();

  let games: any[] = $state([]);
  let error = $state("");
  let logs = $state("");
  let command = $state("");
  let job = $state("");
  let consoleEl: HTMLDivElement | undefined = $state();
  let follow = $state(true);

  const g = $derived(games.find((x) => x.pack === pack));

  async function load() {
    try {
      games = await get("/games");
      error = "";
      if (!pack && games.length === 1) go(`/serwery/${enc(games[0].pack)}`);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function loadLogs() {
    if (!pack) return;
    const l = await get(`/games/${enc(pack)}/logs?lines=500`).catch(() => null);
    if (typeof l === "string" && l !== logs) {
      logs = l;
      if (follow) {
        await tick();
        consoleEl?.scrollTo(0, consoleEl.scrollHeight);
      }
    }
  }
  onMount(() => {
    load();
    const a = setInterval(load, 15_000);
    const b = setInterval(loadLogs, 3_000);
    return () => (clearInterval(a), clearInterval(b));
  });
  $effect(() => {
    void pack;
    logs = "";
    loadLogs();
  });

  /** Console lines without docker's timestamp; level → colour. */
  const lines = $derived(
    logs
      .split("\n")
      .filter(Boolean)
      .map((l) => {
        const t = l.replace(/^\S+Z\s/, "");
        return { t, c: /\/(WARN)\]/.test(t) ? "w" : /\/(ERROR|FATAL)\]/.test(t) ? "e" : /<[^>]+>/.test(t) ? "c" : "" };
      }),
  );

  async function send(e?: SubmitEvent, cmd?: string) {
    e?.preventDefault();
    const c = (cmd ?? command).trim();
    if (!c || !pack) return;
    const r = await act(() => post(`/games/${enc(pack!)}/command`, { command: c }));
    if (r !== undefined) {
      if (!cmd) command = "";
      if (r) toast(String(r).slice(0, 300));
      setTimeout(loadLogs, 500);
    }
  }
  function quick(kind: "say" | "whitelist" | "weather" | "time") {
    const ask = {
      say: ["Wiadomość na czat:", "say "],
      whitelist: ["Nick do whitelisty:", "whitelist add "],
      weather: ["Pogoda (clear, rain, thunder):", "weather "],
      time: ["Czas (day, night, noon, midnight):", "time set "],
    }[kind];
    const v = prompt(ask[0]);
    if (v) send(undefined, ask[1] + v);
  }
  async function power(action: "start" | "stop" | "restart" | "backup") {
    const msg = { start: "Uruchomić serwer?", stop: "Zatrzymać serwer? Gracze zobaczą odliczanie.", restart: "Restart z odliczaniem?", backup: "" }[action];
    if (msg && !confirm(msg)) return;
    const r = await act(() => post(`/games/${enc(pack!)}/${action}`));
    if (r?.job) {
      job = "trwa…";
      try {
        const m = await waitJob(r.job, (m) => (job = m));
        toast(m);
      } catch (err) {
        toast((err as Error).message, true);
      }
      job = "";
      load();
    }
  }
  async function playerCmd(name: string, cmd: "op" | "deop" | "kick") {
    if (cmd === "kick" && !confirm(`Wyrzucić ${name} z serwera?`)) return;
    send(undefined, `${cmd} ${name}`);
  }
  const stateText = (s: string) => ({ running: "Działa", stopped: "Zatrzymany", starting: "Uruchamia się", unknown: "Nieznany" })[s] ?? s;
</script>

<div class="page">
  {#if error}<p class="err">{error}</p>{/if}
  {#if !pack || !g}
    <div class="head"><div><h1>Serwery gry</h1><p class="sub">Serwery Minecrafta na tej maszynie. Dodaje się je w terminalu: <code>sudo blopctl game add &lt;paczka&gt;</code>.</p></div></div>
    <div class="grid g2">
      {#each games as x (x.pack)}
        <a class="card plain" href="#/serwery/{enc(x.pack)}">
          <div class="ch"><h2>{x.pack}</h2><span class="tag {x.state === 'running' ? 'ok' : ''}">{stateText(x.state)}</span></div>
          <p class="muted" style="margin: 0">{x.address ?? ""} · {x.players?.length ?? 0}/{x.maxPlayers ?? "?"} graczy · paczka {x.version ?? "—"}</p>
        </a>
      {:else}
        <p class="empty">{error ? "" : "Na tej maszynie nie ma serwerów gry."}</p>
      {/each}
    </div>
  {:else}
    <div class="head">
      <div>
        {#if games.length > 1}<a class="back" href="#/serwery">← Serwery gry</a>{/if}
        <h1>Serwer gry {g.pack}</h1>
        <p class="sub row"><span class="dotc" class:ok={g.state === "running"} class:bad={g.failed}></span>{stateText(g.state)} · {g.address ?? ""} · paczka {g.version ?? "—"}{job ? ` · ${job}` : ""}</p>
      </div>
      <div class="actions">
        <button class="btn" onclick={() => power("backup")} disabled={!!job}>Kopia świata</button>
        {#if g.state === "running"}
          <button class="btn" onclick={() => power("restart")} disabled={!!job}>Restart z odliczaniem…</button>
          <button class="btn danger" onclick={() => power("stop")} disabled={!!job}>Zatrzymaj…</button>
        {:else}
          <button class="btn primary" onclick={() => power("start")} disabled={!!job}>Uruchom</button>
        {/if}
      </div>
    </div>

    <div class="grid g4" style="margin-bottom: 16px">
      <div class="card stat"><div class="label">Gracze</div><div class="value sm">{g.players?.length ?? 0} / {g.maxPlayers ?? "?"}</div></div>
      <div class="card stat"><div class="label">TPS (spark)</div><div class="value sm">{g.tps != null ? g.tps.toFixed(1).replace(".", ",") : "—"}</div></div>
      <div class="card stat"><div class="label">Pamięć</div><div class="value sm">{g.ram ?? "—"}</div><div class="note">limit {g.memory}</div></div>
      <div class="card stat"><div class="label">Działa od</div><div class="value sm">{g.startedAt ? duration(Date.now() - g.startedAt) : "—"}</div></div>
    </div>

    <div class="cols">
      <div class="card con">
        <div class="ch" style="padding: 14px 16px 0"><h2>Konsola</h2><label class="small muted row"><input type="checkbox" bind:checked={follow} /> na żywo · ostatnie 500 linii</label></div>
        <div class="console grow" bind:this={consoleEl}>
          {#each lines as l, i (i)}<div class={l.c}>{l.t}</div>{/each}
        </div>
        <form class="row cmd" onsubmit={send}>
          <input class="input grow mono" placeholder="Komenda bez ukośnika, np. say Cześć" bind:value={command} maxlength="256" aria-label="Komenda" disabled={g.state !== "running"} />
          <button class="btn primary" disabled={g.state !== "running"}>Wyślij</button>
        </form>
      </div>
      <div class="card">
        <h2>Online</h2>
        {#each g.players ?? [] as name}
          <div class="row pl">
            <span class="sq" style="background: {nickColor(name)}"></span>
            <b class="grow">{name}</b>
            <select class="input sm" style="width: auto" aria-label="Akcja: {name}" onchange={(e) => { const s = e.target as HTMLSelectElement; if (s.value) playerCmd(name, s.value as any); s.value = ""; }}>
              <option value="">⋯</option><option value="op">Daj opa</option><option value="deop">Zabierz opa</option><option value="kick">Wyrzuć</option>
            </select>
          </div>
        {:else}
          <p class="empty">Nikt nie gra.</p>
        {/each}
        <h2 style="margin-top: 16px">Szybkie komendy</h2>
        <div class="stack" style="gap: 8px; margin-top: 10px">
          <button class="btn" onclick={() => quick("say")} disabled={g.state !== "running"}>Wiadomość na czat…</button>
          <button class="btn" onclick={() => quick("whitelist")} disabled={g.state !== "running"}>Dodaj do whitelisty…</button>
          <button class="btn" onclick={() => quick("weather")} disabled={g.state !== "running"}>Pogoda…</button>
          <button class="btn" onclick={() => quick("time")} disabled={g.state !== "running"}>Czas…</button>
        </div>
        <p class="small muted">Każda komenda trafia do dziennika działań.</p>
      </div>
    </div>
  {/if}
</div>

<style>
  .plain {
    color: inherit;
    text-decoration: none;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: 16px;
  }
  .con {
    padding: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    height: 600px;
  }
  .con .ch {
    border-bottom: 1px solid var(--color-border-subtle);
    padding-bottom: 12px !important;
    margin: 0;
  }
  .cmd {
    padding: 12px 16px;
    border-top: 1px solid var(--color-border-subtle);
    flex-wrap: nowrap;
  }
  .pl {
    padding: 6px 0;
    flex-wrap: nowrap;
  }
  @media (max-width: 1100px) {
    .cols {
      grid-template-columns: minmax(0, 1fr);
    }
    .con {
      height: 460px;
    }
  }
</style>
