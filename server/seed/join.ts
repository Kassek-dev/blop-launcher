// Player join check (0.3.0 step 5, ADR-0012): a minimal Minecraft Java client that signs in with a Blop account
// (Drasl Yggdrasil), joins the session like the game does, connects to a game server in online mode
// (encryption + compression), goes through the configuration phase and reaches the play state.
// Proves the whole path: account → Drasl session → authlib-injector on the server → server with the pack's mods.
//
//   node seed/join.ts --auth http://127.0.0.1:25585 --user CiPlayer --password … [--host 127.0.0.1] [--port 25565]
//                     [--protocol 769]   (769 = 1.21.4)   [--skip-session: expect a refusal]
// Exit 0 = in the play state; 1 = refused (prints the reason the server gave).
import { createCipheriv, createDecipheriv, createHash, publicEncrypt, randomBytes, constants } from "node:crypto";
import { connect, type Socket } from "node:net";
import { parseArgs } from "node:util";
import { inflateSync, deflateSync } from "node:zlib";

const { values: a } = parseArgs({
  options: {
    auth: { type: "string" },
    user: { type: "string" },
    password: { type: "string" },
    host: { type: "string", default: "127.0.0.1" },
    port: { type: "string", default: "25565" },
    protocol: { type: "string", default: "769" },
    timeout: { type: "string", default: "60" },
    // Negative check: skip the session join — an online-mode server must refuse the player.
    "skip-session": { type: "boolean", default: false },
    // Seconds to stay in the game (answering keep-alives) before leaving.
    stay: { type: "string", default: "3" },
  },
});
if (!a.auth || !a.user || !a.password) {
  console.error("usage: join.ts --auth <drasl url> --user <name> --password <pw> [--host h] [--port p] [--protocol n]");
  process.exit(2);
}
const fail = (msg: string): never => {
  console.error(`FAIL ${msg}`);
  process.exit(1);
};
setTimeout(() => fail(`timeout after ${a.timeout}s`), (Number(a.timeout) + Number(a.stay ?? 0)) * 1000).unref();

// --- Yggdrasil sign-in ------------------------------------------------------------------------------------------
const post = async (url: string, body: unknown) => {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const text = await r.text();
  return { status: r.status, json: text ? JSON.parse(text) : null };
};
const auth = await post(`${a.auth}/authlib-injector/authserver/authenticate`, {
  agent: { name: "Minecraft", version: 1 },
  username: a.user,
  password: a.password,
  clientToken: randomBytes(16).toString("hex"),
});
if (auth.status !== 200) fail(`authenticate: HTTP ${auth.status} ${JSON.stringify(auth.json)}`);
const token: string = auth.json.accessToken;
const profile: { id: string; name: string } = auth.json.selectedProfile;
console.log(`signed in as ${profile.name} (${profile.id})`);

// --- Protocol primitives ----------------------------------------------------------------------------------------
function varint(n: number): Buffer {
  const out: number[] = [];
  let v = n >>> 0;
  do {
    let b = v & 0x7f;
    v >>>= 7;
    if (v) b |= 0x80;
    out.push(b);
  } while (v);
  return Buffer.from(out);
}
const str = (s: string) => Buffer.concat([varint(Buffer.byteLength(s)), Buffer.from(s, "utf8")]);
const bytes = (b: Buffer) => Buffer.concat([varint(b.length), b]);

class Reader {
  buf: Buffer;
  pos: number;
  constructor(buf: Buffer, pos = 0) {
    this.buf = buf;
    this.pos = pos;
  }
  varint(): number {
    let n = 0;
    for (let shift = 0; ; shift += 7) {
      if (this.pos >= this.buf.length) throw new RangeError("short");
      const b = this.buf[this.pos++];
      n |= (b & 0x7f) << shift;
      if (!(b & 0x80)) return n >>> 0;
      if (shift > 28) throw new Error("varint too long");
    }
  }
  take(n: number) {
    if (this.pos + n > this.buf.length) throw new RangeError("short");
    const b = this.buf.subarray(this.pos, this.pos + n);
    this.pos += n;
    return b;
  }
  string() {
    return this.take(this.varint()).toString("utf8");
  }
  bytes() {
    return this.take(this.varint());
  }
  rest() {
    return this.buf.subarray(this.pos);
  }
}

// Minecraft's "server hash": SHA-1 as a signed two's-complement hex number.
function serverHash(serverId: string, secret: Buffer, publicKey: Buffer) {
  const h = createHash("sha1").update(serverId, "latin1").update(secret).update(publicKey).digest();
  const negative = (h[0] & 0x80) !== 0;
  if (negative) {
    let carry = 1;
    for (let i = h.length - 1; i >= 0; i--) {
      const v = (~h[i] & 0xff) + carry;
      h[i] = v & 0xff;
      carry = v >> 8;
    }
  }
  return (negative ? "-" : "") + h.toString("hex").replace(/^0+/, "");
}

// --- Connection ------------------------------------------------------------------------------------------------
const sock: Socket = connect(Number(a.port), a.host);
let encrypt: ((b: Buffer) => Buffer) | null = null;
let decrypt: ((b: Buffer) => Buffer) | null = null;
let threshold = -1;
let inbox = Buffer.alloc(0);
const waiters: (() => void)[] = [];

