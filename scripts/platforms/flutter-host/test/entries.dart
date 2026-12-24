// The cases that choose a date or a time: the calendar, the list of years and the dialogs.
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';

import 'cases.dart';

final _day = DateTime(2025, 1, 10);
final _first = DateTime(2025, 1, 5);
final _last = DateTime(2025, 1, 28);
final _today = DateTime(2025, 1, 15);
final _range = DateTimeRange(start: _day, end: DateTime(2025, 1, 16));
const _monthNumbers = {'days': 31, 'firstWeekday': 3, 'index': 9, 'today': 14, 'first-enabled': 4, 'last-enabled': 27};

Spec _picker(String? variant, String source, Size size, Map<String, String> slots, Map<String, num> numbers,
        Widget Function() make, {String kind = 'date-picker', String? name}) =>
    Spec(
      kind: kind,
      name: name,
      variant: variant,
      look: Look.material3,
      source: source,
      states: const [[]],
      window: Size(size.width > 520 ? 640 : 520, 1000),
      describes: true,
      raised: true,
      content: written(slots),
      numbers: numbers,
      build: (_) => SizedBox(width: size.width, height: size.height.isFinite ? size.height : null, child: make()),
    );

/// As wide as a phone, whose edges a dialog stays 16dp away from.
const _portrait = Size(360, double.infinity);

Spec _calendar(String? name, String source, Map<String, num> numbers, DateTime today, DateTime first, DateTime last) => Spec(
      kind: 'calendar',
      name: name,
      look: Look.material3,
      source: source,
      states: const [[]],
      window: const Size(520, 1000),
      describes: true,
      content: written(const {'month': 'January 2025'}),
      numbers: numbers,
      build: (_) => SizedBox(
        width: 328,
        child: CalendarDatePicker(initialDate: _day, firstDate: first, lastDate: last, currentDate: today, onDateChanged: ignore),
      ),
    );

/// `shown` is the first of the `count` years the list shows as it stands open. Croatian writes a
/// point behind a year.
Spec _years(String? name, int first, int last, (int shown, int count) list, Map<String, num> numbers, [Locale? locale]) {
  final picker = YearPicker(firstDate: DateTime(first), lastDate: DateTime(last), selectedDate: DateTime(2025), currentDate: DateTime(2027), onChanged: ignore);
  return Spec(
      kind: 'calendar',
      variant: 'years',
      name: name,
      look: Look.material3,
      source: 'YearPicker',
      states: const [[]],
      window: const Size(520, 1000),
      describes: true,
      content: [for (var year = list.$1; year < list.$1 + list.$2; year++) {'text': locale == null ? '$year' : '$year.', 'slot': 'years'}],
      numbers: numbers,
      build: (_) => SizedBox(
        width: 328,
        height: 320,
        child: locale == null ? picker : Localizations(locale: locale, delegates: GlobalMaterialLocalizations.delegates, child: picker),
      ),
    );
}

final List<Spec> entrySpecs = [
  _calendar(null, 'CalendarDatePicker', _monthNumbers, _today, _first, _last),
  _calendar('open', 'CalendarDatePicker(currentDate: initialDate)', const {'days': 31, 'firstWeekday': 3, 'index': 9, 'today': 9}, _day,
      DateTime(2020), DateTime(2030)),
  _years(null, 2020, 2034, (2019, 18), const {'index': 6, 'today': 8, 'first-enabled': 1, 'last-enabled': 15}),
  _years('scrolled', 1990, 2060, (2017, 21), const {'index': 8, 'today': 10}),
  _years('words-hr', 2020, 2034, (2019, 18), const {'index': 6, 'today': 8, 'first-enabled': 1, 'last-enabled': 15}, const Locale('hr')),
  _picker(null, 'DatePickerDialog', _portrait, const {'headline': 'Fri, Jan 10', 'month': 'January 2025'}, _monthNumbers,
      () => DatePickerDialog(initialDate: _day, firstDate: _first, lastDate: _last, currentDate: _today)),
  _picker('input', 'DatePickerDialog(initialEntryMode: input)', _portrait, const {'headline': 'Fri, Jan 10', 'text': '01/10/2025'}, const {'selecting': 1, 'selection-start': 0, 'selection-end': 10},
      () => DatePickerDialog(initialDate: _day, firstDate: _first, lastDate: _last, currentDate: _today, initialEntryMode: DatePickerEntryMode.input)),
  _picker('range', 'DateRangePickerDialog', const Size(412, 700), const {'headline': 'Jan 10 – Jan 16, 2025', 'month': 'January 2025'},
      const {..._monthNumbers, 'range-end': 15},
      () => DateRangePickerDialog(initialDateRange: _range, firstDate: _first, lastDate: _last, currentDate: _today)),
  _picker('range-input', 'DateRangePickerDialog(initialEntryMode: input)', _portrait,
      const {'headline': 'Jan 10 – Jan 16', 'text': '01/10/2025', 'text-end': '01/16/2025'}, const {'selecting': 1, 'selection-start': 0, 'selection-end': 10},
      () => DateRangePickerDialog(initialDateRange: _range, firstDate: _first, lastDate: _last, currentDate: _today, initialEntryMode: DatePickerEntryMode.input)),
  for (final (kind, mode) in [('time-picker', TimePickerEntryMode.dial), ('time-input', TimePickerEntryMode.input)])
    _picker(null, 'TimePickerDialog(initialEntryMode: ${mode.name})', _portrait, const {'hour': '7', 'minute': '05'}, const {'hour': 7}, kind: kind,
        () => TimePickerDialog(initialTime: const TimeOfDay(hour: 7, minute: 5), initialEntryMode: mode)),
  _picker(null, 'TimePickerDialog(orientation: landscape)', const Size(604, double.infinity), const {'hour': '7', 'minute': '05'}, const {'hour': 7, 'lying': 1},
      kind: 'time-picker', name: 'lying',
      () => const TimePickerDialog(initialTime: TimeOfDay(hour: 7, minute: 5), orientation: Orientation.landscape)),
];
