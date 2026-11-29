// Find SwiftUI screen declarations. Types and callees come only from the compiler's index
// store; swift-syntax supplies the shape of each call (which argument is the destination).
// Rules: docs/en/roadmap.md#swiftui-screen-discovery.
import Foundation
import IndexStoreDB
import SwiftParser
import SwiftSyntax

public struct Screen: Encodable, Hashable {
    public var name: String
    public var path: String
    public var source: String
    public var line: Int
    public var dynamic: Bool?
    public var condition: String?
}

public struct ScreenRef: Encodable, Hashable {
    public var path: String
    public var name: String
    public var source: String
    public var line: Int
}

public struct Edge: Encodable, Hashable {
    public var from: ScreenRef
    public var to: ScreenRef
    public var navigationKind: String
    public var source: String
    public var line: Int
    public var call: String
    public var target: String
    public var condition: String?
}

public struct UnresolvedEdge: Encodable, Hashable {
    public var from: ScreenRef?
    public var navigationKind: String
    public var source: String
    public var line: Int
    public var call: String
    public var reason: String
    public var detail: String
    public var condition: String?
}

public struct Report: Encodable {
    public var screens: [Screen] = []
    public var edges: [Edge] = []
    public var unresolvedEdges: [UnresolvedEdge] = []
    public var limitations: [String] = []
}

enum USR {
    static let view = "s:7SwiftUI4ViewP"
    static let viewController = "c:objc(cs)UIViewController"
}

/// A SwiftUI API whose argument holds what the user navigates to.
struct Rule: Sendable {
    /// Matches the compiler-resolved callee.
    let callee: @Sendable (Symbol) -> Bool
    /// Argument labels that hold the destination, in the resolved signature.
    let destinations: Set<String>
    /// Navigation relation kind emitted when the enclosing type is itself a screen.
    var navigationKind = "link"
    /// Whether calls matching this rule can produce a screen-to-screen edge.
    var emitsEdge = true
    /// Each top-level child is its own screen (tab containers).
    var eachChild = false
    /// A stack root is usually the enclosing view's own inline content, so only resolved view
    /// types count and nothing else is reported.
    var quiet = false
}

let swiftUI = "s:7SwiftUI"
func constructor(of type: String) -> @Sendable (Symbol) -> Bool {
    { $0.kind == .constructor && $0.usr.hasPrefix(swiftUI + type) }
}
func viewModifier(_ names: [String]) -> @Sendable (Symbol) -> Bool {
    { symbol in
        symbol.usr.hasPrefix(swiftUI) && names.contains { symbol.name.hasPrefix($0 + "(") }
    }
}

let rules: [Rule] = [
    Rule(callee: constructor(of: "11WindowGroupV"), destinations: ["content", "makeContent"], emitsEdge: false),
    Rule(callee: constructor(of: "15NavigationStackV"), destinations: ["root", "content"], emitsEdge: false, quiet: true),
    Rule(callee: constructor(of: "14NavigationViewV"), destinations: ["content"], emitsEdge: false, quiet: true),
    Rule(callee: constructor(of: "13DocumentGroupV"), destinations: ["editor", "viewer"], emitsEdge: false),
    Rule(callee: constructor(of: "14NavigationLinkV"), destinations: ["destination"], navigationKind: "link"),
    Rule(callee: constructor(of: "7TabViewV"), destinations: ["content"], navigationKind: "link", eachChild: true),
    Rule(callee: constructor(of: "3TabV"), destinations: ["content"], navigationKind: "link"),
    Rule(callee: viewModifier(["navigationDestination"]), destinations: ["destination", "content"], navigationKind: "navigate"),
    Rule(callee: viewModifier(["sheet", "fullScreenCover", "popover"]), destinations: ["destination", "content"], navigationKind: "present"),
    Rule(callee: constructor(of: "19UIHostingControllerC"), destinations: ["rootView"], navigationKind: "present"),
]

/// SwiftUI wrappers whose content is the screen itself.
let transparent = [
    "15NavigationStackV", "14NavigationViewV", "19NavigationSplitViewV", "5GroupV",
].map { swiftUI + $0 }

