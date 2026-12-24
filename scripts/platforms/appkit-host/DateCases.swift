// Date pickers: the field for a date or a time, and the month with its days, which the clock
// joins when the time shows too.
import AppKit
import SwiftUI

/// The fixed date every date picker shows, 2 January 2026 09:41 UTC.
let fixedDate = Date(timeIntervalSince1970: 1_767_346_860)
private let day: TimeInterval = 86_400

func datePicker(
  _ style: NSDatePicker.Style, _ elements: NSDatePicker.ElementFlags = [.yearMonthDay], locale: String = "en_US_POSIX"
) -> NSDatePicker {
  let picker = NSDatePicker()
  picker.datePickerStyle = style
  picker.locale = Locale(identifier: locale)
  picker.timeZone = TimeZone(identifier: "UTC")
  picker.calendar = Calendar(identifier: .gregorian)
  picker.dateValue = fixedDate
  picker.datePickerElements = elements
  return picker
}

/// What a date field writes, one after another: a number or a word with the part of the date it is,
/// or a mark between two of them.
private typealias Piece = (part: String, text: String)

/// The texts AppKit makes room for: it sets each part at the end of a room for the widest of them.
private let widest: [String: [String]] = [
  "month": (1...12).map(String.init), "day": (1...31).map(String.init), "year": (0...9).map { String(repeating: "\($0)", count: 4) },
  "hour": (1...12).map(String.init), "hour-24": (0...23).map { String(format: "%02d", $0) }, "minute": (0...59).map { String(format: "%02d", $0) },
  "second": (0...59).map { String(format: "%02d", $0) }, "period": ["AM", "PM"],
]

private func room(_ piece: Piece, _ font: NSFont) -> CGFloat {
  let width = { (text: String) in (text as NSString).size(withAttributes: [.font: font]).width }
  return ((widest[piece.part] ?? []) + [piece.text]).map(width).max() ?? 0
}

private let american: [Piece] = [("month", "1"), ("mark", "/"), ("day", "2"), ("mark", "/"), ("year", "2026")]
/// English has a narrow space before the half of the day.
private let narrow: Piece = ("mark", "\u{202F}")
private let morning: [Piece] = [("hour", "9"), ("time-mark", ":"), ("minute", "41"), narrow, ("period", "AM")]

private func given(_ pieces: [Piece]) -> [Any] {
  pieces.map { ["kind": "date-field", "variant": $0.part, "slots": ["content": [$0.text]]] as Facts }
}

/// The pieces as texts; a space alone is none.
private func said(_ pieces: [Piece]) -> [String] { pieces.map { $0.text.trimmingCharacters(in: .whitespaces) } }

private func field(
  _ part: String?, _ pieces: [Piece], variant: String? = nil, sizes: [NSControl.ControlSize] = [.regular],
  states: [[String]] = [[]], counts: Facts = [:], make: @escaping () -> NSDatePicker
) -> Spec {
  Spec(kind: "date-picker", variant: variant, source: "NSDatePicker.Style." + (variant == nil ? "textFieldAndStepper" : "textField"),
       sizes: sizes, states: states, part: part, given: ["text": given(pieces)], counts: counts, words: { fieldWords($0, pieces) }, reads: said(pieces), make: make)
}

/// January 2026, with the days of the months around it that fill six weeks.
private func month(
  _ part: String?, title: String = "Jan 2026", weekdays: [String] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
  before: ClosedRange<Int> = 28...31, after: ClosedRange<Int> = 1...7, counts: Facts = [:], states: [[String]] = [[]],
  make: @escaping () -> NSDatePicker
) -> Spec {
  let all: Facts = ["days": 31, "firstWeekday": before.count, "index": 1]
  return Spec(kind: "calendar", variant: nil, source: "NSDatePicker.Style.clockAndCalendar", states: states, part: part,
       given: ["month": [title], "weekdays": weekdays, "before": before.map(String.init), "after": after.map(String.init)],
       counts: all.merging(counts) { $1 }, words: monthWords, reads: [title, ""] + (Array(before) + Array(1...31) + Array(after)).map(String.init), make: make)
}

private func calendar(_ change: (NSDatePicker) -> Void = { _ in }) -> NSDatePicker {
  let picker = datePicker(.clockAndCalendar)
  change(picker)
  return picker
}

/// The rooms of the date in the field, on one line.
private func fieldWords(_ view: NSView, _ pieces: [Piece]) -> [NSRect] {
  guard let picker = view as? NSDatePicker, let font = picker.font else { return [] }
  let hasStepper = picker.datePickerStyle == .textFieldAndStepper
  let height = view.frame.height
  let line = font.ascender - font.descender
  let below: CGFloat = hasStepper ? 3 : (height - line) / 2 - 2
  var x: CGFloat = 2.5
  return pieces.map { piece in
    defer { x += room(piece, font) }
    return NSRect(x: x, y: height - line - below, width: room(piece, font), height: line)
  }
}

