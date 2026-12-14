<script lang="ts">
  import { onMount } from "svelte";
  import { del, enc, get, post, waitJob } from "../lib/api";
  import { date, plural, size, when } from "../lib/format";
  import { act, toast } from "../lib/ui.svelte";

  let st: any = $state(null);
  let reports: any[] = $state([]);
  let sel: any = $state(null);
  let log = $state("");
  let doctor: any[] | null = $state(null);
  let checking = $state(false);
  let backupJob = $state("");
  let error = $state("");

  async function load() {
    try {
      const o = await get("/overview");
      st = o.status;
      reports = (await get("/reports")).reports ?? [];
      error = "";
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);

  const svcText: Record<string, string> = { caddy: "auth., packs., hub., admin. · certyfikaty", drasl: "konta graczy", hub: "znajomi, zgłoszenia, statystyki" };
  async function restart(name: string) {
    if (!confirm(`Zrestartować ${name}? Przez kilka sekund usługa nie odpowie.`)) return;
    if (await act(() => post(`/services/${enc(name)}/restart`), `${name} zrestartowany`)) load();
  }
  async function check() {
    checking = true;
    doctor = (await act(() => get("/doctor"))) ?? null;
    checking = false;
  }
  async function backup() {
    const r = await act(() => post("/backups"));
    if (r?.job) {
      backupJob = "trwa…";
      try {
        toast(await waitJob(r.job, (m) => (backupJob = m)));
      } catch (e) {
        toast((e as Error).message, true);
      }
      backupJob = "";
      load();
    }
  }
  async function open(r: any) {
    sel = r;
    log = "";
    const t = await act(() => get(`/reports/${enc(r.code)}`));
    log = typeof t === "string" ? t : JSON.stringify(t, null, 2);
  }
  function download() {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([log], { type: "text/plain" }));
    a.download = `${sel.code}.txt`;
    a.click();
    URL.revokeObjectURL(a.href);
  }
  async function removeReport() {
    if (!confirm(`Usunąć zgłoszenie ${sel.code}?`)) return;
    if (await act(() => del(`/reports/${enc(sel.code)}`), "Zgłoszenie usunięte")) {
      sel = null;
      load();
    }
  }
  const hintText: Record<string, string> = { memory: "pamięć", mods: "mody", java: "Java", gpu: "karta graficzna", unknown: "nieznana" };
  const lvl = (l: string) => (l === "Fail" ? "bad" : l === "Warn" ? "warn" : "ok");
</script>

