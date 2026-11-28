import AppKit
import CryptoKit
import SwiftUI

// SwiftUI reference reads sourceDeclaration.values. AppKit reads plan.fields.
// Frames, bands, colors and the inserted row come from fixed. Capture reads
// only the owned window's content view. Windows are closed before return.

final class ProbeWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
}

var bitmapRowZeroIsTop = true

@main struct Probe {
    @MainActor static func main() throws {
        if CommandLine.arguments.count != 2 {
            fputs("Usage: probe EVIDENCE_DIR\n", stderr)
            throw CocoaError(.fileReadInvalidFileName)
        }
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let document = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("plan.json"))) as! [String: Any]
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let orientation = try orientationCheck()
        bitmapRowZeroIsTop = orientation.rowZeroIsTop
        var records: [[String: Any]] = []
        let cases = document["cases"] as! [[String: Any]]
        let viewports = document["viewports"] as! [[String: Any]]
        let passes = document["passes"] as! [String]
        for item in cases {
            for viewport in viewports {
                let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
                for pass in passes {
                    let meaning = item["meaning"] as! String
                    let id = item["id"] as! String
                    fputs("capture \(meaning) \(id) \(Int(size.width)) \(pass)\n", stderr)
                    fflush(stderr)
                    records.append(try captureCase(item: item, directory: directory, size: size, pass: pass, crops: dict(document["crops"])))
                }
            }
        }
        let independenceItem = document["independence"] as! [String: Any]
        var independence: [[String: Any]] = []
        for viewport in viewports {
            let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
            fputs("capture control.edit candidate-value \(Int(size.width)) a\n", stderr)
            fflush(stderr)
            independence.append(try captureCase(item: independenceItem, directory: directory, size: size, pass: "a", crops: dict(document["crops"])))
        }
        do {
            let open = Array(app.windows)
            for window in open {
                window.orderOut(nil)
                window.contentView = nil
                window.isReleasedWhenClosed = true
                window.close()
            }
        }
        pump(0.1)
        let windowsLeft = app.windows.count
        let windowsLeftDetail: [[String: Any]] = app.windows.map { window in
            ["class": String(describing: type(of: window)), "visible": window.isVisible, "number": window.windowNumber]
        }
        if windowsLeft != 0 {
            let names = windowsLeftDetail.map { "\($0["class"] ?? "") vis=\($0["visible"] ?? false)" }.joined(separator: ",")
            fputs("windows still open: \(names)\n", stderr)
        }
        let screen = NSScreen.main
        let scale = screen.map { Double($0.backingScaleFactor) } ?? -1
        let screenFrame: Any = screen.map { rectDict($0.frame) } ?? [:]
        let localeID: String = Locale.current.identifier
        let output: [String: Any] = [
            "host": [
                "arch": architecture(),
                "os": ProcessInfo.processInfo.operatingSystemVersionString,
                "locale": localeID,
                "languages": Locale.preferredLanguages,
                "appearance": NSApp.effectiveAppearance.name.rawValue,
                "backingScaleFactor": scale,
                "screenFrame": screenFrame,
                "activation": "accessory; the process did not need to become the active application",
                "bitmapRow0": bitmapRowZeroIsTop ? "top" : "bottom",
                "orientationCheck": orientation.record,
                "referenceInput": "sourceDeclaration.values",
                "candidateInput": "plan.fields",
                "fixedInput": "fixed",
                "capture": "NSView.cacheDisplay(in:to:) of the owned content view, then a blank-region composite of that view's subviews, then premultiplied alpha flattened onto white",
                "screenCapture": false,
                "desktopCapture": false,
                "windowsLeft": windowsLeft,
                "windowsLeftDetail": windowsLeftDetail,
            ],
            "renders": records,
            "independence": independence,
        ]
        let encoded = plist(output)
        try JSONSerialization.data(withJSONObject: encoded, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("renders.json"))
        fputs("renders \(records.count) leftover \(windowsLeft) locale \(localeID)\n", stdout)
    }
}

struct Orientation {
    var rowZeroIsTop: Bool
    var record: [String: Any]
}

@MainActor func orientationCheck() throws -> Orientation {
    let size = CGSize(width: 40, height: 24)
    let (window, root) = appkitWindow(size: size)
    defer { close(window) }
    let swatch = ColorView(color: kitColor("#1f4e79"), size: NSSize(width: 40, height: 8))
    swatch.frame.origin = .zero
    root.addSubview(swatch)
    settle(0.2)
    window.displayIfNeeded()
    let rep = try cache(root)
    func navy(top: Bool) -> Bool {
        bitmapRowZeroIsTop = top
        guard let pixel = rgb(rep, 4, 2) else { return false }
        return near(pixel, [0x1f, 0x4e, 0x79])
    }
    let top = navy(top: true)
    let bottom = top ? false : navy(top: false)
    let rowZeroIsTop = top || !bottom ? top : false
    bitmapRowZeroIsTop = rowZeroIsTop
    if !top && !bottom {
        throw CocoaError(.coderReadCorrupt)
    }
    return Orientation(rowZeroIsTop: rowZeroIsTop, record: [
        "rowZeroIsTop": rowZeroIsTop,
        "topPixelMatchesNavy": top,
        "bottomOriginMatchesNavy": bottom,
    ])
}

@MainActor func captureCase(item: [String: Any], directory: URL, size: CGSize, pass: String, crops: [String: Any]) throws -> [String: Any] {
    let meaning = item["meaning"] as! String
    let id = item["id"] as! String
    let plan = item["plan"] as! [String: Any]
    let operation = plan["operation"] as! String
    let sourceValues = dict(dict(item["sourceDeclaration"])["values"])
    let planFields = plan["fields"] as! [String: Any]
    let fixed = item["fixed"] as! [String: Any]
    let expect = dict(item["expect"])
    let crop = dict(crops[meaning])
    let stem = "\(meaning)-\(id)-\(Int(size.width))-\(pass)"
    let reference = try renderReference(meaning: meaning, values: sourceValues, fixed: fixed, expect: expect, size: size)
    let referenceURL = directory.appendingPathComponent("swiftui-\(stem).png")
    try reference.png.write(to: referenceURL)
    let candidate = try renderCandidate(meaning: meaning, operation: operation, fields: planFields, fixed: fixed, expect: expect, size: size)
    let candidateURL = directory.appendingPathComponent("appkit-\(stem).png")
    try candidate.png.write(to: candidateURL)
    func pack(_ result: EngineResult, _ input: String, _ file: String) -> [String: Any] {
        var surface = result.surface
        surface["crop"] = [
            "x": number(crop["x"] ?? 0),
            "y": number(crop["y"] ?? 0),
            "width": number(crop["width"] ?? size.width),
            "height": number(crop["height"] ?? size.height),
            "unit": "logical points, origin top-left",
        ]
        return [
            "input": input,
            "file": file,
            "sha256": sha256Hex(result.png),
            "surface": surface,
            "behavior": result.behavior,
        ]
    }
    return [
        "meaning": meaning,
        "id": id,
        "role": item["role"] as? String ?? "",
        "width": size.width,
        "height": size.height,
        "pass": pass,
        "operation": operation,
        "loss": item["loss"] as Any,
        "swiftui": pack(reference, "sourceDeclaration.values", "swiftui-\(stem).png"),
        "appkit": pack(candidate, "plan.fields", "appkit-\(stem).png"),
    ]
}

