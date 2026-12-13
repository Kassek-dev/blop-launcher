/** Display name of a pack's mod loader (`fabric` | `neoforge` | `forge`). */
export function loaderName(loader: string): string {
  return ({ fabric: "Fabric", neoforge: "NeoForge", forge: "Forge" } as Record<string, string>)[loader] ?? loader;
}
