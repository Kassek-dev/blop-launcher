<!-- F-64: a player's pack proposal in full before "Utwórz paczkę": general info, compatibility with Modrinth (a warning;
     missing items are skipped on import), the diff against the server pack it was copied from, the content as in
     "Zawartość", and the config files with a preview. -->
<script lang="ts">
  import { enc, get, post } from "../lib/api";
  import Dialog from "../lib/Dialog.svelte";
  import { date, plural, size } from "../lib/format";
  import { act, go, toast } from "../lib/ui.svelte";

  let { open = $bindable(false), prop }: { open?: boolean; prop: any } = $props();

  const KIND: Record<string, string> = { mod: "mod", resourcepack: "resourcepack", shader: "shader" };
  const LOADER: Record<string, string> = { fabric: "Fabric", neoforge: "NeoForge", forge: "Forge" };

  let id = $state("");
  let busy = $state(false);
  let check: any = $state(null);
  let checkError = $state("");
  let tab = $state("zawartosc");
  let shown: any = $state(null);

  const pack = $derived(prop?.pack ?? {});
  const content: any[] = $derived(pack.content ?? []);
  const byId = $derived(Object.fromEntries(content.map((i) => [i.projectId, i.name])));
  const counts = $derived({
    mod: content.filter((i) => i.type === "mod").length,
    resourcepack: content.filter((i) => i.type === "resourcepack").length,
    shader: content.filter((i) => i.type === "shader").length,
  });
  const total = $derived(content.reduce((a, i) => a + (i.size ?? 0), 0));
  const missing = $derived(new Set((check?.missing ?? []).map((m: any) => m.versionId)));
  const sorted = $derived([...content].sort((a, b) => (a.type === b.type ? a.name.localeCompare(b.name, "pl") : a.type.localeCompare(b.type))));

  $effect(() => {
    if (!open || !prop) return;
    const nr = prop.nr;
    id = (pack.name ?? "paczka").toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "paczka";
    check = null;
    checkError = "";
    shown = null;
    tab = "zawartosc";
    get(`/proposals/${nr}/check`)
      .then((r) => {
        if (prop?.nr === nr) check = r;
      })
      .catch((e) => {
        if (prop?.nr === nr) checkError = (e as Error).message;
      });
  });

  async function create(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    const r = await act(() => post(`/proposals/${prop.nr}/import`, { id }));
    busy = false;
    if (r) {
      toast(`Utworzono ${id}: ${r.added} pozycji${r.failed?.length ? `, pominięto ${r.failed.length}` : ""}${r.configs ? `, ${r.configs} plików configu` : ""}`);
      open = false;
      go(`/paczki/${enc(id)}`);
    }
  }
</script>