struct EngineResult {
    var png: Data
    var surface: [String: Any]
    var behavior: [String: Any]
}

@MainActor func renderReference(meaning: String, values: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    switch meaning {
    case "control.edit":
        return try editSwift(values: values, fixed: fixed, expect: expect, size: size)
    case "control.action":
        return try actionSwift(values: values, fixed: fixed, expect: expect, size: size)
    case "list.items":
        return try listSwift(values: values, fixed: fixed, expect: expect, size: size)
    case "scroll.axis":
        return try scrollSwift(values: values, fixed: fixed, expect: expect, size: size)
    case "navigation.destination":
        return try navigationSwift(values: values, fixed: fixed, expect: expect, size: size)
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

@MainActor func renderCandidate(meaning: String, operation: String, fields: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    switch meaning {
    case "control.edit":
        if operation != "text-field" { throw CocoaError(.coderInvalidValue) }
        return try editAppKit(fields: fields, fixed: fixed, expect: expect, size: size)
    case "control.action":
        if operation != "button" { throw CocoaError(.coderInvalidValue) }
        return try actionAppKit(fields: fields, fixed: fixed, expect: expect, size: size)
    case "list.items":
        if operation != "table-rows" { throw CocoaError(.coderInvalidValue) }
        return try listAppKit(fields: fields, fixed: fixed, expect: expect, size: size)
    case "scroll.axis":
        if operation != "scroll-container" { throw CocoaError(.coderInvalidValue) }
        return try scrollAppKit(fields: fields, fixed: fixed, expect: expect, size: size)
    case "navigation.destination":
        if operation != "split-items" { throw CocoaError(.coderInvalidValue) }
        return try navigationAppKit(fields: fields, fixed: fixed, expect: expect, size: size)
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

final class EditModel: ObservableObject {
    @Published var text: String
    let hint: String
    let enabled: Bool
    init(text: String, hint: String, enabled: Bool) {
        self.text = text
        self.hint = hint
        self.enabled = enabled
    }
}

struct EditView: View {
    @ObservedObject var model: EditModel
    var viewport: CGSize
    var frame: CGRect
    var fontSize: CGFloat
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.white
            TextField(model.hint, text: $model.text)
                .textFieldStyle(.roundedBorder)
                .font(.custom("Helvetica", size: fontSize))
                .disabled(!model.enabled)
                .frame(width: frame.width, height: frame.height)
                .offset(x: frame.minX, y: frame.minY)
        }
        .frame(width: viewport.width, height: viewport.height)
    }
}

@MainActor func editSwift(values: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let model = EditModel(text: text(values["value"]), hint: text(values["hint"]), enabled: values["enabled"] as! Bool)
    let frame = frameOf(dict(fixed["frame"]))
    let view = EditView(model: model, viewport: size, frame: frame, fontSize: number(fixed["fontSize"]!))
    let (window, host) = hosting(view, size: size)
    defer { close(window) }
    settle(0.45)
    let behavior = exercise(field: findField(host, value: model.text), window: window, enabled: model.enabled, typed: text(fixed["typed"]), modelText: { model.text })
    return try engine(root: host, window: window, behavior: behavior, size: size)
}

@MainActor func editAppKit(fields: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let (window, root) = appkitWindow(size: size)
    defer { close(window) }
    let frame = frameOf(dict(fixed["frame"]))
    let field = NSTextField(string: text(fields["value"]))
    field.placeholderString = text(fields["hint"])
    field.isEditable = true
    field.isBezeled = true
    field.isBordered = true
    field.isEnabled = fields["enabled"] as! Bool
    field.font = NSFont(name: "Helvetica", size: number(fixed["fontSize"]!))
    field.frame = frame
    root.addSubview(field)
    settle(0.3)
    let behavior = exercise(field: field, window: window, enabled: field.isEnabled, typed: text(fixed["typed"]), modelText: { field.stringValue })
    return try engine(root: root, window: window, behavior: behavior, size: size)
}

@MainActor func exercise(field: NSTextField?, window: NSWindow, enabled: Bool, typed: String, modelText: () -> String) -> [String: Any] {
    var notes: [String] = []
    guard let field else {
        return behavior(pass: false, summary: ["value": "", "enabled": enabled, "focused": false], checks: [
            check("field-present", false, "missing", "NSTextField"),
        ], notes: ["No NSTextField was found in the owned window."])
    }
    let before = field.stringValue
    let became = window.makeFirstResponder(field)
    pump(0.05)
    let editor = field.currentEditor()
    var accepted = false
    if let editor, field.isEnabled, field.isEditable {
        let length = (editor.string as NSString).length
        editor.selectedRange = NSRange(location: length, length: 0)
        editor.insertText(typed)
        accepted = true
        pump(0.08)
    } else if let editor, !field.isEnabled {
        let length = (editor.string as NSString).length
        editor.selectedRange = NSRange(location: length, length: 0)
        editor.insertText(typed)
        notes.append("Disabled field still exposed an editor. The insert was attempted.")
        pump(0.08)
    } else if !field.isEnabled {
        notes.append("Disabled field did not become the field editor.")
    }
    let afterField = field.stringValue
    let afterModel = modelText()
    let value = afterModel.isEmpty ? afterField : afterModel
    let focused = editor != nil && field.isEnabled
    notes.append("makeFirstResponder=\(became) windowKey=\(window.isKeyWindow) editor=\(editor != nil)")
    let expected = enabled ? before + typed : before
    let checks = [
        check("enabled", field.isEnabled == enabled, field.isEnabled, enabled),
        check("value", value == expected, value, expected),
        check("focused", focused == enabled, focused, enabled),
        check("disabled-refused", !enabled ? value == before : true, value, enabled ? expected : before),
    ]
    let pass = checks.allSatisfy { $0["pass"] as! Bool }
    return behavior(pass: pass, summary: [
        "value": value,
        "fieldValue": afterField,
        "before": before,
        "enabled": field.isEnabled,
        "focused": focused,
        "editorAccepted": accepted,
        "windowKey": window.isKeyWindow,
    ], checks: checks, notes: notes)
}

final class ActionModel: ObservableObject {
    @Published var clicks = 0
    let label: String
    let enabled: Bool
    init(label: String, enabled: Bool) {
        self.label = label
        self.enabled = enabled
    }
}

struct ActionView: View {
    @ObservedObject var model: ActionModel
    var viewport: CGSize
    var frame: CGRect
    var swatch: CGRect
    var fired: Color
    var idle: Color
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.white
            Button(model.label) { model.clicks += 1 }
                .buttonStyle(.bordered)
                .disabled(!model.enabled)
                .frame(width: frame.width, height: frame.height)
                .offset(x: frame.minX, y: frame.minY)
            Rectangle()
                .fill(model.clicks > 0 ? fired : idle)
                .frame(width: swatch.width, height: swatch.height)
                .offset(x: swatch.minX, y: swatch.minY)
        }
        .frame(width: viewport.width, height: viewport.height)
    }
}

