<script lang="ts">
  import Head from "../lib/Head.svelte";
  import { onMount } from "svelte";
  import { get, post } from "../lib/api";
  import Bars from "../lib/Bars.svelte";
  import Dialog from "../lib/Dialog.svelte";
  import { ago, plural, size, when } from "../lib/format";
  import { act, go } from "../lib/ui.svelte";

  let o: any = $state(null);
  let error = $state("");
  let range = $state<"24h" | "7d" | "30d">("7d");
  let samples: any[] = $state([]);
  let every = $state(300_000);
  let invite: any = $state(null);
  let inviteOpen = $state(false);

  async function load() {
    try {
      o = await get("/overview");
      error = "";
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function loadCharts() {
    const c = await get(`/charts?range=${range}`).catch(() => null);
    if (c) {
      samples = c.samples;
      every = c.every;
    }
  }
  onMount(() => {
    load();
    const t = setInterval(load, 30_000);
    return () => clearInterval(t);
  });
  $effect(() => {
    void range;
    loadCharts();
  });

  const span = $derived(range === "24h" ? 86_400_000 : range === "7d" ? 7 * 86_400_000 : 30 * 86_400_000);
  const buckets = $derived(range === "24h" ? 24 : range === "7d" ? 28 : 30);
  /** Highest player count in each bucket. */
  const bars = $derived.by(() => {
    const now = Date.now();
    const out = new Array(buckets).fill(0);
    for (const s of samples) {
      const i = Math.floor((s.at - (now - span)) / (span / buckets));
      if (i >= 0 && i < buckets) out[i] = Math.max(out[i], s.online);
    }
    return out;
  });
  const peak = $derived(samples.reduce((m, s) => (s.online > m.online ? s : m), { online: 0, at: 0 }));
  /** Player-hours per pack in the range. */
  const perPack = $derived.by(() => {
    const h: Record<string, number> = {};
    for (const s of samples) for (const [p, n] of Object.entries(s.playing ?? {})) h[p] = (h[p] ?? 0) + (n as number) * (every / 3_600_000);
    const list = Object.entries(h).sort((a, b) => b[1] - a[1]);
    const max = Math.max(1, ...list.map((x) => x[1]));
    return list.map(([name, hours]) => ({ name, hours, pct: (hours / max) * 100 }));
  });

  const services = $derived(o?.status?.services ?? []);
  const down = $derived(services.filter((s: any) => s.state !== "running" || (s.health && s.health !== "healthy")));
  const online = $derived(o?.hub?.online ?? []);
  const review = $derived.by(() => {
    if (!o) return [];
    const r: { level: string; title: string; text: string; at?: number; href?: string }[] = [];
    for (const p of o.proposals ?? [])
      r.push({ level: "warn", title: `Propozycja paczki od ${p.from}`, text: `„${p.name}” · ${p.minecraft} · ${plural(p.items, "pozycja", "pozycje", "pozycji")}`, at: p.created, href: "#/paczki" });
    for (const x of o.reports ?? [])
      r.push({ level: "warn", title: `Zgłoszenie awarii ${x.code.slice(5)}`, text: `${x.player} · ${x.pack ?? x.packName ?? "—"}${x.hint ? " · " + x.hint : ""}`, at: x.created, href: "#/serwer" });
    for (const s of down) r.push({ level: "bad", title: `Usługa ${s.name}: ${s.health ?? s.state}`, text: "Szczegóły: Serwer i kopie → Sprawdź serwer", href: "#/serwer" });
    if (o.status && !o.status.backupRemote)
      r.push({ level: "bad", title: "Brak kopii poza serwerem", text: "Konta, paczki i świat są tylko na tym serwerze. Ustawia się w terminalu: sudo blopctl config set backup.remote …" });
    if (o.status?.update?.latest && o.status.update.latest !== o.status.version)
      r.push({ level: "info", title: `Dostępna wersja ${o.status.update.latest}`, text: "Aktualizacja w terminalu: sudo blopctl update" });
    return r;
  });
  const diskUsed = $derived(o?.status?.disk?.total ? o.status.disk.total - o.status.disk.free : 0);

  async function newInvite() {
    const r = await act(() => post("/invites", { count: 1 }));
    if (r?.[0]) {
      invite = r[0];
      inviteOpen = true;
      load();
    }
  }
</script>

<div class="page">
  <div class="head">
    <div>
      <h1>Pulpit</h1>
      {#if o}
        <p class="sub row">
          <span class="dotc" class:ok={!down.length} class:bad={down.length}></span>
          {down.length ? `Problem z usługami: ${down.map((s: any) => s.name).join(", ")}` : "Wszystkie usługi działają"} · blopctl {o.status.version} · ostatnia kopia {o.status.lastBackup ? when(o.status.lastBackup.at) : "nigdy"}
        </p>
      {:else if error}
        <p class="err">{error}</p>
      {/if}
    </div>
    <div class="actions"><button class="btn primary" onclick={newInvite}>Nowe zaproszenie</button></div>
  </div>

  {#if o}
    <div class="grid g4" style="margin-bottom: 16px">
      <div class="card stat">
        <div class="label">Online teraz</div>
        <div class="value">{online.length}</div>
        <div class="note heads">{#each online.slice(0, 8) as pl (pl.name)}<span class="row" style="gap: 6px; flex-wrap: nowrap"><Head name={pl.name} size={18} />{pl.name}</span>{:else}nikt{/each}</div>
      </div>
      <a class="card stat plain" href="#/gracze">
        <div class="label">Konta</div>
        <div class="value">{o.users ?? "—"}</div>
        <div class="note">{o.hub ? `${o.hub.players} w hubie` : ""}</div>
      </a>
      <a class="card stat plain" href="#/paczki">
        <div class="label">Paczki</div>
        <div class="value">{o.packs?.length ?? "—"}</div>
        <div class="note">{(o.packs ?? []).join(", ")}</div>
      </a>
      <a class="card stat plain" href="#/gracze">
        <div class="label">Zaproszenia</div>
        <div class="value">{o.invites ?? "—"}</div>
        <div class="note">aktywne</div>
      </a>
    </div>

    <div class="grid g-wide" style="margin-bottom: 16px">
      <div class="card">
        <div class="ch">
          <h2>Gracze online</h2>
          <div class="seg" role="group" aria-label="Zakres">
            {#each [["24h", "24 h"], ["7d", "7 dni"], ["30d", "30 dni"]] as [k, l]}
              <button aria-pressed={range === k} onclick={() => (range = k as any)}>{l}</button>
            {/each}
          </div>
        </div>
        <Bars values={bars} labels={[range === "24h" ? "24 h temu" : range === "7d" ? "7 dni temu" : "30 dni temu", "teraz"]} />
        <p class="small muted" style="margin: 14px 0 0">
          {#if samples.length && peak.online}Szczyt: {peak.online} {peak.online === 1 ? "gracz" : "graczy"} ({when(peak.at)}).{:else if samples.length}Nikt nie grał w tym okresie.{:else}Brak próbek — pierwsza za kilka minut.{/if}
          Próbki co 5 minut, trzymane 90 dni.
        </p>
      </div>
      <div class="card">
        <div class="ch"><h2>Do przejrzenia</h2><span class="meta">{review.length}</span></div>
        <div class="stack" style="gap: 8px">
          {#each review as r}
            <svelte:element this={r.href ? "a" : "div"} href={r.href} class="item plain">
              <span class="dotc {r.level}"></span>
              <div class="grow">
                <div style="font-weight: 600">{r.title}</div>
                <div class="small muted">{r.text}</div>
              </div>
              {#if r.at}<span class="small muted">{ago(r.at)}</span>{/if}
            </svelte:element>
          {:else}
            <p class="empty">Nic do zrobienia.</p>
          {/each}
        </div>
      </div>
    </div>

    <div class="grid g2">
      <div class="card">
        <div class="ch"><h2>Granie wg paczek · {range === "24h" ? "24 h" : range === "7d" ? "7 dni" : "30 dni"}</h2></div>
        {#each perPack as p}
          <div class="row pp">
            <span class="grow">{p.name}</span>
            <div class="track"><div style="width: {p.pct}%"></div></div>
            <span class="muted h">{p.hours < 1 ? `${Math.round(p.hours * 60)} min` : `${Math.round(p.hours)} h`}</span>
          </div>
        {:else}
          <p class="empty">Nikt jeszcze nie grał w tym okresie.</p>
        {/each}
      </div>
      <div class="card">
        <div class="ch"><h2>Miejsce na dysku</h2><span class="meta">{size(diskUsed)} z {size(o.status.disk?.total)}</span></div>
        <div class="track big"><div style="width: {o.status.disk?.total ? (diskUsed / o.status.disk.total) * 100 : 0}%"></div></div>
        <p class="small muted">Wolne: {size(o.status.disk?.free)} · kopie zapasowe: {plural(o.status.backupCount, "plik", "pliki", "plików")}{o.status.lastBackup ? `, ostatnia ${size(o.status.lastBackup.size)}` : ""}</p>
      </div>
    </div>
  {/if}
</div>

<Dialog bind:open={inviteOpen} title="Nowe zaproszenie">
  {#if invite}
    <div class="stack">
      <p class="muted" style="margin: 0">Wyślij link znajomemu — otworzy launcher z wpisanym kodem. Działa raz.</p>
      <code class="mono" style="font-size: 18px">{invite.code}</code>
      <input class="input" readonly value={invite.link} onfocus={(e) => (e.target as HTMLInputElement).select()} />
      <div class="row">
        <button class="btn primary" onclick={() => navigator.clipboard?.writeText(invite.link)}>Kopiuj link</button>
        {#if navigator.share}<button class="btn" onclick={() => navigator.share({ text: invite.link })}>Udostępnij…</button>{/if}
        <button class="btn" onclick={() => ((inviteOpen = false), go("/gracze"))}>Wszystkie zaproszenia</button>
      </div>
    </div>
  {/if}
</Dialog>

<style>
  .heads {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
  }
  .plain {
    color: inherit;
    text-decoration: none;
  }
  .pp {
    flex-wrap: nowrap;
    margin: 10px 0;
  }
  .track {
    width: 45%;
    height: 10px;
    border-radius: 5px;
    background: var(--color-bg-elevated);
    overflow: hidden;
  }
  .track > div {
    height: 100%;
    background: var(--color-accent-500);
  }
  .track.big {
    width: 100%;
    height: 14px;
    margin-bottom: 12px;
  }
  .h {
    width: 64px;
    text-align: right;
  }
</style>
