import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
import addFormatsModule from "ajv-formats";
import { PbError } from "./util.ts";

// ajv-formats is CommonJS; under nodenext its default export is the module object.
const addFormats = (addFormatsModule as unknown as { default: typeof addFormatsModule }).default ?? addFormatsModule;

export type SchemaName = "catalog" | "manifest" | "signature" | "pack-source";

export class Schemas {
  private ajv: Ajv2020;

  constructor(schemasDir: string) {
    this.ajv = new Ajv2020({ allErrors: true, strict: false });
    (addFormats as unknown as (a: Ajv2020) => void)(this.ajv);
    for (const f of readdirSync(schemasDir).filter((f) => f.endsWith(".schema.json"))) {
      this.ajv.addSchema(JSON.parse(readFileSync(join(schemasDir, f), "utf8")));
    }
  }

  /** Throws PbError listing all violations. */
  assert(name: SchemaName, value: unknown, label: string = name): void {
    const validate = this.ajv.getSchema(`https://blop.invalid/schemas/${name}.schema.json`);
    if (!validate) throw new PbError(`schema ${name} not found`);
    if (!validate(value)) {
      const errs = (validate.errors ?? []).map((e) => `  ${e.instancePath || "/"} ${e.message}`).join("\n");
      throw new PbError(`${label} does not match schemas/${name}.schema.json:\n${errs}`);
    }
  }
}