public func discover(root: String, storePath: String, libIndexStore: String) throws -> Report {
    let index = try Index(storePath: storePath, libIndexStore: libIndexStore)
    let rootURL = URL(fileURLWithPath: root).resolvingSymlinksInPath()
    var scan = Scan(index: index, root: rootURL.path)
    for file in swiftFiles(rootURL) where index.isIndexed(file) {
        scan.visit(file: file)
    }
    for usr in index.conformers(of: USR.viewController) {
        scan.add(usr, dynamic: false, condition: nil)
    }
    return scan.report()
}

struct Target {
    var usr: String
    var dynamic: Bool
    var condition: String?
}

struct PendingEdge: Hashable {
    var fromUSR: String
    var toUSR: String
    var navigationKind: String
    var source: String
    var line: Int
    var call: String
    var condition: String?
    var allowSelf: Bool
}

struct PendingUnresolvedEdge: Hashable {
    var fromUSR: String?
    var navigationKind: String
    var source: String
    var line: Int
    var call: String
    var reason: String
    var detail: String
    var condition: String?
}

struct ActiveCall {
    var fromUSR: String?
    var navigationKind: String
    var call: String
    var emitsEdge: Bool
}

struct Scan {
    let index: Index
    let root: String
    lazy var views = index.conformers(of: USR.view)
    var found: [String: Screen] = [:]
    var pendingEdges: Set<PendingEdge> = []
    var pendingUnresolved: Set<PendingUnresolvedEdge> = []
    var limitations: Set<String> = []
    /// Project properties and functions being followed, to stop at recursion.
    var following: Set<String> = []
    var quiet = false
    var activeCall: ActiveCall?
    var parsed: [String: Site] = [:]

    init(index: Index, root: String) {
        self.index = index
        self.root = root
    }

    mutating func site(for file: String) -> Site? {
        if let cached = parsed[file] { return cached }
        guard let text = try? String(contentsOfFile: file, encoding: .utf8) else { return nil }
        let tree = Parser.parse(source: text)
        let site = Site(file: file, tree: tree, converter: SourceLocationConverter(fileName: file, tree: tree), index: index)
        parsed[file] = site
        return site
    }

    mutating func visit(file: String) {
        guard let site = site(for: file) else { return }
        for call in Calls(viewMode: .sourceAccurate).collect(site.tree) {
            guard let symbol = site.callee(of: call), let rule = rules.first(where: { $0.callee(symbol) })
            else { continue }
            guard let argument = destination(of: call, resolvedName: symbol.name, labels: rule.destinations)
            else { continue }
            let children: [ExprSyntax]
            if rule.eachChild, let closure = argument.as(ClosureExprSyntax.self) {
                children = closure.statements.compactMap { $0.item.as(ExprSyntax.self) }
            } else {
                children = [argument]
            }
            let ownerUSR = rule.emitsEdge ? site.enclosingTypeUSR(of: Syntax(call)) : nil
            let callToken = site.nameToken(of: call.calledExpression)
            let callPos = callToken?.positionAfterSkippingLeadingTrivia ?? call.positionAfterSkippingLeadingTrivia
            let callLine = site.converter.location(for: callPos).line
            let callLabel = callSummary(call, fallbackName: symbol.name)
            quiet = rule.quiet
            activeCall = ActiveCall(
                fromUSR: ownerUSR,
                navigationKind: rule.navigationKind,
                call: callLabel,
                emitsEdge: rule.emitsEdge)
            defer {
                quiet = false
                activeCall = nil
            }
            for child in children {
                // A Tab inside a TabView is matched by its own rule.
                if rule.eachChild, let tab = child.as(FunctionCallExprSyntax.self),
                    let callee = site.callee(of: tab), rules.contains(where: { $0.callee(callee) })
                {
                    continue
                }
                for target in targets(of: child, site: site, dynamic: false, condition: nil) {
                    add(target.usr, dynamic: target.dynamic, condition: target.condition)
                    if let fromUSR = ownerUSR {
                        pendingEdges.insert(PendingEdge(
                            fromUSR: fromUSR,
                            toUSR: target.usr,
                            navigationKind: rule.navigationKind,
                            source: relative(site.file),
                            line: callLine,
                            call: callLabel,
                            condition: target.condition,
                            allowSelf: !rule.quiet))
                    }
                }
            }
        }
    }

