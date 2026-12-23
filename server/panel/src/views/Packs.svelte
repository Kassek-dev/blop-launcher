<script lang="ts">
  import PackIcon from "../lib/PackIcon.svelte";
  import { ITEM_NAMES, MATERIAL_NAMES, packIcon } from "../../../../app/src/lib/design/packIcon";
  import { del, enc, get, post, put, upload } from "../lib/api";
  import { date, plural } from "../lib/format";
  import { act, go, toast } from "../lib/ui.svelte";
  import Dialog from "../lib/Dialog.svelte";
  import ModSettings from "../lib/ModSettings.svelte";
  import VersionSelect from "../lib/VersionSelect.svelte";
  import Configs from "./Configs.svelte";
  import ModBrowser from "./ModBrowser.svelte";

  let { id, tab }: { id?: string; tab?: string } = $props();

  let p: any = $state(null);
  let icons: Record<string, { icon: string | null; title: string | null }> = $state({});
  let error = $state("");
  const current = $derived(tab ?? "zawartosc");

  async function loadPack() {
    if (!id) return;
    try {
      p = await get(`/packs/${enc(id)}`);
      error = "";
    } catch (e) {
      p = null;
      error = (e as Error).message;
      return;
    }
    // Icons come from Modrinth; without an answer the rows keep the letter tile.
    const of = id;
    const r = await get(`/packs/${enc(of)}/mod-icons`).catch(() => null);
    if (r && of === id) icons = r;
  }
  $effect(() => {
    void id;
    updates = null;
    icons = {};
    loadPack();
  });
  const reload = loadPack;
  const setTab = (t: string) => go(`/paczki/${enc(id ?? "")}/${t}`);

  // ---- Delete the pack ----
  let delOpen = $state(false);
  let delConfirm = $state("");
  let delPassword = $state("");
  let delError = $state("");
  async function deletePack(e: SubmitEvent) {
    e.preventDefault();
    delError = "";
    try {
      await post(`/packs/${enc(id!)}/delete`, { password: delPassword });
      delOpen = false;
      toast(`Paczka ${id} usunięta — 30 dni w „Usunięte paczki”`);
      go("/paczki");
    } catch (err) {
      delError = (err as Error).message;
    }
    delPassword = "";
  }

  async function remove(m: any) {
    if (!confirm(`Usunąć ${m.name} z paczki? Gracze stracą go po następnym wydaniu.`)) return;
    if (await act(() => del(`/packs/${enc(id!)}/mods?key=${enc(m.key)}`), `Usunięto ${m.name}`)) reload();
  }

  // ---- Change a mod: version, side, optional ----
  let modOpen = $state(false);
  let mod: any = $state(null);
  let modVersion = $state("");
  let modSide = $state("");
  let modOptional = $state(false);
  let modOff = $state(false);
  let modDesc = $state("");
  let modBusy = $state(false);
  /** Modrinth's side, or what an uploaded file says (Fabric `environment`); null when nothing is known. */
  const autoSide = (m: any): string | null => (m.canPin ? (m.autoSide ?? "both") : (m.autoSide ?? null));
  const savedSide = (m: any): string => m.ownSide ?? (autoSide(m) ? "" : "both");
  function openMod(m: any) {
    mod = m;
    modVersion = m.pinnedId ?? "";
    modSide = savedSide(m);
    modOptional = !!m.optional;
    modOff = m.optional ? !m.optional.default : false;
    modDesc = m.optional?.description ?? "";
    modOpen = true;
  }
  const versionChanged = $derived(!!mod?.canPin && modVersion !== (mod.pinnedId ?? ""));
  const settingsChanged = $derived(
    !!mod &&
      (modSide !== savedSide(mod) ||
        modOptional !== !!mod.optional ||
        (modOptional && (modOff !== !mod.optional.default || modDesc.trim() !== (mod.optional.description ?? "")))),
  );
  async function saveMod(e: SubmitEvent) {
    e.preventDefault();
    modBusy = true;
    const notes: string[] = [];
    let ok = true;
    if (settingsChanged) {
      const r = await act(() => put(`/packs/${enc(id!)}/mod-settings`, { key: mod.key, side: modSide || null, optional: modOptional, off: modOff, description: modDesc.trim() || null }));
      ok = !!r;
      if (r?.length) notes.push(`do graczy trafią też wymagane mody: ${r.map((k: string) => k.replace("modrinth:", "")).join(", ")}`);
    }
    if (ok && versionChanged) {
      const r = await act(() => put(`/packs/${enc(id!)}/mod-versions`, { key: mod.key, version: modVersion || null }));
      ok = !!r;
      if (r?.length) notes.push(`doszły zależności: ${r.join(", ")}`);
      if (r) updates = null;
    }
    modBusy = false;
    if (ok) {
      modOpen = false;
      toast(notes.length ? `Zapisano; ${notes.join("; ")}` : "Zapisano — gracze dostaną zmianę po wydaniu");
    }
    reload();
  }

  // ---- Files from the admin's computer (ADR-0021) ----
  let uploading = $state("");
  let dragging = $state(false);
  const MOD_FILE = /\.(jar|zip)$/i;
  async function uploadMods(files: FileList | File[] | null | undefined) {
    const list = [...(files ?? [])];
    if (!list.length) return;
    const bad = list.filter((f) => !MOD_FILE.test(f.name));
    if (bad.length) toast(`Pominięto ${bad.map((f) => f.name).join(", ")} — tylko pliki .jar i .zip`, true);
    const added: string[] = [];
    const warnings: string[] = [];
    for (const f of list.filter((f) => MOD_FILE.test(f.name))) {
      uploading = f.name;
      const r = await act(() => upload("POST", `/packs/${enc(id!)}/mod-file?name=${enc(f.name)}`, f));
      if (r) {
        added.push(r.name);
        warnings.push(...(r.warnings ?? []));
      }
    }
    uploading = "";
    if (warnings.length) toast(`Uwaga: ${warnings.join(" · ")}`, true);
    else if (added.length) toast(`Dodano: ${added.join(", ")} — gracze dostaną po wydaniu`);
    if (added.length) reload();
  }
  function dropMods(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    uploadMods(e.dataTransfer?.files);
  }
  async function replaceMod(files: FileList | null) {
    const f = files?.[0];
    if (!f || !mod) return;
    if (!MOD_FILE.test(f.name)) return toast("Tylko pliki .jar i .zip", true);
    modBusy = true;
    const r = await act(() => upload("PUT", `/packs/${enc(id!)}/mod-file?key=${enc(mod.key)}&name=${enc(f.name)}`, f));
    modBusy = false;
    if (r) {
      modOpen = false;
      toast(r.warnings?.length ? `Podmieniono; uwaga: ${r.warnings.join(" · ")}` : `Podmieniono plik ${r.name} — gracze dostaną po wydaniu`, !!r.warnings?.length);
      reload();
    }
  }

  // ---- Game server address ----
  let srvAddress = $state("");
  let srvAuto = $state(true);
  let srvBusy = $state(false);
  const srvSaved = $derived(p?.server ? `${p.server.host}${p.server.port ? `:${p.server.port}` : ""}` : "");
  $effect(() => {
    srvAddress = p?.server?.example ? "" : srvSaved;
    srvAuto = p?.server ? p.server.autoConnect || p.server.example : true;
  });
  async function saveServer(e: SubmitEvent) {
    e.preventDefault();
    srvBusy = true;
    if (await act(() => put(`/packs/${enc(id!)}/server`, { address: srvAddress.trim(), autoConnect: srvAuto }).then(() => true), "Zapisano adres — gracze dostaną go po wydaniu")) await reload();
    srvBusy = false;
  }

  // ---- Updates ----
  let updates: any = $state(null);
  let checking = $state(false);
  let picked: Record<string, boolean> = $state({});
  async function checkUpdates() {
    checking = true;
    updates = await act(() => get(`/packs/${enc(id!)}/updates`));
    checking = false;
    picked = Object.fromEntries((updates?.updates ?? []).map((u: any) => [u.key, true]));
    if (updates && !updates.updates.length && !updates.loader) toast("Wszystko aktualne");
  }
  async function applyUpdates() {
    const keys = Object.entries(picked).filter(([, v]) => v).map(([k]) => k);
    if (!keys.length) return;
    checking = true;
    const r = await act(() => post(`/packs/${enc(id!)}/updates`, { keys }), "Zaktualizowano — zmiany czekają na wydanie");
    checking = false;
    if (r) {
      updates = null;
      reload();
    }
  }
  const updateOf = $derived(Object.fromEntries((updates?.updates ?? []).map((u: any) => [u.key, u])));

  // ---- Settings ----
  let toml = $state("");
  let tomlBusy = $state(false);
  $effect(() => {
    if (p) toml = p.toml;
  });
  async function saveToml() {
    tomlBusy = true;
    if (await act(() => put(`/packs/${enc(id!)}/toml`, { text: toml }), "Zapisano pack.toml")) reload();
    tomlBusy = false;
  }
  async function setImage(kind: "icon" | "banner", files: FileList | null) {
    const f = files?.[0];
    if (!f) return;
    if (await act(() => upload("PUT", `/packs/${enc(id!)}/image/${kind}`, f), kind === "icon" ? "Ikona ustawiona" : "Baner ustawiony")) {
      iconStamp++;
      reload();
    }
  }
  async function removeImage(kind: "icon" | "banner") {
    if (await act(() => del(`/packs/${enc(id!)}/image/${kind}`), "Usunięto")) reload();
  }

  const loaderName = (t: string) => ({ fabric: "Fabric", neoforge: "NeoForge", forge: "Forge" })[t] ?? t;
  const sideText = (s: string | null) => (s === "client" ? "tylko gracze" : s === "server" ? "tylko serwer gry" : "gracze i serwer gry");

  // ---- Icon (F-49): built-in animated item, own PNG, or the one picked from the id ----
  let iconStamp = $state(0);
  const iconSrc = $derived(p?.icon ? `/api/packs/${enc(p.id)}/image/icon?v=${enc(p.version)}&t=${iconStamp}` : null);
  let pickItem = $state("sword");
  let pickColour = $state("emerald");
  $effect(() => {
    const [i, c] = (p?.iconItem ?? "").split("-");
    if (ITEM_NAMES.includes(i)) pickItem = i;
    if (MATERIAL_NAMES.includes(c)) pickColour = c;
  });
  const chosen = $derived(`${pickItem}-${pickColour}`);
  async function setIconItem(item: string | null) {
    if (await act(() => put(`/packs/${enc(id!)}/icon-item`, { item }), item ? "Ikona ustawiona — widać ją po wydaniu" : "Ikona z id paczki")) reload();
  }
