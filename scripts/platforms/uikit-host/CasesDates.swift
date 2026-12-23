// UIDatePicker as a month and as wheels, and UIPickerView with one wheel. The compact style is not here: Mac Catalyst draws
// it as the text field of a Mac, in the iPad and in the phone idiom alike.
import SwiftUI
import UIKit

private let days: Facts = ["days": 31, "firstWeekday": 4, "rows": 5, "index": 1]

private func picker(
  _ style: UIDatePickerStyle, _ mode: UIDatePicker.Mode, _ change: (UIDatePicker) -> Void = { _ in }
) -> UIDatePicker {
  let picker = UIDatePicker()
  picker.preferredDatePickerStyle = style
  picker.datePickerMode = mode
  picker.locale = Locale(identifier: "en_US")
  picker.timeZone = TimeZone(identifier: "UTC")
  picker.date = fixedDate
  change(picker)
  picker.sizeToFit()
  return picker
}

private func day(_ month: Int, _ day: Int) -> Date {
  var calendar = Calendar(identifier: .gregorian)
  calendar.timeZone = TimeZone(identifier: "UTC")!
  return calendar.date(from: DateComponents(year: 2026, month: month, day: day, hour: 9, minute: 41))!
}

private func month(_ example: String?, _ slots: [String: [Any]], _ numbers: Facts, _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "date-picker", variant: "inline", example: example, source: "UIDatePicker.Style.inline",
       slots: slots, numbers: numbers, make: make)
}

private func wheels(
  _ example: String?, _ mode: UIDatePicker.Mode, _ slots: [String: [Any]], _ change: @escaping (UIDatePicker) -> Void = { _ in }
) -> Spec {
  Spec(kind: "date-picker", variant: "wheels", example: example, source: "UIDatePicker.Style.wheels",
       slots: slots, make: { picker(.wheels, mode, change) })
}

/// The rows of one wheel, four on each side of the chosen one.
private func rows(_ name: String, _ texts: String) -> [String: [Any]] {
  ["\(name)-wheel": texts.split(separator: ",").map(String.init)]
}
private func columns(_ all: [String: [Any]]...) -> [String: [Any]] {
  all.reduce(into: [:]) { $0.merge($1) { first, _ in first } }
}

private let monthNames = "September,October,November,December,January,February,March,April,May"
private let months = rows("month", monthNames)
private let years = rows("year", "2022,2023,2024,2025,2026,2027,2028,2029,2030")
private let dayOfMonth = rows("day", "29,30,31,1,2,3,4,5,6")
private let minutes = rows("minute", "37,38,39,40,41,42,43,44,45")
private let clock = columns(rows("hour", "5,6,7,8,9,10,11,12,1"), minutes, rows("period", "AM,PM"))

let dateSpecs: [Spec] = [
  month(nil, ["month": ["January 2026"]], days) { picker(.inline, .date) },
  // February 2026 fills four rows, August 2026 six.
  month("four-rows", ["month": ["February 2026"]], ["days": 28, "firstWeekday": 0, "rows": 4, "index": 1]) {
    picker(.inline, .date) { $0.date = day(2, 2) }
  },
  month("six-rows", ["month": ["August 2026"]], ["days": 31, "firstWeekday": 6, "rows": 6, "index": 1]) {
    picker(.inline, .date) { $0.date = day(8, 2) }
  },
  month("limited", ["month": ["January 2026"]], days.merging(["first-enabled": 1, "last-enabled": 6]) { $1 }) {
    picker(.inline, .date) { $0.minimumDate = day(1, 2); $0.maximumDate = day(1, 7) }
  },
  month("date-time", ["month": ["January 2026"], "time": ["9:41\u{202F}AM"]], days) { picker(.inline, .dateAndTime) },
  month("time", ["time": ["9:41\u{202F}AM"]], [:]) { picker(.inline, .time) },
  wheels(nil, .date, columns(months, dayOfMonth, years)),
  wheels("year-month", .yearAndMonth, columns(months, years)),
  wheels("time", .time, clock),
  wheels("date-time", .dateAndTime, columns(
    rows("weekday", "Mon,Tue,Wed,Thu,Fri,Sat,Sun,Mon,Tue"),
    rows("date", "Dec 29,Dec 30,Dec 31,Jan 1,Jan 2,Jan 3,Jan 4,Jan 5,Jan 6"), clock)),
  wheels("timer", .countDownTimer, columns(
    rows("hour", "5,6,7,8,9,10,11,12,13"), minutes, ["hour-unit": ["hours"], "minute-unit": ["min"]])),
  Spec(kind: "picker-wheel", variant: nil, source: "UIPickerView()",
       slots: ["content": monthNames.split(separator: ",").map(String.init)], numbers: ["index": 4],
       make: {
         let view = OneWheel(frame: CGRect(x: 0, y: 0, width: 320, height: 216))
         view.selectRow(4, inComponent: 0, animated: false)
         return view
       }),
]

/// A picker with one wheel of texts, as its delegate names them.
private final class OneWheel: UIPickerView, UIPickerViewDataSource, UIPickerViewDelegate {
  private let texts = monthNames.split(separator: ",").map(String.init)
  override init(frame: CGRect) {
    super.init(frame: frame)
    dataSource = self
    delegate = self
  }
  required init?(coder: NSCoder) { nil }
  func numberOfComponents(in pickerView: UIPickerView) -> Int { 1 }
  func pickerView(_ pickerView: UIPickerView, numberOfRowsInComponent component: Int) -> Int { texts.count }
  func pickerView(_ pickerView: UIPickerView, titleForRow row: Int, forComponent component: Int) -> String? { texts[row] }
}

