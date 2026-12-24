// The dialogs after a hand was at them: the years of a calendar on show, texts that are no date or
// no time once OK is pressed, and the fields of a time that start empty.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart';

final _day = DateTime(2025, 1, 10);
final _first = DateTime(2020);
final _last = DateTime(2034, 12, 31);
final _today = DateTime(2027, 1, 15);
const _dialog = 360.0;

/// The years that a list from 2020 to 2034 shows as it stands open on 2025.
final _years = [for (var year = 2019; year < 2037; year++) {'text': '$year', 'slot': 'years'}];
const _yearNumbers = {'index': 6, 'today': 8, 'first-enabled': 1, 'last-enabled': 15};

Spec _entered(String kind, String name, String source, Map<String, String> slots, Map<String, num> numbers, Widget Function() make,
        {String? variant, Future<void> Function(WidgetTester)? act, List<Piece> years = const [], double width = _dialog, bool raised = true}) =>
    Spec(
      kind: kind,
      variant: variant,
      name: name,
      look: Look.material3,
      source: source,
      states: const [[]],
      window: const Size(520, 1000),
      describes: true,
      raised: raised,
      content: [...written(slots), ...years],
      numbers: numbers,
      act: act,
      build: (_) => SizedBox(width: width, child: make()),
    );

/// Types the texts into the fields in their order, and presses OK, which checks them.
Future<void> Function(WidgetTester) _typed(List<String> texts) => (tester) async {
      for (final (at, text) in texts.indexed) {
        await tester.enterText(find.byType(TextField).at(at), text);
      }
      await tester.tap(find.text('OK'));
      await tester.pump(const Duration(seconds: 1));
    };

DatePickerDialog _date({String? format, String? invalid}) => DatePickerDialog(
    initialDate: _day, firstDate: _first, lastDate: _last, currentDate: _today, initialEntryMode: DatePickerEntryMode.input, errorFormatText: format, errorInvalidText: invalid);

DateRangePickerDialog _dates() => DateRangePickerDialog(
    initialDateRange: DateTimeRange(start: _day, end: DateTime(2025, 1, 16)), firstDate: _first, lastDate: _last, currentDate: _today, initialEntryMode: DatePickerEntryMode.input);

TimePickerDialog _time({bool empty = false, String? invalid}) =>
    TimePickerDialog(initialTime: const TimeOfDay(hour: 7, minute: 5), initialEntryMode: TimePickerEntryMode.input, emptyInitialInput: empty, errorInvalidText: invalid);

const _headline = {'headline': 'Fri, Jan 10'};

final List<Spec> enteredSpecs = [
  _entered('calendar', 'whole', 'CalendarDatePicker(initialCalendarMode: year)', const {'month': 'January 2025'}, _yearNumbers,
      () => CalendarDatePicker(initialDate: _day, firstDate: _first, lastDate: _last, currentDate: _today, onDateChanged: ignore, initialCalendarMode: DatePickerMode.year),
      variant: 'picking-year', years: _years, width: 328, raised: false),
  _entered('date-picker', 'whole', 'DatePickerDialog(initialCalendarMode: year)', const {..._headline, 'month': 'January 2025'}, _yearNumbers,
      () => DatePickerDialog(initialDate: _day, firstDate: _first, lastDate: _last, currentDate: _today, initialCalendarMode: DatePickerMode.year), variant: 'picking-year', years: _years),
  for (final (name, text, says) in const [('no-date', '1/', 'Invalid format.'), ('outside', '01/10/2019', 'Out of range.')])
    _entered('date-picker', name, 'DatePickerDialog(initialEntryMode: input)', {..._headline, 'text': text, 'supporting-text': says}, const {'error': 1}, _date,
        variant: 'input', act: _typed([text])),
  _entered('date-picker', 'own-words', 'DatePickerDialog(errorFormatText)', const {..._headline, 'text': '1/', 'supporting-text': 'Text'}, const {'error': 1}, () => _date(format: 'Text'),
      variant: 'input', act: _typed(const ['1/'])),
  for (final (name, texts, headline, says, numbers) in const [
    ('no-date', ['1/', '01/16/2025'], 'Date Range', {'supporting-text': 'Invalid format.'}, {'error': 1, 'headline-unset': 1}),
    ('no-dates', ['1/', '01/10/2019'], 'Date Range', {'supporting-text': 'Invalid format.', 'supporting-text-end': 'Out of range.'}, {'error': 1, 'error-end': 1, 'headline-unset': 1}),
    ('backwards', ['01/16/2025', '01/10/2025'], 'Jan 16 – Jan 10, 2025', {'supporting-text': 'Invalid range.'}, {'error': 1}),
  ])
    _entered('date-picker', name, 'DateRangePickerDialog(initialEntryMode: input)', {'headline': headline, 'text': texts[0], 'text-end': texts[1], ...says}, numbers, _dates,
        variant: 'range-input', act: _typed(texts)),
  for (final (name, texts, numbers) in const [
    ('no-hour', ['13', '05'], {'hour-error': 1}),
    ('no-minute', ['7', '75'], {'minute-error': 1}),
    ('no-time', ['13', '75'], {'hour-error': 1, 'minute-error': 1}),
  ])
    _entered('time-input', name, 'TimePickerDialog(initialEntryMode: input)', {'hour': texts[0], 'minute': texts[1], 'supporting-text': 'Enter a valid time'}, numbers, _time,
        act: _typed(texts)),
  _entered('time-input', 'own-words', 'TimePickerDialog(errorInvalidText)', const {'hour': '13', 'minute': '05', 'supporting-text': 'Text'}, const {'hour-error': 1}, () => _time(invalid: 'Text'),
      act: _typed(const ['13', '05'])),
  _entered('time-input', 'empty', 'TimePickerDialog(emptyInitialInput: true)', const {'title': 'Enter time'}, const {}, () => _time(empty: true)),
];
