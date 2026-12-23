<script lang="ts">
  import { onMount } from "svelte";
  import { del, enc, get, post, upload } from "../lib/api";
  import { date } from "../lib/format";
  import { act } from "../lib/ui.svelte";
  import Dialog from "../lib/Dialog.svelte";
  import type { Pose } from "../lib/Skin3D.svelte";
  // three.js only when a 3D preview opens (keeps the panel's first load small).
  const skin3d = () => import("../lib/Skin3D.svelte");

  let list: any[] = $state([]);
  let packs: string[] = $state([]);
  let text = $state("");
  let en = $state("");
  let important = $state(false);
  let pack = $state("");
  let days = $state(7);
  let url = $state("");
  let busy = $state(false);

  let kind: "capes" | "skins" = $state("capes");
  let gallery: Record<string, any[]> = $state({ capes: [], skins: [] });

  async function load() {
    list = (await act(() => get("/announcements"))) ?? [];
    packs = (await get("/overview").catch(() => ({ packs: [] }))).packs ?? [];
    for (const k of ["capes", "skins"] as const) gallery[k] = (await get(`/gallery/${k}`).catch(() => [])) ?? [];
  }
  onMount(load);

  async function publish(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    const r = await act(() => post("/announcements", { text, en: en || null, important, pack: pack || null, days: days || null, url: url || null }));
    busy = false;
    if (r) {
      text = en = url = "";
      important = false;
      load();
    }
  }
  async function remove(id: string) {
    if (await act(() => del(`/announcements/${enc(id)}`), "Ogłoszenie usunięte")) load();
  }

  let gId = $state("");
  let gName = $state("");
  let gSlim = $state(false);
  let gFile: FileList | undefined = $state();
  let gOpen = $state(false);
  async function addImage(e: SubmitEvent) {
    e.preventDefault();
    const f = gFile?.[0];
    if (!f) return;
    const q = `?name=${enc(gName)}${gSlim ? "&slim=true" : ""}`;
    if (await act(() => upload("PUT", `/gallery/${kind}/${enc(gId)}${q}`, f), "Dodano do galerii")) {
      gOpen = false;
      gId = gName = "";
      load();
    }
  }
  async function removeImage(id: string) {
    if (!confirm(`Usunąć ${id} z galerii? Gracze, którzy go używają, zachowają go.`)) return;
    if (await act(() => del(`/gallery/${kind}/${enc(id)}`), "Usunięto")) load();
  }
  // F-62: a gallery item in 3D (a cape on the default figure).
  let view: any = $state(null);
  let viewOpen = $state(false);
  let pose = $state<Pose>("idle");
  let elytra = $state(false);
  function show(g: any) {
    view = { ...g, kind };
    elytra = false;
    viewOpen = true;
  }
  const textPl = (a: any) => (typeof a.text === "string" ? a.text : a.text?.pl);
</script>

