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
} from "./json-consumers.mts";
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
const STORAGE_GLOBALS: Record<string, string> = {
  localStorage: "localStorage",
  sessionStorage: "sessionStorage",
};
const COOKIE_STORE_GLOBALS = ["cookieStore"];

/** Tells where nodes of a file are. Byte offsets are only computed for files that actually contain a
 * fact; a byte map for every inspected file would hold memory for the whole project. */
function locator(sf: any, file: string) {
  let data;
  return (node: any) => {
    data ??= { text: sf.text, bytesAt: conversionForText(sf.text) };
    const start = nodeStart(sf, node);
    const { line, character } = sf.getLineAndCharacterOfPosition(start);
    return { file, line: line + 1, column: character + 1, ...byteRange(data, start, node.end) };
  };
}

function calleeName(callee: any) {
  if (callee?.kind === SyntaxKind.Identifier) return callee.text;
  return callee?.kind === SyntaxKind.PropertyAccessExpression ? callee.name?.text : undefined;
}

function literalKey(checker: any, argument: any) {
  const type = argument && checker.getTypeAtLocation(argument);
  return type?.flags & TypeFlags.StringLiteral ? String(type.value) : undefined;
}

/** What asks and answers about one file share. */
class FileFacts {
  readonly sf: any;
  readonly program: any;
  readonly checker: any;
  readonly locationFor: ReturnType<typeof locator>;
  sessionReads: object[] = [];
  sessionWrites: object[] = [];
  fetchReads: object[] = [];
  #variableDeclarations: any[] = [];
  #callExpressions: any[] = [];
  #constInitializers?: Map<unknown, any>;

  constructor(sf: any, file: string, program: any, checker: any) {
    this.sf = sf;
    this.program = program;
    this.checker = checker;
    this.locationFor = locator(sf, file);
    // Value-flow proofs need the whole file because a guard call or alias binding can
    // appear after the read it narrows. Collection is syntactic; checker queries still
    // happen only for candidate reads, writes, and guard calls.
    forEachNode(sf, (node: any) => {
      if (node.kind === SyntaxKind.VariableDeclaration) this.#variableDeclarations.push(node);
      if (node.kind === SyntaxKind.CallExpression) this.#callExpressions.push(node);
    });
  }

  collect() {
    forEachNode(this.sf, (node: any) => {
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

  #isMember(callee: any, member: { owner?: string; members: string[] }) {
    return isDefaultLibraryMember(this.program, symbolAt(this.checker, callee), member);
  }

  #global(callee: any) {
    return defaultLibraryGlobal(this.program, this.checker, callee.expression);
  }

  #readMechanism(callee: any, name: string) {
    const { storage, cookieStore } = PLATFORM_READS;
    if (storage.members.includes(name) && this.#isMember(callee, storage)) {
      return STORAGE_GLOBALS[this.#global(callee) ?? ""];
    }
    if (cookieStore.members.includes(name) && this.#isMember(callee, cookieStore)) {
      return COOKIE_STORE_GLOBALS.includes(this.#global(callee) ?? "") ? "cookieStore" : undefined;
    }
    return undefined;
  }

  #storageRead(node: any, name: string) {
    const mechanism = this.#readMechanism(node.expression, name);
    if (!mechanism) return;
    const key = literalKey(this.checker, node.arguments[0]);
    this.#pushSessionRead(
      node,
      mechanism,
      key,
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

  #documentCookieRead(node: any) {
    if (!PLATFORM_READS.documentCookie.members.includes(node.name?.text)) return;
    const isWrite = node.parent?.kind === SyntaxKind.BinaryExpression && node.parent.left === node;
    if (isWrite || !this.#isMember(node, PLATFORM_READS.documentCookie)) return;
    this.#pushSessionRead(node, "documentCookie", undefined, { parsed: false, consumers: [] });
  }

  #pushSessionRead(
    node: any,
    mechanism: string,
    key: string | undefined,
    {
      parsed,
      consumers,
    }: { parsed: boolean; consumers: { shape: unknown; proof?: { kind: string; node: any } }[][] },
  ) {
    this.sessionReads.push({
      mechanism,
      key,
      location: this.locationFor(node),
      parsed,
      consumers: consumers.map((group) =>
        group.map(({ shape, proof }) => ({
          shape,
          proof: proof ? { kind: proof.kind, location: this.locationFor(proof.node) } : undefined,
        })),
      ),
    });
  }

  #storageWrite(node: any, name: string) {
    const { storage } = PLATFORM_WRITES;
    if (!storage.members.includes(name) || node.arguments.length < 2) return;
    if (!this.#isMember(node.expression, storage)) return;
    const mechanism = STORAGE_GLOBALS[this.#global(node.expression) ?? ""];
    const key = mechanism && literalKey(this.checker, node.arguments[0]);
    if (key === undefined) return;
    const valueShape = this.#serializedShape(node.arguments[1]);
    if (valueShape) {
      this.sessionWrites.push({ mechanism, key, valueShape, location: this.locationFor(node) });
    }
  }

  #serializedShape(expression: any) {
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

  #fetchRead(node: any, name: string) {
    const { fetch } = PLATFORM_READS;
    if (!fetch.members.includes(name) || !this.#isMember(node.expression, fetch)) return;
    const url = literalKey(this.checker, node.arguments[0]);
    const method = literalMethodForFetch(this.checker, node);
    const responseShape = responseShapeForFetch(this.checker, node);
    this.fetchReads.push({ url, method, responseShape, location: this.locationFor(node) });
  }
}

export function browserFactsForFile(sf: any, relativeFile: string, program: any, checker: any) {
  if (typeof checker?.getSymbolAtLocation !== "function") {
    return { sessionReads: [], sessionWrites: [], fetchReads: [] };
  }
  return new FileFacts(sf, relativeFile, program, checker).collect();
}
