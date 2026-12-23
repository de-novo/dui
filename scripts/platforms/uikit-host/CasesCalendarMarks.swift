// UICalendarView where a whole week is chosen, with the days of the months around it, and with
// decorations under its days: dots, pictures and views of the application.
import UIKit

/// A calendar whose delegate decorates the days of `marks`.
private final class DecoratedCalendar: UICalendarView, UICalendarViewDelegate {
  private let marks: [Int: () -> UICalendarView.Decoration]

  init(_ marks: [Int: () -> UICalendarView.Decoration]) {
    self.marks = marks
    super.init(frame: .zero)
    delegate = self
  }
  required init?(coder: NSCoder) { nil }

  func calendarView(_: UICalendarView, decorationFor date: DateComponents) -> UICalendarView.Decoration? {
    date.month == 1 ? marks[date.day ?? 0]?() : nil
  }
}

/// Lets every week be chosen.
private final class AnyWeek: NSObject, UICalendarSelectionWeekOfYearDelegate {
  static let shared = AnyWeek()
  func week(ofYearSelection _: UICalendarSelectionWeekOfYear, didSelectWeekOfYear _: DateComponents?) {}
}

/// A month of 2026 with this week of the year chosen. UIKit turns to the month the week begins in,
/// so the month is set again.
private func weekView(_ week: Int, month: Int) -> UIView {
  let selection = UICalendarSelectionWeekOfYear(delegate: AnyWeek.shared)
  let view = shownMonth(UICalendarView(), month: month, selection)
  selection.selectedWeekOfYear = DateComponents(calendar: hostCalendar, weekOfYear: week, yearForWeekOfYear: 2026)
  view.visibleDateComponents = DateComponents(calendar: hostCalendar, year: 2026, month: month)
  return view
}

private func week(_ example: String, _ month: String, _ numbers: Facts, before: [Int], after: [Int] = [], _ make: @escaping () -> UIView) -> Spec {
  let around = ["before": before.map(String.init), "after": after.map(String.init)].filter { !$0.value.isEmpty }
  return Spec(kind: "calendar", variant: nil, example: example, source: "UICalendarSelectionWeekOfYear(delegate:)",
       slots: ["month": [month]].merging(around) { $1 }, numbers: numbers, make: make)
}

private func decorated(_ example: String, _ slots: [Int: Facts], _ marks: [Int: () -> UICalendarView.Decoration]) -> Spec {
  let named = Dictionary(uniqueKeysWithValues: slots.map { ("decoration-\($0)", [$1] as [Any]) })
  return Spec(kind: "calendar", variant: nil, example: example, source: "UICalendarViewDelegate.calendarView(_:decorationFor:)",
       slots: ["month": ["January 2026"]].merging(named) { $1 }, numbers: ["days": 31, "firstWeekday": 4, "rows": 5, "decorated": 1],
       make: { shownMonth(DecoratedCalendar(marks), month: 1) })
}

/// A month whose rows leave room for decorations it does not have.
private func undecorated(_ example: String, _ title: String, _ numbers: Facts, month: Int) -> Spec {
  Spec(kind: "calendar", variant: nil, example: example, source: "UICalendarView.delegate",
       slots: ["month": [title]], numbers: numbers.merging(["decorated": 1]) { $1 }, make: { shownMonth(DecoratedCalendar([:]), month: month) })
}

private func mark(_ variant: String?, _ slots: [String: [Any]] = [:]) -> Facts { inner("calendar-decoration", variant: variant, slots) }

/// A plain view of this size that says it as the size of its content.
private final class BlockView: UIView {
  let size: CGSize
  init(_ width: CGFloat, _ height: CGFloat) {
    size = CGSize(width: width, height: height)
    super.init(frame: CGRect(origin: .zero, size: size))
    backgroundColor = .label
  }
  required init?(coder: NSCoder) { nil }
  override var intrinsicContentSize: CGSize { size }
}

let calendarMarkSpecs: [Spec] = [
  week("week", "January 2026", ["days": 31, "firstWeekday": 4, "rows": 5, "index": 10, "range-end": 16], before: [28, 29, 30, 31]) { weekView(3, month: 1) },
  // Week 14 begins on March 29 and ends on April 4.
  week("week-start", "April 2026", ["days": 30, "firstWeekday": 3, "rows": 5, "index": -1, "range-end": 3], before: [29, 30, 31], after: [1, 2]) { weekView(14, month: 4) },
  week("week-end", "March 2026", ["days": 31, "firstWeekday": 0, "rows": 5, "index": 28, "range-end": 31], before: [], after: [1, 2, 3, 4]) { weekView(14, month: 3) },
  decorated("dots", [5: mark("small"), 6: mark("medium"), 7: mark("large")], [
    5: { .default(color: nil, size: .small) }, 6: { .default(color: nil, size: .medium) }, 7: { .default(color: nil, size: .large) },
  ]),
  decorated("pictures", [12: mark(nil, ["icon": [box(16, 12)]]), 13: mark(nil, ["icon": [box(12, 34)]]), 14: mark(nil, ["icon": [box(92, 20)]])], [
    12: { .image(blockImage(16, 12)) }, 13: { .image(blockImage(12, 34)) }, 14: { .image(blockImage(92, 20)) },
  ]),
  undecorated("dots-four", "February 2026", ["days": 28, "firstWeekday": 0, "rows": 4], month: 2),
  undecorated("dots-six", "August 2026", ["days": 31, "firstWeekday": 6, "rows": 6], month: 8),
  decorated("views", [19: mark(nil, ["content": [box(20, 8)]]), 20: mark(nil, ["content": [box(60, 40)]])], [
    19: { .customView { BlockView(20, 8) } }, 20: { .customView { BlockView(60, 40) } },
  ]),
]
