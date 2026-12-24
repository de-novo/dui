// The cases of a table that shows its rows a page at a time.
import 'package:flutter/material.dart';

import 'cases.dart';

const _people = [('Ada', '1'), ('Bo', '2'), ('Cy', '3'), ('Di', '4'), ('Ed', '5')];

class _People extends DataTableSource {
  _People(this.rowCount);
  @override
  final int rowCount;
  @override
  bool get isRowCountApproximate => false;
  @override
  int get selectedRowCount => 0;
  @override
  DataRow? getRow(int index) {
    if (index >= rowCount) return null;
    final (name, count) = _people[index % _people.length];
    return DataRow.byIndex(index: index, cells: [DataCell(Text(name)), DataCell(Text(count))]);
  }
}

/// A page of two rows of `count`. `whole` has all that the table can show around its rows, and a
/// table with enough rows offers pages of `most`.
Spec _paged(String name, int first, {bool whole = false, int count = 5, int most = 5}) {
  final last = first + 2 > count ? count : first + 2;
  return Spec(
    kind: 'table',
    variant: 'paged',
    look: Look.material3,
    name: name,
    source: 'PaginatedDataTable(rowsPerPage: 2, initialFirstRowIndex: $first${whole ? ', header, actions, availableRowsPerPage, showFirstLastButtons' : ''})${count == 5 ? '' : ', $count rows'}',
    states: const [[]],
    describes: true,
    margin: 12,
    numbers: {'lines-below': 1, if (first == 0) 'at-start': 1, if (last == count) 'at-end': 1, if (whole) 'end-buttons': 1},
    content: [
      if (whole) ...const [{'text': 'People', 'slot': 'title'}, {'block': 24, 'slot': 'actions'}],
      const {'kind': 'table-row', 'variant': 'header', 'content': [{'text': 'Name'}, {'text': 'Count'}]},
      for (final (name, count) in _people.sublist(first, last)) {'kind': 'table-row', 'content': [{'text': name}, {'text': count}]},
      // A page keeps the height of all its rows.
      for (var empty = last - first; empty < 2; empty++) const {'kind': 'table-row'},
      if (whole) const {'text': '2', 'slot': 'page-size'},
      if (whole && most > 9) {'text': '$most', 'slot': 'page-size-widest'},
      {'text': '${first + 1}–$last of $count', 'slot': 'page-range'},
    ],
    build: (_) => SizedBox(
      width: 500,
      child: PaginatedDataTable(
        header: whole ? const Text('People') : null,
        actions: whole ? [Builder(builder: (context) => SizedBox.square(dimension: 24, child: ColoredBox(color: IconTheme.of(context).color!)))] : null,
        rowsPerPage: 2,
        availableRowsPerPage: [2, most],
        onRowsPerPageChanged: whole ? ignore : null,
        initialFirstRowIndex: first,
        showFirstLastButtons: whole,
        columns: const [DataColumn(label: Text('Name')), DataColumn(label: Text('Count'))],
        source: _People(count),
      ),
    ),
  );
}

final List<Spec> pagedSpecs = [_paged('first', 0), _paged('middle', 2, whole: true), _paged('last', 4), _paged('many', 2, whole: true, count: 120, most: 100)];
