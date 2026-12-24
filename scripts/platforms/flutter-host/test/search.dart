// The cases of the views that a search opens: the one of `SearchAnchor`, over the whole screen or
// next to its anchor, and the page of `showSearch`. Each opens in a navigator of its own, so
// that its route is inside the picture.
import 'package:flutter/material.dart';

import 'cases.dart';

const _screen = Size(400, 400);

/// Shows a page and opens what `open` pushes on it, once.
class _Opened extends StatefulWidget {
  const _Opened({required this.open, required this.child});

  final void Function(BuildContext context) open;
  final Widget child;

  @override
  State<_Opened> createState() => _OpenedState();
}

class _OpenedState extends State<_Opened> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => widget.open(context));
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

Widget _inScreen(Widget child) => SizedBox.fromSize(
      size: _screen,
      child: ClipRect(child: Navigator(onGenerateRoute: (_) => PageRouteBuilder<void>(pageBuilder: (_, _, _) => child))),
    );

Widget _block(Color? color) => Builder(builder: (context) => SizedBox.square(dimension: 24, child: ColoredBox(color: color ?? IconTheme.of(context).color!)));

List<Piece> _pieces(String typed, bool icons, {String hint = 'Search'}) => [
      if (icons) ...const [{'block': 24, 'slot': 'leading-icon'}, {'block': 24, 'slot': 'trailing-icon'}],
      typed.isEmpty ? {'text': hint, 'slot': 'placeholder'} : {'text': typed, 'slot': 'text'},
      const {'text': 'Flour', 'slot': 'content'},
    ];

Spec _view(bool covers, String name, {String typed = '', bool icons = false}) => Spec(
      kind: 'search-view',
      variant: covers ? 'full-screen' : 'docked',
      name: name,
      look: Look.material3,
      source: 'SearchAnchor(isFullScreen: $covers${icons ? ', viewLeading, viewTrailing' : ''})',
      states: const [[]],
      describes: true,
      raised: !covers,
      content: _pieces(typed, icons),
      build: (_) {
        final search = SearchController()..text = typed;
        return _inScreen(_Opened(
          open: (_) => search.openView(),
          // The panel stands on its anchor, with room for its shadow.
          child: Padding(
            padding: EdgeInsets.all(covers ? 0 : 12),
            child: SearchAnchor(
              searchController: search,
              isFullScreen: covers,
              viewHintText: 'Search',
              viewLeading: icons ? _block(null) : null,
              viewTrailing: icons ? [_block(null)] : null,
              builder: (_, _) => const Align(alignment: Alignment.topLeft, child: SizedBox(width: 376, height: 56)),
              suggestionsBuilder: (_, _) => const [Text('Flour')],
            ),
          ),
        ));
      },
    );

class _Delegate extends SearchDelegate<void> {
  _Delegate(this.icons) : super(searchFieldLabel: 'Find');

  final bool icons;

  @override
  Widget? buildLeading(BuildContext context) => icons ? Center(child: _block(null)) : const BackButton(onPressed: noop);
  @override
  List<Widget>? buildActions(BuildContext context) => icons ? [_block(null)] : null;
  @override
  Widget buildResults(BuildContext context) => buildSuggestions(context);
  @override
  Widget buildSuggestions(BuildContext context) => const Align(alignment: Alignment.topLeft, child: Text('Flour'));
}

Spec _page(String name, {String typed = '', bool icons = false}) => Spec(
      kind: 'search-view',
      variant: 'page',
      name: name,
      look: Look.material3,
      source: 'showSearch(SearchDelegate(searchFieldLabel)${icons ? ', buildLeading, buildActions' : ''})',
      states: const [[]],
      describes: true,
      content: _pieces(typed, icons, hint: 'Find'),
      build: (_) => _inScreen(_Opened(
        open: (context) => showSearch<void>(context: context, delegate: _Delegate(icons), query: typed),
        child: const SizedBox.expand(),
      )),
    );

final List<Spec> searchSpecs = [
  for (final covers in [true, false]) ...[_view(covers, 'hint'), _view(covers, 'typed', typed: 'Fl'), _view(covers, 'icons', icons: true)],
  _page('hint'),
  _page('icons', typed: 'Fl', icons: true),
];