/// SwiftUI puts the label before the wheels, and leaves it out over a month.
let labelledDateSpecs: [Spec] = [
  Spec(kind: "date-picker", variant: "wheels", example: "label", source: "SwiftUI.DatePickerStyle.wheel",
       slots: columns(months, dayOfMonth, years, ["label": ["Label"]]), make: { labelled(.wheel, 216) }),
  Spec(kind: "date-picker", variant: "inline", example: "label", source: "SwiftUI.DatePickerStyle.graphical",
       slots: ["month": ["January 2026"], "label": ["Label"]], numbers: days, make: { labelled(.graphical, 374) }),
]

private func labelled(_ style: some DatePickerStyle, _ height: CGFloat) -> UIView {
  hosted(DatePicker("Label", selection: .constant(fixedDate), displayedComponents: .date).datePickerStyle(style)
    .environment(\.locale, Locale(identifier: "en_US")).environment(\.timeZone, TimeZone(identifier: "UTC")!),
         size: CGSize(width: 390, height: height))
}

/// The rows of each wheel as UIKit answers for them, one list for each table that rolls: the
/// text, its place in the row, and where the corners of the row lie once it is projected.
func wheelFacts(_ view: UIView) -> [[Facts]] {
  var tables: [UITableView] = []
  func walk(_ one: UIView) {
    if let table = one as? UITableView { tables.append(table) } else { one.subviews.forEach(walk) }
  }
  walk(view)
  return tables.map { table in
    table.visibleCells
      .sorted { $0.convert($0.bounds, to: view).midY < $1.convert($1.bounds, to: view).midY }
      .flatMap { cell in labelViews(in: cell).map { rowFacts($0.label, $0.frame, in: cell, of: view) } }
  }
}

private func rowFacts(_ label: UILabel, _ frame: CGRect, in cell: UIView, of view: UIView) -> Facts {
  let box = cell.bounds
  let corners = [CGPoint(x: box.minX, y: box.minY), CGPoint(x: box.maxX, y: box.minY), CGPoint(x: box.maxX, y: box.maxY), CGPoint(x: box.minX, y: box.maxY)]
  return [
    "text": label.text ?? "", "font": describe(label.font), "frame": rect(frame), "row": size(box.size),
    "alignment": label.textAlignment.rawValue,
    "corners": corners.map { cell.convert($0, to: view) }.map { [number($0.x), number($0.y)] },
  ]
}

/// The band behind the chosen row, and the ink of the first wheel's rows and of the chosen one.
func datePickerProbes(_ view: UIView) -> [String: Probe] {
  let middle = view.bounds.midY
  guard firstView(UITableView.self, in: view) != nil else { return monthProbes(view) }
  var probes: [String: Probe] = ["band": .extent(CGPoint(x: 24, y: middle))]
  let labels = labelViews(in: view).filter { sequence(first: $0.label as UIView, next: \.superview).contains { $0 is UITableViewCell } }
  guard let first = labels.first?.frame.minX else { return probes }
  // SwiftUI draws the label before the wheels without a view of its own.
  if view.bounds.width > 320 { probes["words.label"] = .text(CGRect(x: 0, y: middle - 14, width: 60, height: 28), "Label") }
  for step in -4...4 {
    let near = labels.filter { abs($0.frame.minX - first) < 60 && $0.label.font.pointSize == (step == 0 ? 23.5 : 21) }
      .sorted { abs($0.frame.midY - middle) < abs($1.frame.midY - middle) }
    let side = near.filter { step == 0 ? abs($0.frame.midY - middle) < 4 : ($0.frame.midY - middle) * CGFloat(step) > 4 }
    let at = max(abs(step) - 1, 0)
    guard side.count > at else { continue }
    // The rows fade towards both ends of the wheel: the middle line of each stands for it.
    let line = side[at].frame.insetBy(dx: 0, dy: max(side[at].frame.height / 2 - 1, 0))
    let ground = step == 0 ? CGPoint(x: 24, y: middle) : CGPoint(x: 2, y: line.midY)
    probes["row.\(step)"] = .faintMark(line, background: ground)
  }
  return probes
}

/// The parts of a month, and the capsule of the time under it.
private func monthProbes(_ view: UIView) -> [String: Probe] {
  var probes = calendarProbes(view)
  // The months before and after are laid out beside this one, out of sight.
  if let day = labelViews(in: view).first(where: { $0.label.text == "2" && view.bounds.contains($0.frame) })?.frame {
    let cell = CGRect(x: day.midX - 23, y: day.midY - 22.5, width: 46, height: 45)
    probes["selected"] = .fill(cell, background: cell.origin)
  }
  if let time = labelFrame("9:41\u{202F}AM", in: view) {
    let room = time.insetBy(dx: -14, dy: -9)
    probes["time"] = .fill(room, background: CGPoint(x: 2, y: 2))
  }
  return probes.filter { labelFrame("SUN", in: view) != nil || $0.key == "time" }
}
