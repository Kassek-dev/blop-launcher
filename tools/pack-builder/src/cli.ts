#!/usr/bin/env node
// Blop pack-builder — admin CLI (wiki/08-architecture/pack-builder.md).
import { readFileSync } from "node:fs";
import { Command, Option } from "commander";
import { addAnnouncement, readAnnouncements, removeAnnouncement, republish } from "./announce.ts";
import { add, init, keygen, remove, setServer, update } from "./commands.ts";
import { loadConfig } from "./config.ts";
import { release } from "./release.ts";
import { Schemas } from "./schema.ts";
import { parsePublicKeyFile } from "./sign.ts";
import { PbError } from "./util.ts";
import { listPacks, verifyPublic } from "./verify.ts";

const cfg = loadConfig();
const schemas = () => new Schemas(cfg.schemasDir);
const log = (msg: string) => console.log(msg);

const program = new Command()
  .name("pack-builder")
  .description(`Blop admin CLI. Sources: ${cfg.srcDir}\nPublic:  ${cfg.publicDir} (${cfg.publicUrl})`)
  .showHelpAfterError();

program
  .command("keygen")
  .description("create the Ed25519 catalog signing key (secrets/catalog-signing.key) and print the public key")
  .option("--force", "replace an existing key (key rotation!)")
  .action((o) => {
    const r = keygen(cfg, !!o.force);
    log(`private key: ${r.keyFile} (keep secret, back it up)`);
    log(`public key:  ${r.publicKey}`);
    log(`keyId:       ${r.keyId}`);
    log("Build the launcher with this public key (BLOP_CATALOG_PUBKEYS).");
  });

program
  .command("init <id>")
  .description("create a new pack source folder with pack.toml")
  .option("--minecraft <version>", "Minecraft version", "1.21.4")
  .addOption(new Option("--loader <type>", "mod loader").choices(["fabric", "neoforge", "forge"]).default("fabric"))
  .action((id, o) => log(`created ${init(cfg, id, o.minecraft, o.loader)}/pack.toml`));

program
  .command("add <id> <ref>")
  .description("add a mod: modrinth:<slug>[@version] | direct:files/<name>.jar (required Modrinth dependencies are added too)")
  .option("--optional", "player can turn it off (F-10)")
  .option("--off", "with --optional: disabled by default")
  .option("--description <text>", "with --optional: description shown to players")
  .option("--path <folder>", "target folder, e.g. shaderpacks/ (auto from Modrinth project type)")
  .option("--name <name>", "display name")
  .option("--allow-beta", "accept beta builds when no release exists")
  .addOption(new Option("--server-only", "game server only (players do not download it), e.g. Chunky").conflicts(["clientOnly"]))
  .option("--client-only", "players only (the game server skips it); automatic for Modrinth mods marked so")
  .action(async (id, ref, o) => {
    const r = await add(cfg, schemas(), id, ref, {
      optional: o.optional,
      optionalDefault: !o.off,
      description: o.description,
      path: o.path,
      name: o.name,
      allowBeta: o.allowBeta,
      side: o.serverOnly ? "server" : o.clientOnly ? "client" : undefined,
      log,
    });
    log(`added ${r.length} entr${r.length === 1 ? "y" : "ies"} to pack.toml; publish with: pack-builder release ${id}`);
  });

program
  .command("remove <id> <ref>")
  .description("remove a mod by key (e.g. sodium, modrinth:sodium, direct:files/x.jar)")
  .action((id, ref) => log(`removed ${remove(cfg, schemas(), id, ref)}`));

program
  .command("set-server <id> <address>")
  .description("game server address shown in the launcher (host or host:port); publish with release")
  .action((id, address) => {
    const s = setServer(cfg, schemas(), id, address);
    log(`server ${s.host}${s.port ? `:${s.port}` : ""} set in pack.toml; publish with: pack-builder release ${id}`);
  });

