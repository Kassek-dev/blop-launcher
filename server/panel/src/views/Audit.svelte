<script lang="ts">
  import { get, enc } from "../lib/api";
  import { shortIp, when } from "../lib/format";

  let items: any[] = $state([]);
  let q = $state("");
  let source = $state("");
  let kind = $state("");
  let more = $state(true);
  let loading = $state(false);
  let error = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function load(append = false) {
    loading = true;
    const before = append && items.length ? items[items.length - 1].at : 0;
    try {
      const r = await get(`/audit?q=${enc(q)}&source=${source}&kind=${kind}&before=${before}&limit=100`);
      items = append ? [...items, ...r] : r;
      more = r.length === 100;
      error = "";
    } catch (e) {
      error = (e as Error).message;
    }
    loading = false;
  }
  $effect(() => {
    void source;
    void kind;
    clearTimeout(timer);
    load();
  });
  function onSearch() {
    clearTimeout(timer);
    timer = setTimeout(() => load(), 300);
  }
  const kinds: [string, string][] = [["", "Wszystko"], ["login", "Logowanie"], ["players", "Gracze"], ["packs", "Paczki"], ["content", "Treści"], ["game", "Serwery gry"], ["server", "Serwer"]];
  const where = (e: any) => (e.source === "terminal" ? [e.actor, e.ip].filter(Boolean).join(" · ") : e.source === "panel" ? `${e.actor ? e.actor + " · " : ""}${shortIp(e.ip)}` : "—");
</script>

<div class="page">
  <div class="head">
    <div>
      <h1>Dziennik działań</h1>
      <p class="sub">Każda zmiana z panelu i z <code>blopctl</code>. Wpisy trzymane rok, wchodzą do kopii zapasowej.</p>
    </div>
  </div>
  <div class="row" style="margin-bottom: 16px; flex-wrap: nowrap">
    <input class="input grow" placeholder="Szukaj: gracz, paczka, komenda" bind:value={q} oninput={onSearch} aria-label="Szukaj" />
    <select class="input" style="width: auto" bind:value={source} aria-label="Źródło">
      <option value="">Panel i terminal</option><option value="panel">Panel</option><option value="terminal">Terminal</option><option value="system">System</option>
    </select>
    <select class="input hide-m" style="width: auto" bind:value={kind} aria-label="Rodzaj">
      {#each kinds as [k, l]}<option value={k}>{l}</option>{/each}
    </select>
  </div>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="card" style="padding: 8px 12px">
    <table class="t">
      <thead><tr><th>Kiedy</th><th>Skąd</th><th>Co</th><th class="hide-m">Kto / adres</th></tr></thead>
      <tbody>
        {#each items as e, i (i)}
          <tr>
            <td class="small muted" style="white-space: nowrap">{when(e.at)}</td>
            <td><span class="tag {e.ok ? (e.source === 'panel' ? 'ok' : e.source === 'terminal' ? 'info' : '') : 'warn'}">{e.source}</span></td>
            <td>{e.text}{#if !e.ok} <span class="small" style="color: var(--color-state-warning)">(nieudane)</span>{/if}</td>
            <td class="hide-m mono small muted">{where(e)}</td>
          </tr>
        {:else}
          <tr><td colspan="4" class="empty">{loading ? "Wczytywanie…" : "Brak wpisów."}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
  {#if more && items.length}<div class="row" style="justify-content: center; margin-top: 12px"><button class="btn" onclick={() => load(true)} disabled={loading}>Starsze wpisy</button></div>{/if}
  <p class="small muted">Adresy IP są skrócone w widoku; pełne są w pliku dziennika na serwerze.</p>
</div>
