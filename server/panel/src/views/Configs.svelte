<script lang="ts">
  import { del, enc, get, upload } from "../lib/api";
  import { size } from "../lib/format";
  import { act, toast } from "../lib/ui.svelte";

  let { id }: { id: string } = $props();

  let files: any[] = $state([]);
  let open: Record<string, boolean> = $state({ overrides: true, "overrides/config": true });
  let sel: string | null = $state(null);
  let file: any = $state(null);
  let text = $state("");
  let busy = $state(false);

  async function load() {
    files = (await act(() => get(`/packs/${enc(id)}/files`))) ?? [];
  }
  $effect(() => {
    void id;
    sel = null;
    file = null;
    load();
  });

  type Node = { name: string; path: string; dir: boolean; depth: number; f?: any };
  /** Flat tree in display order: folders first, then files; only under open folders. */
  const tree = $derived.by(() => {
    const out: Node[] = [];
    const dirs = new Set<string>();
    for (const f of files) {
      const parts = f.path.split("/");
      for (let i = 1; i < parts.length; i++) dirs.add(parts.slice(0, i).join("/"));
    }
    const entries: Node[] = [
      ...[...dirs].map((d) => ({ name: d.split("/").pop()!, path: d, dir: true, depth: d.split("/").length - 1 })),
      ...files.map((f) => ({ name: f.path.split("/").pop()!, path: f.path, dir: false, depth: f.path.split("/").length - 1, f })),
    ];
    const key = (n: Node) => n.path.split("/").map((p, i, a) => (i === a.length - 1 && !n.dir ? "1" : "0") + p).join("/");
    entries.sort((a, b) => key(a).localeCompare(key(b)));
    for (const n of entries) {
      const parents = n.path.split("/").slice(0, -1);
      if (parents.every((_, i) => open[parents.slice(0, i + 1).join("/")])) out.push(n);
    }
    return out;
  });
  const total = $derived(files.reduce((n, f) => n + (f.size ?? 0), 0));

  async function pick(path: string) {
    sel = path;
    file = await act(() => get(`/packs/${enc(id)}/file?path=${enc(path)}`));
    text = file?.text ?? "";
  }
  async function save() {
    if (!sel) return;
    busy = true;
    if (await act(() => upload("PUT", `/packs/${enc(id)}/file?path=${enc(sel!)}`, new Blob([text])), "Zapisano")) {
      file = { ...file, text };
      load();
    }
    busy = false;
  }
  async function remove() {
    if (!sel || !confirm(`Usunąć ${sel}?`)) return;
    if (await act(() => del(`/packs/${enc(id)}/file?path=${enc(sel!)}`), "Usunięto")) {
      sel = null;
      file = null;
      load();
    }
  }
  async function newFile() {
    const p = prompt("Ścieżka nowego pliku, np. overrides/config/mod.toml", "overrides/config/");
    if (!p) return;
    if (await act(() => upload("PUT", `/packs/${enc(id)}/file?path=${enc(p)}`, new Blob([""])))) {
      await load();
      pick(p);
    }
  }
  async function uploadFiles(list: FileList | null) {
    const f = list?.[0];
    if (!f) return;
    if (f.name.toLowerCase().endsWith(".zip")) {
      const into = prompt("Rozpakować do folderu:", "overrides/config");
      if (!into) return;
      const r = await act(() => upload("POST", `/packs/${enc(id)}/zip?into=${enc(into)}`, f));
      if (r) toast(`Wgrano ${r.files} plików`);
    } else {
      const dir = sel ? sel.split("/").slice(0, -1).join("/") : "overrides/config";
      const path = prompt("Zapisać jako:", `${dir}/${f.name}`);
      if (!path) return;
      await act(() => upload("PUT", `/packs/${enc(id)}/file?path=${enc(path)}`, f), "Wgrano");
    }
    load();
  }
  const stateText: Record<string, string> = { added: "nowy, niewydany", changed: "zmieniony, niewydany", removed: "usunięty, niewydany" };
</script>

<div class="cfg">
  <div class="card side">
    <div class="row" style="flex-wrap: nowrap; margin-bottom: 12px">
      <label class="btn sm grow">Wgraj plik / zip<input type="file" hidden onchange={(e) => uploadFiles((e.target as HTMLInputElement).files)} /></label>
      <button class="btn sm" onclick={newFile}>Nowy</button>
    </div>
    {#each tree as n (n.path)}
      {#if n.dir}
        <button class="node dir" style="padding-left: {8 + n.depth * 14}px" onclick={() => (open[n.path] = !open[n.path])} aria-expanded={!!open[n.path]}>
          {open[n.path] ? "▾" : "▸"} {n.name}
        </button>
      {:else}
        <button class="node" class:on={sel === n.path} class:gone={n.f.state === "removed"} style="padding-left: {22 + n.depth * 14}px" onclick={() => n.f.state !== "removed" && pick(n.path)}>
          {n.name}{#if n.f.state}<span class="st {n.f.state}">●</span>{/if}
        </button>
      {/if}
    {:else}
      <p class="empty small">Brak plików. Wgraj folder config jako zip.</p>
    {/each}
    <p class="small muted" style="margin-top: 12px">Pliki z <code>overrides/</code> trafiają do graczy, z <code>server-overrides/</code> tylko na serwer gry · {files.length} plików · {size(total)}</p>
  </div>
  <div class="card editor">
    {#if file}
      <div class="row bar">
        <code class="grow ell">{sel}</code>
        {#if files.find((f) => f.path === sel)?.state}<span class="small muted">{stateText[files.find((f) => f.path === sel).state]}</span>{/if}
        <button class="btn sm" onclick={remove}>Usuń</button>
        {#if !file.binary}<button class="btn primary sm" onclick={save} disabled={busy || text === file.text}>Zapisz</button>{/if}
      </div>
      {#if file.binary}
        <p class="empty" style="padding: 16px">Plik binarny ({size(file.size)}) — podmień go przez „Wgraj plik”.</p>
      {:else}
        <textarea class="code" bind:value={text} spellcheck="false" aria-label="Zawartość pliku"></textarea>
      {/if}
    {:else}
      <p class="empty" style="padding: 16px">Wybierz plik z listy.</p>
    {/if}
  </div>
</div>

<style>
  .cfg {
    display: grid;
    grid-template-columns: 260px minmax(0, 1fr);
    gap: 16px;
  }
  .side {
    padding: 12px;
  }
  .editor {
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .bar {
    padding: 10px 14px;
    border-bottom: 1px solid var(--color-border-subtle);
    flex-wrap: nowrap;
  }
  .editor textarea {
    flex: 1;
    min-height: 520px;
  }
  .node {
    display: block;
    width: 100%;
    text-align: left;
    background: none;
    border: 0;
    padding: 6px 8px;
    border-radius: 6px;
    color: var(--color-text-secondary);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .node.dir {
    color: var(--color-text-primary);
  }
  .node:hover,
  .node.on {
    background: var(--color-bg-elevated);
    color: var(--color-text-primary);
  }
  .node.gone {
    text-decoration: line-through;
    cursor: default;
  }
  .st {
    margin-left: 6px;
    font-size: 10px;
  }
  .st.added,
  .st.changed {
    color: var(--color-state-warning);
  }
  .st.removed {
    color: var(--color-state-danger);
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  label.btn {
    cursor: pointer;
  }
  @media (max-width: 760px) {
    .cfg {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
