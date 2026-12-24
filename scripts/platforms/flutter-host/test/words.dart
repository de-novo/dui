// The cases of the words and forms that the language of the app gives to a control: the dialogs
// for dates and times, the wheels of Cupertino, the steps and the box about the app. The words
// themselves are those of flutter_localizations.
import 'package:flutter/cupertino.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';

import 'cases.dart';
import 'wheels.dart' show dateRoom;

final _day = DateTime(2025, 1, 10, 9, 30);
final _first = DateTime(2025, 1, 6);
final _last = DateTime(2025, 1, 25);
const _month = {'days': 31, 'firstWeekday': 3, 'index': 9, 'first-enabled': 5, 'last-enabled': 24};

/// English, with the half of the day before the time as Korean and Chinese have it. The font of
/// the pictures has no letters of those languages.
class _EarlyHalf extends DefaultMaterialLocalizations {
  const _EarlyHalf();
  @override
  TimeOfDayFormat timeOfDayFormat({bool alwaysUse24HourFormat = false}) => TimeOfDayFormat.a_space_h_colon_mm;
  @override
  String formatHour(TimeOfDay timeOfDay, {bool alwaysUse24HourFormat = false}) => '${timeOfDay.hourOfPeriod}';
}

/// English with every digit exchanged for the one that makes nine with it, as a language with
/// digits of its own writes them. The font of the pictures has only Latin ones.
String _exchanged(String text) => text.replaceAllMapped(RegExp(r'\d'), (digit) => '${9 - int.parse(digit[0]!)}');

class _OtherDigits extends DefaultMaterialLocalizations {
  const _OtherDigits();
  @override
  String formatDecimal(int number) => _exchanged(super.formatDecimal(number));
  @override
  String formatHour(TimeOfDay timeOfDay, {bool alwaysUse24HourFormat = false}) =>
      alwaysUse24HourFormat ? _exchanged('${timeOfDay.hour}'.padLeft(2, '0')) : formatDecimal(timeOfDay.hourOfPeriod == 0 ? 12 : timeOfDay.hourOfPeriod);
  @override
  String formatMinute(TimeOfDay timeOfDay) => _exchanged(super.formatMinute(timeOfDay));
}

class _EarlyWheel extends DefaultCupertinoLocalizations {
  const _EarlyWheel();
  @override
  DatePickerDateTimeOrder get datePickerDateTimeOrder => DatePickerDateTimeOrder.date_dayPeriod_time;
}

class _Fixed<T> extends LocalizationsDelegate<T> {
  const _Fixed(this.value);
  final T value;
  @override
  bool isSupported(Locale locale) => true;
  @override
  Future<T> load(Locale locale) => SynchronousFuture(value);
  @override
  bool shouldReload(_Fixed<T> old) => false;
}

Widget _in(Locale locale, Widget child, [List<LocalizationsDelegate<Object?>> own = const []]) => Localizations(
      locale: locale,
      delegates: [...own, if (own.isEmpty) ...GlobalMaterialLocalizations.delegates, DefaultMaterialLocalizations.delegate, DefaultCupertinoLocalizations.delegate, DefaultWidgetsLocalizations.delegate],
      child: child,
    );

Spec _said(String kind, String language, String source, double width, Map<String, Object> texts, Map<String, num> numbers, Widget Function() build,
        {String? variant, Look look = Look.material3, double? height}) =>
    Spec(
      kind: kind,
      variant: variant,
      name: 'words-$language',
      look: look,
      source: '$source in $language',
      states: const [[]],
      window: look == Look.material3 ? Size(width > 520 ? 640 : 520, 1000) : const Size(420, 700),
      describes: true,
      raised: look == Look.material3,
      content: [
        for (final MapEntry(:key, :value) in texts.entries)
          for (final text in value is List<String> ? value : [value]) {'text': text, 'slot': key},
      ],
      numbers: numbers,
      build: (_) => SizedBox(width: width, height: height, child: build()),
    );

const _latin = [
  (
    locale: Locale('de'),
    title: 'Datum auswählen', headline: 'Fr., 10. Jan.', month: 'Januar 2025', text: '10.1.2025', label: 'Datum eingeben', hint: 'tt.mm.jjjj', letters: ['M', 'D', 'M', 'D', 'F', 'S', 'S'],
    time: 'Uhrzeit auswählen', input: 'Uhrzeit eingeben', hour: 'Stunde', minute: 'Minute', separator: ':', cancel: 'Abbrechen', confirm: 'OK',
  ),
  (
    locale: Locale('fi'),
    title: 'Valitse päivämäärä', headline: 'pe 10.1.', month: 'tammikuu 2025', text: '10.1.2025', label: 'Lisää päivämäärä', hint: 'pp/kk/vvvv', letters: ['M', 'T', 'K', 'T', 'P', 'L', 'S'],
    time: 'Valitse aika', input: 'Lisää aika', hour: 'Tunti', minute: 'Minuutti', separator: '.', cancel: 'Peru', confirm: 'OK',
  ),
  (
    locale: Locale('fr', 'CA'),
    title: 'Sélectionner la date', headline: 'ven. 10 janv.', month: 'janvier 2025', text: '2025-01-10', label: 'Entrer une date', hint: 'jj-mm-aaaa', letters: ['D', 'L', 'M', 'M', 'J', 'V', 'S'],
    time: "Sélectionner l'heure", input: "Entrer l'heure", hour: 'Heure', minute: 'Minutes', separator: 'h', cancel: 'Annuler', confirm: 'OK',
  ),
];

