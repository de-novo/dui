// The session and request facts of one file.
import { SyntaxKind, TypeFlags } from "./compiler.mjs";
import {
  defaultLibraryGlobal,
  isDefaultLibraryMember,
  symbolAt,
  symbolKey,
} from "./default-library.mjs";
import { literalMethodForFetch, responseShapeForFetch } from "./fetch-consumers.mjs";
import {
  consumerEvidenceForRead,
  isInertJsonSecondArgument,
  resolveConstJsonStringify,
} from "./json-consumers.mjs";
import { shapeFromType } from "./shapes.mjs";
import { forEachNode, isConstIdentifierDeclaration, nodeStart } from "./syntax.mjs";
import { byteRange, conversionForText } from "./text.mjs";

// Standard platform reads that become session or request facts. A node qualifies only when
// the checker resolves it to the default-library declaration named here: the owning
// interface (or global) and the member. The member name narrows which nodes are asked, so
// checker queries stay proportional to candidate reads instead of every call in the project.
const PLATFORM_READS = {
  storage: { owner: "Storage", members: ["getItem"] },
  cookieStore: { owner: "CookieStore", members: ["get", "getAll"] },
  documentCookie: { owner: "Document", members: ["cookie"] },
  fetch: { members: ["fetch"] },
};
const PLATFORM_WRITES = {
  storage: { owner: "Storage", members: ["setItem"] },
};
// Default-library globals whose value is a `Storage`; the checker symbol name selects which.
const STORAGE_GLOBALS = { localStorage: "localStorage", sessionStorage: "sessionStorage" };
const COOKIE_STORE_GLOBALS = ["cookieStore"];

/** Tells where nodes of a file are. Byte offsets are only computed for files that actually contain a
 * fact; a byte map for every inspected file would hold memory for the whole project. */
function locator(sf, file) {
  let data;
  return (node) => {
    data ??= { text: sf.text, bytesAt: conversionForText(sf.text) };
    const start = nodeStart(sf, node);
    const { line, character } = sf.getLineAndCharacterOfPosition(start);
    return { file, line: line + 1, column: character + 1, ...byteRange(data, start, node.end) };
  };
}

function calleeName(callee) {
  if (callee?.kind === SyntaxKind.Identifier) return callee.text;
  return callee?.kind === SyntaxKind.PropertyAccessExpression ? callee.name?.text : undefined;
}

function literalKey(checker, argument) {
  const type = argument && checker.getTypeAtLocation(argument);
  return type?.flags & TypeFlags.StringLiteral ? String(type.value) : undefined;
}

/** What asks and answers about one file share. */
class FileFacts {
  sessionReads = [];
  sessionWrites = [];
  fetchReads = [];
  #variableDeclarations = [];
  #callExpressions = [];
  #constInitializers;

  constructor(sf, file, program, checker) {
    this.sf = sf;
    this.file = file;
    this.program = program;
    this.checker = checker;
    this.locationFor = locator(sf, file);
    // Value-flow proofs need the whole file because a guard call or alias binding can
    // appear after the read it narrows. Collection is syntactic; checker queries still
    // happen only for candidate reads, writes, and guard calls.
    forEachNode(sf, (node) => {
      if (node.kind === SyntaxKind.VariableDeclaration) this.#variableDeclarations.push(node);
      if (node.kind === SyntaxKind.CallExpression) this.#callExpressions.push(node);
    });
  }

  collect() {
    forEachNode(this.sf, (node) => {
      if (node.kind === SyntaxKind.CallExpression && node.arguments?.length >= 1) {
        const name = calleeName(node.expression);
        if (node.expression?.kind === SyntaxKind.PropertyAccessExpression) {
          this.#storageRead(node, name);
          this.#storageWrite(node, name);
        }
        this.#fetchRead(node, name);
      } else if (node.kind === SyntaxKind.PropertyAccessExpression) {
        this.#documentCookieRead(node);
      }
    });
    return {
      sessionReads: this.sessionReads,
      sessionWrites: this.sessionWrites,
      fetchReads: this.fetchReads,
    };
  }

