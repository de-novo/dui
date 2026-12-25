// Controls with several items whose parts the app gives a style: tabs, bars, tables, calendars,
// clocks and dialogs. See dressed.dart.
import 'package:flutter/material.dart';

import 'cases.dart';
import 'dressed.dart';
import 'styles.dart';

Piece _text(String data) => {
      'type': 'widgets.Text',
      'arguments': {'data': data},
    };
Piece _icon(String name) => {
      'type': 'widgets.Icon',
      'arguments': {'icon': 'Icons.$name'},
    };
Piece _day(int day) => {
      'type': 'DateTime',
      'arguments': {'year': 2025, 'month': 1, 'day': day},
    };

final _first = DateTime(2025);
final _last = DateTime(2025, 1, 31);
final _dates = {'initialDate': _day(9), 'firstDate': _day(1), 'lastDate': _day(31), 'currentDate': _day(15)};

const _calendarColors = DatePickerThemeData(
  dayStyle: TextStyle(fontSize: 16),
  weekdayStyle: TextStyle(color: green, fontSize: 14),
  dayForegroundColor: WidgetStateProperty.fromMap({WidgetState.selected: sand, WidgetState.any: blue}),
  dayBackgroundColor: WidgetStateProperty.fromMap({WidgetState.selected: red}),
  todayForegroundColor: WidgetStatePropertyAll(green),
  todayBorder: BorderSide(color: red, width: 2),
  headerBackgroundColor: sand,
  headerForegroundColor: red,
);

List<Fact> get _calendarFacts => [
      ['DatePickerThemeData.dayStyle', {'fontSize': dp(16)}],
      ['DatePickerThemeData.weekdayStyle', ink(green, 14)],
      ['DatePickerThemeData.todayBorder', side(red, 2)],
    ];

/// A calendar outside of a dialog has no header.
List<Fact> get _headerFacts => [
      ['DatePickerThemeData.headerBackgroundColor', sand],
      ['DatePickerThemeData.headerForegroundColor', red],
    ];

/// Upright, as on a phone.
const _phone = Size(400, 800);

/// The colors that depend on the state of a day, as facts for one state each.
List<Piece> get _dayFacts => [
      stateFact('DatePickerThemeData.dayForegroundColor', blue),
      stateFact('DatePickerThemeData.dayForegroundColor', sand, 'selected'),
      stateFact('DatePickerThemeData.dayBackgroundColor', red, 'selected'),
      stateFact('DatePickerThemeData.todayForegroundColor', green),
    ];

