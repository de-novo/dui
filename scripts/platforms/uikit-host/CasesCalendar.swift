// UICalendarView: a month with one chosen day, several, none, and days that cannot be chosen.
// The width is a whole number of points for each of the seven columns.
import UIKit

private let calendar: Calendar = {
  var calendar = Calendar(identifier: .gregorian)
  calendar.locale = Locale(identifier: "en_US")
  calendar.timeZone = TimeZone(identifier: "UTC")!
  return calendar
}()

/// A day of the month on show, January 2026, which begins on a Thursday.
private func january(_ day: Int) -> DateComponents {
  DateComponents(calendar: calendar, year: 2026, month: 1, day: day)
}

private func calendarView(_ selection: UICalendarSelection?, from first: Int? = nil, to last: Int? = nil, month: Int = 1) -> UIView {
  let view = UICalendarView()
  view.calendar = calendar
  view.locale = calendar.locale!
  view.timeZone = calendar.timeZone
  if let first, let last {
    view.availableDateRange = DateInterval(
      start: calendar.date(from: january(first))!, end: calendar.date(from: january(last))!)
  }
  view.visibleDateComponents = DateComponents(calendar: calendar, year: 2026, month: month)
  view.selectionBehavior = selection
  view.frame.size.width = 350
  view.frame.size.height = view.systemLayoutSizeFitting(
    CGSize(width: 350, height: 0), withHorizontalFittingPriority: .required,
    verticalFittingPriority: .fittingSizeLevel).height
  return view
}

private func calendarSpec(_ example: String?, _ numbers: Facts, _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "calendar", variant: nil, example: example, source: "UICalendarView()",
       slots: ["month": ["January 2026"]],
       numbers: ["days": 31, "firstWeekday": 4, "rows": 5].merging(numbers) { $1 }, make: make)
}

let calendarSpecs: [Spec] = [
  calendarSpec(nil, ["index": 14]) {
    let selection = UICalendarSelectionSingleDate(delegate: nil)
    selection.selectedDate = january(15)
    return calendarView(selection)
  },
  calendarSpec("several", ["index": 14, "index-2": 15]) {
    let selection = UICalendarSelectionMultiDate(delegate: nil)
    selection.selectedDates = [january(15), january(16)]
    return calendarView(selection)
  },
  // February 2026 fills four rows, August 2026 six.
  Spec(kind: "calendar", variant: nil, example: "four-rows", source: "UICalendarView()",
       slots: ["month": ["February 2026"]], numbers: ["days": 28, "firstWeekday": 0, "rows": 4],
       make: { calendarView(nil, month: 2) }),
  Spec(kind: "calendar", variant: nil, example: "six-rows", source: "UICalendarView()",
       slots: ["month": ["August 2026"]], numbers: ["days": 31, "firstWeekday": 6, "rows": 6],
       make: { calendarView(nil, month: 8) }),
  calendarSpec("limited", ["first-enabled": 4, "last-enabled": 24]) { calendarView(nil, from: 5, to: 25) },
]