sock.on("data", (d: Buffer) => {
  inbox = Buffer.concat([inbox, decrypt ? decrypt(d) : d]);
  waiters.splice(0).forEach((w) => w());
});
sock.on("error", (e) => fail(`socket: ${e.message}`));
sock.on("close", () => waiters.splice(0).forEach((w) => w()));

function send(id: number, ...parts: Buffer[]) {
  let body = Buffer.concat([varint(id), ...parts]);
  if (threshold >= 0) {
    body =
      body.length >= threshold
        ? Buffer.concat([varint(body.length), deflateSync(body)])
        : Buffer.concat([varint(0), body]);
  }
  const frame = Buffer.concat([varint(body.length), body]);
  sock.write(encrypt ? encrypt(frame) : frame);
}

async function next(): Promise<{ id: number; r: Reader }> {
  for (;;) {
    try {
      const r = new Reader(inbox);
      const len = r.varint();
      const body = r.take(len);
      inbox = inbox.subarray(r.pos);
      let data = body;
      if (threshold >= 0) {
        const br = new Reader(body);
        const dataLen = br.varint();
        data = dataLen === 0 ? br.rest() : inflateSync(br.rest());
      }
      const pr = new Reader(data);
      return { id: pr.varint(), r: pr };
    } catch (e) {
      if (!(e instanceof RangeError)) throw e;
      if (sock.destroyed) fail("connection closed by the server");
      await new Promise<void>((res) => waiters.push(res));
    }
  }
}

const uuidBytes = Buffer.from(profile.id.replaceAll("-", ""), "hex");
send(0x00, varint(Number(a.protocol)), str(a.host!), Buffer.from([Number(a.port) >> 8, Number(a.port) & 0xff]), varint(2));
send(0x00, str(profile.name), uuidBytes);

// --- Login ------------------------------------------------------------------------------------------------------
let loggedIn = false;
while (!loggedIn) {
  const { id, r } = await next();
  switch (id) {
    case 0x00: // Disconnect (JSON text)
      fail(`login refused: ${r.string()}`);
      break;
    case 0x01: {
      // Encryption Request: server id, public key, verify token, should authenticate
      const serverId = r.string();
      const publicKey = r.bytes();
      const verify = r.bytes();
      const secret = randomBytes(16);
      if (!a["skip-session"]) {
        const join = await post(`${a.auth}/authlib-injector/sessionserver/session/minecraft/join`, {
          accessToken: token,
          selectedProfile: profile.id,
          serverId: serverHash(serverId, secret, publicKey),
        });
        if (join.status !== 204) fail(`session join: HTTP ${join.status}`);
      }
      const key = { key: `-----BEGIN PUBLIC KEY-----\n${publicKey.toString("base64")}\n-----END PUBLIC KEY-----`, padding: constants.RSA_PKCS1_PADDING };
      send(0x01, bytes(publicEncrypt(key, secret)), bytes(publicEncrypt(key, verify)));
      const c = createCipheriv("aes-128-cfb8", secret, secret);
      const d = createDecipheriv("aes-128-cfb8", secret, secret);
      encrypt = (b) => c.update(b);
      decrypt = (b) => d.update(b);
      console.log(a["skip-session"] ? "encryption on, session NOT joined" : "encryption on, session joined");
      break;
    }
    case 0x02: {
      // Login Success: uuid, name, properties
      const uuid = r.take(16).toString("hex");
      const name = r.string();
      if (uuid !== uuidBytes.toString("hex")) fail(`server gave uuid ${uuid}, account has ${profile.id}`);
      console.log(`login success: ${name} ${uuid}`);
      send(0x03); // Login Acknowledged → configuration
      loggedIn = true;
      break;
    }
    case 0x03: // Set Compression
      threshold = r.varint();
      break;
    case 0x04: // Login Plugin Request: answer "not understood"
      send(0x02, varint(r.varint()), Buffer.from([0]));
      break;
    default:
      break;
  }
}

// --- Configuration (1.20.2+; ids for 1.21.x) ---------------------------------------------------------------------
for (let configured = false; !configured; ) {
  const { id, r } = await next();
  switch (id) {
    case 0x02: // Disconnect (NBT text) — print what is readable
      fail(`kicked during configuration: ${r.rest().toString("utf8").replace(/[^\x20-\x7e]+/g, " ").trim()}`);
      break;
    case 0x03: // Finish Configuration
      send(0x03);
      configured = true;
      break;
    case 0x04: // Keep Alive
      send(0x04, r.take(8));
      break;
    case 0x05: // Ping
      send(0x05, r.take(4));
      break;
    case 0x0e: // Known Packs: claim the same (vanilla core), so registries come as references
      send(0x07, r.rest());
      break;
    default:
      break;
  }
}
console.log("configuration done — in the play state");

// Stay in play answering keep-alives, then leave like a player closing the game.
const until = Date.now() + Number(a.stay) * 1000;
while (Date.now() < until) {
  const got = await Promise.race([next(), new Promise<null>((res) => setTimeout(() => res(null), until - Date.now()))]);
  if (!got) break;
  if (got.id === 0x1d) fail(`kicked: ${got.r.rest().toString("utf8").replace(/[^\x20-\x7e]+/g, " ").trim()}`); // Disconnect (play)
  if (got.id === 0x27) {
    send(0x1a, got.r.take(8)); // Keep Alive (clientbound 0x27 → serverbound 0x1a in 1.21.4)
    console.log("keep-alive answered");
  }
}
sock.end();
console.log("OK joined");
process.exit(0);