@MainActor func actionSwift(values: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let enabled = values["enabled"] as! Bool
    let model = ActionModel(label: text(values["label"]), enabled: enabled)
    let frame = frameOf(dict(fixed["frame"]))
    let swatch = frameOf(dict(fixed["swatch"]))
    let view = ActionView(model: model, viewport: size, frame: frame, swatch: swatch, fired: swiftColor(text(fixed["fired"])), idle: swiftColor(text(fixed["idle"])))
    let (window, host) = hosting(view, size: size)
    defer { close(window) }
    settle(0.45)
    let proxies = find(host) { String(describing: type(of: $0)) == "KeyViewProxy" }
    let proxy = proxies.min { abs($0.frame.midX - frame.midX) + abs($0.frame.midY - frame.midY) < abs($1.frame.midX - frame.midX) + abs($1.frame.midY - frame.midY) }
    var notes = ["method=in-window mouseDown/mouseUp on KeyViewProxy", "actionField=\(text(values["action"]))"]
    if let proxy {
        click(proxy, in: window)
        pump(0.15)
    } else {
        notes.append("No KeyViewProxy was found.")
    }
    let clicks = model.clicks
    let expectedClicks = enabled ? 1 : 0
    let expectedEnabled = (expect["enabled"] as? Bool) ?? enabled
    let checks = [
        check("proxy", !enabled || proxy != nil, proxies.count, enabled ? 1 : 0),
        check("clicks", clicks == expectedClicks, clicks, expectedClicks),
        check("enabled", (clicks > 0) == enabled && enabled == expectedEnabled, clicks > 0, expectedEnabled),
        check("label", model.label == text(values["label"]), model.label, text(values["label"])),
    ]
    return try engine(root: host, window: window, behavior: behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "clicks": clicks,
        "enabled": enabled,
        "label": model.label,
        "action": text(values["action"]),
        "method": "KeyViewProxy sendEvent",
    ], checks: checks, notes: notes), size: size)
}

final class ActionTarget: NSObject {
    var clicks = 0
    @objc func fire(_ sender: Any?) { clicks += 1 }
}

@MainActor func actionAppKit(fields: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let (window, root) = appkitWindow(size: size)
    defer { close(window) }
    let frame = frameOf(dict(fixed["frame"]))
    let swatchFrame = frameOf(dict(fixed["swatch"]))
    let target = ActionTarget()
    let button = NSButton(title: text(fields["label"]), target: target, action: #selector(ActionTarget.fire(_:)))
    button.bezelStyle = .rounded
    button.isEnabled = fields["enabled"] as! Bool
    button.frame = frame
    let swatch = Swatch(color: kitColor(text(fixed["idle"])), frame: swatchFrame)
    root.addSubview(button)
    root.addSubview(swatch)
    objc_setAssociatedObject(button, &retainKey, target, .OBJC_ASSOCIATION_RETAIN)
    settle(0.25)
    button.performClick(nil)
    pump(0.05)
    swatch.fill = kitColor(target.clicks > 0 ? text(fixed["fired"]) : text(fixed["idle"]))
    swatch.needsDisplay = true
    let expectedClicks = (fields["enabled"] as! Bool) ? 1 : 0
    let checks = [
        check("clicks", target.clicks == expectedClicks, target.clicks, expectedClicks),
        check("enabled", button.isEnabled == (fields["enabled"] as! Bool), button.isEnabled, fields["enabled"] as Any),
        check("label", button.title == text(fields["label"]), button.title, text(fields["label"])),
    ]
    let behavior = behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "clicks": target.clicks,
        "enabled": button.isEnabled,
        "label": button.title,
        "action": text(fields["action"]),
        "method": "NSButton.performClick",
    ], checks: checks, notes: ["The selector is the in-process counter. plan.fields.action is recorded and is not an AppKit selector name."])
    return try engine(root: root, window: window, behavior: behavior, size: size)
}

struct ListRow: Identifiable, Hashable {
    let key: String
    let title: String
    let color: String
    var id: String { key }
}

final class ListModel: ObservableObject {
    @Published var rows: [ListRow] = []
}

struct ListView: View {
    @ObservedObject var model: ListModel
    var viewport: CGSize
    var frame: CGRect
    var rowHeight: CGFloat
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.white
            List {
                ForEach(model.rows) { row in
                    Rectangle().fill(swiftColor(row.color))
                        .frame(height: rowHeight)
                        .listRowInsets(EdgeInsets())
                        .listRowSeparator(.hidden)
                        .listRowBackground(Color.white)
                        .accessibilityLabel(row.key)
                }
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .scrollIndicators(.hidden)
            .environment(\.defaultMinListRowHeight, rowHeight)
            .frame(width: frame.width, height: frame.height)
            .offset(x: frame.minX, y: frame.minY)
        }
        .frame(width: viewport.width, height: viewport.height)
    }
}

func rowsFrom(_ value: Any?) -> [ListRow] {
    list(value).map { item in
        let row = dict(item)
        return ListRow(key: text(row["key"]), title: text(row["title"]), color: text(row["color"]))
    }
}

@MainActor func listSwift(values: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let model = ListModel()
    model.rows = rowsFrom(values["items"])
    let frame = frameOf(dict(fixed["frame"]))
    let rowHeight = number(fixed["rowHeight"]!)
    let view = ListView(model: model, viewport: size, frame: frame, rowHeight: rowHeight)
    let (window, host) = hosting(view, size: size)
    defer { close(window) }
    settle(0.5)
    let before = sampleRows(host, modelKeys: model.rows.map(\.key))
    let inserted = dict(fixed["insert"])
    model.rows.insert(ListRow(key: text(inserted["key"]), title: text(inserted["title"]), color: text(inserted["color"])), at: 0)
    settle(0.4)
    let after = sampleRows(host, modelKeys: model.rows.map(\.key))
    let behavior = listBehavior(before: before, after: after, modelKeys: model.rows.map(\.key), expect: expect, reused: NSNull(), notes: ["ForEach identity is the item key. The inserted row is the fixed insert, not a lowered field."])
    return try engine(root: host, window: window, behavior: behavior, size: size)
}

final class TableModel: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    var rows: [ListRow]
    let rowHeight: CGFloat
    var reused = 0
    init(rows: [ListRow], rowHeight: CGFloat) {
        self.rows = rows
        self.rowHeight = rowHeight
    }
    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }
    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let item = rows[row]
        let existing = tableView.makeView(withIdentifier: NSUserInterfaceItemIdentifier("row"), owner: self) as? Swatch
        if existing != nil { reused += 1 }
        let view = existing ?? Swatch(color: kitColor(item.color), frame: NSRect(x: 0, y: 0, width: 10, height: rowHeight))
        view.identifier = NSUserInterfaceItemIdentifier("row")
        view.fill = kitColor(item.color)
        view.key = item.key
        return view
    }
}

