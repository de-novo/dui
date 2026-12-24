// The cases of the Cupertino wheels to choose a date or a time (`CupertinoDatePicker`,
// `CupertinoTimerPicker`): each column shows the chosen value between those around it, as far
// as the limits and the steps the application gives leave any.
import 'package:flutter/cupertino.dart';

import 'cases.dart';

void _ignore(Object? _) {}

final _day = DateTime(2025, 1, 10, 9, 30);

/// The numbers from one to another, as a wheel writes them.
List<String> _run(int from, int to, {int step = 1, int digits = 1}) =>
    [for (var at = from; at <= to; at += step) '$at'.padLeft(digits, '0')];

const _months = ['September', 'October', 'November', 'December', 'January', 'February', 'March', 'April', 'May'];
const _halves = ['AM', 'PM'];

/// A band of its own on each wheel, round at both ends.
Widget? _band(BuildContext context, {required int selectedIndex, required int columnCount}) => const CupertinoPickerDefaultSelectionOverlay();

/// The wheels with the bands that a builder of the app puts on those named `banded`.
Spec _wheels(String kind, String? name, String source, Widget Function() build, Map<String, List<String>> rows, Map<String, num> numbers, {List<String> banded = const []}) => Spec(
      kind: kind,
      name: name,
      look: Look.cupertino,
      source: source,
      states: const [[]],
      describes: true,
      content: [
        for (final MapEntry(:key, :value) in rows.entries) for (final text in value) {'text': text, 'slot': key},
        for (final wheel in banded) {'kind': 'picker-overlay', 'slot': '$wheel-selection'},
      ],
      numbers: {...numbers, if (banded.isNotEmpty) 'banded': 1},
      build: (_) => SizedBox(width: 320, height: 216, child: build()),
    );

Widget _date(CupertinoDatePickerMode mode, {DateTime? at, DateTime? from, DateTime? to, int firstYear = 1, int? lastYear, int step = 1, bool long = false, DatePickerDateOrder? order, SelectionOverlayBuilder? band}) =>
    CupertinoDatePicker(
      selectionOverlayBuilder: band,
      dateOrder: order,
      mode: mode,
      initialDateTime: at ?? _day,
      use24hFormat: long,
      minimumDate: from,
      maximumDate: to,
      minimumYear: firstYear,
      maximumYear: lastYear,
      minuteInterval: step,
      onDateTimeChanged: _ignore,
    );

/// The texts a column is measured by, a line for each: Flutter takes the widest of them.
String _room(String Function(int) text) => [for (var month = 1; month <= 12; month++) text(month)].join('\n');
final _monthRoom = [_room(const DefaultCupertinoLocalizations().datePickerMonth)];
final _dateRoom = [dateRoom];
final dateRoom = _room((month) => const DefaultCupertinoLocalizations().datePickerMediumDate(DateTime(2018, month, 25)));