TimePickerDialog _time(TimePickerEntryMode mode, [Orientation? orientation]) =>
    TimePickerDialog(initialTime: const TimeOfDay(hour: 19, minute: 5), initialEntryMode: mode, orientation: orientation);
const _dialog = 360.0;

/// The dialogs whose numbers are in other digits: each day, and each hour around the dial.
List<Spec> _otherDigits() {
  const own = [_Fixed<MaterialLocalizations>(_OtherDigits())];
  Map<String, String> each(String slot, Iterable<String> numbers) => {for (final number in numbers) '$slot-$number': _exchanged(number)};
  return [
    _said('date-picker', 'other-digits', 'DatePickerDialog', _dialog, {
      'headline': 'Fri, Jan 10', 'month': 'January 2025', ...each('day', _numbers(1, 31)),
    }, _month, () => _in(const Locale('en'), DatePickerDialog(initialDate: _day, firstDate: _first, lastDate: _last, currentDate: DateTime(2024)), own)),
    for (final isLong in [false, true])
      _said('time-picker', 'other-digits', 'TimePickerDialog(alwaysUse24HourFormat: $isLong)', _dialog, {
        'hour': _exchanged(isLong ? '19' : '7'), 'minute': _exchanged('05'), ...each('dial', isLong ? ['00', ..._numbers(1, 23)] : _numbers(1, 12)),
      }, {'hour': isLong ? 19 : 7}, () => _in(const Locale('en'), Builder(builder: (context) => MediaQuery(
            data: MediaQuery.of(context).copyWith(alwaysUse24HourFormat: isLong), child: _time(TimePickerEntryMode.dial))), own), variant: isLong ? 'twenty-four' : 'pm'),
  ];
}

List<Spec> _dialogs() => [
      for (final words in _latin) ...[
        for (final mode in [DatePickerEntryMode.calendar, DatePickerEntryMode.input])
          _said('date-picker', '${words.locale}', 'DatePickerDialog(initialEntryMode: ${mode.name})', _dialog, {
            'title': words.title, 'headline': words.headline, 'cancel': words.cancel, 'confirm': words.confirm,
            if (mode == DatePickerEntryMode.calendar) ...{'month': words.month, 'weekdays': words.letters}
            else ...{'label': words.label, 'placeholder': words.hint, 'text': words.text},
          }, mode == DatePickerEntryMode.input ? {'selecting': 1, 'selection-start': 0, 'selection-end': words.text.length} : {
            ..._month,
            if (words.locale.countryCode == null) ...{'firstWeekday': 2, 'week-start': 1},
          }, () => _in(words.locale, DatePickerDialog(initialDate: _day, firstDate: _first, lastDate: _last, currentDate: DateTime(2024), initialEntryMode: mode)),
              variant: mode == DatePickerEntryMode.input ? 'input' : null),
        for (final (kind, mode, title) in [('time-picker', TimePickerEntryMode.dial, words.time), ('time-input', TimePickerEntryMode.input, words.input)])
          _said(kind, '${words.locale}', 'TimePickerDialog(initialEntryMode: ${mode.name})', _dialog, {
            'title': title, 'hour': '19', 'minute': '05', 'cancel': words.cancel, 'confirm': words.confirm,
            if (words.separator != ':') 'separator': words.separator,
            if (mode == TimePickerEntryMode.input) ...{'hour-label': words.hour, 'minute-label': words.minute},
          }, {if (mode == TimePickerEntryMode.dial) 'hour': 19, if (words.separator == 'h') 'wide-separator': 1}, () => _in(words.locale, _time(mode)), variant: 'twenty-four'),
      ],
      for (final mode in [DatePickerEntryMode.calendar, DatePickerEntryMode.input])
        _said('date-picker', 'de-unset', 'DateRangePickerDialog(initialEntryMode: ${mode.name})', mode == DatePickerEntryMode.input ? _dialog : 412, {
          'title': 'Zeitraum auswählen',
          if (mode == DatePickerEntryMode.calendar) ...{'headline': 'Startdatum – Enddatum', 'month': 'Januar 2025', 'confirm': 'Speichern', 'weekdays': const ['M', 'D', 'M', 'D', 'F', 'S', 'S']}
          else ...{'headline': 'Zeitraum', 'cancel': 'Abbrechen', 'confirm': 'OK', 'label': 'Startdatum', 'label-end': 'Enddatum', 'placeholder': 'tt.mm.jjjj', 'placeholder-end': 'tt.mm.jjjj'},
        }, mode == DatePickerEntryMode.input ? const {'headline-unset': 1} : const {'days': 31, 'firstWeekday': 2, 'week-start': 1, 'first-enabled': 5, 'last-enabled': 24, 'headline-unset': 1},
            () => _in(const Locale('de'), DateRangePickerDialog(firstDate: _first, lastDate: _last, currentDate: DateTime(2024), initialEntryMode: mode)),
            height: mode == DatePickerEntryMode.input ? null : 700, variant: mode == DatePickerEntryMode.input ? 'range-input' : 'range'),
      for (final (kind, mode, orientation) in const [
        ('time-picker', TimePickerEntryMode.dial, null),
        ('time-picker', TimePickerEntryMode.dial, Orientation.landscape),
        ('time-input', TimePickerEntryMode.input, null),
      ])
        _said(kind, orientation == null ? 'early-half' : 'early-half-lying', 'TimePickerDialog(initialEntryMode: ${mode.name}), a_space_h_colon_mm', orientation == null ? _dialog : 604,
            const {'hour': '7', 'minute': '05'}, {if (mode == TimePickerEntryMode.dial) 'hour': 7, 'period-first': 1, if (orientation != null) 'lying': 1},
            () => _in(const Locale('en'), _time(mode, orientation), const [_Fixed<MaterialLocalizations>(_EarlyHalf())]), variant: 'pm'),
    ];