private func labelledWords(_ view: NSView, _ pieces: [Piece]) -> [NSRect] {
  func picker(in view: NSView) -> NSDatePicker? {
    view as? NSDatePicker ?? view.subviews.lazy.compactMap(picker).first
  }
  guard let picker = picker(in: view) else { return [] }
  let origin = place(picker, in: view).origin
  return [NSRect(x: 0, y: 2, width: origin.x - 8, height: view.frame.height - 4)]
    + fieldWords(picker, pieces).map { $0.offsetBy(dx: origin.x, dy: origin.y) }
}

/// The name of the month, those of the weekdays, and the numbers in the six rows of days.
private func monthWords(_ view: NSView) -> [NSRect] {
  let days = (0..<42).map { day in
    NSRect(x: 4 + 18.5 * CGFloat(day % 7 + 1) - 15, y: 42 + 18 * CGFloat(day / 7), width: 14, height: 10)
  }
  return [NSRect(x: 2, y: 3, width: 90, height: 15), NSRect(x: 4, y: 24, width: 130, height: 12)] + days
}

private enum DatePickerStyleName { case automatic, field }

/// The picker of SwiftUI, which sets its label before the field and the numbers in digits of one
/// width.
private func swiftUI(_ part: String, _ style: DatePickerStyleName, _ pieces: [Piece] = american, _ shown: DatePickerComponents = [.date]) -> Spec {
  let picker = SwiftUI.DatePicker("Due", selection: .constant(fixedDate), displayedComponents: shown)
    .environment(\.locale, Locale(identifier: "en_US")).environment(\.timeZone, TimeZone(identifier: "UTC")!).fixedSize()
  return Spec(
    kind: "date-picker", variant: style == .field ? "field" : nil, source: "SwiftUI.DatePicker", part: part,
    given: ["label": ["Due"], "text": given(pieces)], counts: ["equal-digits": 1], words: { labelledWords($0, pieces) }, reads: ["Due"] + said(pieces),
    make: { style == .field ? NSHostingView(rootView: AnyView(picker.datePickerStyle(.field))) : NSHostingView(rootView: AnyView(picker)) })
}

private let german: [Piece] = [("day", "2"), ("mark", "."), ("month", "1"), ("mark", "."), ("year", "2026")]
private let bothParts: NSDatePicker.ElementFlags = [.yearMonthDay, .hourMinute]

private func evening(_ picker: NSDatePicker) -> NSDatePicker {
  picker.dateValue = fixedDate.addingTimeInterval(day / 2)
  return picker
}

let dateSpecs: [Spec] = [
  field(nil, american, sizes: allSizes, states: [[], ["disabled"]]) { datePicker(.textFieldAndStepper) },
  field("time", morning) { datePicker(.textFieldAndStepper, [.hourMinute]) },
  field("evening", [("hour", "9"), ("time-mark", ":"), ("minute", "41"), narrow, ("period", "PM")]) { evening(datePicker(.textFieldAndStepper, [.hourMinute])) },
  field("seconds", morning.dropLast(2) + [("time-mark", ":"), ("second", "00"), narrow, ("period", "AM")], sizes: allSizes) { datePicker(.textFieldAndStepper, [.hourMinuteSecond]) },
  field("both", american + [("mark", ", ")] + morning) { datePicker(.textFieldAndStepper, bothParts) },
  field("month", [("month", "1"), ("mark", "/"), ("year", "2026")]) { datePicker(.textFieldAndStepper, [.yearMonth]) },
  field("german", german) { datePicker(.textFieldAndStepper, locale: "de_DE") },
  field("german-both", german + [("mark", ", "), ("hour-24", "09"), ("time-mark", ":"), ("minute", "41")], sizes: allSizes) {
    datePicker(.textFieldAndStepper, bothParts, locale: "de_DE")
  },
  field("korean", [("year", "2026"), ("mark", ". "), ("month", "1"), ("mark", ". "), ("day", "2"), ("mark", ". "), ("period", "오전"), ("mark", " "), ("hour", "9"), ("time-mark", ":"), ("minute", "41")]) {
    datePicker(.textFieldAndStepper, bothParts, locale: "ko_KR")
  },
  field(nil, american, variant: "field", sizes: allSizes, states: [[], ["disabled"]]) { datePicker(.textField) },
  field("borderless", american, sizes: allSizes, counts: ["borderless": 1]) { let one = datePicker(.textFieldAndStepper); one.isBezeled = false; return one },
  field("bordered", american, sizes: allSizes, counts: ["bordered": 1]) { let one = datePicker(.textFieldAndStepper); one.isBezeled = false; one.isBordered = true; return one },
  field("borderless", american, variant: "field", sizes: allSizes, counts: ["borderless": 1]) { let one = datePicker(.textField); one.isBezeled = false; return one },
  field("bordered", american, variant: "field", sizes: allSizes, counts: ["bordered": 1]) { let one = datePicker(.textField); one.isBezeled = false; one.isBordered = true; return one },
  swiftUI("swiftui", DatePickerStyleName.automatic),
  swiftUI("swiftui-both", DatePickerStyleName.automatic, american + [("mark", ", ")] + morning, [.date, .hourAndMinute]),
  swiftUI("swiftui-field", DatePickerStyleName.field),
  month(nil, states: [[], ["disabled"]]) { calendar() },
  month("range", counts: ["range-end": 4]) { calendar { $0.datePickerMode = .range; $0.timeInterval = 3 * day } },
  month("limits", counts: ["first-enabled": 1, "last-enabled": 19]) {
    calendar { $0.minDate = fixedDate; $0.maxDate = fixedDate.addingTimeInterval(18 * day) }
  },
  month("monday", weekdays: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"], before: 29...31, after: 1...8) {
    calendar { $0.calendar?.firstWeekday = 2 }
  },
  month("german", title: "Jan. 2026", weekdays: ["M", "D", "M", "D", "F", "S", "S"], before: 29...31, after: 1...8) {
    calendar { $0.locale = Locale(identifier: "de_DE") }
  },
]