final groupSpecs = [
  dressed(
    'tabs',
    const DefaultTabController(
      length: 2,
      child: TabBar(
        tabs: [Tab(text: 'Cars'), Tab(text: 'Bikes')],
        labelColor: red,
        unselectedLabelColor: blue,
        indicatorColor: green,
        dividerColor: sand,
      ),
    ),
    'TabBar',
    {
      'tabs': [
        {
          'type': 'material.Tab',
          'arguments': {'text': 'Cars'},
        },
        {
          'type': 'material.Tab',
          'arguments': {'text': 'Bikes'},
        },
      ],
      'controller': {
        'type': 'material.TabController',
        'arguments': {'index': 0},
      },
    },
    [
      ['TabBar.labelColor', red],
      ['TabBar.unselectedLabelColor', blue],
      ['TabBar.indicatorColor', green],
      ['TabBar.dividerColor', sand],
    ],
    width: 240,
  ),
  dressed(
    'navigation',
    NavigationBarTheme(
      data: const NavigationBarThemeData(
        labelTextStyle: WidgetStatePropertyAll(TextStyle(color: blue, fontSize: 14)),
        iconTheme: WidgetStatePropertyAll(IconThemeData(color: red)),
      ),
      child: NavigationBar(
        selectedIndex: 0,
        indicatorColor: sand,
        destinations: const [
          NavigationDestination(icon: Icon(Icons.home), label: 'Home'),
          NavigationDestination(icon: Icon(Icons.star), label: 'Stars'),
        ],
      ),
    ),
    'NavigationBar',
    {
      'selectedIndex': 0,
      'destinations': [
        for (final (icon, label) in [('home', 'Home'), ('star', 'Stars')])
          {
            'type': 'material.NavigationDestination',
            'arguments': {'icon': _icon(icon), 'label': label},
          },
      ],
    },
    [
      ['NavigationBarThemeData.labelTextStyle', ink(blue, 14)],
      ['NavigationBarThemeData.iconTheme', ink(red)],
      ['NavigationBar.indicatorColor', sand],
    ],
    width: 320,
  ),
  dressed(
    'dialog',
    const AlertDialog(
      icon: Icon(Icons.home),
      iconColor: red,
      title: Text('Title'),
      titleTextStyle: TextStyle(fontFamily: face, color: blue, fontSize: 20),
      content: Text('Text'),
      contentTextStyle: TextStyle(fontFamily: face, color: green),
      backgroundColor: sand,
    ),
    'AlertDialog',
    {'icon': _icon('home'), 'title': _text('Title'), 'content': _text('Text')},
    [
      ['AlertDialog.iconColor', red],
      ['AlertDialog.titleTextStyle', ink(blue, 20)],
      ['AlertDialog.contentTextStyle', ink(green)],
      ['AlertDialog.backgroundColor', sand],
    ],
    raised: true,
  ),
  dressed(
    'table',
    DataTable(
      headingRowColor: const WidgetStatePropertyAll(sand),
      dataRowColor: const WidgetStatePropertyAll(blue),
      headingTextStyle: const TextStyle(color: red, fontSize: 16),
      dataTextStyle: const TextStyle(color: sand),
      headingRowHeight: 40,
      columns: const [DataColumn(label: Text('Name'))],
      rows: const [
        DataRow(cells: [DataCell(Text('Ada'))]),
        DataRow(cells: [DataCell(Text('Bob'))]),
      ],
    ),
    'DataTable',
    {
      'columns': [
        {
          'type': 'material.DataColumn',
          'arguments': {'label': _text('Name')},
        },
      ],
      'rows': [
        for (final name in ['Ada', 'Bob'])
          {
            'type': 'material.DataRow',
            'arguments': {
              'cells': [
                {
                  'type': 'material.DataCell',
                  'arguments': {'child': _text(name)},
                },
              ],
            },
          },
      ],
    },
    [
      ['DataTable.headingRowColor', sand],
      ['DataTable.dataRowColor', blue],
      ['DataTable.headingTextStyle', ink(red, 16)],
      ['DataTable.dataTextStyle', ink(sand)],
      ['DataTable.headingRowHeight', 40, 'dp'],
    ],
  ),
  dressed(
    'calendar',
    Material(
      type: MaterialType.transparency,
      child: DatePickerTheme(
        data: _calendarColors,
        child: CalendarDatePicker(initialDate: DateTime(2025, 1, 9), firstDate: _first, lastDate: _last, currentDate: DateTime(2025, 1, 15), onDateChanged: ignore),
      ),
    ),
    'CalendarDatePicker',
    _dates,
    _calendarFacts,
    more: _dayFacts,
    width: 328,
  ),
  dressed(
    'dates',
    DatePickerTheme(
      data: _calendarColors,
      child: DatePickerDialog(initialDate: DateTime(2025, 1, 9), firstDate: _first, lastDate: _last, currentDate: DateTime(2025, 1, 15)),
    ),
    'DatePickerDialog',
    _dates,
    [..._calendarFacts, ..._headerFacts],
    more: _dayFacts,
    raised: true,
    window: _phone,
  ),
  dressed(
    'clock',
    const TimePickerTheme(
      data: TimePickerThemeData(
        dialBackgroundColor: sand,
        dialHandColor: red,
        dialTextColor: blue,
        hourMinuteColor: sand,
        hourMinuteTextColor: blue,
        dayPeriodColor: sand,
        dayPeriodTextColor: green,
        dayPeriodBorderSide: BorderSide(color: red),
        entryModeIconColor: green,
        helpTextStyle: TextStyle(color: red, fontSize: 14),
      ),
      child: TimePickerDialog(initialTime: TimeOfDay(hour: 7, minute: 5)),
    ),
    'TimePickerDialog',
    {
      'initialTime': {
        'type': 'TimeOfDay',
        'arguments': {'hour': 7, 'minute': 5},
      },
    },
    [
      ['TimePickerThemeData.dialBackgroundColor', sand],
      ['TimePickerThemeData.dialHandColor', red],
      ['TimePickerThemeData.dialTextColor', blue],
      ['TimePickerThemeData.hourMinuteColor', sand],
      ['TimePickerThemeData.hourMinuteTextColor', blue],
      ['TimePickerThemeData.dayPeriodColor', sand],
      ['TimePickerThemeData.dayPeriodTextColor', green],
      ['TimePickerThemeData.dayPeriodBorderSide', side(red, 1)],
      ['TimePickerThemeData.entryModeIconColor', green],
      ['TimePickerThemeData.helpTextStyle', ink(red, 14)],
    ],
    raised: true,
    window: _phone,
  ),
];
