// Synchronous compiler handles cannot cross the JSON-lines transport. Their
// lifetime is one Rust inspection or type batch, within one project snapshot.
export type Project = { program: any; checker: any; compilerOptions?: any };
/** The current snapshot of the compiler and the project of the session. */
type Session = { snapshot: any; project: Project | undefined };

export class Handles {
  #objects: any[] = [undefined];
  #ids = new WeakMap<object, number>();
  #ast: any;
  #project: any;
  #source: any;

  constructor(ast: any, project: unknown) {
    this.#ast = ast;
    this.#project = project;
  }

  #id = (object: any): number => {
    if (object == null) return 0;
    let id = this.#ids.get(object);
    if (id === undefined) {
      id = this.#objects.push(object) - 1;
      this.#ids.set(object, id);
    }
    return id;
  };

  #node = (node: any) => {
    const id = this.#id;
    const children: number[] = [];
    node.forEachChild?.((child: any) => {
      children.push(id(child));
    });
    return {
      id: id(node),
      kind: this.#ast.SyntaxKind[node.kind] ?? String(node.kind),
      pos: node.pos,
      end: node.end,
      flags: node.flags,
      parent: id(node.parent),
      children,
      text: node === this.#source ? undefined : node.text,
      name: id(node.name),
      expression: id(node.expression),
      initializer: id(node.initializer),
      type: id(node.type),
      typeName: id(node.typeName),
      body: id(node.body),
      operatorToken: id(node.operatorToken),
      left: id(node.left),
      right: id(node.right),
      whenTrue: id(node.whenTrue),
      whenFalse: id(node.whenFalse),
      propertyName: id(node.propertyName),
      moduleSpecifier: id(node.moduleSpecifier),
      tagName: id(node.tagName),
      importClause: id(node.importClause),
      isTypeOnly: node.isTypeOnly,
      isExportEquals: node.isExportEquals,
      arguments: node.arguments?.map(id),
      properties: node.properties?.map(id),
      typeArguments: node.typeArguments?.map(id),
      typeParameters: node.typeParameters?.map(id),
      modifiers: node.modifiers?.map(id),
    };
  };

  #tree(source: any) {
    const rows: object[] = [];
    const visit = (node: any) => {
      const row = this.#node(node);
      rows.push(row);
      for (const child of row.children) visit(this.#objects[child]);
    };
    visit(source);
    return rows;
  }

  #declaration = (d: any) =>
    d && {
      ref: this.#id(d),
      kind: this.#ast.SyntaxKind[d.kind] ?? String(d.kind),
      path: d.path,
      fileName: d.fileName,
    };

  #symbol = (s: any) =>
    s && {
      ref: this.#id(s),
      id: s.id,
      name: s.name,
      flags: s.flags,
      valueDeclaration: this.#declaration(s.valueDeclaration),
      declarations: s.declarations?.map(this.#declaration),
    };

  // Each operation projects one public compiler API call or reads a handle.
  invoke(session: Session, request: any): unknown {
    const { action, path, arg, args } = request;
    const obj = this.#objects[request.ref];
    const id = this.#id;
    const deref = (ref: number) => this.#objects[ref];
    const { program, checker } = this.#project ?? {};
    const sf = this.#source;
    switch (action) {
      case "file":
        if (arg === "configured") this.#project = session.project;
        if (arg === "default") this.#project = session.snapshot.getDefaultProjectForFile?.(path);
        this.#source = this.#project?.program?.getSourceFile?.(path);
        return (
          this.#source && {
            ref: id(this.#source),
            fileName: this.#source.fileName,
            isDeclarationFile: this.#source.isDeclarationFile,
            paths: this.#project.compilerOptions?.paths,
            imports: this.#source.imports?.map(id),
          }
        );
      case "source":
        return { text: sf.text, nodes: this.#tree(sf) };
      case "nodes":
        return args.map((ref: number) => this.#node(deref(ref)));
      case "position":
        return sf.getLineAndCharacterOfPosition(arg);
      case "starts":
        return args.map((pos: number) => this.#ast.skipTrivia?.(sf.text, pos));
      case "names":
        return program.getSourceFileNames?.();
      case "metadata": {
        const m = program.getSourceFileMetadata?.(path);
        return (
          m && {
            isDefaultLibrary: m.isDefaultLibrary,
            isFromExternalLibrary: m.isFromExternalLibrary,
          }
        );
      }
      case "sourceFile": {
        const f = program.getSourceFile(path);
        return f && { ref: id(f), fileName: f.fileName, isDeclarationFile: f.isDeclarationFile };
      }
      case "external":
        return program.isSourceFileFromExternalLibrary?.(obj);
      case "library":
        return program.isSourceFileDefaultLibrary?.(obj);
      case "diagnostics":
        return program
          .getSyntacticDiagnostics?.(path)
          ?.map((d: any) => ({ pos: d.pos, end: d.end, text: d.text }));
      case "resolve":
        return id(arg ? obj.resolve?.(this.#project) : obj.resolve?.());
      case "parentName":
        return obj.getParent?.()?.name;
      case "fileName":
        return obj.getSourceFile?.()?.fileName;
      case "symbol":
        return this.#symbol(checker.getSymbolAtLocation(obj));
      case "symbols":
        return checker.getSymbolAtLocation(args.map(deref)).map(this.#symbol);
      case "exports":
        return checker.getExportsOfModule(obj).map(this.#symbol);
      case "alias":
        return this.#symbol(checker.getAliasedSymbol(obj));
      case "nextAlias":
        return this.#symbol(checker.getImmediateAliasedSymbol?.(obj));
      case "local":
        return this.#symbol(checker.getExportSpecifierLocalTargetSymbol?.(obj));
      case "unknown":
        return checker.isUnknownSymbol?.(obj);
      case "signature": {
        const signature = checker.getResolvedSignature?.(obj);
        return (
          signature && { ref: id(signature), declaration: this.#declaration(signature.declaration) }
        );
      }
      case "predicate": {
        const pred = checker.getTypePredicateOfSignature?.(obj);
        return pred && { parameterIndex: pred.parameterIndex, type: id(pred.type) };
      }
      case "positions":
        return checker.getTypeAtPosition(path, args).map(id);
      case "atPosition":
        return id(checker.getTypeAtPosition(path, arg));
      case "at":
        return id(checker.getTypeAtLocation(obj));
      case "fromNode":
        return id(checker.getTypeFromTypeNode?.(obj));
      case "ofSymbol":
        return id(checker.getTypeOfSymbol(obj));
      case "type":
        return {
          flags: obj.flags,
          id: obj.id,
          value: typeof obj.value === "bigint" ? undefined : obj.value,
        };
      case "error":
        return obj.isErrorType?.();
      case "members":
        return obj.getTypes?.()?.map(id);
      case "typeText":
        return checker.typeToString(obj);
      case "array":
        return checker.isArrayType(obj);
      case "tuple":
        return checker.isTupleType?.(obj);
      case "typeArguments":
        return checker.getTypeArguments(obj).map(id);
      case "properties":
        return checker.getPropertiesOfType(obj).map(this.#symbol);
      case "indexes":
        return checker.getIndexInfosOfType(obj).length;
      case "signatures":
        return checker.getSignaturesOfType(obj, arg).length;
      case "unicode":
        return args.map((c: string) => [/\p{ID_Start}/u.test(c), /\p{ID_Continue}/u.test(c)]);
      case "collate":
        return args.sort((a: string, b: string) => a.localeCompare(b));
      default:
        throw Error("unknown binding");
    }
  }
}