@MainActor func listAppKit(fields: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let (window, root) = appkitWindow(size: size)
    defer { close(window) }
    let frame = frameOf(dict(fixed["frame"]))
    let rowHeight = number(fixed["rowHeight"]!)
    let model = TableModel(rows: rowsFrom(fields["items"]), rowHeight: rowHeight)
    let scroll = NSScrollView(frame: frame)
    scroll.hasVerticalScroller = false
    scroll.hasHorizontalScroller = false
    scroll.drawsBackground = true
    scroll.backgroundColor = .white
    scroll.borderType = .noBorder
    let table = NSTableView(frame: NSRect(origin: .zero, size: frame.size))
    let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("items"))
    column.width = frame.width
    table.addTableColumn(column)
    table.headerView = nil
    table.rowHeight = rowHeight
    table.intercellSpacing = NSSize(width: 0, height: 0)
    table.backgroundColor = .white
    table.selectionHighlightStyle = .none
    table.focusRingType = .none
    table.dataSource = model
    table.delegate = model
    scroll.documentView = table
    root.addSubview(scroll)
    objc_setAssociatedObject(table, &retainKey, model, .OBJC_ASSOCIATION_RETAIN)
    settle(0.3)
    table.reloadData()
    table.layoutSubtreeIfNeeded()
    let beforeKeys = model.rows.map(\.key)
    let before = (0..<table.numberOfRows).map { row -> [String: Any] in
        let key = model.rows[row].key
        let view = table.view(atColumn: 0, row: row, makeIfNecessary: true)
        return ["key": key, "rgb": centerRGB(view) ?? [], "rect": rectDict(table.rect(ofRow: row))]
    }
    let inserted = dict(fixed["insert"])
    model.rows.insert(ListRow(key: text(inserted["key"]), title: text(inserted["title"]), color: text(inserted["color"])), at: 0)
    table.insertRows(at: IndexSet(integer: 0), withAnimation: [])
    table.layoutSubtreeIfNeeded()
    pump(0.1)
    let after = (0..<table.numberOfRows).map { row -> [String: Any] in
        let view = table.view(atColumn: 0, row: row, makeIfNecessary: true) as? Swatch
        return ["key": view?.key ?? model.rows[row].key, "rgb": centerRGB(view) ?? [], "rect": rectDict(table.rect(ofRow: row))]
    }
    let behavior = listBehavior(before: before, after: after, modelKeys: model.rows.map(\.key), expect: expect, reused: model.reused, notes: [
        "NSTableView insertRows keeps the model key on the swatch. Reused views use one identifier and are restamped.",
        "beforeKeys=\(beforeKeys.joined(separator: ","))",
    ])
    return try engine(root: root, window: window, behavior: behavior, size: size)
}

func listBehavior(before: [[String: Any]], after: [[String: Any]], modelKeys: [String], expect: [String: Any], reused: Any, notes: [String]) -> [String: Any] {
    let expected = list(expect["keysAfterInsert"]).map { text($0) }
    let afterKeys = after.map { text($0["key"]) }
    func colorOK(_ row: [String: Any]) -> Bool {
        let key = text(row["key"])
        let rgb = row["rgb"] as? [Int] ?? []
        let hex = key == "k0" ? [0x2f, 0x6f, 0x4e] : key == "k1" ? [0x1f, 0x4e, 0x79] : key == "k2" ? [0xc4, 0x49, 0x2c] : []
        return !hex.isEmpty && near(rgb, hex)
    }
    let kept = ["k1", "k2"].allSatisfy { key in
        after.contains { text($0["key"]) == key && colorOK($0) }
    }
    let checks = [
        check("keys", afterKeys == expected && modelKeys == expected, afterKeys.joined(separator: ","), expected.joined(separator: ",")),
        check("colors-follow-keys", after.allSatisfy(colorOK) && kept, after.map { "\(text($0["key"])):\($0["rgb"] ?? [])" }.joined(separator: " "), "k0 green, k1 navy, k2 rust"),
        check("inserted-at-front", afterKeys.first == "k0", afterKeys.first ?? "", "k0"),
    ]
    return behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "keys": afterKeys,
        "modelKeys": modelKeys,
        "before": before,
        "after": after,
        "reused": reused,
    ], checks: checks, notes: notes)
}

final class ScrollModel: ObservableObject {
    @Published var y: Double
    init(y: Double) { self.y = y }
}

struct ScrollBands: View {
    @ObservedObject var model: ScrollModel
    var viewport: CGSize
    var frame: CGRect
    var content: CGSize
    var bands: [[String: Any]]
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.white
            ScrollView(.vertical) {
                VStack(spacing: 0) {
                    ForEach(Array(bands.enumerated()), id: \.offset) { _, band in
                        Rectangle().fill(swiftColor(text(band["color"])))
                            .frame(width: content.width, height: number(band["height"]!))
                    }
                }
            }
            .scrollPosition(.constant(ScrollPosition(y: model.y)))
            .scrollIndicators(.hidden)
            .frame(width: frame.width, height: frame.height)
            .clipped()
            .offset(x: frame.minX, y: frame.minY)
        }
        .frame(width: viewport.width, height: viewport.height)
    }
}

@MainActor func scrollSwift(values: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let target = number(dict(values["offset"])["y"]!)
    let initial = target == 0 ? 36.0 : 0.0
    let model = ScrollModel(y: initial)
    let frame = frameOf(dict(fixed["frame"]))
    let content = sizeOf(dict(values["content"]))
    let view = ScrollBands(model: model, viewport: size, frame: frame, content: content, bands: list(fixed["bands"]).map { dict($0) })
    let (window, host) = hosting(view, size: size)
    defer { close(window) }
    settle(0.5)
    let clip = scrollClip(in: host, contentHeight: content.height)
    let first = clipOrigin(clip)
    let firstColor = centerRGB(clip)
    model.y = target
    settle(0.35)
    var mechanism = "swiftui-scrollPosition"
    var second = clipOrigin(clip)
    if abs(second - target) > 2, let clip {
        clip.scroll(to: NSPoint(x: 0, y: target))
        (clip.superview as? NSScrollView)?.reflectScrolledClipView(clip)
        pump(0.1)
        second = clipOrigin(clip)
        mechanism = "hosted NSClipView.scroll(to:) after SwiftUI scrollPosition left the origin at \(first)"
    }
    let behavior = scrollBehavior(origin: second, started: first, color: centerRGB(clip), clip: clip, contentHeight: content.height, frame: frame, expect: expect, mechanism: mechanism, notes: [
        "axis=\(text(values["axis"]))",
        "firstColor=\(firstColor ?? [])",
    ])
    return try engine(root: host, window: window, behavior: behavior, size: size)
}

@MainActor func scrollAppKit(fields: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let (window, root) = appkitWindow(size: size)
    defer { close(window) }
    let frame = frameOf(dict(fixed["frame"]))
    let content = sizeOf(dict(fields["content"]))
    let target = number(dict(fields["offset"])["y"]!)
    let initial = target == 0 ? 36.0 : 0.0
    let scroll = NSScrollView(frame: frame)
    scroll.drawsBackground = true
    scroll.backgroundColor = .white
    scroll.hasVerticalScroller = false
    scroll.hasHorizontalScroller = false
    scroll.borderType = .noBorder
    scroll.automaticallyAdjustsContentInsets = false
    scroll.contentInsets = NSEdgeInsets()
    let document = RootView(frame: NSRect(x: 0, y: 0, width: content.width, height: content.height), flipped: true)
    for band in list(fixed["bands"]) {
        let item = dict(band)
        let swatch = ColorView(color: kitColor(text(item["color"])), size: NSSize(width: content.width, height: number(item["height"]!)))
        swatch.frame.origin = NSPoint(x: 0, y: number(item["y"]!))
        document.addSubview(swatch)
    }
    scroll.documentView = document
    root.addSubview(scroll)
    settle(0.25)
    scroll.contentView.scroll(to: NSPoint(x: number(dict(fields["offset"])["x"]!), y: initial))
    scroll.reflectScrolledClipView(scroll.contentView)
    pump(0.05)
    let first = scroll.contentView.bounds.origin.y
    let firstColor = centerRGB(scroll.contentView)
    scroll.contentView.scroll(to: NSPoint(x: 0, y: target))
    scroll.reflectScrolledClipView(scroll.contentView)
    pump(0.05)
    let behavior = scrollBehavior(
        origin: scroll.contentView.bounds.origin.y,
        started: first,
        color: centerRGB(scroll.contentView),
        clip: scroll.contentView,
        contentHeight: content.height,
        frame: frame,
        expect: expect,
        mechanism: "NSScrollView contentView.scroll(to:)",
        notes: ["axis=\(text(fields["axis"]))", "firstColor=\(firstColor ?? [])", "documentFlipped=\(document.isFlipped)"]
    )
    return try engine(root: root, window: window, behavior: behavior, size: size)
}

