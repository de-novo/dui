// Use the same package configuration as flutter.dart. No installed SDK
// checkout, application, framework runtime or network is required.
import 'flutter.dart' show readDeclarations;

void require(bool ok, String message) {
  if (!ok) throw StateError(message);
}

void main() {
  final rows = <Map<String, dynamic>>[];
  readDeclarations(
    r'''
    class View extends Box with Surface implements Named {
      final double size;
      const View(this.size, {required super.label, int count = 3});
      factory View.compact(double value) => View(value, label: '');
      void set scale(double value) {}
      double get scale => 1.0;
      static const icon = 1;
      View operator -(View other) => this;
      View._private(this.size);
      void _update() {}
    }
    class _Hidden { final int public = 0; }
    mixin Surface on Box { bool enabled = true; }
    enum Appearance { dark, light }
    extension type Size(int px) {}
    typedef Scale = double Function(int);
    const double padding = 2.0;
    double scale(double n,{bool enabled = true}) => n;
    int get amount => 0;
    void set amount(int n) {}
  ''',
    'widgets',
    'test.dart',
    rows.add,
  );

  Map<String, dynamic> lookup(String kind, String name) => rows.singleWhere(
    (r) => r['kind'] == 'dart-$kind' && r['path'] == 'widgets.$name',
  )['attributes'];

  final type = lookup('class', 'View');
  require(
    type['parent'] == 'Box' &&
        type['interfaces'].single == 'Named' &&
        type['mixins'].single == 'Surface',
    'Missing public bases',
  );
  final ctor = lookup('constructor', 'View.new');
  final args = ctor['parameters'];
  require(
    args.length == 3 &&
        args[0]['fieldFormal'] &&
        !args[0]['named'] &&
        !args[0].containsKey('type'),
    'Inferred parameter type',
  );
  require(
    args[1]['superFormal'] && args[1]['required'] && args[1]['named'],
    'Lost forwarded argument',
  );
  require(
    args[2]['initial'] == '3' && !args[2]['required'],
    'Lost scalar default',
  );
  require(
    ctor['const'] && lookup('constructor', 'View.compact')['factory'],
    'Constructor modes',
  );
  require(lookup('field', 'View.size')['type'] == 'double', 'Declared type');
  require(lookup('method', 'View.-')['operator'], 'Missing operator');
  require(
    lookup('getter', 'View.scale')['type'] == 'double' &&
        lookup('setter', 'View.scale')['type'] == 'double',
    'Accessor types',
  );
  require(
    lookup('field', 'View.icon')['static'] &&
        lookup('field', 'View.icon')['const'],
    'Static constant',
  );
  require(
    lookup('class', 'Surface')['constraints'].single == 'Box',
    'Mixin constraint',
  );
  require(
    lookup('class', 'Appearance')['kind'] == 'enum' &&
        lookup('enum-value', 'Appearance.dark').isEmpty,
    'Enum values',
  );
  require(
    lookup('class', 'Size')['kind'] == 'extension-type',
    'Extension type',
  );
  require(
    lookup('alias', 'Scale')['type'] == 'double Function(int)',
    'Type alias',
  );
  require(
    lookup('variable', 'padding')['const'] &&
        lookup('function', 'scale')['result'] == 'double',
    'Library values',
  );
  require(
    lookup('library-getter', 'amount')['result'] == 'int' &&
        lookup('library-setter', 'amount')['parameters'].single['type'] ==
            'int',
    'Library accessors',
  );
  require(
    rows.every(
      (r) =>
          !r['path'].contains('._') && r['identity'].startsWith('test.dart#L'),
    ),
    'Private name or missing source location',
  );
}