</script>

{#snippet modIcon(key: string, name: string)}
  {#if icons[key]?.icon}
    <img class="modicon" src={icons[key].icon} alt="" width="32" height="32" loading="lazy" referrerpolicy="no-referrer" />
  {:else}
    <span class="modicon letter" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>
  {/if}
{/snippet}

<div class="page">
  <a class="back" href="#/paczki">← Paczki</a>
  {#if error}<p class="err">{error}</p>{/if}

  {#if p}
    <div class="head">
      <div class="row" style="gap: 16px; flex-wrap: nowrap; align-items: center">
        <button class="iconbtn" title="Zmień ikonę" aria-label="Zmień ikonę" onclick={() => setTab("ustawienia")}>
          <PackIcon id={p.iconItem ?? p.id} src={iconSrc} size={64} />
        </button>
        <div>
          <h1 style="margin: 0">{p.name}</h1>
          <div class="row" style="margin-top: 8px; gap: 6px">
            <span class="tag">{loaderName(p.loader.type)} {p.resolved?.loader ?? p.loader.version}</span>
            <span class="tag">Minecraft {p.minecraft}</span>
            {#if p.releases.length}<span class="tag">wydana v{p.releases[0].version} · {date(p.releases[0].at)}</span>{:else}<span class="tag">niewydana</span>{/if}
            {#if p.changes.length && p.releases.length}<span class="tag warn">{plural(p.changes.length, "niewydana zmiana", "niewydane zmiany", "niewydanych zmian")}</span>{/if}
          </div>
        </div>
      </div>
      <div class="actions"><a class="btn primary lg" href="#/paczki/{enc(p.id)}/wydanie">Wydaj…</a></div>
    </div>

    {#if p.server?.example}
      <div class="err" style="margin-bottom: 16px">Adres serwera gry to wciąż przykład (<code>{srvSaved}</code>), więc gra nie połączy się z serwerem. <button class="link" onclick={() => setTab("ustawienia")}>Ustaw prawdziwy adres</button> i wydaj paczkę.</div>
    {/if}

    <div class="tabs" role="tablist">
      {#each [["zawartosc", `Zawartość · ${p.mods.length}`], ["dodaj", "+ Dodaj mody"], ["configi", "Configi"], ["wydania", "Wydania"], ["ustawienia", "Ustawienia"]] as [k, l]}
        <button role="tab" aria-selected={current === k} onclick={() => setTab(k)}>{l}</button>
      {/each}
    </div>

    {#if current === "zawartosc"}
      <div class="row" style="margin-bottom: 16px">
        <button class="btn primary" onclick={() => setTab("dodaj")}>+ Dodaj mody, resourcepacki, shadery…</button>
        <label class="btn" title="Plik moda z Twojego komputera (.jar) albo resourcepack/shader (.zip); gracze pobiorą go z serwera">
          {uploading ? `Wgrywam ${uploading}…` : "Wgraj plik…"}<input type="file" accept=".jar,.zip" multiple hidden disabled={!!uploading} onchange={(e) => { const t = e.target as HTMLInputElement; uploadMods(t.files).then(() => (t.value = "")); }} />
        </label>
        <span class="grow"></span>
        <button class="btn" onclick={checkUpdates} disabled={checking}>{checking ? "Sprawdzam…" : "Sprawdź aktualizacje"}</button>
      </div>
      {#if updates && (updates.updates.length || updates.loader)}
        <div class="box-ok" style="margin-bottom: 16px">
          <div class="row" style="margin-bottom: 10px">
            <b class="grow">{plural(updates.updates.length, "mod ma", "mody mają", "modów ma")} nowsze wersje dla {loaderName(p.loader.type)} {p.minecraft}</b>
            <button class="btn primary sm" onclick={applyUpdates} disabled={checking}>Aktualizuj zaznaczone ({Object.values(picked).filter(Boolean).length})</button>
          </div>
          {#each updates.updates as u (u.key)}
            <label class="row" style="padding: 4px 0"><input type="checkbox" bind:checked={picked[u.key]} /> {@render modIcon(u.key, u.name)} {u.name} <span class="small muted mono">{u.from} → {u.to}</span></label>
          {/each}
          {#if updates.loader}<p class="small muted" style="margin: 8px 0 0">Loader: {updates.loader.from} → {updates.loader.to} (zmienia się przy aktualizacji wszystkiego).</p>{/if}
        </div>
      {/if}
      <div class="card drop" class:dragging style="padding: 8px 12px" role="region" aria-label="Zawartość paczki — upuść tu pliki .jar"
        ondragover={(e) => { if (e.dataTransfer?.types.includes("Files")) { e.preventDefault(); dragging = true; } }}
        ondragleave={(e) => { if (e.currentTarget === e.target) dragging = false; }}
        ondrop={dropMods}>
        {#if dragging}<div class="dropnote">Upuść pliki .jar / .zip — trafią do paczki</div>{/if}
        <table class="t">
          <thead><tr><th>Nazwa</th><th class="hide-m">Wersja</th><th class="hide-m">Gdzie</th><th>Uwagi</th><th></th></tr></thead>
          <tbody>
            {#each p.mods as m (m.key)}
              <tr>
                <th scope="row">
                  <div class="modname">
                    {@render modIcon(m.key, m.name)}
                    <div><b>{m.version ? m.name : (icons[m.key]?.title ?? m.name)}</b>{#if m.file}<div class="small faint" title={m.file}>plik z serwera</div>{/if}<div class="mono small faint only-m">{m.version ?? ""}</div></div>
                  </div>
                </th>
                <td class="mono small hide-m">{m.version ?? "—"}{#if m.pinned}<span class="faint"> (przypięta)</span>{/if}</td>
                <td class="hide-m muted small">{sideText(m.side)}</td>
                <td>
                  {#if updateOf[m.key]}<span class="tag ok">aktualizacja {updateOf[m.key].to}</span>
                  {:else if m.status === "added"}<span class="tag warn">nowy, niewydany</span>
                  {:else if m.status === "updated" || m.status === "changed"}<span class="tag warn">zmieniony, niewydany</span>
                  {/if}
                  {#if m.optional}<span class="small muted">opcjonalny{m.optional.default ? "" : ", domyślnie wyłączony"}</span>
                  {:else if !m.status && m.path && !m.path.startsWith("mods/")}<span class="small muted">{m.path.split("/")[0]}</span>{/if}
                </td>
                <td class="r"><button class="btn sm" onclick={() => openMod(m)} aria-label="Zmień {m.name}">Zmień…</button> <button class="btn sm" onclick={() => remove(m)} aria-label="Usuń {m.name}">Usuń</button></td>
              </tr>
            {:else}
              <tr><td colspan="5" class="empty">Paczka jest pusta — <button class="link" onclick={() => setTab("dodaj")}>dodaj mody</button>.</td></tr>
            {/each}
            {#each p.changes.filter((c: any) => c.kind === "removed") as c}
              <tr><th scope="row" class="faint"><s>{c.text}</s></th><td class="hide-m"></td><td class="hide-m"></td><td><span class="tag bad">usunięty, niewydany</span></td><td></td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if current === "dodaj"}
      <ModBrowser id={p.id} minecraft={p.minecraft} loader={p.loader.type} onadded={reload} />
    {:else if current === "configi"}
      <Configs id={p.id} />
    {:else if current === "wydania"}
      <div class="card" style="padding: 8px 12px">
        <table class="t">
          <thead><tr><th>Wersja</th><th>Wydana</th></tr></thead>
          <tbody>
            {#each p.releases as r}<tr><th scope="row" class="mono">{r.version}</th><td>{date(r.at)}</td></tr>{:else}<tr><td colspan="2" class="empty">Jeszcze nie wydana.</td></tr>{/each}
          </tbody>
        </table>
      </div>
    {:else}
      <div class="grid g-wide">
        <div class="card" style="padding: 0; overflow: hidden">
          <div class="row" style="padding: 12px 16px; border-bottom: 1px solid var(--color-border-subtle)">
            <code class="grow">pack.toml</code>
            <button class="btn primary sm" onclick={saveToml} disabled={tomlBusy || toml === p.toml}>Zapisz</button>
          </div>
          <textarea class="code" bind:value={toml} spellcheck="false" aria-label="pack.toml"></textarea>
        </div>
        <div class="stack">
          <form class="card stack" onsubmit={saveServer}>
            <h2 style="margin: 0">Serwer gry</h2>
            <div class="field">
              <label for="srv">Adres (host albo host:port)</label>
              <input id="srv" class="input mono" bind:value={srvAddress} placeholder="np. mc.{location.hostname.replace(/^admin\./, "")}" spellcheck="false" autocapitalize="none" />
            </div>
            <label class="row"><input type="checkbox" bind:checked={srvAuto} /> Łącz z serwerem od razu po starcie gry</label>
            <p class="small muted" style="margin: 0">Puste pole = paczka bez serwera. Gracz może wyłączyć łączenie u siebie. Zmiana trafi do graczy po wydaniu.</p>
            <div class="row"><button class="btn primary sm" disabled={srvBusy}>Zapisz</button></div>
          </form>
          <div class="card">
            <h2>Ikona</h2>
            <div class="row" style="gap: 14px; flex-wrap: nowrap; margin-bottom: 12px">
              <div class="preview"><PackIcon id={chosen} size={72} /></div>
              <p class="small muted" style="margin: 0">Wybierz przedmiot i kolor — w launcherze ikona podskakuje i błyszczy po najechaniu. Własny PNG ma pierwszeństwo. Zmiana widoczna po wydaniu (launcher 0.9.1+, trzy ostatnie przedmioty 1.0.0+).</p>
            </div>
            <div class="items" role="group" aria-label="Przedmiot">
              {#each ITEM_NAMES as it}
                <button class="pick" aria-pressed={pickItem === it} title={it} onclick={() => (pickItem = it)}><PackIcon id="{it}-{pickColour}" size={40} /></button>
              {/each}
            </div>
            <div class="colours" role="group" aria-label="Kolor">
              {#each MATERIAL_NAMES as c}
                <button class="sw" aria-pressed={pickColour === c} title={c} aria-label={c} style:background={packIcon(`sword-${c}`).tint} onclick={() => (pickColour = c)}></button>
              {/each}
            </div>
            <div class="row" style="margin-top: 12px">
              <button class="btn primary sm" disabled={p.iconItem === chosen && !p.icon} onclick={() => setIconItem(chosen)}>Ustaw tę ikonę</button>
              <label class="btn sm">Własny PNG…<input type="file" accept="image/png" hidden onchange={(e) => setImage("icon", (e.target as HTMLInputElement).files)} /></label>
              {#if p.icon}<button class="btn sm" onclick={() => removeImage("icon")}>Usuń PNG</button>{/if}
              {#if p.iconItem && !p.icon}<button class="btn sm" onclick={() => setIconItem(null)}>Z id paczki</button>{/if}
            </div>
            <p class="small faint" style="margin: 8px 0 0">Teraz: {p.icon ? "własny PNG" : p.iconItem ? p.iconItem : "wybrana z id paczki"}.</p>
          </div>
          <div class="card">
            <h2>Baner</h2>
            <p class="small muted">Szeroki PNG lub WebP, ok. 2256×640. Widać go po wydaniu.</p>
            <div class="row">
              <label class="btn sm">Baner…<input type="file" accept="image/png,image/webp" hidden onchange={(e) => setImage("banner", (e.target as HTMLInputElement).files)} /></label>
              {#if p.banner}<button class="btn sm" onclick={() => removeImage("banner")}>Usuń baner</button>{/if}
            </div>
          </div>
          <div class="card dangerzone">
            <h2>Usuń paczkę</h2>
            <p class="small muted">Paczka od razu zniknie graczom z launchera (ich kopie i światy zostają u nich). Przez 30 dni da się ją przywrócić albo pobrać (Paczki → Usunięte paczki), potem znika na dobre.</p>
            <button class="btn danger sm" onclick={() => { delConfirm = ""; delError = ""; delOpen = true; }}>Usuń paczkę…</button>
          </div>
          <div class="card">
            <h2>Pomoc</h2>
            <p class="small muted">Tu zmienisz nazwę, opis, RAM (<code>[memory]</code>), argumenty JVM i reguły configów. Plik jest sprawdzany przed zapisem; <code>id</code> paczki musi zostać. Zmiany trafią do graczy z następnym wydaniem.</p>
          </div>
        </div>
      </div>
    {/if}
  {:else if !error}
    <p class="muted">Wczytuję…</p>
  {/if}
</div>

<Dialog bind:open={modOpen} title="Zmień: {mod?.name ?? ''}">
  <form class="stack" onsubmit={saveMod}>
    {#if mod && modOpen}
      {#if mod.canPin}<VersionSelect id="mver" pack={id!} project={mod.project} bind:value={modVersion} />{/if}
      {#if mod.file}
        <div class="field">
          <span class="label">Plik</span>
          <div class="row"><code class="grow" style="overflow-wrap: anywhere">{mod.file}</code>
            <label class="btn sm" class:disabled={modBusy}>Podmień plik…<input type="file" accept=".jar,.zip" hidden disabled={modBusy} onchange={(e) => replaceMod((e.target as HTMLInputElement).files)} /></label>
          </div>
          <span class="small muted">Nowsza wersja tego moda; ustawienia niżej zostają.</span>
        </div>
      {/if}
      <ModSettings id="mside" auto={autoSide(mod)} autoFrom={mod.canPin ? "Modrinth" : "pliku moda"} bind:side={modSide} bind:optional={modOptional} bind:off={modOff} bind:description={modDesc} />
    {/if}
    <p class="small muted" style="margin: 0">{#if mod?.version}Teraz w paczce: <span class="mono">{mod.version}</span>.{" "}{/if}Zmiany trafią do graczy po wydaniu.</p>
    <div class="row"><button class="btn primary" disabled={modBusy || !(versionChanged || settingsChanged)}>{modBusy ? "Zapisuję…" : "Zapisz"}</button><button type="button" class="btn" onclick={() => (modOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

<Dialog bind:open={delOpen} title="Usuń paczkę {id}">
  <form class="stack" onsubmit={deletePack}>
    <p style="margin: 0">{p?.version ? "Paczka zniknie graczom z launchera przy następnym odświeżeniu." : "Paczka nie była wydana — gracze jej nie widzą."} Serwer gry tej paczki trzeba najpierw usunąć.</p>
    <div class="field">
      <label for="dc">Wpisz <code>{id}</code>, żeby potwierdzić</label>
      <input id="dc" class="input" autocomplete="off" bind:value={delConfirm} required />
    </div>
    <div class="field">
      <label for="dpw">Twoje hasło</label>
      <input id="dpw" class="input" type="password" autocomplete="current-password" bind:value={delPassword} required />
    </div>
    {#if delError}<div class="err">{delError}</div>{/if}
    <div class="row"><button class="btn danger" disabled={delConfirm !== id}>Usuń paczkę</button><button type="button" class="btn" onclick={() => (delOpen = false)}>Anuluj</button></div>
  </form>
</Dialog>

<style>
  .modname {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .only-m {
    display: none;
    overflow-wrap: anywhere;
  }
  @media (max-width: 760px) {
    .only-m {
      display: block;
    }
    .modname {
      gap: 8px;
    }
    .t .tag {
      white-space: normal;
    }
  }
  .modicon {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-sm, 4px);
    object-fit: cover;
  }
  .modicon.letter {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--color-bg-elevated);
    color: var(--color-text-secondary);
    font-weight: 600;
  }
  .drop {
    position: relative;
  }
  .drop.dragging {
    outline: 2px dashed var(--color-accent-500);
    outline-offset: 2px;
  }
  .dropnote {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--color-bg-surface) 85%, transparent);
    font-weight: 600;
    z-index: 1;
    pointer-events: none;
  }
  .dangerzone {
    border-color: #5a2a2a;
  }
  .back {
    display: inline-block;
    margin-bottom: 12px;
    color: var(--color-text-secondary);
    text-decoration: none;
  }
  .back:hover {
    color: var(--color-text-primary);
  }
  .iconbtn,
  .pick {
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
    border-radius: var(--radius-lg);
  }
  .items {
    display: grid;
    grid-template-columns: repeat(6, 44px);
    gap: 6px;
  }
  .pick {
    padding: 2px;
    border: 2px solid transparent;
  }
  .pick[aria-pressed="true"] {
    border-color: var(--color-accent-500);
  }
  .colours {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .sw {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 2px solid var(--color-bg-surface);
    box-shadow: 0 0 0 1px var(--color-border-default);
    cursor: pointer;
  }
  .sw[aria-pressed="true"] {
    box-shadow: 0 0 0 2px var(--color-text-primary);
  }
  .link {
    background: none;
    border: 0;
    padding: 0;
    color: var(--color-accent-500);
    cursor: pointer;
    font: inherit;
  }
  label.btn {
    cursor: pointer;
  }
</style>