<Dialog bind:open wide title="Propozycja nr {prop?.nr ?? ''}: {pack.name ?? ''}">
  {#if prop}
    <form class="stack" onsubmit={create}>
      <div class="info">
        <div><span class="k">Od</span><b>{prop.from}</b></div>
        <div><span class="k">Wysłana</span>{prop.created ? date(prop.created) : "—"}</div>
        <div><span class="k">Minecraft</span>{pack.minecraft}</div>
        <div><span class="k">Loader</span>{pack.loader ? `${LOADER[pack.loader.type] ?? pack.loader.type} ${pack.loader.version}` : "vanilla"}</div>
        <div><span class="k">Serwer</span>{pack.server ? `${pack.server.host}${pack.server.port ? `:${pack.server.port}` : ""}` : "—"}</div>
        <div><span class="k">Rozmiar</span>{size(total)}</div>
        <div>
          <span class="k">Zawartość</span>{[plural(counts.mod, "mod", "mody", "modów"), counts.resourcepack ? plural(counts.resourcepack, "resourcepack", "resourcepacki", "resourcepacków") : "", counts.shader ? plural(counts.shader, "shader", "shadery", "shaderów") : ""].filter(Boolean).join(" · ")}
        </div>
        <div><span class="k">Configi</span>{prop.configFiles?.length ? `${plural(prop.configFiles.length, "plik", "pliki", "plików")}${pack.configs?.size ? ` · ${size(pack.configs.size)}` : ""}` : "brak"}</div>
      </div>
      {#if prop.comment}<blockquote>„{prop.comment}”</blockquote>{/if}
      {#if pack.skipped}<p class="small muted" style="margin: 0">Gracz miał też {plural(pack.skipped, "plik", "pliki", "plików")} spoza Modrinth — nie zostały wysłane.</p>{/if}

      {#if checkError}
        <p class="err">Nie udało się sprawdzić zgodności z Modrinth: {checkError}</p>
      {:else if !check}
        <p class="small muted" style="margin: 0">Sprawdzam, czy wszystkie wersje są nadal na Modrinth…</p>
      {:else if check.missing.length}
        <div class="warnbox">
          <b>Na Modrinth nie ma już: {plural(check.missing.length, "pozycja", "pozycje", "pozycji")}</b> — przy tworzeniu paczki zostaną pominięte:
          {check.missing.map((m: any) => m.name).join(", ")}.
        </div>
      {:else}
        <p class="small ok-t" style="margin: 0">✓ Wszystkie {check.checked} wersje są dostępne na Modrinth.</p>
      {/if}

      <div class="tabs" role="tablist">
        <button type="button" role="tab" aria-selected={tab === "zawartosc"} onclick={() => (tab = "zawartosc")}>Zawartość · {content.length}</button>
        {#if prop.diff}<button type="button" role="tab" aria-selected={tab === "roznice"} onclick={() => (tab = "roznice")}>Różnice z „{prop.diff.packName}”</button>{/if}
        <button type="button" role="tab" aria-selected={tab === "configi"} onclick={() => (tab = "configi")}>Configi · {prop.configFiles?.length ?? 0}</button>
      </div>

      {#if tab === "zawartosc"}
        <div class="scroll">
          <table class="t">
            <thead><tr><th>Nazwa</th><th>Wersja</th><th class="hide-m">Typ</th><th class="hide-m">Rozmiar</th><th class="hide-m">Wymagany przez</th></tr></thead>
            <tbody>
              {#each sorted as i (i.projectId)}
                <tr class:gone={missing.has(i.versionId)}>
                  <th scope="row">
                    <div class="modname">
                      {#if i.iconUrl}<img src={i.iconUrl} alt="" width="28" height="28" loading="lazy" referrerpolicy="no-referrer" />{:else}<span class="letter">{i.name.slice(0, 1)}</span>{/if}
                      <a href="https://modrinth.com/project/{enc(i.projectId)}" target="_blank" rel="noopener noreferrer">{i.name}</a>
                      {#if missing.has(i.versionId)}<span class="tag bad">brak na Modrinth</span>{/if}
                    </div>
                  </th>
                  <td class="mono small">{i.versionNumber ?? "—"}</td>
                  <td class="hide-m small muted">{KIND[i.type] ?? i.type}</td>
                  <td class="hide-m small muted">{i.size ? size(i.size) : "—"}</td>
                  <td class="hide-m small muted">{(i.requiredBy ?? []).map((r: string) => byId[r] ?? r).join(", ")}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else if tab === "roznice" && prop.diff}
        {@const d = prop.diff}
        <p class="small muted" style="margin: 0">
          Porównanie z paczką serwera <b>{d.packName}</b> {d.exact ? `w wersji ${d.version}, z której gracz zrobił kopię` : `(wersji ${d.version} nie ma już w migawkach — porównanie z ostatnim wydaniem)`}. Bez zmian: {d.same}.
          {#if d.serverFiles}Pliki z serwera ({d.serverFiles}) nie są wysyłane w propozycji.{/if}
        </p>
        <div class="scroll">
          {#each [["Dodane przez gracza", d.added, "ok"], ["Inna wersja", d.changed, "warn"], ["Usunięte przez gracza", d.removed, "bad"]] as [label, list, cls]}
            {#if (list as any[]).length}
              <h4>{label} · {(list as any[]).length}</h4>
              <ul class="diff">
                {#each list as any[] as x}
                  <li><span class="tag {cls}">{cls === "ok" ? "+" : cls === "bad" ? "−" : "≠"}</span> {x.name}
                    <span class="mono small muted">{x.from !== undefined ? `${x.from ?? "?"} → ${x.to ?? "?"}` : (x.version ?? "")}</span></li>
                {/each}
              </ul>
            {/if}
          {/each}
          {#if !d.added.length && !d.changed.length && !d.removed.length}<p class="muted">Ta sama zawartość co paczka serwera (różnić się mogą configi).</p>{/if}
        </div>
      {:else}
        {#if !prop.configFiles?.length}
          <p class="muted">Gracz nie dołączył folderu config.</p>
        {:else}
          <div class="configs">
            <ul class="files">
              {#each prop.configFiles as f (f.path)}
                <li><button type="button" class:on={shown === f} disabled={f.text === undefined} onclick={() => (shown = f)}>{f.path}<span class="small muted"> · {size(f.size)}</span></button></li>
              {/each}
            </ul>
            <pre class="preview">{shown ? shown.text : "Wybierz plik, żeby zobaczyć treść (pliki binarne i większe niż 64 KB są bez podglądu)."}</pre>
          </div>
        {/if}
      {/if}

      <div class="field">
        <label for="pid">Identyfikator nowej paczki</label>
        <input id="pid" class="input" bind:value={id} required pattern="[a-z0-9][a-z0-9\-]{'{'}1,47{'}'}" />
        <span class="hint">Mody w wersjach gracza, configi w overrides/config. Niczego nie wydaje.</span>
      </div>
      <div class="row">
        <button class="btn primary" disabled={busy}>{busy ? "Tworzę…" : "Utwórz paczkę"}</button>
        <button type="button" class="btn" onclick={() => (open = false)}>Anuluj</button>
      </div>
    </form>
  {/if}
</Dialog>

<style>
  .info {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 8px 16px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
  }
  .k {
    display: block;
    font-size: 12px;
    color: var(--color-text-secondary);
  }
  blockquote {
    margin: 0;
    padding: 8px 12px;
    border-left: 3px solid var(--color-accent-500);
    color: var(--color-text-secondary);
  }
  .warnbox {
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: #2b2312;
    border: 1px solid #4a3a16;
  }
  .ok-t {
    color: var(--color-state-success);
  }
  .scroll {
    max-height: 340px;
    overflow-y: auto;
  }
  .modname {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .modname img,
  .letter {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-sm, 4px);
    flex: none;
  }
  .letter {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--color-bg-elevated);
    color: var(--color-text-secondary);
    font-weight: 600;
  }
  .modname a {
    color: var(--color-text-primary);
    text-decoration: none;
  }
  .modname a:hover {
    text-decoration: underline;
  }
  tr.gone th,
  tr.gone td {
    opacity: 0.6;
  }
  h4 {
    margin: 10px 0 6px;
    font-size: 14px;
  }
  .diff {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .configs {
    display: grid;
    grid-template-columns: minmax(0, 260px) minmax(0, 1fr);
    gap: 12px;
    max-height: 340px;
  }
  .files {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
  }
  .files button {
    width: 100%;
    text-align: left;
    background: none;
    border: 0;
    border-radius: var(--radius-sm, 4px);
    padding: 4px 8px;
    color: var(--color-text-primary);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .files button.on {
    background: var(--color-bg-elevated);
  }
  .files button:disabled {
    color: var(--color-text-secondary);
    cursor: default;
  }
  .preview {
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-base, #0c0e11);
    overflow: auto;
    font-size: 12px;
    white-space: pre-wrap;
  }
  @media (max-width: 760px) {
    .configs {
      grid-template-columns: 1fr;
    }
  }
</style>