final List<Spec> wheelSpecs = [
  _wheels('date-picker', 'date', 'CupertinoDatePicker(mode: date)', () => _date(CupertinoDatePickerMode.date),
      {'month': _months, 'month-widest': _monthRoom, 'day': _run(6, 14), 'year': _run(2021, 2029)},
      const {'month-row': 4, 'day-row': 4, 'year-row': 4}),
  for (final (order, places) in const [
    (DatePickerDateOrder.dmy, {'day-at': 0, 'month-at': 1}),
    (DatePickerDateOrder.ymd, {'year-at': 0, 'month-at': 1, 'day-at': 2}),
    (DatePickerDateOrder.ydm, {'year-at': 0, 'month-at': 2}),
  ])
    _wheels('date-picker', order.name, 'CupertinoDatePicker(mode: date, dateOrder: ${order.name})', () => _date(CupertinoDatePickerMode.date, order: order),
        {'month': _months, 'month-widest': _monthRoom, 'day': _run(6, 14), 'year': _run(2021, 2029)},
        {'month-row': 4, 'day-row': 4, 'year-row': 4, ...places}),
  _wheels('date-picker', 'year-month', 'CupertinoDatePicker(mode: monthYear, dateOrder: ymd)', () => _date(CupertinoDatePickerMode.monthYear, order: DatePickerDateOrder.ymd),
      {'month': _months, 'month-widest': _monthRoom, 'year': _run(2020, 2030)},
      const {'month-row': 4, 'year-row': 5, 'year-at': 0, 'month-at': 1, 'day-at': 2}),
  _wheels('date-picker', 'limits', 'CupertinoDatePicker(mode: date, minimumDate, maximumDate)',
      () => _date(CupertinoDatePickerMode.date, from: DateTime(2025, 1, 8), to: DateTime(2025, 3, 5)),
      {'month': _months, 'month-widest': _monthRoom, 'day': _run(6, 14), 'year': _run(2021, 2029)},
      const {'month-row': 4, 'month-closed': 0, 'month-closed-end': 3, 'month-closed-2': 7, 'month-closed-2-end': 8, 'day-row': 4,
        'day-closed': 0, 'day-closed-end': 1, 'year-row': 4, 'year-closed': 0, 'year-closed-end': 3, 'year-closed-2': 5, 'year-closed-2-end': 8}),
  _wheels('date-picker', 'years', 'CupertinoDatePicker(mode: date, minimumYear, maximumYear)',
      () => _date(CupertinoDatePickerMode.date, firstYear: 2024, lastYear: 2026),
      {'month': _months, 'month-widest': _monthRoom, 'day': _run(6, 14), 'year': _run(2024, 2026)},
      const {'month-row': 4, 'day-row': 4, 'year-row': 1}),
  _wheels('date-picker', 'time', 'CupertinoDatePicker(mode: time, minuteInterval: 5)', () => _date(CupertinoDatePickerMode.time, step: 5),
      {'hour': [..._run(5, 12), '1'], 'minute': _run(10, 50, step: 5), 'period': _halves},
      const {'hour-row': 4, 'minute-row': 4, 'period-row': 0}),
  _wheels('date-picker', 'date-time', 'CupertinoDatePicker(minimumDate, maximumDate)',
      () => _date(CupertinoDatePickerMode.dateAndTime, from: DateTime(2025, 1, 9, 8), to: DateTime(2025, 1, 12, 10)),
      {'date': const ['Thu Jan 9', 'Fri Jan 10', 'Sat Jan 11', 'Sun Jan 12'], 'date-widest': _dateRoom, 'hour': [..._run(5, 12), '1'], 'minute': _run(26, 34), 'period': _halves},
      const {'date-row': 1, 'hour-row': 4, 'minute-row': 4, 'period-row': 0}),
  // The days a month does not have, and those before the first one of a year.
  _wheels('date-picker', 'february', 'CupertinoDatePicker(mode: date)', () => _date(CupertinoDatePickerMode.date, at: DateTime(2025, 2, 1)),
      {'month': [..._months.sublist(1), 'June'], 'month-widest': _monthRoom, 'day': [..._run(28, 31), ..._run(1, 5)], 'year': _run(2021, 2029)},
      const {'month-row': 4, 'day-row': 4, 'day-closed': 1, 'day-closed-end': 3, 'year-row': 4}),
  // Hours and minutes outside the limits of the chosen day.
  _wheels('date-picker', 'hours', 'CupertinoDatePicker(minimumDate, maximumDate)',
      () => _date(CupertinoDatePickerMode.dateAndTime, from: DateTime(2025, 1, 10, 8, 20), to: DateTime(2025, 1, 10, 9, 32)),
      {'date': const ['Fri Jan 10'], 'date-widest': _dateRoom, 'hour': [..._run(5, 12), '1'], 'minute': _run(26, 34), 'period': _halves},
      const {'date-row': 0, 'hour-row': 4, 'hour-closed': 0, 'hour-closed-end': 2, 'hour-closed-2': 5, 'hour-closed-2-end': 8, 'minute-row': 4,
        'minute-closed': 7, 'minute-closed-end': 8, 'period-row': 0, 'period-closed': 1, 'period-closed-end': 1}),
  _wheels('date-picker', 'afternoon', 'CupertinoDatePicker(mode: time, minimumDate, maximumDate)',
      () => _date(CupertinoDatePickerMode.time, from: DateTime(2025, 1, 10, 8, 20), to: DateTime(2025, 1, 10, 14)),
      {'hour': [..._run(5, 12), '1'], 'minute': _run(26, 34), 'period': _halves},
      const {'hour-row': 4, 'hour-closed': 0, 'hour-closed-end': 2, 'minute-row': 4, 'period-row': 0, 'period-closed': 1, 'period-closed-end': 1}),
  _wheels('date-picker', 'long-time', 'CupertinoDatePicker(mode: time, use24hFormat: true)', () => _date(CupertinoDatePickerMode.time, long: true),
      {'hour': _run(5, 13), 'minute': _run(26, 34)},
      const {'hour-row': 4, 'minute-row': 4}),
  _wheels('date-picker', 'long-date-time', 'CupertinoDatePicker(use24hFormat: true)', () => _date(CupertinoDatePickerMode.dateAndTime, long: true),
      {'date': const ['Mon Jan 6', 'Tue Jan 7', 'Wed Jan 8', 'Thu Jan 9', 'Fri Jan 10', 'Sat Jan 11', 'Sun Jan 12', 'Mon Jan 13', 'Tue Jan 14'], 'date-widest': _dateRoom,
        'hour': _run(5, 13), 'minute': _run(26, 34)},
      const {'date-row': 4, 'hour-row': 4, 'minute-row': 4}),
  _wheels('date-picker', 'month-year', 'CupertinoDatePicker(mode: monthYear, minimumDate)',
      () => _date(CupertinoDatePickerMode.monthYear, from: DateTime(2024, 12, 3)),
      {'month': _months, 'month-widest': _monthRoom, 'year': _run(2020, 2030)},
      const {'month-row': 4, 'year-row': 5, 'year-closed': 0, 'year-closed-end': 3}),
  for (final mode in [CupertinoTimerPickerMode.hm, CupertinoTimerPickerMode.ms])
    _wheels('time-picker', mode.name, 'CupertinoTimerPicker(mode: ${mode.name})',
        () => CupertinoTimerPicker(mode: mode, initialTimerDuration: const Duration(minutes: 5, seconds: 20), onTimerDurationChanged: _ignore),
        {
          if (mode == CupertinoTimerPickerMode.hm) ...{'hour': _run(0, 4), 'hour-label': const ['hours'], 'hour-widest': const ['hours']},
          'minute': _run(1, 9), 'minute-label': const ['min.'], 'minute-widest': const ['min.'],
          if (mode == CupertinoTimerPickerMode.ms) ...{'second': _run(16, 24), 'second-label': const ['sec.'], 'second-widest': const ['sec.']},
        },
        {if (mode == CupertinoTimerPickerMode.hm) 'hour-row': 0, 'minute-row': 4, if (mode == CupertinoTimerPickerMode.ms) 'second-row': 4}),
  for (final (name, minutes, seconds) in [(null, 1, 1), ('steps', 5, 10)])
    _wheels('time-picker', name, 'CupertinoTimerPicker(minuteInterval: $minutes, secondInterval: $seconds)',
        () => CupertinoTimerPicker(
              initialTimerDuration: const Duration(hours: 1, minutes: 5, seconds: 20),
              minuteInterval: minutes,
              secondInterval: seconds,
              onTimerDurationChanged: _ignore,
            ),
        {
          'hour': _run(0, 5), 'hour-label': const ['hour'], 'hour-widest': const ['hours'],
          'minute': minutes == 1 ? _run(1, 9) : const ['45', '50', '55', '0', '5', '10', '15', '20', '25'], 'minute-label': const ['min.'], 'minute-widest': const ['min.'],
          'second': seconds == 1 ? _run(16, 24) : const ['40', '50', '0', '10', '20', '30', '40', '50', '0'], 'second-label': const ['sec.'], 'second-widest': const ['sec.'],
        },
        const {'hour-row': 1, 'minute-row': 4, 'second-row': 4}),
  _wheels('date-picker', 'bands', 'CupertinoDatePicker(mode: date, selectionOverlayBuilder)', () => _date(CupertinoDatePickerMode.date, band: _band),
      {'month': _months, 'month-widest': _monthRoom, 'day': _run(6, 14), 'year': _run(2021, 2029)},
      const {'month-row': 4, 'day-row': 4, 'year-row': 4}, banded: const ['month', 'day', 'year']),
  _wheels('date-picker', 'time-bands', 'CupertinoDatePicker(mode: time, selectionOverlayBuilder)', () => _date(CupertinoDatePickerMode.time, band: _band),
      {'hour': [..._run(5, 12), '1'], 'minute': _run(26, 34), 'period': _halves},
      const {'hour-row': 4, 'minute-row': 4, 'period-row': 0}, banded: const ['hour', 'minute', 'period']),
  _wheels('time-picker', 'bands', 'CupertinoTimerPicker(selectionOverlayBuilder)',
      () => CupertinoTimerPicker(initialTimerDuration: const Duration(hours: 1, minutes: 5, seconds: 20), selectionOverlayBuilder: _band, onTimerDurationChanged: _ignore),
      {
        'hour': _run(0, 5), 'hour-label': const ['hour'], 'hour-widest': const ['hours'],
        'minute': _run(1, 9), 'minute-label': const ['min.'], 'minute-widest': const ['min.'],
        'second': _run(16, 24), 'second-label': const ['sec.'], 'second-widest': const ['sec.'],
      },
      const {'hour-row': 1, 'minute-row': 4, 'second-row': 4}, banded: const ['hour', 'minute', 'second']),
];
