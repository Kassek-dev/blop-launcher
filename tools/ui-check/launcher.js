// Launcher UI in a browser with made-up data: for looking at a change and clicking through it without Tauri, an account
// or the game. Start `npm run dev` in app/ (port 1420), then run this file with Playwright (`browser_run_code_unsafe` with
// `filename`) and add the steps to check at the end.
// Commands the mock does not know return null; calls worth checking are collected in window.__calls.
async (page) => {
  const out = { errors: [] };
  page.on("pageerror", (e) => out.errors.push(e.message));
  await page.addInitScript(() => {
    const ago = (d, h) => new Date(Date.now() - d * 864e5 - h * 36e5).toISOString().slice(0, 19) + "Z";
    const pt = { total: 45000, week: 12600, recent: [{ start: ago(0, 1), seconds: 2700 }, { start: ago(1, 2), seconds: 8100 }, { start: ago(4, 2), seconds: 1800 }, { start: ago(9, 2), seconds: 14400 }, { start: ago(12, 1), seconds: 18000 }] };
    window.__pt = pt;
    const set = { memoryMb: null, jvmArgs: null, resolution: null, autoConnect: null };
    const base = { id: "blop", name: "Blop Survival", version: "1.0.6", minecraft: "1.21.1", loader: "neoforge", loaderVersion: "21.1.1", installedVersion: "1.0.6", server: "mc.bloppo.test", lastPlayed: ago(0, 1), installSize: 3e8 };
    const loc = { id: "l1", name: "Moja paczka", iconSeed: "gear-copper", iconImage: null, minecraft: "1.21.1", loader: "fabric", loaderVersion: "0.17", lastPlayed: ago(1, 0), created: ago(20, 0), modCount: 3 };
    const R = {
      session_get: { username: "kuba", playerName: "Kuba", uuid: "00000000-0000-0000-0000-000000000001", authServer: "x", offline: false },
      settings_get: { language: "pl" }, system_info: { totalMemoryMb: 32768, tray: true },
      app_info: { version: "0.9.1", coreVersion: "0.9.1", os: "linux", dataDir: "/x" },
      catalog_get: { packs: [{ ...base, summary: null, hasIcon: false, iconItem: "crown-gold", hasBanner: false }], announcements: [], offline: false },
      pack_details: { ...base, description: { pl: "Opis paczki.", en: "x" }, javaMajor: 21, autoConnect: true, playTime: pt, modCount: 42, memoryMinMb: 4096, memoryRecommendedMb: 6144, jvmArgs: [], changelog: [], optional: [], mods: [], settings: set },
      local_list: [loc], local_updates: [],
      local_get: { pack: loc, playTime: pt, originPackId: null, originName: null, sharedBy: null, sharedAt: null, modpack: null, serverHost: null, serverPort: null, autoConnect: true, settings: set, items: [{path:"mods/s.jar",name:"Sodium",kind:"mod",version:"0.9.4",enabled:true,dependency:false,pinned:false,projectId:"P1",iconUrl:null,pageUrl:null,size:1e6}], shaderMod: null, fingerprint: "x" },
      social_get: { friends: [], online: [], incoming: [], outgoing: [], invites: [], shares: [], servers: [] },
      update_info: { kind: "appimage", current: "0.9.1", available: "1.0.0", notes: "## Nowe\n- **Przykład** opisu wersji.", ready: true, downloading: false, releasesUrl: "https://github.com/x" },
    };
    let n = 1; const cbs = {}; window.__ls = {};
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
      transformCallback: (cb) => { cbs[n] = cb; return n++; },
      unregisterCallback: () => {},
      invoke: async (cmd, a) => {
        if (cmd === "plugin:event|listen") { window.__ls[a.event] = (p) => cbs[a.handler]({ event: a.event, id: 1, payload: p }); return 1; }
        if (cmd === "auth_change_password") { (window.__calls ??= []).push([a.current, a.new]); await new Promise(r=>setTimeout(r,100)); if (a.current !== "dobre-haslo") throw { code: "auth.invalid", message: "x" }; return { session: R.session_get, admin: window.__admin ?? false }; }
        if (cmd === "skin_get") return { image: null, slim: false, cape: null };
        if (cmd === "gallery_get") return [];
        if (cmd.startsWith("local_") && ["local_project","local_add","local_set_version"].includes(cmd)) (window.__calls ??= []).push([cmd, a.project ?? a.path, a.version]);
        if (cmd === "local_categories") return (await (await fetch("https://api.modrinth.com/v2/tag/category")).json()).filter((c) => ["mod","resourcepack","shader"].includes(c.project_type)).map((c) => ({ name: c.name, kind: c.project_type, group: c.header }));
        if (cmd === "local_search") { (window.__calls ??= []).push(["search", a.kind, a.sort, a.categories.join("+"), a.query, a.offset]); const fc = [["project_type:" + a.kind], ["versions:1.21.1"], ...a.categories.map((c) => ["categories:" + c])]; const r = await (await fetch(`https://api.modrinth.com/v2/search?query=${encodeURIComponent(a.query)}&index=${a.sort}&offset=${a.offset}&limit=20&facets=${encodeURIComponent(JSON.stringify(fc))}`)).json(); return { total: r.total_hits, hits: r.hits.map((h) => ({ projectId: h.project_id, slug: h.slug, title: h.title, author: h.author, description: h.description, iconUrl: h.icon_url, categories: h.categories, downloads: h.downloads, inPack: h.slug === "sodium" })) }; }
        if (cmd === "local_set_version") { const i = R.local_get.items[0]; i.pinned = !!a.version; i.version = a.version ? "0.9.2" : "0.9.4"; window.__cur = a.version ?? "v3"; return { added: [], missing: [] }; }
        if (cmd === "local_add") return { added: ["Jade"], missing: [] };
        if (cmd === "local_project") { const inp = a.project === "P1"; return { id: a.project, slug: "x", title: inp ? "Sodium" : "Jade", description: "Opis.", kind: "mod", iconUrl: null, categories: [], gallery: [], pageUrl: "x", side: "client", version: a.version ? "wybrana" : "0.9.4", newest: "0.9.4", versions: [["v4","1.0-beta","beta"],["v3","0.9.4","release"],["v2","0.9.2","release"]].map(([id, number, kind]) => ({ id, number, kind, date: "2026-12-07T03:11:44Z" })), itemPath: inp ? "mods/s.jar" : null, itemVersion: inp ? (window.__cur ?? "v3") : null, itemPinned: inp && R.local_get.items[0].pinned, dependencies: a.version ? ["Cloth"] : [], inPack: inp }; }
        if (cmd === "clipboard_read") return "wklejony\ntekst"; if (cmd === "local_open_folder" || cmd === "pack_play") (window.__calls ??= []).push([cmd, a]); return cmd in R ? structuredClone(R[cmd]) : null;
      },
    };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  });
  await page.setViewportSize({ width: 1200, height: 760 });
  await page.goto("http://localhost:1420/");
  await page.waitForTimeout(1500);

  // Steps to check, e.g. the account view and the password dialog:
  await page.locator('[aria-label="Konto"]').first().click();
  await page.getByRole("button", { name: "Zmień hasło…" }).click();
  out.dialog = await page.locator("[role=dialog]").innerText();
  await page.screenshot({ path: ".playwright-mcp/launcher.png" });
  return out;
}