  #isMember(callee, member) {
    return isDefaultLibraryMember(this.program, symbolAt(this.checker, callee), member);
  }

  #global(callee) {
    return defaultLibraryGlobal(this.program, this.checker, callee.expression);
  }

  #readMechanism(callee, name) {
    const { storage, cookieStore } = PLATFORM_READS;
    if (storage.members.includes(name) && this.#isMember(callee, storage)) {
      return STORAGE_GLOBALS[this.#global(callee)];
    }
    if (cookieStore.members.includes(name) && this.#isMember(callee, cookieStore)) {
      return COOKIE_STORE_GLOBALS.includes(this.#global(callee)) ? "cookieStore" : undefined;
    }
    return undefined;
  }

  #storageRead(node, name) {
    const mechanism = this.#readMechanism(node.expression, name);
    if (!mechanism) return;
    const key = literalKey(this.checker, node.arguments[0]);
    this.#pushSessionRead(
      node,
      mechanism,
      key,
      key === undefined ? "storage or cookie key is dynamic or not a checker string literal" : undefined,
      consumerEvidenceForRead(
        this.sf,
        this.program,
        this.checker,
        node,
        this.#callExpressions,
        this.#variableDeclarations,
      ),
    );
  }

  #documentCookieRead(node) {
    if (!PLATFORM_READS.documentCookie.members.includes(node.name?.text)) return;
    const isWrite = node.parent?.kind === SyntaxKind.BinaryExpression && node.parent.left === node;
    if (isWrite || !this.#isMember(node, PLATFORM_READS.documentCookie)) return;
    this.#pushSessionRead(
      node,
      "documentCookie",
      undefined,
      "document.cookie exposes an aggregate string; no key is statically proven",
      { shape: { kind: "string" } },
    );
  }

  #pushSessionRead(node, mechanism, key, unresolved, evidence) {
    const location = this.locationFor(node);
    this.sessionReads.push({
      id: `${this.file}#session-read.${location.start}`,
      mechanism,
      key,
      consumerType: { kind: "unknown" },
      consumerShape: evidence.shape,
      consumerShapeProof: evidence.proof
        ? { kind: evidence.proof.kind, location: this.locationFor(evidence.proof.node) }
        : undefined,
      origin: "compiler",
      location,
      unresolved,
    });
  }

  #storageWrite(node, name) {
    const { storage } = PLATFORM_WRITES;
    if (!storage.members.includes(name) || node.arguments.length < 2) return;
    if (!this.#isMember(node.expression, storage)) return;
    const mechanism = STORAGE_GLOBALS[this.#global(node.expression)];
    const key = mechanism && literalKey(this.checker, node.arguments[0]);
    if (key === undefined) return;
    const valueShape = this.#serializedShape(node.arguments[1]);
    // Only a representable serialized type is a proof; `any`, `unknown` and
    // unserializable types record nothing rather than guessing a seed.
    if (!valueShape || valueShape.kind === "unknown") return;
    const location = this.locationFor(node);
    this.sessionWrites.push({
      id: `${this.file}#session-write.${location.start}`,
      mechanism,
      key,
      valueShape,
      origin: "compiler",
      location,
    });
  }

  #serializedShape(expression) {
    this.#constInitializers ??= this.#readConstInitializers();
    const call = resolveConstJsonStringify(
      this.program,
      this.checker,
      expression,
      this.#constInitializers,
    );
    if (!call?.arguments?.length || !isInertJsonSecondArgument(this.checker, call.arguments[1])) {
      return undefined;
    }
    const value = call.arguments[0];
    return shapeFromType(this.checker, this.checker.getTypeAtLocation(value), value);
  }

  #readConstInitializers() {
    const initializers = new Map();
    for (const declaration of this.#variableDeclarations) {
      if (!isConstIdentifierDeclaration(declaration)) continue;
      const key = symbolKey(symbolAt(this.checker, declaration.name));
      if (key !== undefined && !initializers.has(key)) {
        initializers.set(key, declaration.initializer);
      }
    }
    return initializers;
  }

  #fetchRead(node, name) {
    const { fetch } = PLATFORM_READS;
    if (!fetch.members.includes(name) || !this.#isMember(node.expression, fetch)) return;
    const url = literalKey(this.checker, node.arguments[0]);
    const method = literalMethodForFetch(this.checker, node);
    const shape = responseShapeForFetch(this.checker, node);
    const responseShape = shape?.kind === "unknown" ? undefined : shape;
    const unresolved = [];
    if (url === undefined) unresolved.push("fetch URL is dynamic or not a checker string literal");
    if (!responseShape) unresolved.push("fetch JSON body consumer type is not proven");
    const location = this.locationFor(node);
    this.fetchReads.push({
      id: `${this.file}#fetch-read.${location.start}`,
      url,
      method,
      responseShape,
      origin: "compiler",
      location,
      unresolved: unresolved.length ? unresolved.join("; ") : undefined,
    });
  }
}

export function browserFactsForFile(sf, relativeFile, program, checker) {
  if (typeof checker?.getSymbolAtLocation !== "function") {
    return { sessionReads: [], sessionWrites: [], fetchReads: [] };
  }
  return new FileFacts(sf, relativeFile, program, checker).collect();
}