    /// The type of each view a destination expression can produce.
    mutating func targets(of expr: ExprSyntax, site: Site, dynamic: Bool, condition: String?) -> [Target] {
        if let closure = expr.as(ClosureExprSyntax.self) {
            return statements(closure.statements, site: site, dynamic: dynamic, condition: condition)
        }
        // `X() #if … .modifier() #endif` presents X.
        if let postfix = expr.as(PostfixIfConfigExprSyntax.self), let base = postfix.base {
            return targets(of: base, site: site, dynamic: dynamic, condition: condition)
        }
        if let branch = expr.as(IfExprSyntax.self) {
            return branches(of: branch, site: site, condition: condition)
        }
        if let choice = expr.as(SwitchExprSyntax.self) {
            let subject = choice.subject.trimmedDescription
            return choice.cases.flatMap { item -> [Target] in
                guard let switchCase = item.as(SwitchCaseSyntax.self) else { return [] }
                let label = switchCase.label.trimmedDescription.trimmingCharacters(in: CharacterSet(charactersIn: ":"))
                return statements(switchCase.statements, site: site, dynamic: true,
                                  condition: join(condition, "\(subject) \(label)"))
            }
        }
        if let call = expr.as(FunctionCallExprSyntax.self) {
            if let member = call.calledExpression.as(MemberAccessExprSyntax.self), let base = member.base {
                // `X.init(...)` constructs X.
                if member.declName.baseName.text == "init" {
                    if let type = site.type(at: base), views.contains(type.usr) {
                        return [Target(usr: type.usr, dynamic: dynamic, condition: condition)]
                    }
                } else if site.type(at: base) != nil {
                    // `X.make(...)`: the index does not record what a static member returns.
                    limit(site, call, "is returned by `\(call.calledExpression.trimmedDescription)`, whose result type the index does not record", code: "opaque-destination", condition: condition)
                    return []
                } else {
                    // A modifier chain (`X().navigationTitle(...)`) presents its receiver.
                    return targets(of: base, site: site, dynamic: dynamic, condition: condition)
                }
            }
            guard let type = site.type(at: call.calledExpression) else {
                if let followed = follow(call.calledExpression, site: site, dynamic: dynamic, condition: condition) {
                    return followed
                }
                limit(site, call, "is produced by `\(call.calledExpression.trimmedDescription)` at runtime", code: "dynamic-destination", condition: condition)
                return []
            }
            if views.contains(type.usr) {
                return [Target(usr: type.usr, dynamic: dynamic, condition: condition)]
            }
            if transparent.contains(where: type.usr.hasPrefix) {
                let inner = [call.trailingClosure.map(ExprSyntax.init)]
                    + call.arguments.map { Optional($0.expression) }
                    + call.additionalTrailingClosures.map { Optional(ExprSyntax($0.closure)) }
                return inner.compactMap { $0 }.flatMap {
                    targets(of: $0, site: site, dynamic: dynamic, condition: condition)
                }
            }
            if type.usr == swiftUI + "7AnyViewV" {
                limit(site, call, "is type-erased with AnyView", code: "type-erased-destination", condition: condition)
            } else {
                limit(site, call, "is inline `\(type.name)` content, not a screen type", code: "inline-destination", condition: condition)
            }
            return []
        }
        if let reference = expr.as(DeclReferenceExprSyntax.self), let type = site.type(at: ExprSyntax(reference)),
            views.contains(type.usr)
        {
            return [Target(usr: type.usr, dynamic: dynamic, condition: condition)]
        }
        if let followed = follow(expr, site: site, dynamic: dynamic, condition: condition) {
            return followed
        }
        limit(site, expr, "is chosen at runtime (`\(expr.trimmedDescription.prefix(60))`)", code: "dynamic-destination", condition: condition)
        return []
    }

    mutating func statements(_ items: CodeBlockItemListSyntax, site: Site, dynamic: Bool, condition: String?) -> [Target] {
        items.flatMap { item -> [Target] in
            if let expr = item.item.as(ExprSyntax.self) {
                return targets(of: expr, site: site, dynamic: dynamic, condition: condition)
            }
            if let statement = item.item.as(ExpressionStmtSyntax.self) {
                return targets(of: statement.expression, site: site, dynamic: dynamic, condition: condition)
            }
            if let result = item.item.as(ReturnStmtSyntax.self), let expr = result.expression {
                return targets(of: expr, site: site, dynamic: dynamic, condition: condition)
            }
            return []
        }
    }