<div class="page">
  <div class="head">
    <div>
      <h1>Serwer i kopie</h1>
      {#if st}<p class="sub">{st.domain} · {st.mode === "proxy" ? "tryb proxy (Caddy systemowy)" : "własny Caddy"} · blopctl {st.version}</p>{/if}
    </div>
    <div class="actions"><button class="btn" onclick={check} disabled={checking}>{checking ? "Sprawdzam…" : "Sprawdź serwer"}</button></div>
  </div>
  {#if error}<p class="err">{error}</p>{/if}

  {#if doctor}
    <div class="card" style="margin-bottom: 16px">
      <div class="ch"><h2>Wynik sprawdzenia</h2><button class="btn sm" onclick={() => (doctor = null)}>Zamknij</button></div>
      <div class="grid g2">
        {#each doctor as sec}
          <div>
            <b>{sec.title}</b>
            {#each sec.findings as f}
              <div class="row fnd"><span class="dotc {lvl(f.level)}"></span><span class="grow">{f.what}{#if f.hint}<div class="small muted">{f.hint}</div>{/if}</span></div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if st}
    <div class="grid g2" style="margin-bottom: 16px">
      <div class="card">
        <h2 style="margin-bottom: 12px">Usługi</h2>
        {#each st.services as s}
          <div class="row svc">
            <span class="dotc" class:ok={s.state === "running" && (!s.health || s.health === "healthy")} class:bad={s.state !== "running"} class:warn={s.state === "running" && s.health && s.health !== "healthy"}></span>
            <b style="width: 90px">{s.name}</b>
            <span class="grow small muted">{svcText[s.name] ?? ""}{s.health && s.health !== "healthy" ? ` · ${s.health}` : ""}</span>
            {#if ["caddy", "drasl", "hub"].includes(s.name)}<button class="btn sm" onclick={() => restart(s.name)}>Restart</button>{/if}
          </div>
        {/each}
        <div class="row svc"><span class="dotc ok"></span><b style="width: 90px">Panel</b><span class="grow small muted">ta strona · logi w Dzienniku</span></div>
      </div>
      <div class="card">
        <div class="ch"><h2>Kopie zapasowe</h2><button class="btn primary sm" onclick={backup} disabled={!!backupJob}>{backupJob ? "Robię kopię…" : "Zrób kopię teraz"}</button></div>
        <table class="t kv">
          <tbody>
            <tr><th scope="row">Ostatnia</th><td>{st.lastBackup ? `${when(st.lastBackup.at)} · ${size(st.lastBackup.size)}` : "nigdy"}</td></tr>
            <tr><th scope="row">Automatycznie</th><td>{st.backupDaily ? `codziennie, trzymane ${st.backupKeep} dni` : "wyłączone"}</td></tr>
            <tr><th scope="row">Na serwerze</th><td>{plural(st.backupCount, "kopia", "kopie", "kopii")}</td></tr>
          </tbody>
        </table>
        {#if backupJob}<p class="small muted">{backupJob}</p>{/if}
        {#if !st.backupRemote}
          <div class="box-bad small" style="margin-top: 12px"><b style="color: #ff8a87">Brak kopii poza serwerem.</b> Ustawia się ją w terminalu:<br /><code>sudo blopctl config set backup.remote …</code></div>
        {/if}
      </div>
    </div>
  {/if}

  <div class="card">
    <div class="ch"><h2>Zgłoszenia awarii</h2><span class="meta">gracze wysyłają je z okna awarii w launcherze</span></div>
    <div class="rep">
      <table class="t">
        <thead><tr><th>Kod</th><th>Gracz</th><th class="hide-m">Paczka</th><th>Przyczyna</th><th>Kiedy</th></tr></thead>
        <tbody>
          {#each reports as r (r.code)}
            <tr class:sel={sel?.code === r.code}>
              <th scope="row"><button class="link mono" onclick={() => open(r)}>{r.code.slice(5)}</button></th>
              <td>{r.player}</td>
              <td class="hide-m">{r.local ? `${r.packName ?? "?"} (własna)` : (r.pack ?? "—")}</td>
              <td class:warn={r.hint && r.hint !== "unknown"}>{hintText[r.hint] ?? r.hint ?? "—"}</td>
              <td class="small muted">{date(r.created)}</td>
            </tr>
          {:else}
            <tr><td colspan="5" class="empty">Brak zgłoszeń.</td></tr>
          {/each}
        </tbody>
      </table>
      {#if sel}
        <div class="stack" style="gap: 10px; min-width: 0">
          <div class="row"><b class="grow">{sel.code.slice(5)} · {sel.player} · {sel.pack ?? sel.packName ?? "—"}</b><button class="btn sm" onclick={download} disabled={!log}>Pobierz log</button><button class="btn sm" onclick={removeReport}>Usuń</button></div>
          <p class="small muted" style="margin: 0">{sel.os ?? "?"} · launcher {sel.launcherVersion ?? "?"} · kod wyjścia {sel.exitCode ?? "—"}</p>
          <div class="console" style="height: 360px; border-radius: 6px">{log || "Wczytywanie…"}</div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .svc {
    padding: 10px 0;
    flex-wrap: nowrap;
  }
  .fnd {
    padding: 4px 0;
    flex-wrap: nowrap;
    align-items: flex-start;
  }
  .fnd .dotc {
    margin-top: 7px;
  }
  .kv th {
    color: var(--color-text-secondary);
    font-size: 13px;
    width: 140px;
  }
  .rep {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .warn {
    color: var(--color-state-warning);
  }
  @media (max-width: 1100px) {
    .rep {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
