// Regenerates rules/webidl-accessors.v1.json from the pinned, MIT-licensed
// @webref/idl data package. The package is fetched as a version- and
// integrity-pinned tarball at generation time only; it is never a runtime or
// install-time dependency, so its webidl2 peer package (W3C-licensed, outside
// the repository license policy) is never installed or used. The small IDL
// reader below is a clean-room implementation limited to the catalog's needs:
// interface and mixin attribute members, partials, and includes statements.
//
// Usage: node scripts/generate-webidl-accessors.mts [--check] [path-to-tgz]
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { get } from "node:https";

const PACKAGE_NAME = "@webref/idl";
const PACKAGE_VERSION = "3.88.2";
const PACKAGE_LICENSE = "MIT";
const INTEGRITY =
  "sha512-KhGnUrlPtDmiJVm5W1X+Ln6JXW1gdeKwTUBs2qtwQOXGg7XXUzhRv19WpKkBF3T4MIhj4T3fH1KyhC5WOx9Ojg==";
const TARBALL_URL = `https://registry.npmjs.org/@webref/idl/-/idl-${PACKAGE_VERSION}.tgz`;
const OUTPUT = new URL("../rules/webidl-accessors.v1.json", import.meta.url);

interface InterfaceFacts {
  attributes: Set<string>;
  readonlyAttributes: Set<string>;
}

type IdlIndex = Map<string, InterfaceFacts>;

function fetchTarball(url: string): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    get(url, (response) => {
      if (response.statusCode !== 200) {
        reject(new Error(`unexpected status ${response.statusCode} fetching ${url}`));
        response.resume();
        return;
      }
      const chunks: Buffer[] = [];
      response.on("data", (chunk) => chunks.push(chunk));
      response.on("end", () => resolve(Buffer.concat(chunks)));
      response.on("error", reject);
    }).on("error", reject);
  });
}

function verifyIntegrity(bytes: Buffer): void {
  const digest = createHash("sha512").update(bytes).digest("base64");
  if (`sha512-${digest}` !== INTEGRITY) {
    throw new Error(`integrity mismatch for ${PACKAGE_NAME}@${PACKAGE_VERSION}`);
  }
}