List<String> _digits(int from, int to) => [for (var at = from; at <= to; at++) '$at'.padLeft(2, '0')];
List<String> _numbers(int from, int to) => [for (var at = from; at <= to; at++) '$at'];
const _size = 320.0;

/// The dates that German measures the column of a date by.
const _germanDates = [
  'Do., 25. Jan.', 'So., 25. Feb.', 'So., 25. März', 'Mi., 25. Apr.', 'Fr., 25. Mai', 'Mo., 25. Juni',
  'Mi., 25. Juli', 'Sa., 25. Aug.', 'Di., 25. Sept.', 'Do., 25. Okt.', 'So., 25. Nov.', 'Di., 25. Dez.',
];

Spec _wheel(String kind, String language, Map<String, Object> texts, Map<String, num> numbers, Widget Function() build) =>
    _said(kind, language, kind == 'date-picker' ? 'CupertinoDatePicker' : 'CupertinoTimerPicker', _size, texts, numbers, build, look: Look.cupertino, height: 216);

List<Spec> _wheels() => [
      _wheel('date-picker', 'de', {
        'date': const ['Mo., 6. Jan.', 'Di., 7. Jan.', 'Mi., 8. Jan.', 'Do., 9. Jan.', 'Fr., 10. Jan.', 'Sa., 11. Jan.', 'So., 12. Jan.', 'Mo., 13. Jan.', 'Di., 14. Jan.'],
        'date-widest': _germanDates.join('\n'), 'hour': [..._digits(5, 12), '01'], 'minute': _digits(26, 34), 'period': const ['AM', 'PM'],
      }, const {'date-row': 4, 'hour-row': 4, 'minute-row': 4, 'period-row': 0}, () => _in(const Locale('de'), CupertinoDatePicker(initialDateTime: _day, onDateTimeChanged: (_) {}))),
      for (final mode in [CupertinoDatePickerMode.dateAndTime, CupertinoDatePickerMode.time])
        _wheel('date-picker', 'early-half-${mode.name}', {
          if (mode == CupertinoDatePickerMode.dateAndTime) ...{
            'date': const ['Mon Jan 6', 'Tue Jan 7', 'Wed Jan 8', 'Thu Jan 9', 'Fri Jan 10', 'Sat Jan 11', 'Sun Jan 12', 'Mon Jan 13', 'Tue Jan 14'],
            'date-widest': dateRoom,
          },
          'hour': [..._numbers(5, 12), '1'], 'minute': _digits(26, 34), 'period': const ['AM', 'PM'],
        }, {if (mode == CupertinoDatePickerMode.dateAndTime) 'date-row': 4, 'hour-row': 4, 'minute-row': 4, 'period-row': 0, 'period-first': 1},
            () => _in(const Locale('en'), CupertinoDatePicker(mode: mode, initialDateTime: _day, onDateTimeChanged: (_) {}), const [_Fixed<CupertinoLocalizations>(_EarlyWheel())])),
      for (final mode in CupertinoTimerPickerMode.values)
        _wheel('time-picker', 'de-${mode.name}', {
          if (mode != CupertinoTimerPickerMode.ms) ...{'hour': _digits(0, 6), 'hour-label': 'Stunden', 'hour-widest': 'Stunde\nStunden'},
          'minute': _numbers(1, 9), 'minute-label': 'Min.', 'minute-widest': 'Min.',
          if (mode != CupertinoTimerPickerMode.hm) ...{'second': _numbers(16, 24), 'second-label': 's', 'second-widest': 's'},
        }, {if (mode != CupertinoTimerPickerMode.ms) 'hour-row': 2, 'minute-row': 4, if (mode != CupertinoTimerPickerMode.hm) 'second-row': 4},
            () => _in(const Locale('de'), CupertinoTimerPicker(mode: mode, initialTimerDuration: const Duration(hours: 2, minutes: 5, seconds: 20), onTimerDurationChanged: (_) {}))),
    ];

final List<Spec> wordSpecs = [..._dialogs(), ..._otherDigits(), ..._wheels()];