    /// A reference to a project property or function (`root`, `view(for:)`) produces what its
    /// body produces. The index resolves the declaration; its body is read with the same rules.
    mutating func follow(_ expr: ExprSyntax, site: Site, dynamic: Bool, condition: String?) -> [Target]? {
        guard let symbol = site.declaration(at: expr), !following.contains(symbol.usr),
            let definition = index.definition(of: symbol.usr), inProject(definition),
            let target = self.site(for: URL(fileURLWithPath: definition.location.path).resolvingSymlinksInPath().path),
            let body = target.body(at: definition)
        else { return nil }
        following.insert(symbol.usr)
        defer { following.remove(symbol.usr) }
        return statements(body, site: target, dynamic: dynamic, condition: condition)
    }

    mutating func branches(of branch: IfExprSyntax, site: Site, condition: String?) -> [Target] {
        let test = branch.conditions.trimmedDescription
        var out = statements(branch.body.statements, site: site, dynamic: true, condition: join(condition, test))
        let negated = join(condition, "!(\(test))")
        switch branch.elseBody {
        case .codeBlock(let block):
            out += statements(block.statements, site: site, dynamic: true, condition: negated)
        case .ifExpr(let next):
            out += branches(of: next, site: site, condition: negated)
        case nil:
            break
        }
        return out
    }

    mutating func limit(_ site: Site, _ node: some SyntaxProtocol, _ reason: String, code: String, condition: String?) {
        if quiet { return }
        let line = site.converter.location(for: node.positionAfterSkippingLeadingTrivia).line
        limitations.insert("\(relative(site.file)):\(line): destination \(reason).")
        if let active = activeCall, active.emitsEdge {
            pendingUnresolved.insert(PendingUnresolvedEdge(
                fromUSR: active.fromUSR,
                navigationKind: active.navigationKind,
                source: relative(site.file),
                line: line,
                call: active.call,
                reason: code,
                detail: "Destination \(reason).",
                condition: condition))
        }
    }

    /// Declared in the project's own sources, not in a dependency checkout or the SDK.
    func inProject(_ definition: SymbolOccurrence) -> Bool {
        URL(fileURLWithPath: definition.location.path).resolvingSymlinksInPath().path.hasPrefix(root + "/")
    }

    mutating func add(_ usr: String, dynamic: Bool, condition: String?) {
        guard let definition = index.definition(of: usr), inProject(definition) else { return }
        let file = URL(fileURLWithPath: definition.location.path).resolvingSymlinksInPath().path
        let name = index.qualifiedName(of: definition)
        let screen = Screen(
            name: name,
            path: "\(definition.location.moduleName)/\(URL(fileURLWithPath: file).lastPathComponent)#\(name)",
            source: relative(file),
            line: definition.location.line,
            dynamic: dynamic ? true : nil,
            condition: dynamic ? condition : nil)
        // A screen reached by any static route is not dynamic.
        if let existing = found[usr], existing.dynamic == nil || dynamic { return }
        found[usr] = screen
    }

    func relative(_ file: String) -> String {
        file.hasPrefix(root + "/") ? String(file.dropFirst(root.count + 1)) : file
    }

    func ref(_ screen: Screen) -> ScreenRef {
        ScreenRef(path: screen.path, name: screen.name, source: screen.source, line: screen.line)
    }