<div class="page">
  <div class="head">
    <div>
      <h1>Ogłoszenia i galeria</h1>
      <p class="sub">Ogłoszenia widać na ekranie Start launchera albo na stronie paczki. Galeria to peleryny i skiny do wyboru w zakładce Konto.</p>
    </div>
  </div>
  <div class="grid g2">
    <form class="card stack" onsubmit={publish}>
      <h2>Nowe ogłoszenie</h2>
      <div class="field"><label for="tpl">Treść (PL)</label><textarea id="tpl" class="input" bind:value={text} required maxlength="500"></textarea></div>
      <div class="field"><label for="ten">Treść (EN, opcjonalnie)</label><input id="ten" class="input" bind:value={en} maxlength="500" placeholder="Bez tłumaczenia launcher pokaże tekst polski" /></div>
      <div class="row" style="align-items: flex-end">
        <div class="field">
          <span class="label">Poziom</span>
          <div class="seg" role="group" aria-label="Poziom">
            <button type="button" aria-pressed={!important} onclick={() => (important = false)}>Info</button>
            <button type="button" aria-pressed={important} onclick={() => (important = true)}>Ważne</button>
          </div>
        </div>
        <div class="field grow">
          <label for="gdz">Gdzie</label>
          <select id="gdz" class="input" bind:value={pack}><option value="">Ekran Start</option>{#each packs as p}<option value={p}>Paczka {p}</option>{/each}</select>
        </div>
        <div class="field" style="width: 120px"><label for="dn">Dni</label><input id="dn" class="input" type="number" min="1" max="365" bind:value={days} /></div>
      </div>
      <div class="field"><label for="lnk">Link (opcjonalnie)</label><input id="lnk" class="input" type="url" pattern="https://.*" bind:value={url} placeholder="https://" /></div>
      {#if text}
        <div class="field">
          <span class="label">Podgląd w launcherze</span>
          <div class="preview" class:imp={important}><span class="mark">{important ? "!" : "i"}</span><span class="grow">{text}</span></div>
        </div>
      {/if}
      <div class="row" style="justify-content: flex-end"><button class="btn primary" disabled={busy}>Opublikuj</button></div>
    </form>

    <div class="stack">
      <div class="card">
        <div class="ch"><h2>Aktywne</h2><span class="meta">{list.length}</span></div>
        <div class="stack" style="gap: 8px">
          {#each list as a (a.id)}
            <div class="item">
              <span class="tag {a.level === 'important' ? 'warn' : 'info'}">{a.level === "important" ? "Ważne" : "Info"}</span>
              <div class="grow">{textPl(a)}<div class="small muted">{a.packId ?? "Start"} · {a.until ? `do ${date(Date.parse(a.until))}` : "bez końca"}</div></div>
              <button class="btn sm" onclick={() => remove(a.id)}>Usuń</button>
            </div>
          {:else}
            <p class="empty">Brak ogłoszeń.</p>
          {/each}
        </div>
      </div>
      <div class="card">
        <div class="ch">
          <h2>Galeria</h2>
          <div class="seg" role="group" aria-label="Rodzaj">
            <button aria-pressed={kind === "capes"} onclick={() => (kind = "capes")}>Peleryny · {gallery.capes.length}</button>
            <button aria-pressed={kind === "skins"} onclick={() => (kind = "skins")}>Skiny · {gallery.skins.length}</button>
          </div>
        </div>
        <div class="gal">
          {#each gallery[kind] as g (g.id)}
            <div class="tile">
              <button class="look" title="Podgląd 3D" onclick={() => show(g)}><img src="/api/gallery/{kind}/{g.id}/png" alt="Podgląd 3D: {g.name}" class="pix" onerror={(e) => ((e.target as HTMLImageElement).style.visibility = "hidden")} /></button>
              <span class="small">{g.name}</span>
              <button class="link muted small" onclick={() => removeImage(g.id)}>Usuń</button>
            </div>
          {/each}
          <button class="tile add" onclick={() => (gOpen = !gOpen)}>+ Wgraj PNG</button>
        </div>
        {#if gOpen}
          <form class="stack" style="margin-top: 12px" onsubmit={addImage}>
            <div class="row">
              <input class="input grow" placeholder="id (np. szmaragd)" bind:value={gId} required pattern="[a-z0-9][a-z0-9\-]{'{'}1,47{'}'}" aria-label="Identyfikator" />
              <input class="input grow" placeholder="Nazwa dla graczy" bind:value={gName} aria-label="Nazwa" />
            </div>
            <input type="file" accept="image/png" bind:files={gFile} required aria-label="Plik PNG" />
            {#if kind === "skins"}<label class="row small"><input type="checkbox" bind:checked={gSlim} /> Smukłe ręce (Alex)</label>{/if}
            <div class="row"><button class="btn primary sm">Dodaj</button></div>
          </form>
        {/if}
        <p class="small muted" style="margin-bottom: 0">{kind === "capes" ? "Peleryna: PNG 64×32. Gracze wybierają ją w launcherze (Konto → Peleryna)." : "Skin: PNG 64×64 (albo 64×32). Gracze wybierają go w launcherze (Konto → Skin)."}</p>
      </div>
    </div>
  </div>
</div>

<Dialog bind:open={viewOpen} title={view ? `${view.name} — podgląd 3D` : ""}>
  {#if view && viewOpen}
    <div class="stack" style="align-items: center">
      {#await skin3d()}
        <p class="muted">Wczytuję podgląd…</p>
      {:then { default: Skin3D }}
      <Skin3D
        src={view.kind === "skins" ? `/api/gallery/skins/${view.id}/png` : null}
        slim={!!view.slim}
        cape={view.kind === "capes" ? `/api/gallery/capes/${view.id}/png` : null}
        {elytra}
        {pose}
        width={260}
        height={340}
        label="Przeciągnij, żeby obrócić"
      />
      {/await}
      <div class="seg" role="group" aria-label="Animacja">
        {#each [["idle", "Stoi"], ["walk", "Chodzi"], ["run", "Biegnie"], ["still", "Pauza"]] as [k, l]}<button aria-pressed={pose === k} onclick={() => (pose = k as Pose)}>{l}</button>{/each}
      </div>
      {#if view.kind === "capes"}
        <div class="seg" role="group" aria-label="Na plecach">
          <button aria-pressed={!elytra} onclick={() => (elytra = false)}>Peleryna</button>
          <button aria-pressed={elytra} onclick={() => (elytra = true)}>Elytra</button>
        </div>
      {/if}
      <p class="small muted" style="margin: 0">Przeciągnij postać, żeby ją obrócić.{view.kind === "capes" ? " Peleryna na domyślnej postaci." : ""}</p>
    </div>
  {/if}
</Dialog>

<style>
  .look {
    background: none;
    border: 0;
    padding: 0;
    cursor: zoom-in;
  }
  .preview {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 12px 14px;
    border-radius: 6px;
    background: #13202f;
    border: 1px solid #1d3550;
  }
  .preview.imp {
    background: #2b2312;
    border-color: #4a3a16;
  }
  .mark {
    font-weight: 700;
    color: var(--color-state-info);
  }
  .imp .mark {
    color: var(--color-state-warning);
  }
  .gal {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
  }
  .tile {
    background: var(--color-bg-elevated);
    border-radius: 6px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    border: 0;
    color: inherit;
    min-height: 92px;
    justify-content: center;
  }
  .tile.add {
    background: none;
    border: 1px dashed var(--color-border-strong);
    color: var(--color-text-secondary);
    font-size: 13px;
  }
  .pix {
    image-rendering: pixelated;
    width: 64px;
    height: 32px;
    object-fit: contain;
  }
</style>