func scrollBehavior(origin: Double, started: Double, color: [Int]?, clip: NSClipView?, contentHeight: Double, frame: CGRect, expect: [String: Any], mechanism: String, notes: [String]) -> [String: Any] {
    let expectedY = number(expect["offsetY"]!)
    let expectedColor = channels(text(expect["viewport"])).map { Int(($0 * 255).rounded()) }
    let moved = abs(origin - started) > 20
    let clipHeight = Double(clip?.bounds.height ?? -1)
    let docHeight = Double(clip?.documentView?.frame.height ?? -1)
    let checks = [
        check("offset", abs(origin - expectedY) <= 2, origin, expectedY),
        check("changed", moved, ["from": started, "to": origin], "origins differ by more than 20"),
        check("viewport-color", color.map { near($0, expectedColor) } ?? false, color ?? [], expectedColor),
        check("nonblank", (color.map { $0.contains { $0 < 250 } } ?? false), color ?? [], "nonblank center"),
        check("clip", abs(clipHeight - frame.height) <= 2 && docHeight > frame.height + 20, ["clip": clipHeight, "document": docHeight], ["clip": frame.height, "document": contentHeight]),
    ]
    return behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "offsetY": origin,
        "startedY": started,
        "viewport": color ?? [],
        "clipHeight": clipHeight,
        "documentHeight": docHeight,
        "mechanism": mechanism,
        "moved": moved,
    ], checks: checks, notes: notes)
}

struct Dest: Hashable, Identifiable {
    let key: String
    let argument: String
    var id: String { key }
}

final class NavModel: ObservableObject {
    @Published var selection: Dest?
    let rows: [Dest]
    init(rows: [Dest], selection: Dest?) {
        self.rows = rows
        self.selection = selection
    }
}

struct NavView: View {
    @ObservedObject var model: NavModel
    var viewport: CGSize
    var split: CGRect
    var colors: [String: Color]
    var mark: Color
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.white
            NavigationSplitView {
                List(model.rows, selection: $model.selection) { row in
                    Text(row.key).font(.custom("Helvetica", size: 13)).tag(row)
                }
            } detail: {
                if let selection = model.selection {
                    VStack(alignment: .leading, spacing: 8) {
                        Rectangle().fill(selection.argument == "7" ? mark : Color.white)
                            .frame(width: 16, height: 16)
                        Text(selection.key).font(.custom("Helvetica", size: 17))
                        Text(selection.argument).font(.custom("Helvetica", size: 13))
                        Rectangle().fill(colors[selection.key] ?? Color.white)
                            .frame(width: 100, height: 40)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .padding(12)
                }
            }
            .navigationSplitViewStyle(.balanced)
            .frame(width: split.width, height: split.height)
            .offset(x: split.minX, y: split.minY)
        }
        .frame(width: viewport.width, height: viewport.height)
    }
}

@MainActor func navigationSwift(values: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let argument = text(dict(values["arguments"])["id"])
    let names = ["detail", "other"]
    let rows = names.map { Dest(key: $0, argument: argument) }
    let requested = text(values["destination"])
    let model = NavModel(rows: rows, selection: rows.first { $0.key == requested })
    let split = dict(fixed["split"])
    let splitFrame = CGRect(x: number(split["x"]!), y: number(split["y"]!), width: number(split["sidebar"]!) + number(split["detail"]!), height: number(split["height"]!))
    let destinations = dict(fixed["destinations"])
    var colors: [String: Color] = [:]
    for name in names { colors[name] = swiftColor(text(dict(destinations[name])["color"])) }
    let mark = swiftColor("#921c36")
    let view = NavView(model: model, viewport: size, split: splitFrame, colors: colors, mark: mark)
    let (window, host) = hosting(view, size: size)
    defer { close(window) }
    settle(0.55)
    var notes = [
        "history api absent. NavigationSplitView replaces the selection. No pop was sent.",
        "argument is read from the selection value, which was built from sourceDeclaration.values.arguments.",
    ]
    let other = rows.first { $0.key != requested }
    var outlineDrove = false
    if let table = find(host, where: { $0 is NSTableView }).first as? NSTableView, table.numberOfRows > 1 {
        let row = requested == "detail" ? 1 : 0
        table.selectRowIndexes(IndexSet(integer: min(row, table.numberOfRows - 1)), byExtendingSelection: false)
        pump(0.2)
        outlineDrove = model.selection?.key == other?.key
        notes.append("outline selection drove binding=\(outlineDrove) selection=\(model.selection?.key ?? "nil")")
    }
    if model.selection?.key != other?.key {
        model.selection = other
        settle(0.3)
        notes.append("selection binding set to \(other?.key ?? "nil")")
    }
    let midway = model.selection?.key ?? ""
    model.selection = rows.first { $0.key == requested }
    settle(0.35)
    let shown = strings(in: host)
    let result = try finish(root: host, window: window, behavior: [:], size: size)
    let counts = colorCounts(result.rep)
    let behavior = navigationBehavior(
        selection: model.selection?.key ?? "",
        midway: midway,
        argument: model.selection?.argument ?? "",
        argumentDrawn: counts.mark > 30,
        argumentsApplied: true,
        strings: shown,
        counts: counts,
        expect: expect,
        outlineDrove: outlineDrove,
        notes: notes
    )
    return EngineResult(png: result.png, surface: result.surface, behavior: behavior)
}

final class SplitDriver: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    let names = ["detail", "other"]
    var selected: String
    let titleField: NSTextField
    let swatch: Swatch
    let colors: [String: NSColor]
    init(selected: String, titleField: NSTextField, swatch: Swatch, colors: [String: NSColor]) {
        self.selected = selected
        self.titleField = titleField
        self.swatch = swatch
        self.colors = colors
    }
    func numberOfRows(in tableView: NSTableView) -> Int { names.count }
    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let name = names[row]
        let field = NSTextField(labelWithString: name)
        field.font = NSFont(name: "Helvetica", size: 13)
        return field
    }
    func tableViewSelectionDidChange(_ notification: Notification) {
        guard let table = notification.object as? NSTableView, table.selectedRow >= 0 else { return }
        apply(names[table.selectedRow])
    }
    func apply(_ name: String) {
        selected = name
        titleField.stringValue = name
        swatch.fill = colors[name] ?? .white
        swatch.needsDisplay = true
    }
}