    mutating func report() -> Report {
        var resolvedEdges: Set<Edge> = []
        for pending in pendingEdges {
            guard let fromScreen = found[pending.fromUSR], let toScreen = found[pending.toUSR] else { continue }
            if !pending.allowSelf && pending.fromUSR == pending.toUSR { continue }
            resolvedEdges.insert(Edge(
                from: ref(fromScreen),
                to: ref(toScreen),
                navigationKind: pending.navigationKind,
                source: pending.source,
                line: pending.line,
                call: pending.call,
                target: toScreen.path,
                condition: pending.condition))
        }
        var unresolved: Set<UnresolvedEdge> = []
        for pending in pendingUnresolved {
            let fromRef = pending.fromUSR.flatMap { found[$0] }.map(ref)
            unresolved.insert(UnresolvedEdge(
                from: fromRef,
                navigationKind: pending.navigationKind,
                source: pending.source,
                line: pending.line,
                call: pending.call,
                reason: pending.reason,
                detail: pending.detail,
                condition: pending.condition))
        }
        return Report(
            screens: found.values.sorted { ($0.path, $0.line) < ($1.path, $1.line) },
            edges: resolvedEdges.sorted {
                ($0.from.path, $0.to.path, $0.source, $0.line, $0.call, $0.condition ?? "")
                    < ($1.from.path, $1.to.path, $1.source, $1.line, $1.call, $1.condition ?? "")
            },
            unresolvedEdges: unresolved.sorted {
                ($0.source, $0.line, $0.reason, $0.call, $0.detail)
                    < ($1.source, $1.line, $1.reason, $1.call, $1.detail)
            },
            limitations: limitations.sorted())
    }
}