program
  .command("update <id> [mods...]")
  .description("re-resolve newest versions into pack.lock.json (all mods when none given); publish with release")
  .option("--allow-beta", "accept beta builds when no release exists")
  .action(async (id, mods: string[], o) => {
    const lock = await update(cfg, schemas(), id, mods.length ? mods : "all", { allowBeta: o.allowBeta, log });
    log(`pack.lock.json: ${lock.mods.length} files, ${lock.loader.type} ${lock.loader.version}, Java ${lock.javaMajor}`);
  });

program
  .command("release <id>")
  .description("resolve, build manifest, bump version and serial, sign and publish the catalog")
  .addOption(new Option("--major").conflicts(["minor", "patch"]))
  .addOption(new Option("--minor").conflicts(["patch"]))
  .option("--patch", "default")
  .option("--note <text>", "changelog note (otherwise NOTES.md in the pack folder)")
  .option("--allow-beta", "accept beta builds when no release exists")
  .option("--no-announce", "no automatic \"new version\" announcement for players")
  .action(async (id, o) => {
    const bump = o.major ? "major" : o.minor ? "minor" : "patch";
    const r = await release(cfg, schemas(), id, { bump, note: o.note, allowBeta: o.allowBeta, announce: o.announce, log });
    log(`released ${id} ${r.version} (catalog serial ${r.serial})`);
    for (const c of r.changes) log(`  ${c.kind.padEnd(7)} ${typeof c.text === "string" ? c.text : c.text.pl}`);
    const problems = verifyPublic(cfg, schemas());
    if (problems.length) throw new PbError(`published output failed verification:\n  ${problems.join("\n  ")}`);
  });

const announce = program.command("announce").description("announcements shown in the launcher (Start screen, or a pack with --pack)");
announce
  .command("add <text>")
  .description("publish an announcement now (re-signs the catalog)")
  .option("--en <text>", "English text (otherwise players see the Polish one)")
  .option("--pack <id>", "pin to a pack instead of the Start screen")
  .option("--important", "highlighted; level 'important'")
  .option("--url <https-url>", "\"More\" link")
  .option("--until <date>", "hide after this date/time, e.g. 2026-12-31 or 2026-12-31T20:00:00Z")
  .option("--days <n>", "hide after n days", (v) => Number.parseInt(v, 10))
  .action((text, o) => {
    const a = addAnnouncement(cfg, text, { en: o.en, packId: o.pack, important: o.important, url: o.url, until: o.until, days: o.days });
    const serial = republish(cfg, schemas());
    log(`announcement ${a.id} ${serial ? `published (catalog serial ${serial})` : "saved — goes live with the first release"}`);
  });
announce
  .command("list")
  .description("current announcements")
  .action(() => {
    const list = readAnnouncements(cfg);
    if (!list.length) return log("(no announcements)");
    for (const a of list) {
      const text = typeof a.text === "string" ? a.text : a.text.pl;
      log(`${a.id}  ${a.level.padEnd(9)} ${a.packId ? `[${a.packId}] ` : ""}${text}${a.until ? `  (until ${a.until})` : ""}`);
    }
  });
announce
  .command("remove <id>")
  .description("take an announcement down now (re-signs the catalog)")
  .action((id) => {
    removeAnnouncement(cfg, id);
    const serial = republish(cfg, schemas());
    log(`removed ${id}${serial ? ` (catalog serial ${serial})` : ""}`);
  });

program
  .command("verify")
  .description("verify public/: signature, schemas, sha256 of manifests and assets, hashes of hosted files")
  .option("--pubkey <file>", "trusted public key file (default: secrets/catalog-signing.pub)")
  .action((o) => {
    const keys = o.pubkey ? [parsePublicKeyFile(readFileSync(o.pubkey, "utf8"))] : undefined;
    const problems = verifyPublic(cfg, schemas(), keys);
    if (problems.length) throw new PbError(problems.join("\n"));
    log("public/ OK");
  });

program
  .command("list")
  .description("list pack sources")
  .action(() => log(listPacks(cfg).join("\n") || "(no packs)"));

program.parseAsync().catch((e) => {
  console.error(e instanceof PbError ? `error: ${e.message}` : e);
  process.exit(1);
});