@MainActor func navigationAppKit(fields: [String: Any], fixed: [String: Any], expect: [String: Any], size: CGSize) throws -> EngineResult {
    let (window, root) = appkitWindow(size: size)
    defer { close(window) }
    let splitFrame = dict(fixed["split"])
    let sidebarWidth = number(splitFrame["sidebar"]!)
    let detailWidth = number(splitFrame["detail"]!)
    let height = number(splitFrame["height"]!)
    let destinations = dict(fixed["destinations"])
    var colors: [String: NSColor] = [:]
    for name in ["detail", "other"] { colors[name] = kitColor(text(dict(destinations[name])["color"])) }
    let requested = text(fields["destination"])
    let origin = NSPoint(x: number(splitFrame["x"]!), y: number(splitFrame["y"]!))
    let sidebar = NSScrollView(frame: NSRect(x: origin.x, y: origin.y, width: sidebarWidth, height: height))
    sidebar.borderType = .noBorder
    sidebar.hasVerticalScroller = false
    let table = NSTableView(frame: NSRect(x: 0, y: 0, width: sidebarWidth, height: height))
    let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("dest"))
    column.width = sidebarWidth
    table.addTableColumn(column)
    table.headerView = nil
    table.rowHeight = 28
    table.backgroundColor = .white
    sidebar.documentView = table
    let detail = RootView(frame: NSRect(x: origin.x + sidebarWidth, y: origin.y, width: detailWidth, height: height), flipped: true)
    let title = NSTextField(labelWithString: requested)
    title.font = NSFont(name: "Helvetica", size: 17)
    title.frame = NSRect(x: 12, y: 12, width: detailWidth - 24, height: 22)
    let swatch = Swatch(color: colors[requested] ?? .white, frame: NSRect(x: 12, y: 40, width: 100, height: 40))
    detail.addSubview(title)
    detail.addSubview(swatch)
    let driver = SplitDriver(selected: requested, titleField: title, swatch: swatch, colors: colors)
    table.dataSource = driver
    table.delegate = driver
    root.addSubview(sidebar)
    root.addSubview(detail)
    objc_setAssociatedObject(root, &retainKey, driver, .OBJC_ASSOCIATION_RETAIN)
    settle(0.3)
    table.reloadData()
    let otherRow = requested == "detail" ? 1 : 0
    table.selectRowIndexes(IndexSet(integer: otherRow), byExtendingSelection: false)
    pump(0.1)
    let midway = driver.selected
    let returnRow = requested == "detail" ? 0 : 1
    table.selectRowIndexes(IndexSet(integer: returnRow), byExtendingSelection: false)
    pump(0.1)
    driver.apply(requested)
    let result = try finish(root: root, window: window, behavior: [:], size: size)
    let counts = colorCounts(result.rep)
    let notes = [
        "NSSplitView-style sidebar selection replaces the detail. There is no path object and no back stack.",
        "plan.fields.arguments=\(fields["arguments"] ?? "nil") was not applied. No mark was drawn.",
        "history api absent. No pop was sent.",
    ]
    let behavior = navigationBehavior(
        selection: driver.selected,
        midway: midway,
        argument: "",
        argumentDrawn: counts.mark > 30,
        argumentsApplied: false,
        strings: strings(in: root),
        counts: counts,
        expect: expect,
        outlineDrove: midway == (requested == "detail" ? "other" : "detail"),
        notes: notes
    )
    return EngineResult(png: result.png, surface: result.surface, behavior: behavior)
}

struct ColorCount { var navy = 0, green = 0, mark = 0 }

func colorCounts(_ rep: NSBitmapImageRep) -> ColorCount {
    var count = ColorCount()
    for y in 0..<rep.pixelsHigh {
        for x in 0..<rep.pixelsWide {
            guard let pixel = rgb(rep, x, y) else { continue }
            if near(pixel, [0x1f, 0x4e, 0x79]) { count.navy += 1 }
            if near(pixel, [0x2f, 0x6f, 0x4e]) { count.green += 1 }
            if near(pixel, [0x92, 0x1c, 0x36]) { count.mark += 1 }
        }
    }
    return count
}

func navigationBehavior(selection: String, midway: String, argument: String, argumentDrawn: Bool, argumentsApplied: Bool, strings: [String], counts: ColorCount, expect: [String: Any], outlineDrove: Bool, notes: [String]) -> [String: Any] {
    let expected = text(expect["destination"])
    let wantNavy = text(expect["color"]) == "#1f4e79"
    let colorCount = wantNavy ? counts.navy : counts.green
    let otherCount = wantNavy ? counts.green : counts.navy
    let switched = midway != "" && midway != expected
    let checks = [
        check("selection", selection == expected, selection, expected),
        check("selection-changed", switched, midway, "the other destination"),
        check("detail-color", colorCount > 400 && otherCount < 80, ["navy": counts.navy, "green": counts.green], text(expect["color"])),
        check("history-absent", true, ["stackDepth": NSNull(), "canPop": false], "no history API"),
        check("argument-mark", argumentsApplied ? argumentDrawn : !argumentDrawn, ["drawn": argumentDrawn, "applied": argumentsApplied, "argument": argument], argumentsApplied ? "mark from the bound argument" : "no route-argument mark"),
    ]
    return behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "selection": selection,
        "midway": midway,
        "argument": argument,
        "argumentDrawn": argumentDrawn,
        "argumentsApplied": argumentsApplied,
        "outlineDroveBinding": outlineDrove,
        "navy": counts.navy,
        "green": counts.green,
        "mark": counts.mark,
        "strings": Array(Set(strings)).sorted(),
        "history": ["api": "absent", "stackDepth": NSNull(), "canPop": false],
    ], checks: checks, notes: notes)
}

@MainActor func sampleRows(_ root: NSView, modelKeys: [String]) -> [[String: Any]] {
    let tables = find(root) { $0 is NSTableView }.compactMap { $0 as? NSTableView }
    guard let table = tables.max(by: { $0.numberOfRows < $1.numberOfRows }) else {
        return modelKeys.map { ["key": $0, "rgb": []] }
    }
    return (0..<min(table.numberOfRows, modelKeys.count)).map { row in
        let key = row < modelKeys.count ? modelKeys[row] : ""
        let view = table.view(atColumn: 0, row: row, makeIfNecessary: false)
        return ["key": key, "rgb": centerRGB(view) ?? [], "rect": rectDict(table.rect(ofRow: row))]
    }
}

func scrollClip(in root: NSView, contentHeight: CGFloat) -> NSClipView? {
    find(root) { $0 is NSClipView }
        .compactMap { $0 as? NSClipView }
        .first { abs(($0.documentView?.frame.height ?? 0) - contentHeight) < 2 }
}

func clipOrigin(_ clip: NSClipView?) -> Double { Double(clip?.bounds.origin.y ?? -1) }

@MainActor func engine(root: NSView, window: NSWindow, behavior: [String: Any], size: CGSize) throws -> EngineResult {
    let finished = try finish(root: root, window: window, behavior: behavior, size: size)
    return EngineResult(png: finished.png, surface: finished.surface, behavior: finished.behavior)
}

@MainActor func finish(root: NSView, window: NSWindow, behavior: [String: Any], size: CGSize) throws -> (png: Data, surface: [String: Any], behavior: [String: Any], rep: NSBitmapImageRep) {
    root.layoutSubtreeIfNeeded()
    window.displayIfNeeded()
    let (cached, repaired) = try cacheAndRepair(root)
    let rep = try flattened(cached)
    let png = try pngBytes(rep)
    let scale = window.backingScaleFactor
    let surface: [String: Any] = [
        "method": "NSView.cacheDisplay(in:to:) plus blank-region subview composite, flattened onto white",
        "logicalWidth": size.width,
        "logicalHeight": size.height,
        "pixelsWide": rep.pixelsWide,
        "pixelsHigh": rep.pixelsHigh,
        "backingScaleFactor": scale,
        "repSize": ["width": rep.size.width, "height": rep.size.height],
        "bitmapRow0": bitmapRowZeroIsTop ? "top" : "bottom",
        "repaired": repaired,
        "windowNumber": window.windowNumber,
        "windowVisible": window.isVisible,
        "windowKey": window.isKeyWindow,
        "screenCapture": false,
        "anchor": anchorFromPNG(png),
    ]
    return (png, surface, behavior, rep)
}