func callSummary(_ call: FunctionCallExprSyntax, fallbackName: String) -> String {
    let head: String
    if let member = call.calledExpression.as(MemberAccessExprSyntax.self) {
        head = "." + member.declName.baseName.text
    } else {
        head = call.calledExpression.trimmedDescription
    }
    let args = call.arguments.map { arg in
        if let label = arg.label?.text {
            return "\(label): \(arg.expression.trimmedDescription)"
        }
        return arg.expression.trimmedDescription
    }.joined(separator: ", ")
    let raw = args.isEmpty ? head : "\(head)(\(args))"
    let collapsed = raw.replacingOccurrences(of: #"\s+"#, with: " ", options: .regularExpression)
        .trimmingCharacters(in: .whitespacesAndNewlines)
    if collapsed.isEmpty { return fallbackName }
    return collapsed.count > 160 ? String(collapsed.prefix(159)) + "…" : collapsed
}

func join(_ outer: String?, _ inner: String) -> String {
    outer.map { "\($0) && \(inner)" } ?? inner
}

/// The argument that holds the destination. A trailing closure binds to the destination when it
/// is the last parameter of the resolved signature that the call does not pass by label.
func destination(of call: FunctionCallExprSyntax, resolvedName: String, labels: Set<String>) -> ExprSyntax? {
    let parameters = argumentLabels(resolvedName)
    guard let label = parameters.last(where: labels.contains) else { return nil }
    if let argument = call.arguments.first(where: { $0.label?.text == label }) {
        return argument.expression
    }
    if let closure = call.additionalTrailingClosures.first(where: { $0.label.text == label }) {
        return ExprSyntax(closure.closure)
    }
    guard let trailing = call.trailingClosure else { return nil }
    var remaining = parameters
    var unlabeled = call.arguments.filter { $0.label == nil }.count
    remaining.removeAll { parameter in
        if parameter == "_", unlabeled > 0 {
            unlabeled -= 1
            return true
        }
        return call.arguments.contains { $0.label?.text == parameter }
            || call.additionalTrailingClosures.contains { $0.label.text == parameter }
    }
    return remaining.last == label ? ExprSyntax(trailing) : nil
}

/// `sheet(isPresented:onDismiss:content:)` → ["isPresented", "onDismiss", "content"].
func argumentLabels(_ name: String) -> [String] {
    guard let open = name.firstIndex(of: "("), let close = name.lastIndex(of: ")") else { return [] }
    return name[name.index(after: open)..<close].split(separator: ":", omittingEmptySubsequences: true).map(String.init)
}

final class Declarations: SyntaxVisitor {
    let converter: SourceLocationConverter
    let line: Int
    let column: Int
    var body: CodeBlockItemListSyntax?

    init(converter: SourceLocationConverter, line: Int, column: Int) {
        self.converter = converter
        self.line = line
        self.column = column
        super.init(viewMode: .sourceAccurate)
    }

    func at(_ token: TokenSyntax) -> Bool {
        let location = converter.location(for: token.positionAfterSkippingLeadingTrivia)
        return location.line == line && location.column == column
    }

    override func visit(_ node: FunctionDeclSyntax) -> SyntaxVisitorContinueKind {
        if at(node.name) { body = node.body?.statements }
        return body == nil ? .visitChildren : .skipChildren
    }

    override func visit(_ node: PatternBindingSyntax) -> SyntaxVisitorContinueKind {
        guard let name = node.pattern.as(IdentifierPatternSyntax.self)?.identifier, at(name),
            let accessors = node.accessorBlock?.accessors
        else { return .visitChildren }
        switch accessors {
        case .getter(let statements):
            body = statements
        case .accessors(let list):
            body = list.first { $0.accessorSpecifier.tokenKind == .keyword(.get) }?.body?.statements
        }
        return .skipChildren
    }
}

final class Calls: SyntaxVisitor {
    var calls: [FunctionCallExprSyntax] = []
    func collect(_ tree: SourceFileSyntax) -> [FunctionCallExprSyntax] {
        walk(tree)
        return calls
    }
    override func visit(_ node: FunctionCallExprSyntax) -> SyntaxVisitorContinueKind {
        calls.append(node)
        return .visitChildren
    }
}

/// Joins syntax positions in one file with the index occurrences at the same line and column.
struct Site {
    let file: String
    let tree: SourceFileSyntax
    let converter: SourceLocationConverter
    let index: Index

    /// The project property or function a name refers to, as resolved by the compiler. Result
    /// builder calls recorded at the same position are SwiftUI's own and have no project definition.
    func declaration(at expr: ExprSyntax) -> Symbol? {
        guard let token = nameToken(of: expr) else { return nil }
        let kinds: [IndexSymbolKind] = [.instanceProperty, .classProperty, .staticProperty, .variable,
                                        .instanceMethod, .classMethod, .staticMethod, .function]
        let candidates = occurrences(at: token)
            .filter { kinds.contains($0.symbol.kind) && !$0.symbol.name.hasPrefix("getter:") }
            .map(\.symbol)
        return candidates.first { index.definition(of: $0.usr) != nil }
    }

    /// The statements of the property getter or function declared at an index definition.
    func body(at definition: SymbolOccurrence) -> CodeBlockItemListSyntax? {
        let finder = Declarations(converter: converter, line: definition.location.line,
                                  column: definition.location.utf8Column)
        finder.walk(tree)
        return finder.body
    }

    func occurrences(at token: TokenSyntax) -> [SymbolOccurrence] {
        let location = converter.location(for: token.positionAfterSkippingLeadingTrivia)
        return index.occurrences(in: file)[Key(line: location.line, column: location.column)] ?? []
    }

    func nameToken(of callee: ExprSyntax) -> TokenSyntax? {
        if let reference = callee.as(DeclReferenceExprSyntax.self) { return reference.baseName }
        if let member = callee.as(MemberAccessExprSyntax.self) { return member.declName.baseName }
        if let generic = callee.as(GenericSpecializationExprSyntax.self) { return nameToken(of: generic.expression) }
        return nil
    }

    /// The compiler-resolved function or initializer a call invokes.
    func callee(of call: FunctionCallExprSyntax) -> Symbol? {
        guard let token = nameToken(of: call.calledExpression) else { return nil }
        let found = occurrences(at: token).filter { $0.roles.contains(.call) || $0.symbol.kind == .constructor }
        return found.first(where: { $0.symbol.kind == .constructor })?.symbol ?? found.first?.symbol
    }

    /// The nominal type a call constructs or a name refers to.
    func type(at callee: ExprSyntax) -> Symbol? {
        guard let token = nameToken(of: callee) else { return nil }
        return occurrences(at: token).first { [.struct, .class, .enum].contains($0.symbol.kind) }?.symbol
    }

    /// The USR of the enclosing nominal type (struct/class/enum, or the type extended by an extension).
    func enclosingTypeUSR(of node: Syntax) -> String? {
        var current = node.parent
        while let parent = current {
            if let decl = parent.as(StructDeclSyntax.self) {
                return typeDefinitionUSR(at: decl.name)
            }
            if let decl = parent.as(ClassDeclSyntax.self) {
                return typeDefinitionUSR(at: decl.name)
            }
            if let decl = parent.as(EnumDeclSyntax.self) {
                return typeDefinitionUSR(at: decl.name)
            }
            if let ext = parent.as(ExtensionDeclSyntax.self), let token = typeNameToken(of: ext.extendedType) {
                let occs = occurrences(at: token)
                if let sym = occs.first(where: { [.struct, .class, .enum].contains($0.symbol.kind) })?.symbol {
                    return sym.usr
                }
                if let extSym = occs.first(where: { $0.symbol.kind == .extension })?.symbol,
                    let target = index.extended(extSym).first
                {
                    return target.usr
                }
            }
            current = parent.parent
        }
        return nil
    }

    func typeDefinitionUSR(at token: TokenSyntax) -> String? {
        occurrences(at: token)
            .first { [.struct, .class, .enum].contains($0.symbol.kind) && $0.roles.contains(.definition) }?
            .symbol.usr
    }

    func typeNameToken(of type: TypeSyntax) -> TokenSyntax? {
        if let id = type.as(IdentifierTypeSyntax.self) { return id.name }
        if let member = type.as(MemberTypeSyntax.self) { return member.name }
        return nil
    }
}

struct Key: Hashable {
    let line: Int
    let column: Int
}

final class Index {
    let db: IndexStoreDB
    var byFile: [String: [Key: [SymbolOccurrence]]] = [:]

    init(storePath: String, libIndexStore: String) throws {
        let library = try IndexStoreLibrary(dylibPath: libIndexStore)
        let database = FileManager.default.temporaryDirectory
            .appendingPathComponent("dui-swift-index-\(UUID().uuidString)").path
        db = try IndexStoreDB(
            storePath: storePath, databasePath: database, library: library,
            waitUntilDoneInitializing: true, listenToUnitEvents: false)
        db.pollForUnitChangesAndWait(isInitialScan: true)
    }

    func isIndexed(_ file: String) -> Bool { !occurrences(in: file).isEmpty }

    func occurrences(in file: String) -> [Key: [SymbolOccurrence]] {
        if let cached = byFile[file] { return cached }
        var map: [Key: [SymbolOccurrence]] = [:]
        for occurrence in db.symbolOccurrences(inFilePath: file) {
            map[Key(line: occurrence.location.line, column: occurrence.location.utf8Column), default: []]
                .append(occurrence)
        }
        byFile[file] = map
        return map
    }

    /// Project types that conform to a protocol or inherit from a class, directly, through refining
    /// protocols, superclasses or extensions.
    func conformers(of root: String) -> Set<String> {
        var pending = [root]
        var seen: Set<String> = [root]
        var types: Set<String> = []
        while let usr = pending.popLast() {
            for occurrence in db.occurrences(ofUSR: usr, roles: .reference) {
                for relation in occurrence.relations where relation.roles.contains(.baseOf) {
                    for symbol in extended(relation.symbol) where seen.insert(symbol.usr).inserted {
                        pending.append(symbol.usr)
                        if symbol.kind != .protocol, definition(of: symbol.usr) != nil {
                            types.insert(symbol.usr)
                        }
                    }
                }
            }
        }
        return types
    }

    /// An extension stands for the type it extends.
    func extended(_ symbol: Symbol) -> [Symbol] {
        guard symbol.kind == .extension else { return [symbol] }
        return db.occurrences(relatedToUSR: symbol.usr, roles: .extendedBy).map(\.symbol)
    }

    func definition(of usr: String) -> SymbolOccurrence? {
        db.occurrences(ofUSR: usr, roles: .definition)
            .filter { !$0.location.isSystem }
            .min { ($0.location.path, $0.location.line) < ($1.location.path, $1.location.line) }
    }

    /// `Outer.Inner` for nested types.
    func qualifiedName(of occurrence: SymbolOccurrence) -> String {
        guard let parent = occurrence.relations.first(where: { $0.roles.contains(.childOf) })?.symbol,
            [.struct, .class, .enum, .extension].contains(parent.kind),
            let parentDefinition = definition(of: extended(parent).first?.usr ?? parent.usr)
        else { return occurrence.symbol.name }
        return qualifiedName(of: parentDefinition) + "." + occurrence.symbol.name
    }
}

func swiftFiles(_ root: URL) -> [String] {
    let skip: Set<String> = [".build", "DerivedData", "Pods", "Carthage", ".git", "node_modules"]
    var out: [String] = []
    guard let walker = FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil) else { return [] }
    for case let url as URL in walker {
        if skip.contains(url.lastPathComponent) {
            walker.skipDescendants()
            continue
        }
        if url.pathExtension == "swift" { out.append(url.resolvingSymlinksInPath().path) }
    }
    return out.sorted()
}