/// The field of a date picker: its outline and the room inside it, the digits of the year for
/// the place of the text, and beside them the stepper with its two arrows.
func dateField(_ view: NSView) -> [String: Probe] {
  guard let picker = view as? NSDatePicker else { return [:] }
  let size = view.frame.size
  let hasStepper = picker.datePickerStyle == .textFieldAndStepper
  // The outline of the field begins under the alignment inset, except at the two large sizes.
  let isTall = [.large, .extraLarge].contains(picker.controlSize)
  let top = hasStepper && !isTall ? view.alignmentRectInsets.top : 0
  let digits = NSRect(x: size.width * 0.58, y: top + 2, width: size.width * 0.08, height: size.height - top - 2)
  var probes: [String: Probe] = [
    "outline": .edge(.top, along: 5),
    "inside": .extent(4, top + 2.5),
    "edgeStart": .edgeStart(y: top - 0.25, x: -0.5, at: (20, top - 0.25)),
    "digits": .mark(digits, background: (digits.minX, top + 2)),
  ]
  guard hasStepper else { return probes }
  let width = NSStepper.width(of: picker.controlSize)
  let (center, half) = (size.width - width / 2, width * 0.3)
  let middle = isTall ? size.height / 2 : (top + size.height) / 2
  let area = NSRect(x: size.width - width - 3, y: -1, width: width + 4, height: size.height + 2)
  let arrow = { (from: CGFloat, to: CGFloat, on: CGFloat) -> Probe in
    .mark(NSRect(x: center - half, y: from, width: 2 * half, height: to - from), background: (center, on))
  }
  probes["stepper"] = .fill(area, background: (area.minX, area.minY))
  probes["middle"] = .extent(center, middle - 0.25)
  probes["upArrow"] = arrow(top + 2, middle - 1, middle - 1.25)
  probes["downArrow"] = arrow(middle + 1, size.height - 2, middle + 1.25)
  return probes
}

/// The month of a date picker: its frame, the arrows and the dot of its head, the line under
/// the weekdays, the chosen day, and a text of each color. The places are those of January 2026.
func monthGrid(_ view: NSView) -> [String: Probe] {
  let size = view.frame.size
  let mark = { (x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat) -> Probe in
    .mark(NSRect(x: x, y: y, width: width, height: height), background: nil)
  }
  return [
    "fill": .color(3, size.height / 2),
    "leftEdge": .edge(.left, along: size.height / 2), "bottomEdge": .edge(.bottom, along: size.width / 2),
    "previous": mark(94, 4, 13, 13), "today": mark(109, 4, 13, 13), "next": mark(124, 4, 12, 13),
    "year": mark(28, 3, 38, 15), "weekday": mark(5, 23, 16, 12),
    "line": .extent(size.width / 2, 37.5),
    "chosen": .fill(NSRect(x: 95, y: 38.5, width: 22, height: 17), background: (95.5, 38.5)),
    "other": mark(5, 40, 17, 14), "outside": mark(87, 40, 8, 14), "day": mark(119, 58, 14, 14),
  ]
}

extension NSStepper {
  /// The width AppKit gives a stepper of a size, which the one beside a date takes up too.
  static func width(of size: NSControl.ControlSize) -> CGFloat {
    let stepper = NSStepper()
    stepper.controlSize = size
    return stepper.intrinsicContentSize.width
  }
}
