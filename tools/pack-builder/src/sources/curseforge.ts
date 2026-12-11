// CurseForge sources need an API key (server/data/secrets/curseforge.key) — planned for milestone M3.
import { PbError } from "../util.ts";

export function curseforgeNotYet(): never {
  throw new PbError(
    "CurseForge sources are not implemented yet (milestone M3, needs the CurseForge API key). Use a Modrinth project for now.",
  );
}