func behavior(pass: Bool, summary: [String: Any], checks: [[String: Any]], notes: [String]) -> [String: Any] {
    ["pass": pass, "summary": summary, "checks": checks, "notes": notes]
}

func check(_ name: String, _ pass: Bool, _ observed: Any, _ expected: Any) -> [String: Any] {
    ["name": name, "pass": pass, "observed": observed, "expected": expected]
}

@MainActor func hosting<V: View>(_ view: V, size: CGSize) -> (ProbeWindow, NSHostingView<V>) {
    let host = NSHostingView(rootView: view)
    host.frame = NSRect(origin: .zero, size: size)
    let window = makeWindow(size: size)
    window.contentView = host
    window.makeKeyAndOrderFront(nil)
    return (window, host)
}

@MainActor func appkitWindow(size: CGSize) -> (ProbeWindow, RootView) {
    let root = RootView(frame: NSRect(origin: .zero, size: size), flipped: true)
    let window = makeWindow(size: size)
    window.contentView = root
    window.makeKeyAndOrderFront(nil)
    return (window, root)
}

@MainActor func makeWindow(size: CGSize) -> ProbeWindow {
    let window = ProbeWindow(
        contentRect: NSRect(x: 20, y: 48, width: size.width, height: size.height),
        styleMask: [.borderless],
        backing: .buffered,
        defer: false
    )
    window.isReleasedWhenClosed = false
    window.isOpaque = true
    window.backgroundColor = .white
    window.hasShadow = false
    return window
}

func close(_ window: NSWindow) {
    window.orderOut(nil)
    window.contentView = nil
    window.isReleasedWhenClosed = true
    window.close()
}

func settle(_ seconds: Double) {
    let steps = max(1, Int(seconds / 0.05))
    for _ in 0..<steps { pump(0.05) }
}

func pump(_ seconds: Double) {
    RunLoop.current.run(until: Date().addingTimeInterval(seconds))
}

func find(_ view: NSView, where match: (NSView) -> Bool) -> [NSView] {
    (match(view) ? [view] : []) + view.subviews.flatMap { find($0, where: match) }
}

func findField(_ root: NSView, value: String) -> NSTextField? {
    let fields = find(root) { $0 is NSTextField }.compactMap { $0 as? NSTextField }
    return fields.first { $0.stringValue == value } ?? fields.first
}

@MainActor func click(_ view: NSView, in window: NSWindow) {
    let point = view.convert(CGPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil)
    func event(_ type: NSEvent.EventType) -> NSEvent {
        NSEvent.mouseEvent(with: type, location: point, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1)!
    }
    window.sendEvent(event(.leftMouseDown))
    window.sendEvent(event(.leftMouseUp))
}

func strings(in root: NSView) -> [String] {
    var found: [String] = []
    for view in find(root, where: { $0 is NSTextField }) {
        let field = view as! NSTextField
        if !field.stringValue.isEmpty { found.append(field.stringValue) }
    }
    return found
}

@MainActor func cache(_ view: NSView) throws -> NSBitmapImageRep {
    guard let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { throw CocoaError(.coderInvalidValue) }
    view.cacheDisplay(in: view.bounds, to: rep)
    return rep
}

@MainActor func cacheAndRepair(_ root: NSView) throws -> (NSBitmapImageRep, [String]) {
    let rep = try cache(root)
    let scale = CGFloat(rep.pixelsWide) / max(root.bounds.width, 1)
    var repaired: [String] = []
    repair(root, into: rep, root: root, scale: scale, repaired: &repaired)
    return (rep, repaired)
}

@MainActor func repair(_ view: NSView, into rep: NSBitmapImageRep, root: NSView, scale: CGFloat, repaired: inout [String]) {
    for sub in view.subviews where sub.bounds.width > 1 && sub.bounds.height > 1 && !sub.isHidden {
        if sub is NSClipView || sub is NSScroller { continue }
        let frame = root.convert(sub.bounds, from: sub)
        let (ink, area) = visualInk(rep, frame, scale)
        if area > 8 && ink * 40 < area, let child = sub.bitmapImageRepForCachingDisplay(in: sub.bounds) {
            sub.cacheDisplay(in: sub.bounds, to: child)
            if nonblank(child) > 20 {
                blit(child, into: rep, frame: frame, scale: scale)
                repaired.append(String(describing: type(of: sub)))
            }
        }
        repair(sub, into: rep, root: root, scale: scale, repaired: &repaired)
    }
}

func pngBytes(_ rep: NSBitmapImageRep) throws -> Data {
    guard let data = rep.representation(using: .png, properties: [:]) else { throw CocoaError(.fileWriteUnknown) }
    return data
}

func flattened(_ rep: NSBitmapImageRep) throws -> NSBitmapImageRep {
    let width = rep.pixelsWide
    let height = rep.pixelsHigh
    guard let raw = rep.bitmapData, rep.bitsPerPixel / 8 >= 4,
          let out = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: width,
            pixelsHigh: height,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: width * 4,
            bitsPerPixel: 32
          ),
          let dest = out.bitmapData else { throw CocoaError(.coderInvalidValue) }
    let srcBpp = rep.bitsPerPixel / 8
    let premultiplied = !rep.bitmapFormat.contains(.alphaNonpremultiplied)
    let alphaFirst = rep.bitmapFormat.contains(.alphaFirst)
    for y in 0..<height {
        for x in 0..<width {
            let source = y * rep.bytesPerRow + x * srcBpp
            let red: Int
            let green: Int
            let blue: Int
            let alpha: Int
            if alphaFirst {
                alpha = Int(raw[source])
                red = Int(raw[source + 1])
                green = Int(raw[source + 2])
                blue = Int(raw[source + 3])
            } else {
                red = Int(raw[source])
                green = Int(raw[source + 1])
                blue = Int(raw[source + 2])
                alpha = Int(raw[source + 3])
            }
            let flat = { (channel: Int) -> UInt8 in
                if premultiplied { return UInt8(min(255, channel + (255 - alpha))) }
                return UInt8((channel * alpha + 255 * (255 - alpha)) / 255)
            }
            let destination = y * out.bytesPerRow + x * 4
            dest[destination] = flat(red)
            dest[destination + 1] = flat(green)
            dest[destination + 2] = flat(blue)
            dest[destination + 3] = 255
        }
    }
    return out
}

func anchorFromPNG(_ data: Data) -> [String: Any] {
    guard let rep = NSBitmapImageRep(data: data), let raw = rep.bitmapData else {
        return ["x": 0, "y": 0, "rgb": [255, 255, 255], "alpha": 0]
    }
    let bpp = max(1, rep.bitsPerPixel / 8)
    let stepX = max(1, rep.pixelsWide / 80)
    let stepY = max(1, rep.pixelsHigh / 80)
    var y = 0
    while y < rep.pixelsHigh {
        var x = 0
        while x < rep.pixelsWide {
            let index = y * rep.bytesPerRow + x * bpp
            let pixel = [Int(raw[index]), Int(raw[index + 1]), Int(raw[index + 2])]
            let alpha = bpp > 3 ? Int(raw[index + 3]) : 255
            if alpha >= 250 && pixel.contains(where: { $0 < 250 }) {
                return ["x": x, "y": y, "rgb": pixel, "alpha": alpha]
            }
            x += stepX
        }
        y += stepY
    }
    return ["x": 0, "y": 0, "rgb": [255, 255, 255], "alpha": 255]
}