// POSIX ustar: 512-byte header blocks, size at offset 124 octal, typeflag at
// 156, name at 0. Long names use the GNU 'L' extension, which the npm package
// layout never needs; refuse them rather than guessing.
function extractIdlFiles(tarball: Buffer): Map<string, string> {
  const tar = gunzipSync(tarball);
  const files = new Map<string, string>();
  let offset = 0;
  while (offset + 512 <= tar.length) {
    const header = tar.subarray(offset, offset + 512);
    if (header.every((byte) => byte === 0)) break;
    const name = header.subarray(0, 100).toString("utf8").replace(/\0.*$/s, "");
    const prefix = header.subarray(345, 500).toString("utf8").replace(/\0.*$/s, "");
    const size = parseInt(
      header.subarray(124, 136).toString("utf8").replace(/\0.*$/s, "").trim(),
      8,
    );
    const type = String.fromCharCode(header[156]!);
    if (!Number.isFinite(size) || size < 0) throw new Error("corrupt tar header");
    if (type === "L") throw new Error("long tar names are unsupported");
    const full = prefix ? `${prefix}/${name}` : name;
    const body = tar.subarray(offset + 512, offset + 512 + size);
    if ((type === "0" || type === "") && full.endsWith(".idl")) {
      files.set(full.replace(/^package\//, ""), body.toString("utf8"));
    }
    offset += 512 + Math.ceil(size / 512) * 512;
  }
  if (!files.size) throw new Error("no .idl files in tarball");
  return files;
}

function stripComments(text: string): string {
  let out = "";
  let i = 0;
  while (i < text.length) {
    if (text[i] === "/" && text[i + 1] === "/") {
      while (i < text.length && text[i] !== "\n") i += 1;
    } else if (text[i] === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2);
      if (end < 0) throw new Error("unterminated block comment");
      i = end + 2;
    } else {
      out += text[i];
      i += 1;
    }
  }
  return out;
}

// A character scanner over one stripped IDL file. Extended attribute lists
// are balanced-bracket input that this catalog never reads; strings can
// appear inside them and are skipped with their quotes.
class Scanner {
  pos = 0;
  private text: string;
  constructor(text: string) {
    this.text = text;
  }

  eof(): boolean {
    this.skipSpace();
    return this.pos >= this.text.length;
  }

  skipSpace(): void {
    while (this.pos < this.text.length && /\s/.test(this.text[this.pos]!)) this.pos += 1;
  }

  peek(): string {
    this.skipSpace();
    return this.text[this.pos] ?? "";
  }

  word(): string {
    this.skipSpace();
    const match = /^[A-Za-z_][A-Za-z0-9_-]*/.exec(this.text.slice(this.pos));
    if (!match) throw new Error(`expected a word at offset ${this.pos}`);
    this.pos += match[0].length;
    return match[0];
  }

  tryWord(candidate: string): boolean {
    this.skipSpace();
    if (!new RegExp(`^${candidate}(?![A-Za-z0-9_-])`).test(this.text.slice(this.pos))) return false;
    this.pos += candidate.length;
    return true;
  }

  expect(character: string): void {
    this.skipSpace();
    if (this.text[this.pos] !== character) {
      throw new Error(`expected '${character}' at offset ${this.pos}`);
    }
    this.pos += 1;
  }

  skipExtendedAttributes(): void {
    this.skipSpace();
    if (this.text[this.pos] !== "[") return;
    let depth = 0;
    while (this.pos < this.text.length) {
      const character = this.text[this.pos]!;
      if (character === '"') {
        this.pos += 1;
        while (this.pos < this.text.length && this.text[this.pos] !== '"') this.pos += 1;
      } else if (character === "[") depth += 1;
      else if (character === "]") {
        depth -= 1;
        if (depth === 0) {
          this.pos += 1;
          return;
        }
      }
      this.pos += 1;
    }
    throw new Error("unterminated extended attribute list");
  }

  // Reads one member up to and excluding its terminating semicolon. Default
  // values can carry balanced braces, and string defaults can carry any
  // punctuation, so depth and strings are tracked exactly.
  memberText(): string {
    const start = this.pos;
    let depth = 0;
    while (this.pos < this.text.length) {
      const character = this.text[this.pos]!;
      if (character === '"') {
        this.pos += 1;
        while (this.pos < this.text.length && this.text[this.pos] !== '"') this.pos += 1;
        if (this.pos >= this.text.length) throw new Error("unterminated string in member");
      } else if (character === "(" || character === "{" || character === "<" || character === "[") {
        depth += 1;
      } else if (character === ")" || character === "}" || character === ">" || character === "]") {
        if (depth === 0) throw new Error("member missing semicolon");
        depth -= 1;
      } else if (character === ";" && depth === 0) {
        const member = this.text.slice(start, this.pos);
        this.pos += 1;
        return member;
      }
      this.pos += 1;
    }
    throw new Error("unterminated member");
  }

  skipDefinitionBody(): void {
    // Skips to the next semicolon at brace depth zero, consuming one balanced
    // brace block if the definition opens one.
    let depth = 0;
    while (this.pos < this.text.length) {
      const character = this.text[this.pos]!;
      if (character === "{") depth += 1;
      else if (character === "}") depth -= 1;
      else if (character === ";" && depth <= 0) {
        this.pos += 1;
        return;
      }
      this.pos += 1;
    }
    throw new Error("unterminated definition");
  }
}

function attributeMember(member: string): { name: string; readonly: boolean } | null {
  const tokens: string[] = member.match(/[A-Za-z_][A-Za-z0-9_-]*/g) ?? [];
  const keywordIndex = tokens.indexOf("attribute");
  if (keywordIndex < 0) return null;
  // An operation's parameters come after parentheses; the keyword before any
  // type token is decisive. Type or argument identifiers can end in
  // "Attribute" but never equal the lowercase keyword.
  const parenIndex = member.indexOf("(");
  const keywordOffset = member.search(/\battribute\b/);
  if (parenIndex >= 0 && parenIndex < keywordOffset) return null;
  const modifiers = tokens.slice(0, keywordIndex);
  if (modifiers.includes("static")) return null;
  if (
    !modifiers.every(
      (modifier) => modifier === "readonly" || modifier === "inherit" || modifier === "stringifier",
    )
  ) {
    throw new Error(`unsupported attribute modifiers in '${member.trim()}'`);
  }
  const name =
    tokens[keywordIndex + 1] && tokens.length >= 2 ? tokens[tokens.length - 1] : undefined;
  if (!name || name === "attribute")
    throw new Error(`attribute without a name in '${member.trim()}'`);
  return { name, readonly: modifiers.includes("readonly") };
}

function parseInterfaceMembers(scanner: Scanner, facts: InterfaceFacts): void {
  for (;;) {
    scanner.skipSpace();
    if (scanner.peek() === "}") {
      scanner.pos += 1;
      scanner.expect(";");
      return;
    }
    scanner.skipExtendedAttributes();
    const member = scanner.memberText();
    if (!member.trim()) continue;
    const attribute = attributeMember(member);
    if (attribute) {
      const set = attribute.readonly ? facts.readonlyAttributes : facts.attributes;
      const other = attribute.readonly ? facts.attributes : facts.readonlyAttributes;
      if (!other.has(attribute.name)) set.add(attribute.name);
    }
  }
}

function parseIdl(text: string, index: IdlIndex, includes: [string, string][]): void {
  const scanner = new Scanner(stripComments(text));
  while (!scanner.eof()) {
    scanner.skipExtendedAttributes();
    if (scanner.eof()) break;
    const keyword = scanner.word();
    if (keyword === "partial") {
      const kind = scanner.word();
      if (kind === "interface") parseInterfaceHead(scanner, index, true);
      else scanner.skipDefinitionBody();
    } else if (keyword === "interface") {
      parseInterfaceHead(scanner, index, true);
    } else if (keyword === "callback") {
      if (scanner.tryWord("interface")) parseInterfaceHead(scanner, index, true);
      else scanner.skipDefinitionBody();
    } else if (
      keyword === "dictionary" ||
      keyword === "enum" ||
      keyword === "typedef" ||
      keyword === "namespace"
    ) {
      scanner.skipDefinitionBody();
    } else {
      // The only remaining top-level shape is `Target includes Mixin;`.
      if (!scanner.tryWord("includes"))
        throw new Error(`unsupported definition starting '${keyword}'`);
      const mixin = scanner.word();
      scanner.expect(";");
      includes.push([keyword, mixin]);
    }
  }
}

function parseInterfaceHead(scanner: Scanner, index: IdlIndex, allowMixin = false): void {
  // A mixin head only differs by the keyword; its members are resolved through `includes`.
  if (allowMixin) scanner.tryWord("mixin");
  const name = scanner.word();
  // Inheritance is runtime prototype data, not catalog input. Skip the type.
  scanner.skipSpace();
  if (scanner.peek() === ":") {
    scanner.pos += 1;
    scanner.word();
  }
  scanner.expect("{");
  const facts = index.get(name) ?? { attributes: new Set(), readonlyAttributes: new Set() };
  index.set(name, facts);
  parseInterfaceMembers(scanner, facts);
}

function buildIndex(files: Map<string, string>): {
  interfaces: IdlIndex;
  mixins: Set<string>;
  includes: [string, string][];
} {
  const index: IdlIndex = new Map();
  const includes: [string, string][] = [];
  for (const [file, text] of [...files.entries()].sort()) {
    try {
      parseIdl(text, index, includes);
    } catch (error) {
      throw new Error(`${file}: ${error instanceof Error ? error.message : String(error)}`);
    }
  }
  // `X includes Y` statements: Y is always a mixin in this data. Resolve the
  // mixin's members into every including interface, transitively with cycle
  // protection, so the runtime never resolves mixins itself.
  const mixinNames = new Set<string>();
  for (const [, text] of files) {
    for (const match of stripComments(text).matchAll(
      /\binterface\s+mixin\s+([A-Za-z_][A-Za-z0-9_]*)/g,
    )) {
      mixinNames.add(match[1]!);
    }
  }
  for (const [target, mixin] of includes) {
    if (!mixinNames.has(mixin)) throw new Error(`includes target '${mixin}' is not a mixin`);
    const facts = index.get(target);
    if (!facts) continue;
    const seen = new Set<string>();
    const queue = [mixin];
    while (queue.length) {
      const current = queue.pop()!;
      if (seen.has(current)) continue;
      seen.add(current);
      const members = index.get(current);
      if (!members) continue;
      for (const name of members.attributes) {
        if (!facts.readonlyAttributes.has(name)) facts.attributes.add(name);
      }
      for (const name of members.readonlyAttributes) {
        if (!facts.attributes.has(name)) facts.readonlyAttributes.add(name);
      }
      for (const nested of includes
        .filter(([left]) => left === current)
        .map(([, right]) => right)) {
        if (mixinNames.has(nested)) queue.push(nested);
      }
    }
  }
  return { interfaces: index, mixins: mixinNames, includes };
}

function catalog(files: Map<string, string>) {
  const { interfaces, mixins } = buildIndex(files);
  const entries: Record<string, { attributes: string[]; readonlyAttributes: string[] }> = {};
  for (const [name, facts] of [...interfaces.entries()].sort(([a], [b]) => a.localeCompare(b))) {
    // Mixins are resolved into their including interfaces; they never
    // instantiate a prototype of their own.
    if (mixins.has(name)) continue;
    const attributes = [...facts.attributes].sort();
    const readonlyAttributes = [...facts.readonlyAttributes].sort();
    if (!attributes.length && !readonlyAttributes.length) continue;
    entries[name] = {
      attributes,
      ...(readonlyAttributes.length ? { readonlyAttributes } : {}),
    } as { attributes: string[]; readonlyAttributes: string[] };
  }
  return {
    schemaVersion: 1,
    dataVersion: `webref-idl-${PACKAGE_VERSION}`,
    source: {
      package: PACKAGE_NAME,
      version: PACKAGE_VERSION,
      license: PACKAGE_LICENSE,
      integrity: INTEGRITY,
      url: TARBALL_URL,
    },
    description:
      "Standard WebIDL interface attribute facts generated by scripts/generate-webidl-accessors.mts from the pinned, MIT-licensed @webref/idl data package. The browserless executor uses them only to record assignments to accessors the runtime does not implement; the file contains no application, library, or framework names.",
    interfaces: entries,
  };
}

async function main(): Promise<void> {
  const check = process.argv.includes("--check");
  const local = process.argv.find((arg, index) => index > 1 && !arg.startsWith("--"));
  const tarball = local ? readFileSync(local) : await fetchTarball(TARBALL_URL);
  verifyIntegrity(tarball);
  const files = extractIdlFiles(tarball);
  const json = `${JSON.stringify(catalog(files), null, 2)}\n`;
  if (check) {
    let current = "";
    try {
      current = readFileSync(OUTPUT, "utf8");
    } catch {
      /* missing output is a diff */
    }
    if (current !== json) {
      throw new Error(
        "rules/webidl-accessors.v1.json is stale; run scripts/generate-webidl-accessors.mts",
      );
    }
    console.log("rules/webidl-accessors.v1.json is up to date");
    return;
  }
  writeFileSync(OUTPUT, json);
  console.log(`wrote ${OUTPUT.pathname}`);
}

await main();
