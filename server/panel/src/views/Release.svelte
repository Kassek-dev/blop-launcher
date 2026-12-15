<script lang="ts">
  import { enc, get, post } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { act, go, toast } from "../lib/ui.svelte";

  let { id }: { id: string } = $props();

  let bump = $state("patch");
  let pv: any = $state(null);
  let error = $state("");
  let loading = $state(false);
  let note = $state("");
  let noteTouched = $state(false);
  let announce = $state(true);
  let password = $state("");
  let busy = $state(false);
  let confirmOpen = $state(false);
  let games: any[] = $state([]);
  let prevVersion = $state("");

  const icon: Record<string, string> = { added: "+", updated: "↑", removed: "−", changed: "~" };
  const text = (c: any) => (typeof c.text === "string" ? c.text : (c.text?.pl ?? ""));

  async function load() {
    loading = true;
    error = "";
    try {
      pv = await get(`/packs/${enc(id)}/preview?bump=${bump}`);
      if (!noteTouched) note = pv.note ?? "";
    } catch (e) {
      error = (e as Error).message;
      pv = null;
    }
    loading = false;
  }
  $effect(() => {
    void bump;
    load();
  });
  $effect(() => {
    get(`/packs/${enc(id)}`).then((p) => (prevVersion = p.version)).catch(() => {});
    get("/games").then((g) => (games = g.filter((x: any) => x.pack === id))).catch(() => {});
  });

  async function release(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    const r = await act(() => post(`/packs/${enc(id)}/release`, { bump, note, announce, password }));
    password = "";
    busy = false;
    if (r) {
      confirmOpen = false;
      toast(`Wydano ${id} ${r.version} (katalog nr ${r.serial})`);
      go(`/paczki/${enc(id)}`);
    }
  }
</script>

<div class="page">
  <a class="back" href="#/paczki/{enc(id)}">← {id}</a>
  <div class="head" style="margin-top: 4px">
    <div>
      <h1>Wydanie {pv?.version ?? "…"}</h1>
      <p class="sub">Podgląd zmian względem v{prevVersion || "—"}. Nic nie jest jeszcze opublikowane.</p>
    </div>
  </div>
  {#if error}<div class="box-bad" style="margin-bottom: 16px">{error}</div>{/if}

  <div class="grid g2">
    <div class="stack">
      <div class="card">
        <div class="ch"><h2>Mody i zasoby</h2>{#if loading}<span class="meta">sprawdzam…</span>{/if}</div>
        {#each pv?.changes ?? [] as c}
          <div class="row ch-row"><span class="ic {c.kind}">{icon[c.kind] ?? "·"}</span><span>{text(c)}</span></div>
        {:else}
          {#if pv}<p class="empty">Bez zmian w modach.</p>{/if}
        {/each}
      </div>
      <div class="card">
        <div class="ch"><h2>Configi</h2></div>
        {#each pv?.files ?? [] as f}
          <div class="row ch-row"><span class="ic {f.kind === 'changed' ? 'changed' : f.kind}">{icon[f.kind === "changed" ? "changed" : f.kind]}</span><code>{f.path}</code></div>
        {:else}
          {#if pv}<p class="empty">Bez zmian w plikach.</p>{/if}
        {/each}
      </div>
    </div>
    <div class="stack">
      <div class="card">
        <div class="ch"><h2>Notatki dla graczy</h2><span class="meta">widać je w launcherze przy aktualizacji</span></div>
        <textarea class="input" style="width: 100%; min-height: 160px" bind:value={note} oninput={() => (noteTouched = true)} maxlength="2000" placeholder="Co nowego? (opcjonalnie)"></textarea>
        <div class="row" style="margin-top: 12px">
          <span class="small muted">Wersja</span>
          <div class="seg" role="group" aria-label="Rodzaj wydania">
            {#each [["patch", "poprawka"], ["minor", "nowe mody"], ["major", "duża zmiana"]] as [k, l]}
              <button type="button" aria-pressed={bump === k} onclick={() => (bump = k)}>{l}</button>
            {/each}
          </div>
          <span class="small muted">poprzednia {prevVersion}</span>
        </div>
        <label class="row small" style="margin-top: 12px"><input type="checkbox" bind:checked={announce} /> Ogłoszenie „nowa wersja” na ekranie Start (7 dni)</label>
      </div>
      {#each games as g}
        <div class="card">
          <h2>Serwer gry {g.pack}</h2>
          <p class="muted" style="margin-bottom: 0">{g.players?.length ? `${g.players.length} graczy online. ` : ""}Po wydaniu serwer ogłosi restart na czacie i zaktualizuje się po odliczaniu.</p>
        </div>
      {/each}
      <div class="row" style="justify-content: flex-end">
        <a class="btn" href="#/paczki/{enc(id)}">Wróć do edycji</a>
        <button class="btn primary lg" disabled={!pv || loading} onclick={() => (confirmOpen = true)}>Wydaj {pv?.version ?? ""}…</button>
      </div>
    </div>
  </div>
</div>

<Dialog bind:open={confirmOpen} title="Wydać {id} {pv?.version ?? ''}?">
  <form class="stack" onsubmit={release}>
    <p class="muted" style="margin: 0">Gracze zobaczą w launcherze przycisk „Zaktualizuj”. Potwierdź hasłem.</p>
    <input class="input" type="password" autocomplete="current-password" placeholder="Twoje hasło" bind:value={password} required aria-label="Twoje hasło" />
    <div class="row"><button class="btn primary" disabled={busy}>{busy ? "Wydaję…" : "Wydaj"}</button><button type="button" class="btn" onclick={() => (confirmOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

<style>
  .ch-row {
    padding: 6px 0;
    flex-wrap: nowrap;
  }
  .ic {
    width: 22px;
    height: 22px;
    border-radius: 5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    flex-shrink: 0;
    background: var(--color-bg-elevated);
  }
  .ic.added {
    background: #13241a;
    color: var(--color-accent-400);
  }
  .ic.updated,
  .ic.changed {
    background: #13202f;
    color: var(--color-state-info);
  }
  .ic.removed {
    background: #2a1517;
    color: #ff8a87;
  }
</style>