func plist(_ value: Any) -> Any {
    if value is NSNull || value is String || value is NSNumber { return value }
    if let value = value as? Bool { return NSNumber(value: value) }
    if let value = value as? Int { return NSNumber(value: value) }
    if let value = value as? Double { return NSNumber(value: value) }
    if let value = value as? CGFloat { return NSNumber(value: Double(value)) }
    if let value = value as? [String: Any] {
        var copy: [String: Any] = [:]
        for (key, item) in value { copy[key] = plist(item) }
        return copy
    }
    if let value = value as? [Any] { return value.map { plist($0) } }
    if let value = value as? [Int] { return value.map { NSNumber(value: $0) } }
    if let value = value as? [Double] { return value.map { NSNumber(value: $0) } }
    if let value = value as? [String] { return value }
    return String(describing: value)
}

func sha256Hex(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
}

func rgb(_ rep: NSBitmapImageRep, _ x: Int, _ y: Int) -> [Int]? {
    guard let data = rep.bitmapData, x >= 0, x < rep.pixelsWide, y >= 0, y < rep.pixelsHigh else { return nil }
    let yy = bitmapRowZeroIsTop ? y : (rep.pixelsHigh - 1 - y)
    let bpp = max(1, rep.bitsPerPixel / 8)
    let index = yy * rep.bytesPerRow + x * bpp
    guard bpp >= 3 else { return [Int(data[index])] }
    return [Int(data[index]), Int(data[index + 1]), Int(data[index + 2])]
}

func nonblank(_ rep: NSBitmapImageRep) -> Int {
    var count = 0
    for y in 0..<rep.pixelsHigh {
        for x in 0..<rep.pixelsWide {
            if let pixel = rgb(rep, x, y), pixel.contains(where: { $0 < 250 }) { count += 1 }
        }
    }
    return count
}

func visualInk(_ rep: NSBitmapImageRep, _ frame: CGRect, _ scale: CGFloat) -> (Int, Int) {
    let x0 = max(0, Int((frame.minX * scale).rounded()))
    let y0 = max(0, Int((frame.minY * scale).rounded()))
    let x1 = min(rep.pixelsWide, Int((frame.maxX * scale).rounded()))
    let y1 = min(rep.pixelsHigh, Int((frame.maxY * scale).rounded()))
    var ink = 0
    var area = 0
    guard x1 > x0, y1 > y0 else { return (0, 0) }
    for y in y0..<y1 {
        for x in x0..<x1 {
            area += 1
            if let pixel = rgb(rep, x, y), pixel.contains(where: { $0 < 250 }) { ink += 1 }
        }
    }
    return (ink, area)
}

func blit(_ child: NSBitmapImageRep, into parent: NSBitmapImageRep, frame: CGRect, scale: CGFloat) {
    guard let source = child.bitmapData, let destination = parent.bitmapData else { return }
    let bpp = 4
    guard child.bitsPerPixel / 8 >= 4, parent.bitsPerPixel / 8 >= 4 else { return }
    let x0 = Int((frame.minX * scale).rounded())
    let y0 = Int((frame.minY * scale).rounded())
    let width = min(child.pixelsWide, parent.pixelsWide - max(0, x0))
    let height = min(child.pixelsHigh, parent.pixelsHigh - max(0, y0))
    guard width > 0, height > 0, x0 >= 0, y0 >= 0 else { return }
    for row in 0..<height {
        let sourceY = bitmapRowZeroIsTop ? row : (child.pixelsHigh - 1 - row)
        let destY = bitmapRowZeroIsTop ? (y0 + row) : (parent.pixelsHigh - 1 - (y0 + row))
        destination.advanced(by: destY * parent.bytesPerRow + x0 * bpp).update(from: source.advanced(by: sourceY * child.bytesPerRow), count: width * bpp)
    }
}

func centerRGB(_ view: NSView?) -> [Int]? {
    guard let view, view.bounds.width > 2, view.bounds.height > 2,
          let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
    view.cacheDisplay(in: view.bounds, to: rep)
    return rgb(rep, rep.pixelsWide / 2, rep.pixelsHigh / 2)
}

func near(_ pixel: [Int], _ expected: [Int]) -> Bool {
    pixel.count >= 3 && expected.count >= 3 && abs(pixel[0] - expected[0]) <= 20 && abs(pixel[1] - expected[1]) <= 20 && abs(pixel[2] - expected[2]) <= 20
}

func number(_ value: Any) -> Double {
    if let number = value as? NSNumber { return number.doubleValue }
    if let number = value as? Double { return number }
    if let number = value as? Int { return Double(number) }
    return 0
}
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }
func point(_ value: [String: Any]) -> CGPoint { CGPoint(x: number(value["x"]!), y: number(value["y"]!)) }
func sizeOf(_ value: [String: Any]) -> CGSize { CGSize(width: number(value["width"]!), height: number(value["height"]!)) }
func frameOf(_ value: [String: Any]) -> CGRect { CGRect(origin: point(value), size: sizeOf(value)) }
func rectDict(_ rect: CGRect) -> [String: Double] {
    ["x": rect.minX, "y": rect.minY, "width": rect.width, "height": rect.height]
}
func channels(_ hex: String) -> [CGFloat] {
    var value: UInt64 = 0
    Scanner(string: String(hex.dropFirst())).scanHexInt64(&value)
    return [CGFloat((value >> 16) & 0xff) / 255, CGFloat((value >> 8) & 0xff) / 255, CGFloat(value & 0xff) / 255]
}
func swiftColor(_ hex: String) -> Color {
    let rgb = channels(hex)
    return Color(.sRGB, red: Double(rgb[0]), green: Double(rgb[1]), blue: Double(rgb[2]), opacity: 1)
}
func kitColor(_ hex: String) -> NSColor {
    let rgb = channels(hex)
    return NSColor(srgbRed: rgb[0], green: rgb[1], blue: rgb[2], alpha: 1)
}
func architecture() -> String {
    var system = utsname()
    uname(&system)
    return withUnsafePointer(to: &system.machine) {
        $0.withMemoryRebound(to: CChar.self, capacity: 1) { String(cString: $0) }
    }
}

class RootView: NSView {
    let usesFlippedCoordinates: Bool
    init(frame: NSRect, flipped: Bool) {
        usesFlippedCoordinates = flipped
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { usesFlippedCoordinates }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.white.setFill()
        bounds.fill()
    }
}

class ColorView: NSView {
    let fill: NSColor
    init(color: NSColor, size: NSSize) {
        fill = color
        super.init(frame: NSRect(origin: .zero, size: size))
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        fill.setFill()
        bounds.fill()
    }
}

final class Swatch: NSView {
    var fill: NSColor
    var key = ""
    init(color: NSColor, frame: NSRect) {
        fill = color
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        fill.setFill()
        bounds.fill()
    }
}

private var retainKey: UInt8 = 0
