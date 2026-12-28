English | [简体中文](../zh-CN/flutter-args-painting.md) | [한국어](../ko/flutter-args-painting.md)

# Flutter arguments · `painting`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## painting · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Accumulator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart#L29) | `C L29C3` | `p _value int =0` | — |
| `Accumulator.increment` | `M L37C3` | `P addend int` | `a39C5` |
| [`Alignment.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L316) | `C L316C3` | `P x double` · `P y double` | — |
| `Alignment.add` | `M L372C3` | `P other AlignmentGeometry` | — |
| `Alignment.-` | `M L380C3` | `P other Alignment` | — |
| `Alignment.+` | `M L385C3` | `P other Alignment` | — |
| `Alignment.-` | `M L390C3` | — | — |
| `Alignment.*` | `M L396C3` | `P other double` | — |
| `Alignment./` | `M L402C3` | `P other double` | — |
| `Alignment.~/` | `M L408C3` | `P other double` | — |
| `Alignment.%` | `M L414C3` | `P other double` | — |
| `Alignment.alongOffset` | `M L420C3` | `P other Offset` | — |
| `Alignment.alongSize` | `M L427C3` | `P other Size` | — |
| `Alignment.withinRect` | `M L434C3` | `P rect Rect` | — |
| `Alignment.inscribe` | `M L441C3` | `P size Size` · `P rect Rect` | — |
| `Alignment.lerp` | `Ms L458C3` | `P a Alignment?` · `P b Alignment?` · `P t double` | — |
| `Alignment.resolve` | `M L476C3` | `P direction TextDirection?` | — |
| `Alignment.toString` | `M L494C3` | — | — |
| [`AlignmentDirectional.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L510) | `C L510C3` | `P start double` · `P y double` | — |
| `AlignmentDirectional.add` | `M L582C3` | `P other AlignmentGeometry` | — |
| `AlignmentDirectional.-` | `M L590C3` | `P other AlignmentDirectional` | — |
| `AlignmentDirectional.+` | `M L595C3` | `P other AlignmentDirectional` | — |
| `AlignmentDirectional.-` | `M L600C3` | — | — |
| `AlignmentDirectional.*` | `M L606C3` | `P other double` | — |
| `AlignmentDirectional./` | `M L612C3` | `P other double` | — |
| `AlignmentDirectional.~/` | `M L618C3` | `P other double` | — |
| `AlignmentDirectional.%` | `M L624C3` | `P other double` | — |
| `AlignmentDirectional.lerp` | `Ms L630C3` | `P a AlignmentDirectional?` · `P b AlignmentDirectional?` · `P t double` | — |
| `AlignmentDirectional.resolve` | `M L648C3` | `P direction TextDirection?` | `a650C5` |
| `AlignmentDirectional.toString` | `M L672C3` | — | — |
| [`AlignmentGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L26) | `C L26C3` | — | — |
| `AlignmentGeometry.xy` | `F L30C3` | `P x double` · `P y double` | — |
| `AlignmentGeometry.directional` | `F L33C3` | `P start double` · `P y double` | — |
| `AlignmentGeometry.add` | `M L167C3` | `P other AlignmentGeometry` | — |
| `AlignmentGeometry.-` | `Ma L182C3` | — | — |
| `AlignmentGeometry.*` | `Ma L189C3` | `P other double` | — |
| `AlignmentGeometry./` | `Ma L194C3` | `P other double` | — |
| `AlignmentGeometry.~/` | `Ma L199C3` | `P other double` | — |
| `AlignmentGeometry.%` | `Ma L204C3` | `P other double` | — |
| `AlignmentGeometry.lerp` | `Ms L209C3` | `P a AlignmentGeometry?` · `P b AlignmentGeometry?` · `P t double` | — |
| `AlignmentGeometry.resolve` | `Ma L244C3` | `P direction TextDirection?` | — |
| `AlignmentGeometry.toString` | `M L255C3` | — | — |
| `AlignmentGeometry.==` | `M L266C3` | `P other Object` | — |
| [`applyBoxFit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_fit.dart#L95) | `T L95C1` | `P fit BoxFit` · `P inputSize Size` · `P outputSize Size` | — |
| [`AssetBundleImageKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L693) | `C L693C3` | `N bundle AssetBundle` · `N name String` · `N scale double` | — |
| `AssetBundleImageKey.==` | `M L709C3` | `P other Object` | — |
| `AssetBundleImageKey.toString` | `M L723C3` | — | — |
| [`AssetBundleImageProvider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L733) | `C L733C3` | — | — |
| `AssetBundleImageProvider.loadImage` | `M L737C3` | `P key AssetBundleImageKey` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | `a740C5` |
| `AssetBundleImageProvider.loadBuffer` | `M L755C3` | `P key AssetBundleImageKey` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | `a760C5` |
| [`AssetImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L237) | `C L237C3` | `P assetName String` · `n bundle AssetBundle?` · `n package String?` | — |
| `AssetImage.obtainKey` | `M L271C3` | `P configuration ImageConfiguration` | `a+312C11 a+313C11` |
| `AssetImage.==` | `M L387C3` | `P other Object` | — |
| `AssetImage.toString` | `M L398C3` | — | — |
| [`AutomaticNotchedShape.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/notched_shapes.dart#L151) | `C L151C3` | `P host ShapeBorder` · `p guest ShapeBorder?` | — |
| `AutomaticNotchedShape.getOuterPath` | `M L172C3` | `P hostRect Rect` · `P guestRect Rect?` | — |
| [`axisDirectionIsReversed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L320) | `T L320C1` | `P axisDirection AxisDirection` | — |
| [`axisDirectionToAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L279) | `T L279C1` | `P axisDirection AxisDirection` | — |

## painting · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`BeveledRectangleBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/beveled_rectangle_border.dart#L24) | `C L24C3` | `n side BorderSide ↑=BorderSide.none` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` | — |
| `BeveledRectangleBorder.scale` | `M L39C3` | `P t double` | — |
| `BeveledRectangleBorder.lerpFrom` | `M L44C3` | `P a ShapeBorder?` · `P t double` | — |
| `BeveledRectangleBorder.lerpTo` | `M L55C3` | `P b ShapeBorder?` · `P t double` | — |
| `BeveledRectangleBorder.copyWith` | `M L66C3` | `n side BorderSide?` · `n borderRadius BorderRadiusGeometry?` | — |
| `BeveledRectangleBorder.getInnerPath` | `M L105C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `BeveledRectangleBorder.getOuterPath` | `M L110C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `BeveledRectangleBorder.paint` | `M L115C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `BeveledRectangleBorder.==` | `M L132C3` | `P other Object` | — |
| `BeveledRectangleBorder.toString` | `M L145C3` | — | — |
| [`Border.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_border.dart#L430) | `C L430C3` | `n top BorderSide =BorderSide.none` · `n right BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` · `n left BorderSide =BorderSide.none` | — |
| `Border.fromBorderSide` | `C L440C3` | `P side BorderSide` | — |
| `Border.symmetric` | `C L447C3` | `n vertical BorderSide =BorderSide.none` · `n horizontal BorderSide =BorderSide.none` | — |
| `Border.all` | `F L461C3` | `n color Color =Color(4278190080)` · `n width double =1.0` · `n style BorderStyle =BorderStyle.solid` · `n strokeAlign double =BorderSide.strokeAlignInside→-1.0` | — |
| `Border.merge` | `Ms L474C3` | `P a Border` · `P b Border` | `a480C5 a481C5 a482C5 a483C5` |
| `Border.add` | `M L558C3` | `P other ShapeBorder` · `n reversed bool =false` | — |
| `Border.scale` | `M L570C3` | `P t double` | — |
| `Border.lerpFrom` | `M L580C3` | `P a ShapeBorder?` · `P t double` | — |
| `Border.lerpTo` | `M L588C3` | `P b ShapeBorder?` · `P t double` | — |
| `Border.lerp` | `Ms L596C3` | `P a Border?` · `P b Border?` · `P t double` | — |
| `Border.paint` | `M L620C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` · `n shape BoxShape =BoxShape.rectangle` · `n borderRadius BorderRadius?` | `a659C15 a702C5 a!+704C9 t!+710C9 a718C5 t!+720C9 a728C5 t!+730C9` |
| `Border.==` | `M L742C3` | `P other Object` | — |
| `Border.toString` | `M L760C3` | — | — |
| [`BorderDirectional.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_border.dart#L798) | `C L798C3` | `n top BorderSide =BorderSide.none` · `n start BorderSide =BorderSide.none` · `n end BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` | — |
| `BorderDirectional.merge` | `Ms L812C3` | `P a BorderDirectional` · `P b BorderDirectional` | `a818C5 a819C5 a820C5 a821C5` |
| `BorderDirectional.add` | `M L907C3` | `P other ShapeBorder` · `n reversed bool =false` | `a929C9 a930C9 a938C7 a939C7` |
| `BorderDirectional.scale` | `M L950C3` | `P t double` | — |
| `BorderDirectional.lerpFrom` | `M L960C3` | `P a ShapeBorder?` · `P t double` | — |
| `BorderDirectional.lerpTo` | `M L968C3` | `P b ShapeBorder?` · `P t double` | — |
| `BorderDirectional.lerp` | `Ms L976C3` | `P a BorderDirectional?` · `P b BorderDirectional?` · `P t double` | — |
| `BorderDirectional.paint` | `M L1000C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` · `n shape BoxShape =BoxShape.rectangle` · `n borderRadius BorderRadius?` | `a1037C15 a1057C5 a1088C7 a1093C5 a1097C5 a1101C5` |
| `BorderDirectional.==` | `M L1109C3` | `P other Object` | — |
| `BorderDirectional.toString` | `M L1127C3` | — | — |
| [`BorderRadius.all`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/border_radius.dart#L354) | `C L354C3` | `P radius Radius` | — |
| `BorderRadius.circular` | `C L358C3` | `P radius double` | — |
| `BorderRadius.vertical` | `C L363C3` | `n top Radius =Radius.zero` · `n bottom Radius =Radius.zero` | — |
| `BorderRadius.horizontal` | `C L368C3` | `n left Radius =Radius.zero` · `n right Radius =Radius.zero` | — |
| `BorderRadius.only` | `C L373C3` | `n topLeft Radius =Radius.zero` · `n topRight Radius =Radius.zero` · `n bottomLeft Radius =Radius.zero` · `n bottomRight Radius =Radius.zero` | — |
| `BorderRadius.copyWith` | `M L382C3` | `n topLeft Radius?` · `n topRight Radius?` · `n bottomLeft Radius?` · `n bottomRight Radius?` | — |
| `BorderRadius.toRRect` | `M L437C3` | `P rect Rect` | — |
| `BorderRadius.toRSuperellipse` | `M L454C3` | `P rect Rect` | — |
| `BorderRadius.subtract` | `M L471C3` | `P other BorderRadiusGeometry` | — |
| `BorderRadius.add` | `M L479C3` | `P other BorderRadiusGeometry` | — |
| `BorderRadius.-` | `M L487C3` | `P other BorderRadius` | — |
| `BorderRadius.+` | `M L497C3` | `P other BorderRadius` | — |
| `BorderRadius.-` | `M L507C3` | — | — |
| `BorderRadius.*` | `M L520C3` | `P other double` | — |
| `BorderRadius./` | `M L531C3` | `P other double` | — |
| `BorderRadius.~/` | `M L542C3` | `P other double` | — |
| `BorderRadius.%` | `M L553C3` | `P other double` | — |
| `BorderRadius.lerp` | `Ms L564C3` | `P a BorderRadius?` · `P b BorderRadius?` · `P t double` | — |
| `BorderRadius.resolve` | `M L587C3` | `P direction TextDirection?` | — |
| [`BorderRadiusDirectional.all`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/border_radius.dart#L604) | `C L604C3` | `P radius Radius` | — |
| `BorderRadiusDirectional.circular` | `C L608C3` | `P radius double` | — |
| `BorderRadiusDirectional.vertical` | `C L614C3` | `n top Radius =Radius.zero` · `n bottom Radius =Radius.zero` | — |
| `BorderRadiusDirectional.horizontal` | `C L619C3` | `n start Radius =Radius.zero` · `n end Radius =Radius.zero` | — |
| `BorderRadiusDirectional.only` | `C L624C3` | `n topStart Radius =Radius.zero` · `n topEnd Radius =Radius.zero` · `n bottomStart Radius =Radius.zero` · `n bottomEnd Radius =Radius.zero` | — |
| `BorderRadiusDirectional.subtract` | `M L675C3` | `P other BorderRadiusGeometry` | — |
| `BorderRadiusDirectional.add` | `M L683C3` | `P other BorderRadiusGeometry` | — |
| `BorderRadiusDirectional.-` | `M L691C3` | `P other BorderRadiusDirectional` | — |
| `BorderRadiusDirectional.+` | `M L701C3` | `P other BorderRadiusDirectional` | — |
| `BorderRadiusDirectional.-` | `M L711C3` | — | — |
| `BorderRadiusDirectional.*` | `M L724C3` | `P other double` | — |
| `BorderRadiusDirectional./` | `M L735C3` | `P other double` | — |
| `BorderRadiusDirectional.~/` | `M L746C3` | `P other double` | — |
| `BorderRadiusDirectional.%` | `M L757C3` | `P other double` | — |
| `BorderRadiusDirectional.lerp` | `Ms L768C3` | `P a BorderRadiusDirectional?` · `P b BorderRadiusDirectional?` · `P t double` | — |
| `BorderRadiusDirectional.resolve` | `M L795C3` | `P direction TextDirection?` | `a797C5` |
| [`BorderRadiusGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/border_radius.dart#L26) | `C L26C3` | — | — |
| `BorderRadiusGeometry.all` | `F L30C3` | `P radius Radius` | — |
| `BorderRadiusGeometry.circular` | `F L35C3` | `P radius double` | — |
| `BorderRadiusGeometry.horizontal` | `F L43C3` | `n left Radius?` · `n right Radius?` · `n start Radius?` · `n end Radius?` | `a54C5` |
| `BorderRadiusGeometry.only` | `F L68C3` | `n topLeft Radius →=Radius.zero` · `n topRight Radius →=Radius.zero` · `n bottomLeft Radius →=Radius.zero` · `n bottomRight Radius →=Radius.zero` | — |
| `BorderRadiusGeometry.directional` | `F L78C3` | `n topStart Radius →=Radius.zero` · `n topEnd Radius →=Radius.zero` · `n bottomStart Radius →=Radius.zero` · `n bottomEnd Radius →=Radius.zero` | — |
| `BorderRadiusGeometry.vertical` | `F L88C3` | `n top Radius →=Radius.zero` · `n bottom Radius →=Radius.zero` | — |
| `BorderRadiusGeometry.subtract` | `M L104C3` | `P other BorderRadiusGeometry` | — |
| `BorderRadiusGeometry.add` | `M L133C3` | `P other BorderRadiusGeometry` | — |
| `BorderRadiusGeometry.-` | `Ma L157C3` | — | — |
| `BorderRadiusGeometry.*` | `Ma L164C3` | `P other double` | — |
| `BorderRadiusGeometry./` | `Ma L169C3` | `P other double` | — |
| `BorderRadiusGeometry.~/` | `Ma L174C3` | `P other double` | — |
| `BorderRadiusGeometry.%` | `Ma L182C3` | `P other double` | — |
| `BorderRadiusGeometry.lerp` | `Ms L190C3` | `P a BorderRadiusGeometry?` · `P b BorderRadiusGeometry?` · `P t double` | — |
| `BorderRadiusGeometry.resolve` | `Ma L212C3` | `P direction TextDirection?` | — |
| `BorderRadiusGeometry.toString` | `M L223C3` | — | — |
| `BorderRadiusGeometry.==` | `M L312C3` | `P other Object` | — |
| [`BorderSide.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L66) | `C L66C3` | `n color Color =Color(4278190080)` · `n width double =1.0` · `n style BorderStyle =BorderStyle.solid` · `n strokeAlign double =strokeAlignInside→-1.0` | `a74C8` |
| `BorderSide.merge` | `Ms L76C3` | `P a BorderSide` · `P b BorderSide` | `a86C5 a98C5 a99C5` |
| `BorderSide.copyWith` | `M L181C3` | `n color Color?` · `n width double?` · `n style BorderStyle?` · `n strokeAlign double?` | — |
| `BorderSide.scale` | `M L191C3` | `P t double` | — |
| `BorderSide.toPaint` | `M L215C3` | — | — |
| `BorderSide.canMerge` | `Ms L239C3` | `P a BorderSide` · `P b BorderSide` | — |
| `BorderSide.lerp` | `Ms L252C3` | `P a BorderSide` · `P b BorderSide` · `P t double` | — |
| `BorderSide.==` | `M L319C3` | `P other Object` | — |
| `BorderSide.toStringShort` | `M L337C3` | — | — |
| `BorderSide.debugFillProperties` | `M L340C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`BoxBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_border.dart#L68) | `C L68C3` | — | — |
| `BoxBorder.fromLTRB` | `F L72C3` | `n top BorderSide =BorderSide.none` · `n right BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` · `n left BorderSide =BorderSide.none` | — |
| `BoxBorder.all` | `F L82C3` | `n color Color →=Color(4278190080)` · `n width double →=1.0` · `n style BorderStyle →=BorderStyle.solid` · `n strokeAlign double →=BorderSide.strokeAlignInside→-1.0` | — |
| `BoxBorder.fromBorderSide` | `F L88C3` | `P side BorderSide` | — |
| `BoxBorder.symmetric` | `F L91C3` | `n vertical BorderSide →=BorderSide.none` · `n horizontal BorderSide →=BorderSide.none` | — |
| `BoxBorder.fromSTEB` | `F L101C3` | `n top BorderSide =BorderSide.none` · `n start BorderSide =BorderSide.none` · `n end BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` | — |
| `BoxBorder.add` | `M L135C3` | `P other ShapeBorder` · `n reversed bool =false` | — |
| `BoxBorder.lerp` | `Ms L138C3` | `P a BoxBorder?` · `P b BoxBorder?` · `P t double` | — |
| `BoxBorder.getInnerPath` | `M L213C3` | `P rect Rect` · `n textDirection TextDirection?` | `a215C5` |
| `BoxBorder.getOuterPath` | `M L222C3` | `P rect Rect` · `n textDirection TextDirection?` | `a224C5` |
| `BoxBorder.hitTest` | `M L231C3` | `P rect Rect` · `P position Offset` · `n textDirection TextDirection?` | — |
| `BoxBorder.paintInterior` | `M L236C3` | `P canvas Canvas` · `P rect Rect` · `P paint Paint` · `n textDirection TextDirection?` | — |
| `BoxBorder.paint` | `Ma L248C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection? ?` · `n shape BoxShape =BoxShape.rectangle` · `n borderRadius BorderRadius? ?` | — |
| `BoxBorder.paintNonUniformBorder` | `Ms L300C3` | `P canvas Canvas` · `P rect Rect` · `N borderRadius BorderRadius?` · `N textDirection TextDirection?` · `n shape BoxShape =BoxShape.rectangle` · `n top BorderSide =BorderSide.none` · `n right BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` · `n left BorderSide =BorderSide.none` · `N color Color` | `a324C9` |
| [`BoxDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L82) | `C L82C3` | `n color Color?` · `n image DecorationImage?` · `n border BoxBorder?` · `n borderRadius BorderRadiusGeometry?` · `n boxShadow List<BoxShadow>?` · `n gradient Gradient?` · `n backgroundBlendMode BlendMode?` · `n shape BoxShape =BoxShape.rectangle` | `a102C8` |
| `BoxDecoration.copyWith` | `M L108C3` | `n color Color?` · `n image DecorationImage?` · `n border BoxBorder?` · `n borderRadius BorderRadiusGeometry?` · `n boxShadow List<BoxShadow>?` · `n gradient Gradient?` · `n backgroundBlendMode BlendMode?` · `n shape BoxShape?` | — |
| `BoxDecoration.debugAssertIsValid` | `M L132C3` | — | `a134C5` |
| `BoxDecoration.getClipPath` | `M L222C3` | `P rect Rect` · `P textDirection TextDirection` | — |
| `BoxDecoration.scale` | `M L238C3` | `P factor double` | — |
| `BoxDecoration.lerpFrom` | `M L254C3` | `P a Decoration?` · `P t double` | — |
| `BoxDecoration.lerpTo` | `M L261C3` | `P b Decoration?` · `P t double` | — |
| `BoxDecoration.lerp` | `Ms L268C3` | `P a BoxDecoration?` · `P b BoxDecoration?` · `P t double` | — |
| `BoxDecoration.==` | `M L318C3` | `P other Object` | — |
| `BoxDecoration.debugFillProperties` | `M L349C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `BoxDecoration.hitTest` | `M L374C3` | `P size Size` · `P position Offset` · `n textDirection TextDirection?` | `a376C5` |
| `BoxDecoration.createBoxPainter` | `M L393C3` | `p onChanged VoidCallback void Function()? F001` | `a395C5` |
| [`BoxPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration.dart#L210) | `C L210C3` | `p onChanged VoidCallback void Function()? F001` | — |
| `BoxPainter.paint` | `Ma L214C3` | `P canvas Canvas` · `P offset Offset` · `P configuration ImageConfiguration` | — |
| `BoxPainter.dispose` | `M L250C3` | — | — |
| [`BoxShadow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_shadow.dart#L33) | `C L33C3` | `n color Color ↑=Color(4278190080)` · `n offset Offset ↑=Offset.zero` · `n blurRadius double ↑=0.0` · `n spreadRadius double =0.0` · `n blurStyle BlurStyle =BlurStyle.normal` | — |
| `BoxShadow.toPaint` | `M L56C3` | — | `a73C5` |
| `BoxShadow.scale` | `M L82C3` | `P factor double` | — |
| `BoxShadow.copyWith` | `M L95C3` | `n color Color?` · `n offset Offset?` · `n blurRadius double?` · `n spreadRadius double?` · `n blurStyle BlurStyle?` | — |
| `BoxShadow.lerp` | `Ms L113C3` | `P a BoxShadow?` · `P b BoxShadow?` · `P t double` | — |
| `BoxShadow.lerpList` | `Ms L139C3` | `P a List<BoxShadow>?` · `P b List<BoxShadow>?` · `P t double` | — |
| `BoxShadow.==` | `M L158C3` | `P other Object` | — |
| `BoxShadow.toString` | `M L177C3` | — | — |

## painting · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`CircleBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/circle_border.dart#L38) | `C L38C3` | `n side BorderSide ↑=BorderSide.none` · `n eccentricity double =0.0` | `a40C7 a44C7` |
| `CircleBorder.scale` | `M L55C3` | `P t double` | — |
| `CircleBorder.lerpFrom` | `M L58C3` | `P a ShapeBorder?` · `P t double` | — |
| `CircleBorder.lerpTo` | `M L69C3` | `P b ShapeBorder?` · `P t double` | — |
| `CircleBorder.getInnerPath` | `M L80C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `CircleBorder.getOuterPath` | `M L85C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `CircleBorder.hitTest` | `M L90C3` | `P rect Rect` · `P position Offset` · `n textDirection TextDirection?` | — |
| `CircleBorder.paintInterior` | `M L99C3` | `P canvas Canvas` · `P rect Rect` · `P paint Paint` · `n textDirection TextDirection?` | — |
| `CircleBorder.copyWith` | `M L111C3` | `n side BorderSide?` · `n eccentricity double?` | — |
| `CircleBorder.paint` | `M L116C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `CircleBorder.==` | `M L148C3` | `P other Object` | — |
| `CircleBorder.toString` | `M L159C3` | — | — |
| [`CircularNotchedRectangle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/notched_shapes.dart#L43) | `C L43C3` | `n inverted bool =false` | — |
| `CircularNotchedRectangle.getOuterPath` | `M L52C3` | `P host Rect` · `P guest Rect?` | — |
| [`ClipContext.clipPathAndPaint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/clip.dart#L40) | `M L40C3` | `P path Path` · `P clipBehavior Clip` · `P bounds Rect` · `P painter VoidCallback void Function() F003` | — |
| `ClipContext.clipRRectAndPaint` | `M L53C3` | `P rrect RRect` · `P clipBehavior Clip` · `P bounds Rect` · `P painter VoidCallback void Function() F003` | — |
| `ClipContext.clipRSuperellipseAndPaint` | `M L66C3` | `P rse RSuperellipse` · `P clipBehavior Clip` · `P bounds Rect` · `P painter VoidCallback void Function() F003` | — |
| `ClipContext.clipRectAndPaint` | `M L85C3` | `P rect Rect` · `P clipBehavior Clip` · `P bounds Rect` · `P painter VoidCallback void Function() F003` | — |
| [`ColorProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L502) | `C L502C3` | `P name String` · `P value Color?` · `n showName bool ↑=true` · `n defaultValue Object? ↑=kNoDefaultValue` · `n style DiagnosticsTreeStyle ↑=DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `ColorProperty.toJsonMap` | `M L512C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| [`ColorSwatch.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L421) | `C L421C3` | `P primary int` · `P _swatch Map<T, Color>` | — |
| `ColorSwatch.[]` | `M L432C3` | `P key T` | — |
| `ColorSwatch.==` | `M L438C3` | `P other Object` | — |
| `ColorSwatch.toString` | `M L452C3` | — | — |
| `ColorSwatch.lerp` | `Ms L456C3` | `P a ColorSwatch<T>?` · `P b ColorSwatch<T>?` · `P t double` | — |
| [`combineSemanticsInfo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart#L125) | `T L125C1` | `P infoList List<InlineSpanSemanticsInformation>` | — |
| [`ContinuousRectangleBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/continuous_rectangle_border.dart#L39) | `C L39C3` | `n side BorderSide ↑=BorderSide.none` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` | — |
| `ContinuousRectangleBorder.scale` | `M L51C3` | `P t double` | — |
| `ContinuousRectangleBorder.lerpFrom` | `M L56C3` | `P a ShapeBorder?` · `P t double` | — |
| `ContinuousRectangleBorder.lerpTo` | `M L67C3` | `P b ShapeBorder?` · `P t double` | — |
| `ContinuousRectangleBorder.getInnerPath` | `M L110C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `ContinuousRectangleBorder.getOuterPath` | `M L115C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `ContinuousRectangleBorder.copyWith` | `M L120C3` | `n side BorderSide?` · `n borderRadius BorderRadiusGeometry?` | — |
| `ContinuousRectangleBorder.paint` | `M L128C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `ContinuousRectangleBorder.==` | `M L141C3` | `P other Object` | — |
| `ContinuousRectangleBorder.toString` | `M L154C3` | — | — |

## painting · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugAssertAllPaintingVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/debug.dart#L187) | `T L187C1` | `P reason String` · `n debugDisableShadowsOverride bool =false` | `a+199C3 t!+205C7` |
| [`debugCheckCanResolveTextDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/debug.dart#L238) | `T L238C1` | `P direction TextDirection?` · `P target String` | `a+249C3 t!+251C7` |
| [`debugDescribeTransform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/matrix_utils.dart#L612) | `T L612C1` | `P transform Matrix4?` | — |
| [`debugFlushLastFrameImageSizeInfo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L510) | `Tt L510C1` | — | `a+515C3` |
| [`debugRestoreHttpRequestFactory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_web.dart#L37) | `Ttu L37C1` | — | — |
| [`debugRestoreImgElementFactory`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_web.dart#L53) | `Ttu L53C1` | — | — |
| [`decodeImageFromList`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_decoder.dart#L13) | `T L13C1` | `P bytes Uint8List` | — |
| [`Decoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration.dart#L34) | `C L34C3` | — | — |
| `Decoration.toStringShort` | `M L38C3` | — | — |
| `Decoration.debugAssertIsValid` | `M L41C3` | — | — |
| `Decoration.lerpFrom` | `Mp L74C3` | `P a Decoration?` · `P t double` | — |
| `Decoration.lerpTo` | `Mp L102C3` | `P b Decoration?` · `P t double` | — |
| `Decoration.lerp` | `Ms L131C3` | `P a Decoration?` · `P b Decoration?` · `P t double` | — |
| `Decoration.hitTest` | `M L159C3` | `P size Size` · `P position Offset` · `n textDirection TextDirection?` | — |
| `Decoration.createBoxPainter` | `Ma L176C3` | `p onChanged VoidCallback void Function() F003 ?` | — |
| `Decoration.getClipPath` | `M L184C3` | `P rect Rect` · `P textDirection TextDirection` | `t195C5` |
| [`DecorationImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L49) | `C L49C3` | `N image ImageProvider<Object>` · `n placeholder ImageProvider<Object>?` · `n onError ImageErrorListener void Function(Object, StackTrace?)? F008` · `n colorFilter ColorFilter?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n centerSlice Rect?` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n matchTextDirection bool =false` · `n scale double =1.0` · `n opacity double =1.0` · `n filterQuality FilterQuality =FilterQuality.medium` · `n invertColors bool =false` · `n isAntiAlias bool =false` | — |
| `DecorationImage.createPainter` | `M L189C3` | `P onChanged VoidCallback void Function() F003` | — |
| `DecorationImage.==` | `M L198C3` | `P other Object` | — |
| `DecorationImage.toString` | `M L239C3` | — | — |
| `DecorationImage.lerp` | `Ms L262C3` | `P a DecorationImage?` · `P b DecorationImage?` · `P t double` | — |
| [`DecorationImagePainter.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L297) | `Ma L297C3` | `P canvas Canvas` · `P rect Rect` · `P clipPath Path?` · `P configuration ImageConfiguration` · `n blend double =1.0` · `n blendMode BlendMode =BlendMode.srcOver` | — |
| `DecorationImagePainter.dispose` | `Ma L327C3` | — | — |

## painting · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`EdgeInsets.fromLTRB`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart#L391) | `C L391C3` | `P left double` · `P top double` · `P right double` · `P bottom double` | — |
| `EdgeInsets.all` | `C L394C3` | `P value double` | — |
| `EdgeInsets.only` | `C L406C3` | `n left double =0.0` · `n top double =0.0` · `n right double =0.0` · `n bottom double =0.0` | — |
| `EdgeInsets.symmetric` | `C L418C3` | `n vertical double =0.0` · `n horizontal double =0.0` | — |
| `EdgeInsets.fromViewPadding` | `C L434C3` | `P padding ViewPadding` · `P devicePixelRatio double` | — |
| `EdgeInsets.fromWindowPadding` | `Fd L446C3` | `P padding ViewPadding` · `P devicePixelRatio double` | — |
| `EdgeInsets.inflateRect` | `M L509C3` | `P rect Rect` | — |
| `EdgeInsets.deflateRect` | `M L528C3` | `P rect Rect` | — |
| `EdgeInsets.inflateRRect` | `M L550C3` | `P rect RRect` | — |
| `EdgeInsets.deflateRRect` | `M L579C3` | `P rect RRect` | — |
| `EdgeInsets.subtract` | `M L610C3` | `P other EdgeInsetsGeometry` | — |
| `EdgeInsets.add` | `M L618C3` | `P other EdgeInsetsGeometry` | — |
| `EdgeInsets.clamp` | `M L626C3` | `P min EdgeInsetsGeometry` · `P max EdgeInsetsGeometry` | — |
| `EdgeInsets.-` | `M L636C3` | `P other EdgeInsets` | — |
| `EdgeInsets.+` | `M L646C3` | `P other EdgeInsets` | — |
| `EdgeInsets.-` | `M L656C3` | — | — |
| `EdgeInsets.*` | `M L664C3` | `P other double` | — |
| `EdgeInsets./` | `M L670C3` | `P other double` | — |
| `EdgeInsets.~/` | `M L676C3` | `P other double` | — |
| `EdgeInsets.%` | `M L687C3` | `P other double` | — |
| `EdgeInsets.lerp` | `Ms L693C3` | `P a EdgeInsets?` · `P b EdgeInsets?` · `P t double` | — |
| `EdgeInsets.resolve` | `M L716C3` | `P direction TextDirection?` | — |
| `EdgeInsets.copyWith` | `M L719C3` | `n left double?` · `n top double?` · `n right double?` · `n bottom double?` | — |
| [`EdgeInsetsDirectional.fromSTEB`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart#L743) | `C L743C3` | `P start double` · `P top double` · `P end double` · `P bottom double` | — |
| `EdgeInsetsDirectional.only` | `C L746C3` | `n start double =0.0` · `n top double =0.0` · `n end double =0.0` · `n bottom double =0.0` | — |
| `EdgeInsetsDirectional.symmetric` | `C L763C3` | `n horizontal double =0.0` · `n vertical double =0.0` | — |
| `EdgeInsetsDirectional.all` | `C L782C3` | `P value double` | — |
| `EdgeInsetsDirectional.subtract` | `M L855C3` | `P other EdgeInsetsGeometry` | — |
| `EdgeInsetsDirectional.add` | `M L863C3` | `P other EdgeInsetsGeometry` | — |
| `EdgeInsetsDirectional.-` | `M L871C3` | `P other EdgeInsetsDirectional` | — |
| `EdgeInsetsDirectional.+` | `M L881C3` | `P other EdgeInsetsDirectional` | — |
| `EdgeInsetsDirectional.-` | `M L891C3` | — | — |
| `EdgeInsetsDirectional.*` | `M L899C3` | `P other double` | — |
| `EdgeInsetsDirectional./` | `M L905C3` | `P other double` | — |
| `EdgeInsetsDirectional.~/` | `M L911C3` | `P other double` | — |
| `EdgeInsetsDirectional.%` | `M L922C3` | `P other double` | — |
| `EdgeInsetsDirectional.lerp` | `Ms L928C3` | `P a EdgeInsetsDirectional?` · `P b EdgeInsetsDirectional?` · `P t double` | — |
| `EdgeInsetsDirectional.resolve` | `M L955C3` | `P direction TextDirection?` | `a957C5` |
| `EdgeInsetsDirectional.copyWith` | `M L964C3` | `n start double?` · `n top double?` · `n end double?` · `n bottom double?` | — |
| [`EdgeInsetsGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart#L32) | `C L32C3` | — | — |
| `EdgeInsetsGeometry.all` | `F L36C3` | `P value double` | — |
| `EdgeInsetsGeometry.only` | `F L39C3` | `n left double →=0.0` · `n right double →=0.0` · `n top double →=0.0` · `n bottom double →=0.0` | — |
| `EdgeInsetsGeometry.directional` | `F L43C3` | `n start double →=0.0` · `n end double →=0.0` · `n top double →=0.0` · `n bottom double →=0.0` | — |
| `EdgeInsetsGeometry.symmetric` | `F L51C3` | `n vertical double →=0.0` · `n horizontal double →=0.0` | — |
| `EdgeInsetsGeometry.fromLTRB` | `F L55C3` | `P left double` · `P top double` · `P right double` · `P bottom double` | — |
| `EdgeInsetsGeometry.fromViewPadding` | `F L59C3` | `P padding ViewPadding` · `P devicePixelRatio double` | — |
| `EdgeInsetsGeometry.fromSTEB` | `F L68C3` | `P start double` · `P top double` · `P end double` · `P bottom double` | — |
| `EdgeInsetsGeometry.along` | `M L111C3` | `P axis Axis` | — |
| `EdgeInsetsGeometry.inflateSize` | `M L126C3` | `P size Size` | — |
| `EdgeInsetsGeometry.deflateSize` | `M L139C3` | `P size Size` | — |
| `EdgeInsetsGeometry.subtract` | `M L155C3` | `P other EdgeInsetsGeometry` | — |
| `EdgeInsetsGeometry.add` | `M L182C3` | `P other EdgeInsetsGeometry` | — |
| `EdgeInsetsGeometry.clamp` | `M L204C3` | `P min EdgeInsetsGeometry` · `P max EdgeInsetsGeometry` | — |
| `EdgeInsetsGeometry.-` | `Ma L217C3` | — | — |
| `EdgeInsetsGeometry.*` | `Ma L224C3` | `P other double` | — |
| `EdgeInsetsGeometry./` | `Ma L229C3` | `P other double` | — |
| `EdgeInsetsGeometry.~/` | `Ma L234C3` | `P other double` | — |
| `EdgeInsetsGeometry.%` | `Ma L242C3` | `P other double` | — |
| `EdgeInsetsGeometry.lerp` | `Ms L250C3` | `P a EdgeInsetsGeometry?` · `P b EdgeInsetsGeometry?` · `P t double` | — |
| `EdgeInsetsGeometry.resolve` | `Ma L288C3` | `P direction TextDirection?` | — |
| `EdgeInsetsGeometry.toString` | `M L299C3` | — | — |
| `EdgeInsetsGeometry.==` | `M L330C3` | `P other Object` | — |
| [`ExactAssetImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1854) | `C L1854C3` | `P assetName String` · `n scale double =1.0` · `n bundle AssetBundle?` · `n package String?` | — |
| `ExactAssetImage.obtainKey` | `M L1889C3` | `P configuration ImageConfiguration` | — |
| `ExactAssetImage.==` | `M L1900C3` | `P other Object` | — |
| `ExactAssetImage.toString` | `M L1914C3` | — | — |

## painting · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FileImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1633) | `C L1633C3` | `P file File` · `n scale double =1.0` | — |
| `FileImage.obtainKey` | `M L1642C3` | `P configuration ImageConfiguration` | — |
| `FileImage.loadBuffer` | `M L1647C3` | `P key FileImage` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | — |
| `FileImage.loadImage` | `Mp L1657C3` | `P key FileImage` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| `FileImage.==` | `M L1685C3` | `P other Object` | — |
| `FileImage.toString` | `M L1696C3` | — | — |
| [`FittedSizes.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_fit.dart#L84) | `C L84C3` | `P source Size` · `P destination Size` | — |
| [`flipAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L142) | `T L142C1` | `P direction Axis` | — |
| [`flipAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L302) | `T L302C1` | `P axisDirection AxisDirection` | — |
| [`FlutterLogoDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/flutter_logo.dart#L40) | <a id="args-flutterlogodecoration"></a> `C L40C3` | `n textColor Color =Color(4285887861)` · `n style FlutterLogoStyle =FlutterLogoStyle.markOnly` · `n margin EdgeInsets =EdgeInsets.zero` | — |
| `FlutterLogoDecoration.debugAssertIsValid` | `M L87C3` | — | `a89C5` |
| `FlutterLogoDecoration.lerp` | `Ms L96C3` | `P a FlutterLogoDecoration?` · `P b FlutterLogoDecoration?` · `P t double` | `a110C5 a111C5` |
| `FlutterLogoDecoration.lerpFrom` | `M L148C3` | `P a Decoration?` · `P t double` | `a150C5 a152C7` |
| `FlutterLogoDecoration.lerpTo` | `M L158C3` | `P b Decoration?` · `P t double` | `a160C5 a162C7` |
| `FlutterLogoDecoration.hitTest` | `M L168C3` | `P size Size` · `P position Offset` · `n textDirection TextDirection?` | — |
| `FlutterLogoDecoration.createBoxPainter` | `M L172C3` | `p onChanged VoidCallback void Function()? F001` | `a174C5` |
| `FlutterLogoDecoration.getClipPath` | `M L178C3` | `P rect Rect` · `P textDirection TextDirection` | — |
| `FlutterLogoDecoration.==` | `M L183C3` | `P other Object` | `a185C5` |
| `FlutterLogoDecoration.debugFillProperties` | `M L201C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FractionalOffset.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/fractional_offset.dart#L55) | `C L55C3` | `P dx double` · `P dy double` | — |
| `FractionalOffset.fromOffsetAndSize` | `F L58C3` | `P offset Offset` · `P size Size` | — |
| `FractionalOffset.fromOffsetAndRect` | `F L66C3` | `P offset Offset` · `P rect Rect` | — |
| `FractionalOffset.-` | `M L123C3` | `P other Alignment` | — |
| `FractionalOffset.+` | `M L131C3` | `P other Alignment` | — |
| `FractionalOffset.-` | `M L139C3` | — | — |
| `FractionalOffset.*` | `M L144C3` | `P other double` | — |
| `FractionalOffset./` | `M L149C3` | `P other double` | — |
| `FractionalOffset.~/` | `M L154C3` | `P other double` | — |
| `FractionalOffset.%` | `M L159C3` | `P other double` | — |
| `FractionalOffset.lerp` | `Ms L164C3` | `P a FractionalOffset?` · `P b FractionalOffset?` · `P t double` | — |
| `FractionalOffset.toString` | `M L182C3` | — | — |

## painting · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Gradient.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L158) | `C L158C3` | `N colors List<Color>` · `n stops List<double>?` · `n transform GradientTransform?` | — |
| `Gradient.createShader` | `Ma L216C3` | `P rect Rect` · `n textDirection TextDirection? ?` | — |
| `Gradient.scale` | `Ma L227C3` | `P factor double` | — |
| `Gradient.withOpacity` | `Ma L238C3` | `P opacity double` | — |
| `Gradient.fromColor` | `M L241C3` | `P color Color` | — |
| `Gradient.lerpFrom` | `Mp L261C3` | `P a Gradient?` · `P t double` | — |
| `Gradient.lerpTo` | `Mp L292C3` | `P b Gradient?` · `P t double` | — |
| `Gradient.lerp` | `Ms L324C3` | `P a Gradient?` · `P b Gradient?` · `P t double` | `a346C5` |
| [`GradientRotation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L106) | `C L106C3` | `P radians double` | — |
| `GradientRotation.transform` | `M L114C3` | `P bounds Rect` · `n textDirection TextDirection?` | — |
| `GradientRotation.==` | `M L127C3` | `P other Object` | — |
| `GradientRotation.toString` | `M L141C3` | — | — |
| [`GradientTransform.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L77) | `C L77C3` | — | — |
| `GradientTransform.transform` | `Ma L81C3` | `P bounds Rect` · `n textDirection TextDirection? ?` | — |

## painting · H

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`HSLColor.fromAHSL`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L247) | `C L247C3` | `P alpha double` · `P hue double` · `P saturation double` · `P lightness double` | `a252C7 a253C7 a254C7 a255C7 a256C7 a257C7 a258C7 a259C7` |
| `HSLColor.fromColor` | `F L261C3` | `P color Color` | — |
| `HSLColor.withAlpha` | `M L308C3` | `P alpha double` | — |
| `HSLColor.withHue` | `M L314C3` | `P hue double` | — |
| `HSLColor.withSaturation` | `M L320C3` | `P saturation double` | — |
| `HSLColor.withLightness` | `M L326C3` | `P lightness double` | — |
| `HSLColor.toColor` | `M L332C3` | — | — |
| `HSLColor.lerp` | `Ms L345C3` | `P a HSLColor?` · `P b HSLColor?` · `P t double` | — |
| `HSLColor.==` | `M L389C3` | `P other Object` | — |
| `HSLColor.toString` | `M L404C3` | — | — |
| [`HSVColor.fromAHSV`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L79) | `C L79C3` | `P alpha double` · `P hue double` · `P saturation double` · `P value double` | `a84C7 a85C7 a86C7 a87C7 a88C7 a89C7 a90C7 a91C7` |
| `HSVColor.fromColor` | `F L93C3` | `P color Color` | — |
| `HSVColor.withAlpha` | `M L135C3` | `P alpha double` | — |
| `HSVColor.withHue` | `M L141C3` | `P hue double` | — |
| `HSVColor.withSaturation` | `M L147C3` | `P saturation double` | — |
| `HSVColor.withValue` | `M L153C3` | `P value double` | — |
| `HSVColor.toColor` | `M L159C3` | — | — |
| `HSVColor.lerp` | `Ms L172C3` | `P a HSVColor?` · `P b HSVColor?` · `P t double` | — |
| `HSVColor.==` | `M L206C3` | `P other Object` | — |
| `HSVColor.toString` | `M L221C3` | — | — |

## painting · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ImageCache.clear`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L172) | `M L172C3` | — | — |
| `ImageCache.evict` | `M L208C3` | `P key Object` · `n includeLive bool =true` | — |
| `ImageCache.putIfAbsent` | `M L309C3` | `P key Object` · `P loader ImageStreamCompleter Function() F207` · `n onError ImageErrorListener void Function(Object, StackTrace?)? F008` | — |
| `ImageCache.statusForKey` | `M L446C3` | `P key Object` | — |
| `ImageCache.containsKey` | `M L455C3` | `P key Object` | — |
| `ImageCache.clearLiveImages` | `M L470C3` | — | — |
| [`ImageCacheStatus.==`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L569) | `M L569C3` | `P other Object` | — |
| `ImageCacheStatus.toString` | `M L583C3` | — | — |
| [`ImageChunkEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L285) | `C L285C3` | `N cumulativeBytesLoaded int` · `N expectedTotalBytes int?` | `a287C7 a288C7` |
| `ImageChunkEvent.debugFillProperties` | `M L306C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ImageConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L48) | `C L48C3` | `n bundle AssetBundle?` · `n devicePixelRatio double?` · `n locale Locale?` · `n textDirection TextDirection?` · `n size Size?` · `n platform TargetPlatform?` | — |
| `ImageConfiguration.copyWith` | `M L61C3` | `n bundle AssetBundle?` · `n devicePixelRatio double?` · `n locale Locale?` · `n textDirection TextDirection?` · `n size Size?` · `n platform TargetPlatform?` | — |
| `ImageConfiguration.==` | `M L110C3` | `P other Object` | — |
| `ImageConfiguration.toString` | `M L127C3` | — | — |
| [`ImageInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L40) | `C L40C3` | `N image Image` · `n scale double =1.0` · `n debugLabel String?` | `a46C5` |
| `ImageInfo.clone` | `M L49C3` | — | — |
| `ImageInfo.isCloneOf` | `M L65C3` | `P other ImageInfo` | — |
| `ImageInfo.dispose` | `M L131C3` | — | `a136C5 a137C5` |
| `ImageInfo.toString` | `M L141C3` | — | — |
| `ImageInfo.==` | `M L148C3` | `P other Object` | — |
| [`ImageProvider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L361) | `C L361C3` | — | — |
| `ImageProvider.resolve` | `M L365C3` | `P configuration ImageConfiguration` | `a+389C9` |
| `ImageProvider.createStream` | `Mp L412C3` | `P configuration ImageConfiguration` | — |
| `ImageProvider.obtainCacheStatus` | `M L422C3` | `N configuration ImageConfiguration` · `n handleError ImageErrorListener void Function(Object, StackTrace?)? F008` | `a+446C11` |
| `ImageProvider.resolveStreamForKey` | `Mp L512C3` | `P configuration ImageConfiguration` · `P stream ImageStream` · `P key T` · `P handleError ImageErrorListener void Function(Object, StackTrace?) F106` | `a545C7` |
| `ImageProvider.evict` | `M L572C3` | `n cache ImageCache?` · `n configuration ImageConfiguration =ImageConfiguration.empty` | — |
| `ImageProvider.obtainKey` | `Ma L625C3` | `P configuration ImageConfiguration` | — |
| `ImageProvider.loadBuffer` | `Mpd L640C3` | `P key T` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | — |
| `ImageProvider.loadImage` | `Mp L660C3` | `P key T` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| `ImageProvider.toString` | `M L680C3` | — | — |
| [`ImageSizeInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/debug.dart#L71) | `C L71C3` | `n source String?` · `N displaySize Size` · `N imageSize Size` | — |
| `ImageSizeInfo.toJson` | `M L101C3` | — | — |
| `ImageSizeInfo.==` | `M L112C3` | `P other Object` | — |
| `ImageSizeInfo.toString` | `M L126C3` | — | — |
| [`ImageStream.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L336) | `C L336C3` | — | — |
| `ImageStream.setCompleter` | `M L349C3` | `P value ImageStreamCompleter` | `a358C5` |
| `ImageStream.addListener` | `M L369C3` | `P listener ImageStreamListener` | — |
| `ImageStream.removeListener` | `M L398C3` | `P listener ImageStreamListener` | `a406C5` |
| `ImageStream.debugFillProperties` | `M L428C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ImageStreamCompleter.addListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L538) | `M L538C3` | `P listener ImageStreamListener` | — |
| `ImageStreamCompleter.addEphemeralErrorListener` | `M L588C3` | `P listener ImageErrorListener void Function(Object, StackTrace?) F106` | — |
| `ImageStreamCompleter.keepAlive` | `M L642C3` | — | — |
| `ImageStreamCompleter.removeListener` | `M L655C3` | `P listener ImageStreamListener` | — |
| `ImageStreamCompleter.onDisposed` | `Mp L682C3` | — | — |
| `ImageStreamCompleter.maybeDispose` | `M L690C3` | — | — |
| `ImageStreamCompleter.addOnLastListenerRemovedCallback` | `M L729C3` | `P callback VoidCallback void Function() F003` | — |
| `ImageStreamCompleter.removeOnLastListenerRemovedCallback` | `M L738C3` | `P callback VoidCallback void Function() F003` | — |
| `ImageStreamCompleter.setImage` | `Mp L745C3` | `P image ImageInfo` | — |
| `ImageStreamCompleter.reportError` | `M L773C3` | `n context DiagnosticsNode?` · `N exception Object` · `n stack StackTrace?` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` · `n silent bool =false` | — |
| `ImageStreamCompleter.reportImageChunkEvent` | `Mp L861C3` | `P event ImageChunkEvent` | — |
| `ImageStreamCompleter.debugFillProperties` | `M L879C3` | `P description DiagnosticPropertiesBuilder` | — |
| [`ImageStreamCompleterHandle.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L469) | `M L469C3` | — | `a474C5 a475C5 a476C5 a481C5` |
| [`ImageStreamListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L172) | `C L172C3` | `P onImage ImageListener void Function(ImageInfo, bool) F305` · `n onChunk ImageChunkListener void Function(ImageChunkEvent)? F304` · `n onError ImageErrorListener void Function(Object, StackTrace?)? F008` · `n reportErrors bool =true` | — |
| `ImageStreamListener.==` | `M L234C3` | `P other Object` | — |
| [`InlineSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart#L220) | `C L220C3` | `n style TextStyle?` | — |
| `InlineSpan.build` | `Ma L229C3` | `P builder ParagraphBuilder` · `n textScaler TextScaler =TextScaler.noScaling` · `n dimensions List<PlaceholderDimensions>? ?` | — |
| `InlineSpan.visitChildren` | `Ma L247C3` | `P visitor InlineSpanVisitor bool Function(InlineSpan) F047` | — |
| `InlineSpan.visitDirectChildren` | `Ma L260C3` | `P visitor InlineSpanVisitor bool Function(InlineSpan) F047` | — |
| `InlineSpan.getSpanForPosition` | `M L277C3` | `P position TextPosition` | `a279C5` |
| `InlineSpan.getSpanForPositionVisitor` | `Map L289C3` | `P position TextPosition` · `P offset Accumulator` | — |
| `InlineSpan.toPlainText` | `M L300C3` | `n includeSemanticsLabels bool =true` · `n includePlaceholders bool =true` | — |
| `InlineSpan.getSemanticsInformation` | `M L318C3` | — | — |
| `InlineSpan.computeSemanticsInformation` | `Map L329C3` | `P collector List<InlineSpanSemanticsInformation>` | — |
| `InlineSpan.computeToPlainText` | `Map L340C3` | `P buffer StringBuffer` · `n includeSemanticsLabels bool =true` · `n includePlaceholders bool =true` | — |
| `InlineSpan.codeUnitAt` | `M L361C3` | `P index int` | — |
| `InlineSpan.codeUnitAtVisitor` | `Map L379C3` | `P index int` · `P offset Accumulator` | — |
| `InlineSpan.debugAssertIsValid` | `M L390C3` | — | — |
| `InlineSpan.compareTo` | `Ma L400C3` | `P other InlineSpan` | — |
| `InlineSpan.==` | `M L411C3` | `P other Object` | — |
| `InlineSpan.debugFillProperties` | `M L425C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`InlineSpanSemanticsInformation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart#L59) | `C L59C3` | `P text String` · `n isPlaceholder bool =false` · `n semanticsLabel String?` · `n semanticsIdentifier String?` · `n stringAttributes List<StringAttribute> =list[]` · `n recognizer GestureRecognizer?` | `a71C8` |
| `InlineSpanSemanticsInformation.==` | `M L105C3` | `P other Object` | — |
| `InlineSpanSemanticsInformation.toString` | `M L120C3` | — | — |

## painting · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`lerpFontVariations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L1690) | `T L1690C1` | `P a List<FontVariation>?` · `P b List<FontVariation>?` · `P t double` | `a+1744C3` |
| [`LinearBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/linear_border.dart#L141) | `C L141C3` | `n side BorderSide ↑=BorderSide.none` · `n start LinearBorderEdge?` · `n end LinearBorderEdge?` · `n top LinearBorderEdge?` · `n bottom LinearBorderEdge?` | — |
| `LinearBorder.start` | `C L144C3` | `n side BorderSide ↑=BorderSide.none` · `n alignment double =0.0` · `n size double =1.0` | — |
| `LinearBorder.end` | `C L152C3` | `n side BorderSide ↑=BorderSide.none` · `n alignment double =0.0` · `n size double =1.0` | — |
| `LinearBorder.top` | `C L160C3` | `n side BorderSide ↑=BorderSide.none` · `n alignment double =0.0` · `n size double =1.0` | — |
| `LinearBorder.bottom` | `C L167C3` | `n side BorderSide ↑=BorderSide.none` · `n alignment double =0.0` · `n size double =1.0` | — |
| `LinearBorder.scale` | `M L191C3` | `P t double` | — |
| `LinearBorder.lerpFrom` | `M L207C3` | `P a ShapeBorder?` · `P t double` | — |
| `LinearBorder.lerpTo` | `M L221C3` | `P b ShapeBorder?` · `P t double` | — |
| `LinearBorder.copyWith` | `M L235C3` | `n side BorderSide?` · `n start LinearBorderEdge?` · `n end LinearBorderEdge?` · `n top LinearBorderEdge?` · `n bottom LinearBorderEdge?` | — |
| `LinearBorder.getInnerPath` | `M L254C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `LinearBorder.getOuterPath` | `M L260C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `LinearBorder.paint` | `M L265C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `LinearBorder.==` | `M L339C3` | `P other Object` | — |
| `LinearBorder.toString` | `M L358C3` | — | — |
| [`LinearBorderEdge.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/linear_border.dart#L34) | `C L34C3` | `n size double =1.0` · `n alignment double =0.0` | `a39C7` |
| `LinearBorderEdge.lerp` | `Ms L56C3` | `P a LinearBorderEdge?` · `P b LinearBorderEdge?` · `P t double` | — |
| `LinearBorderEdge.==` | `M L76C3` | `P other Object` | — |
| `LinearBorderEdge.toString` | `M L90C3` | — | — |
| [`LinearGradient.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L398) | `C L398C3` | `n begin AlignmentGeometry =Alignment.centerLeft` · `n end AlignmentGeometry =Alignment.centerRight` · `N colors List<Color>` · `n stops List<double>? ↑∅` · `n tileMode TileMode =TileMode.clamp` · `n transform GradientTransform? ↑∅` | — |
| `LinearGradient.createShader` | `M L451C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `LinearGradient.scale` | `M L463C3` | `P factor double` | — |
| `LinearGradient.fromColor` | `M L479C3` | `P color Color` | — |
| `LinearGradient.lerpFrom` | `M L491C3` | `P a Gradient?` · `P t double` | — |
| `LinearGradient.lerpTo` | `M L499C3` | `P b Gradient?` · `P t double` | — |
| `LinearGradient.lerp` | `Ms L507C3` | `P a LinearGradient?` · `P b LinearGradient?` · `P t double` | — |
| `LinearGradient.==` | `M L553C3` | `P other Object` | — |
| `LinearGradient.toString` | `M L580C3` | — | — |
| `LinearGradient.withOpacity` | `M L594C3` | `P opacity double` | — |

## painting · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MatrixUtils.getAsTranslation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/matrix_utils.dart#L15) | `Ms L15C3` | `P transform Matrix4` | — |
| `MatrixUtils.getAsScale` | `Ms L45C3` | `P transform Matrix4` | — |
| `MatrixUtils.multiplyInPlace` | `Ms L77C3` | `P a Matrix4` · `P b Matrix4` | — |
| `MatrixUtils.matrixEquals` | `Ms L136C3` | `P a Matrix4?` · `P b Matrix4?` | `a142C5` |
| `MatrixUtils.isIdentity` | `Ms L167C3` | `P a Matrix4` | — |
| `MatrixUtils.transformPoint` | `Ms L195C3` | `P transform Matrix4` · `P point Offset` | — |
| `MatrixUtils.transformRect` | `Ms L267C3` | `P transform Matrix4` · `P rect Rect` | — |
| `MatrixUtils.inverseTransformRect` | `Ms L503C3` | `P transform Matrix4` · `P rect Rect` | — |
| `MatrixUtils.createCylindricalProjectionTransform` | `Ms L521C3` | `N radius double` · `N angle double` · `n perspective double =0.001` · `n orientation Axis =Axis.vertical` | `a559C5` |
| `MatrixUtils.forceToPoint` | `Ms L598C3` | `P offset Offset` | — |
| [`MemoryImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1715) | `C L1715C3` | `P bytes Uint8List` · `n scale double =1.0` | — |
| `MemoryImage.obtainKey` | `M L1736C3` | `P configuration ImageConfiguration` | — |
| `MemoryImage.loadBuffer` | `M L1741C3` | `P key MemoryImage` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | `a1743C5` |
| `MemoryImage.loadImage` | `M L1751C3` | `P key MemoryImage` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| `MemoryImage.==` | `M L1765C3` | `P other Object` | — |
| `MemoryImage.toString` | `M L1776C3` | — | — |
| [`MultiFrameImageStreamCompleter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L980) | `C L980C3` | `N codec Future<Codec>` · `N scale double` · `n debugLabel String?` · `n chunkEvents Stream<ImageChunkEvent>?` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` | — |
| `MultiFrameImageStreamCompleter.addListener` | `M L1164C3` | `P listener ImageStreamListener` | — |
| `MultiFrameImageStreamCompleter.removeListener` | `M L1172C3` | `P listener ImageStreamListener` | — |

## painting · N

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`NetworkImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L24) | `Cu L24C3` | `P url String` · `n scale double =1.0` · `n headers Map<String, String>?` · `n webHtmlElementStrategy WebHtmlElementStrategy =WebHtmlElementStrategy.never` | — |
| `NetworkImage.obtainKey` | `Mu L44C3` | `P configuration ImageConfiguration` | — |
| `NetworkImage.loadBuffer` | `Mu L49C3` | `P key NetworkImage` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | — |
| `NetworkImage.loadImage` | `Mu L71C3` | `P key NetworkImage` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| `NetworkImage.==` | `Mu L174C3` | `P other Object` | — |
| `NetworkImage.toString` | `Mu L188C3` | — | — |
| [`NetworkImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_web.dart#L65) | `Cu L65C3` | `P url String` · `n scale double =1.0` · `n headers Map<String, String>?` · `n webHtmlElementStrategy WebHtmlElementStrategy =WebHtmlElementStrategy.never` | — |
| `NetworkImage.obtainKey` | `Mu L85C3` | `P configuration ImageConfiguration` | — |
| `NetworkImage.loadBuffer` | `Mu L90C3` | `P key NetworkImage` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | — |
| `NetworkImage.loadImage` | `Mu L102C3` | `P key NetworkImage` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| `NetworkImage.==` | `Mu L241C3` | `P other Object` | — |
| `NetworkImage.toString` | `Mu L261C3` | — | — |
| [`NetworkImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1579) | `F L1579C3` | `P url String` · `n scale double →=1.0` · `n headers Map<String, String>? →∅` · `n webHtmlElementStrategy WebHtmlElementStrategy →=WebHtmlElementStrategy.never` | — |
| `NetworkImage.loadBuffer` | `Ma L1615C3` | `P key NetworkImage` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | — |
| `NetworkImage.loadImage` | `Ma L1618C3` | `P key NetworkImage` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| [`NetworkImageLoadException.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1924) | `C L1924C3` | `N statusCode int` · `N uri Uri` | — |
| `NetworkImageLoadException.toString` | `M L1938C3` | — | — |
| [`NotchedShape.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/notched_shapes.dart#L24) | `C L24C3` | — | — |
| `NotchedShape.getOuterPath` | `Ma L28C3` | `P host Rect` · `P guest Rect?` | — |

## painting · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`OneFrameImageStreamCompleter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L914) | `C L914C3` | `P image Future<ImageInfo>` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` | — |
| [`OutlinedBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L679) | `C L679C3` | `n side BorderSide =BorderSide.none` | — |
| `OutlinedBorder.copyWith` | `Ma L692C3` | `n side BorderSide? ?` | — |
| `OutlinedBorder.scale` | `Ma L696C3` | `P t double` | — |
| `OutlinedBorder.lerpFrom` | `M L699C3` | `P a ShapeBorder?` · `P t double` | — |
| `OutlinedBorder.lerpTo` | `M L707C3` | `P b ShapeBorder?` · `P t double` | — |
| `OutlinedBorder.lerp` | `Ms L715C3` | `P a OutlinedBorder?` · `P b OutlinedBorder?` · `P t double` | — |
| [`OvalBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/oval_border.dart#L30) | `C L30C3` | `n side BorderSide ↑=BorderSide.none` · `n eccentricity double =1.0` | — |
| `OvalBorder.scale` | `M L33C3` | `P t double` | — |
| `OvalBorder.copyWith` | `M L36C3` | `n side BorderSide?` · `n eccentricity double?` | — |
| `OvalBorder.lerpFrom` | `M L41C3` | `P a ShapeBorder?` · `P t double` | — |
| `OvalBorder.lerpTo` | `M L52C3` | `P b ShapeBorder?` · `P t double` | — |
| `OvalBorder.toString` | `M L63C3` | — | — |

## painting · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`paintBorder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L891) | `T L891C1` | `P canvas Canvas` · `P rect Rect` · `n top BorderSide =BorderSide.none` · `n right BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` · `n left BorderSide =BorderSide.none` | — |
| [`paintImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L521) | `T L521C1` | `N canvas Canvas` · `N rect Rect` · `N image Image` · `n debugImageLabel String?` · `n scale double =1.0` · `n opacity double =1.0` · `n colorFilter ColorFilter?` · `n fit BoxFit?` · `n alignment Alignment =Alignment.center` · `n centerSlice Rect?` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n flipHorizontally bool =false` · `n invertColors bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` · `n isAntiAlias bool =false` · `n blendMode BlendMode =BlendMode.srcOver` | `a+604C3 a+628C3 a+640C5 a+695C5` |
| [`PaintingBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/binding.dart#L25) | `M L25C3` | — | — |
| `PaintingBinding.createImageCache` | `Mp L82C3` | — | — |
| `PaintingBinding.instantiateImageCodecFromBuffer` | `Md L88C3` | `P buffer ImmutableBuffer` · `n cacheWidth int?` · `n cacheHeight int?` · `n allowUpscaling bool =false` | `a119C5 a120C5` |
| `PaintingBinding.instantiateImageCodecWithSize` | `M L129C3` | `P buffer ImmutableBuffer` · `n getTargetSize TargetImageSizeCallback TargetImageSize Function(int, int)? F133` | — |
| `PaintingBinding.evict` | `M L151C3` | `P asset String` | — |
| `PaintingBinding.handleMemoryPressure` | `M L158C3` | — | — |
| `PaintingBinding.handleSystemMessage` | `M L176C3` | `P systemMessage Object` | — |
| [`paintZigZag`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/paint_utilities.dart#L9) | `T L9C1` | `P canvas Canvas` · `P paint Paint` · `P start Offset` · `P end Offset` · `P zigs int` · `P width double` | `a+24C3 a+25C3` |
| [`PlaceholderDimensions.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L76) | `C L76C3` | `N size Size` · `N alignment PlaceholderAlignment` · `n baseline TextBaseline?` · `n baselineOffset double?` | — |
| `PlaceholderDimensions.==` | `M L121C3` | `P other Object` | — |
| `PlaceholderDimensions.toString` | `M L136C3` | — | — |
| [`PlaceholderSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/placeholder_span.dart#L40) | `C L40C3` | `n alignment PlaceholderAlignment =PlaceholderAlignment.bottom` · `n baseline TextBaseline?` · `n style TextStyle? ↑∅` | — |
| `PlaceholderSpan.computeToPlainText` | `M L64C3` | `P buffer StringBuffer` · `n includeSemanticsLabels bool =true` · `n includePlaceholders bool =true` | — |
| `PlaceholderSpan.computeSemanticsInformation` | `M L77C3` | `P collector List<InlineSpanSemanticsInformation>` | — |
| `PlaceholderSpan.debugFillProperties` | `M L82C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `PlaceholderSpan.debugAssertIsValid` | `M L92C3` | — | `a94C5` |
| [`positionDependentBox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/geometry.dart#L14) | `T L14C1` | `N size Size` · `N childSize Size` · `N target Offset` · `N preferBelow bool` · `n verticalOffset double =0.0` · `n margin double =10.0` | — |

## painting · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`RadialGradient.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L677) | `C L677C3` | `n center AlignmentGeometry =Alignment.center` · `n radius double =0.5` · `N colors List<Color>` · `n stops List<double>? ↑∅` · `n tileMode TileMode =TileMode.clamp` · `n focal AlignmentGeometry?` · `n focalRadius double =0.0` · `n transform GradientTransform? ↑∅` | — |
| `RadialGradient.createShader` | `M L753C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `RadialGradient.scale` | `M L767C3` | `P factor double` | — |
| `RadialGradient.fromColor` | `M L785C3` | `P color Color` | — |
| `RadialGradient.lerpFrom` | `M L799C3` | `P a Gradient?` · `P t double` | — |
| `RadialGradient.lerpTo` | `M L807C3` | `P b Gradient?` · `P t double` | — |
| `RadialGradient.lerp` | `Ms L815C3` | `P a RadialGradient?` · `P b RadialGradient?` · `P t double` | — |
| `RadialGradient.==` | `M L863C3` | `P other Object` | — |
| `RadialGradient.toString` | `M L894C3` | — | — |
| `RadialGradient.withOpacity` | `M L910C3` | `P opacity double` | — |
| [`ResizeImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1260) | `C L1260C3` | `P imageProvider ImageProvider<Object>` · `n width int?` · `n height int?` · `n policy ResizeImagePolicy =ResizeImagePolicy.exact` · `n allowUpscaling bool =false` · `n useLogicalSize bool =false` | `a1276C8` |
| `ResizeImage.resizeIfNeeded` | `Ms L1323C3` | `P cacheWidth int?` · `P cacheHeight int?` · `P provider ImageProvider<Object>` · `n useLogicalSize bool =false` | — |
| `ResizeImage.loadBuffer` | `Md L1346C3` | `P key ResizeImageKey` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | `a+1358C7` |
| `ResizeImage.loadImage` | `M L1382C3` | `P key ResizeImageKey` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | `a+1391C7 a+1433C19` |
| `ResizeImage.obtainKey` | `M L1476C3` | `P configuration ImageConfiguration` | — |
| `ResizeImage.==` | `M L1508C3` | `P other Object` | — |
| [`ResizeImageKey.==`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L818) | `M L818C3` | `P other Object` | — |
| [`RoundedRectangleBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/rounded_rectangle_border.dart#L39) | `C L39C3` | `n side BorderSide ↑=BorderSide.none` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` | — |
| `RoundedRectangleBorder.scale` | `M L46C3` | `P t double` | — |
| `RoundedRectangleBorder.lerpFrom` | `M L51C3` | `P a ShapeBorder?` · `P t double` | — |
| `RoundedRectangleBorder.lerpTo` | `M L70C3` | `P b ShapeBorder?` · `P t double` | — |
| `RoundedRectangleBorder.copyWith` | `M L89C3` | `n side BorderSide?` · `n borderRadius BorderRadiusGeometry?` | — |
| `RoundedRectangleBorder.getInnerPath` | `M L99C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `RoundedRectangleBorder.getOuterPath` | `M L106C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `RoundedRectangleBorder.hitTest` | `M L111C3` | `P rect Rect` · `P position Offset` · `n textDirection TextDirection?` | — |
| `RoundedRectangleBorder.paintInterior` | `M L120C3` | `P canvas Canvas` · `P rect Rect` · `P paint Paint` · `n textDirection TextDirection?` | — |
| `RoundedRectangleBorder.paint` | `M L132C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `RoundedRectangleBorder.==` | `M L150C3` | `P other Object` | — |
| `RoundedRectangleBorder.toString` | `M L163C3` | — | — |
| [`RoundedSuperellipseBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/rounded_rectangle_border.dart#L241) | `C L241C3` | `n side BorderSide ↑=BorderSide.none` · `n borderRadius BorderRadiusGeometry?` | — |
| `RoundedSuperellipseBorder.scale` | `M L252C3` | `P t double` | — |
| `RoundedSuperellipseBorder.lerpFrom` | `M L257C3` | `P a ShapeBorder?` · `P t double` | — |
| `RoundedSuperellipseBorder.lerpTo` | `M L276C3` | `P b ShapeBorder?` · `P t double` | — |
| `RoundedSuperellipseBorder.copyWith` | `M L295C3` | `n side BorderSide?` · `n borderRadius BorderRadiusGeometry?` | — |
| `RoundedSuperellipseBorder.getInnerPath` | `M L305C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `RoundedSuperellipseBorder.getOuterPath` | `M L316C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `RoundedSuperellipseBorder.hitTest` | `M L325C3` | `P rect Rect` · `P position Offset` · `n textDirection TextDirection?` | — |
| `RoundedSuperellipseBorder.paintInterior` | `M L334C3` | `P canvas Canvas` · `P rect Rect` · `P paint Paint` · `n textDirection TextDirection?` | — |
| `RoundedSuperellipseBorder.paint` | `M L346C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `RoundedSuperellipseBorder.==` | `M L366C3` | `P other Object` | — |
| `RoundedSuperellipseBorder.toString` | `M L379C3` | — | — |

## painting · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ShaderWarmUp.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shader_warm_up.dart#L57) | `C L57C3` | — | — |
| `ShaderWarmUp.warmUpOnCanvas` | `Map L70C3` | `P canvas Canvas` | — |
| `ShaderWarmUp.execute` | `M L83C3` | — | `a92C5 a99C7` |
| [`ShapeBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L368) | `C L368C3` | — | — |
| `ShapeBorder.add` | `Mp L388C3` | `P other ShapeBorder` · `n reversed bool =false` | — |
| `ShapeBorder.+` | `M L401C3` | `P other ShapeBorder` | — |
| `ShapeBorder.scale` | `Ma L415C3` | `P t double` | — |
| `ShapeBorder.lerpFrom` | `Mp L439C3` | `P a ShapeBorder?` · `P t double` | — |
| `ShapeBorder.lerpTo` | `Mp L472C3` | `P b ShapeBorder?` · `P t double` | — |
| `ShapeBorder.lerp` | `Ms L504C3` | `P a ShapeBorder?` · `P b ShapeBorder?` · `P t double` | — |
| `ShapeBorder.getOuterPath` | `Ma L523C3` | `P rect Rect` · `n textDirection TextDirection? ?` | — |
| `ShapeBorder.getInnerPath` | `Ma L544C3` | `P rect Rect` · `n textDirection TextDirection? ?` | — |
| `ShapeBorder.hitTest` | `M L565C3` | `P rect Rect` · `P position Offset` · `n textDirection TextDirection?` | — |
| `ShapeBorder.paintInterior` | `M L583C3` | `P canvas Canvas` · `P rect Rect` · `P paint Paint` · `n textDirection TextDirection?` | `a630C5 a634C5` |
| `ShapeBorder.paint` | `Ma L661C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection? ?` | — |
| `ShapeBorder.toString` | `M L669C3` | — | — |
| [`ShapeDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shape_decoration.dart#L66) | `C L66C3` | `n color Color?` · `n image DecorationImage?` · `n gradient Gradient?` · `n shadows List<BoxShadow>?` · `N shape ShapeBorder` | `a76C7` |
| `ShapeDecoration.fromBoxDecoration` | `F L78C3` | `P source BoxDecoration` | `a93C11 a100C11` |
| `ShapeDecoration.getClipPath` | `M L118C3` | `P rect Rect` · `P textDirection TextDirection` | — |
| `ShapeDecoration.lerpFrom` | `M L183C3` | `P a Decoration?` · `P t double` | — |
| `ShapeDecoration.lerpTo` | `M L192C3` | `P b Decoration?` · `P t double` | — |
| `ShapeDecoration.lerp` | `Ms L201C3` | `P a ShapeDecoration?` · `P b ShapeDecoration?` · `P t double` | — |
| `ShapeDecoration.==` | `M L257C3` | `P other Object` | — |
| `ShapeDecoration.debugFillProperties` | `M L277C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `ShapeDecoration.hitTest` | `M L295C3` | `P size Size` · `P position Offset` · `n textDirection TextDirection?` | — |
| `ShapeDecoration.createBoxPainter` | `M L300C3` | `p onChanged VoidCallback void Function()? F001` | `a302C5` |
| [`StadiumBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/stadium_border.dart#L30) | `C L30C3` | `n side BorderSide ↑=BorderSide.none` | — |
| `StadiumBorder.scale` | `M L33C3` | `P t double` | — |
| `StadiumBorder.lerpFrom` | `M L36C3` | `P a ShapeBorder?` · `P t double` | — |
| `StadiumBorder.lerpTo` | `M L58C3` | `P b ShapeBorder?` · `P t double` | — |
| `StadiumBorder.copyWith` | `M L80C3` | `n side BorderSide?` | — |
| `StadiumBorder.getInnerPath` | `M L85C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `StadiumBorder.getOuterPath` | `M L93C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `StadiumBorder.hitTest` | `M L99C3` | `P rect Rect` · `P position Offset` · `n textDirection TextDirection?` | — |
| `StadiumBorder.paintInterior` | `M L105C3` | `P canvas Canvas` · `P rect Rect` · `P paint Paint` · `n textDirection TextDirection?` | — |
| `StadiumBorder.paint` | `M L114C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `StadiumBorder.==` | `M L126C3` | `P other Object` | — |
| `StadiumBorder.toString` | `M L137C3` | — | — |
| [`StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L47) | `C L47C3` | `n side BorderSide ↑=BorderSide.none` · `n points double =5.0` · `n innerRadiusRatio double =0.4` · `n pointRounding double =0.0` · `n valleyRounding double =0.0` · `n rotation double =0.0` · `n squash double =0.0` | `a57C8 a58C8 a59C8 a60C8 a61C8 a62C8 a63C8 a68C8 a69C8 a70C8` |
| `StarBorder.polygon` | `C L74C3` | `n side BorderSide ↑=BorderSide.none` · `n sides double =5.0` · `n pointRounding double =0.0` · `n rotation double =0.0` · `n squash double =0.0` | `a81C8 a82C8 a83C8 a84C8 a85C8` |
| `StarBorder.scale` | `M L174C3` | `P t double` | — |
| `StarBorder.lerpFrom` | `M L202C3` | `P a ShapeBorder?` · `P t double` | — |
| `StarBorder.lerpTo` | `M L283C3` | `P b ShapeBorder?` · `P t double` | — |
| `StarBorder.copyWith` | `M L362C3` | `n side BorderSide?` · `n points double?` · `n innerRadiusRatio double?` · `n pointRounding double?` · `n valleyRounding double?` · `n rotation double?` · `n squash double?` | — |
| `StarBorder.getInnerPath` | `M L383C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `StarBorder.getOuterPath` | `M L396C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `StarBorder.paint` | `M L408C3` | `P canvas Canvas` · `P rect Rect` · `n textDirection TextDirection?` | — |
| `StarBorder.==` | `M L427C3` | `P other Object` | — |
| `StarBorder.toString` | `M L445C3` | — | — |
| [`StrutStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L292) | `C L292C3` | `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n fontSize double?` · `n height double?` · `n leadingDistribution TextLeadingDistribution?` · `n leading double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n forceStrutHeight bool?` · `n debugLabel String?` · `n package String?` | `a315C8 a316C8 a317C8` |
| `StrutStyle.fromTextStyle` | `C L319C3` | `P textStyle TextStyle` · `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n fontSize double?` · `n height double?` · `n leadingDistribution TextLeadingDistribution?` · `n leading double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n forceStrutHeight bool?` · `n debugLabel String?` · `n package String?` | — |
| `StrutStyle.compareTo` | `M L514C3` | `P other StrutStyle` | — |
| `StrutStyle.inheritFromTextStyle` | `M L538C3` | `P other TextStyle?` | — |
| `StrutStyle.merge` | `M L570C3` | `P other StrutStyle?` | — |
| `StrutStyle.==` | `M L596C3` | `P other Object` | — |
| `StrutStyle.toStringShort` | `M L620C3` | — | — |
| `StrutStyle.debugFillProperties` | `M L623C3` | `P properties DiagnosticPropertiesBuilder` · `n prefix String =""` | — |
| [`SweepGradient.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L1004) | `C L1004C3` | `n center AlignmentGeometry =Alignment.center` · `n startAngle double =0.0` · `n endAngle double =6.283185307179586` · `N colors List<Color>` · `n stops List<double>? ↑∅` · `n tileMode TileMode =TileMode.clamp` · `n transform GradientTransform? ↑∅` | — |
| `SweepGradient.createShader` | `M L1077C3` | `P rect Rect` · `n textDirection TextDirection?` | — |
| `SweepGradient.scale` | `M L1090C3` | `P factor double` | — |
| `SweepGradient.fromColor` | `M L1107C3` | `P color Color` | — |
| `SweepGradient.lerpFrom` | `M L1120C3` | `P a Gradient?` · `P t double` | — |
| `SweepGradient.lerpTo` | `M L1128C3` | `P b Gradient?` · `P t double` | — |
| `SweepGradient.lerp` | `Ms L1136C3` | `P a SweepGradient?` · `P b SweepGradient?` · `P t double` | — |
| `SweepGradient.==` | `M L1182C3` | `P other Object` | — |
| `SweepGradient.toString` | `M L1211C3` | — | — |
| `SweepGradient.withOpacity` | `M L1226C3` | `P opacity double` | — |

## painting · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`TextAlignVertical.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L743) | `C L743C3` | `N y double` | `a744C48` |
| `TextAlignVertical.toString` | `M L761C3` | — | — |
| [`textDirectionToAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/basic_types.dart#L291) | `T L291C1` | `P textDirection TextDirection` | — |
| [`TextPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L621) | `C L621C3` | `n text InlineSpan?` · `n textAlign TextAlign =TextAlign.start` · `n textDirection TextDirection?` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =_UnspecifiedTextScaler()` · `n maxLines int?` · `n ellipsis String?` · `n locale Locale?` · `n strutStyle StrutStyle?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens =Hyphens.manual` | `a645C8 a646C8 a647C8 a656C5` |
| `TextPainter.computeWidth` | `Ms L659C3` | `N text InlineSpan` · `N textDirection TextDirection` · `n textAlign TextAlign =TextAlign.start` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =TextScaler.noScaling` · `n maxLines int?` · `n ellipsis String?` · `n locale Locale?` · `n strutStyle StrutStyle?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens =Hyphens.manual` · `n minWidth double =0.0` · `n maxWidth double =double.infinity→Infinity` | `a688C5` |
| `TextPainter.computeMaxIntrinsicWidth` | `Ms L715C3` | `N text InlineSpan` · `N textDirection TextDirection` · `n textAlign TextAlign =TextAlign.start` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =TextScaler.noScaling` · `n maxLines int?` · `n ellipsis String?` · `n locale Locale?` · `n strutStyle StrutStyle?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens =Hyphens.manual` · `n minWidth double =0.0` · `n maxWidth double =double.infinity→Infinity` | `a744C5` |
| `TextPainter.markNeedsLayout` | `M L804C3` | — | `a811C5` |
| `TextPainter.setPlaceholderDimensions` | `M L1103C3` | `P value List<PlaceholderDimensions>?` | `a1116C5` |
| `TextPainter.computeDistanceToActualBaseline` | `M L1223C3` | `P baseline TextBaseline` | `a1228C5` |
| `TextPainter.layout` | `M L1261C3` | `n minWidth double =0.0` · `n maxWidth double =double.infinity→Infinity` | `a1271C5 a1272C5 a1273C5 t1285C7 t1291C7 a1323C7` |
| `TextPainter.paint` | `M L1359C3` | `P canvas Canvas` · `P offset Offset` | `t1374C7 a1386C7 a1395C7 a1398C7 a1400C7 a1402C5 a1404C5` |
| `TextPainter.isHighSurrogate` | `Ms L1433C3` | `P value int` | `a1442C5` |
| `TextPainter.isLowSurrogate` | `Ms L1446C3` | `P value int` | `a1455C5` |
| `TextPainter.getOffsetAfter` | `M L1459C3` | `P offset int` | — |
| `TextPainter.getOffsetBefore` | `M L1470C3` | `P offset int` | — |
| `TextPainter.getOffsetForCaret` | `M L1493C3` | `P position TextPosition` · `P caretPrototype Rect` | — |
| `TextPainter.getFullHeightForCaret` | `M L1540C3` | `P position TextPosition` · `P caretPrototype Rect` | — |
| `TextPainter.getBoxesForSelection` | `M L1694C3` | `P selection TextSelection` · `n boxHeightStyle BoxHeightStyle =BoxHeightStyle.tight` · `n boxWidthStyle BoxWidthStyle =BoxWidthStyle.tight` | `a1717C5 a1718C5 a1719C5` |
| `TextPainter.getClosestGlyphForOffset` | `M L1736C3` | `P offset Offset` | `a1743C5 a1744C5` |
| `TextPainter.getPositionForOffset` | `M L1759C3` | `P offset Offset` | `a1761C5 a1762C5` |
| `TextPainter.getWordBoundary` | `M L1767C3` | `P position TextPosition` | `a1777C5` |
| `TextPainter.getLineBoundary` | `M L1793C3` | `P position TextPosition` | `a1797C5` |
| `TextPainter.computeLineMetrics` | `M L1829C3` | — | `a1844C5 a1845C5` |
| `TextPainter.dispose` | `M L1863C3` | — | `a1867C5 a1868C5 a1872C5` |
| [`TextScaler.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L21) | `C L21C3` | — | — |
| `TextScaler.linear` | `F L24C3` | `P textScaleFactor double` | — |
| `TextScaler.scale` | `Ma L34C3` | `P fontSize double` | — |
| `TextScaler.clamp` | `M L60C3` | `n minScaleFactor double =0.0` · `n maxScaleFactor double =double.infinity→Infinity` | `a63C5 a64C5 a65C5 a66C5` |
| [`TextSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L75) | `C L75C3` | `n text String?` · `n children List<InlineSpan>?` · `n style TextStyle? ↑∅` · `n recognizer GestureRecognizer?` · `n mouseCursor MouseCursor?` · `n onEnter PointerEnterEventListener void Function(PointerEnterEvent)? F074` · `n onExit PointerExitEventListener void Function(PointerExitEvent)? F075` · `n semanticsLabel String?` · `n semanticsIdentifier String?` · `n locale Locale?` · `n spellOut bool?` | `a93C8` |
| `TextSpan.handleEvent` | `M L271C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | — |
| `TextSpan.build` | `M L278C3` | `P builder ParagraphBuilder` · `n textScaler TextScaler =TextScaler.noScaling` · `n dimensions List<PlaceholderDimensions>?` | `a291C5` |
| `TextSpan.visitChildren` | `M L324C3` | `P visitor InlineSpanVisitor bool Function(InlineSpan) F047` | — |
| `TextSpan.visitDirectChildren` | `M L345C3` | `P visitor InlineSpanVisitor bool Function(InlineSpan) F047` | — |
| `TextSpan.getSpanForPositionVisitor` | `M L358C3` | `P position TextPosition` · `P offset Accumulator` | — |
| `TextSpan.computeToPlainText` | `M L378C3` | `P buffer StringBuffer` · `n includeSemanticsLabels bool =true` · `n includePlaceholders bool =true` | `a384C5` |
| `TextSpan.computeSemanticsInformation` | `M L401C3` | `P collector List<InlineSpanSemanticsInformation>` · `n inheritedLocale Locale?` · `n inheritedSpellOut bool =false` | `a407C5` |
| `TextSpan.codeUnitAtVisitor` | `M L447C3` | `P index int` · `P offset Accumulator` | `a454C5` |
| `TextSpan.debugAssertIsValid` | `M L459C3` | — | `a469C5 a!+472C11` |
| `TextSpan.compareTo` | `M L480C3` | `P other InlineSpan` | — |
| `TextSpan.==` | `M L520C3` | `P other Object` | — |
| `TextSpan.toStringShort` | `M L555C3` | — | — |
| `TextSpan.debugFillProperties` | `M L558C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `TextSpan.debugDescribeChildren` | `M L592C3` | — | — |
| [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L469) | `C L469C3` | `n inherit bool =true` · `n color Color?` · `n backgroundColor Color?` · `n fontSize double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n letterSpacing double?` · `n wordSpacing double?` · `n textBaseline TextBaseline?` · `n height double?` · `n leadingDistribution TextLeadingDistribution?` · `n locale Locale?` · `n foreground Paint?` · `n background Paint?` · `n shadows List<Shadow>?` · `n fontFeatures List<FontFeature>?` · `n fontVariations List<FontVariation>?` · `n decoration TextDecoration?` · `n decorationColor Color?` · `n decorationStyle TextDecorationStyle?` · `n decorationThickness double?` · `n debugLabel String?` · `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n package String?` · `n overflow TextOverflow?` | `a511C8 a512C8 a514C8` |
| `TextStyle.copyWith` | `M L861C3` | `n inherit bool?` · `n color Color?` · `n backgroundColor Color?` · `n fontSize double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n letterSpacing double?` · `n wordSpacing double?` · `n textBaseline TextBaseline?` · `n height double?` · `n leadingDistribution TextLeadingDistribution?` · `n locale Locale?` · `n foreground Paint?` · `n background Paint?` · `n shadows List<Shadow>?` · `n fontFeatures List<FontFeature>?` · `n fontVariations List<FontVariation>?` · `n decoration TextDecoration?` · `n decorationColor Color?` · `n decorationStyle TextDecorationStyle?` · `n decorationThickness double?` · `n debugLabel String?` · `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n package String?` · `n overflow TextOverflow?` | `a898C5 a899C5 a901C5` |
| `TextStyle.apply` | `M L942C3` | `n color Color?` · `n backgroundColor Color?` · `n decoration TextDecoration?` · `n decorationColor Color?` · `n decorationStyle TextDecorationStyle?` · `n decorationThicknessFactor double =1.0` · `n decorationThicknessDelta double =0.0` · `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n fontSizeFactor double =1.0` · `n fontSizeDelta double =0.0` · `n fontWeightDelta int =0` · `n fontStyle FontStyle?` · `n letterSpacingFactor double =1.0` · `n letterSpacingDelta double =0.0` · `n wordSpacingFactor double =1.0` · `n wordSpacingDelta double =0.0` · `n heightFactor double =1.0` · `n heightDelta double =0.0` · `n textBaseline TextBaseline?` · `n leadingDistribution TextLeadingDistribution?` · `n locale Locale?` · `n shadows List<Shadow>?` · `n fontFeatures List<FontFeature>?` · `n fontVariations List<FontVariation>?` · `n package String?` · `n overflow TextOverflow?` | `a999C5 a1000C5 a1001C5 a1002C5 a1003C5 a1009C5` |
| `TextStyle.merge` | `M L1057C3` | `P other TextStyle?` | `a1087C5` |
| `TextStyle.lerp` | `Ms L1124C3` | `P a TextStyle?` · `P b TextStyle?` · `P t double` | `a1152C5 a1220C5 t!+1244C7` |
| `TextStyle.getTextStyle` | `M L1335C3` | `nd textScaleFactor double =1.0` · `n textScaler TextScaler =TextScaler.noScaling` | `a1345C5` |
| `TextStyle.getParagraphStyle` | `M L1383C3` | `n textAlign TextAlign?` · `n textDirection TextDirection?` · `n textScaler TextScaler =TextScaler.noScaling` · `n ellipsis String?` · `n maxLines int?` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens?` · `n locale Locale?` · `n fontFamily String?` · `n fontSize double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n height double?` · `n strutStyle StrutStyle?` | `a1407C5 a1408C5` |
| `TextStyle.compareTo` | `M L1450C3` | `P other TextStyle` | — |
| `TextStyle.==` | `M L1491C3` | `P other Object` | — |
| `TextStyle.toStringShort` | `M L1566C3` | — | — |
| `TextStyle.debugFillProperties` | `M L1569C3` | `P properties DiagnosticPropertiesBuilder` · `n prefix String =""` | `a1651C7` |
| [`TransformProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/matrix_utils.dart#L630) | `C L630C3` | `P name String` · `P value Matrix4?` · `n showName bool ↑=true` · `n defaultValue Object? ↑=kNoDefaultValue` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `TransformProperty.valueToString` | `M L639C3` | `n parentConfiguration TextTreeConfiguration?` | — |

## painting · W

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`WebImageInfo.clone`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_web_image_info_io.dart#L17) | `Mu L17C3` | — | — |
| `WebImageInfo.dispose` | `Mu L23C3` | — | — |
| `WebImageInfo.isCloneOf` | `Mu L29C3` | `P other ImageInfo` | — |
| [`WebImageInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_web_image_info_web.dart#L18) | `Cu L18C3` | `P htmlImage HTMLImageElement` · `n debugLabel String?` | — |
| `WebImageInfo.clone` | `Mu L28C3` | — | — |
| `WebImageInfo.dispose` | `Mu L36C3` | — | — |
| `WebImageInfo.isCloneOf` | `Mu L52C3` | `P other ImageInfo` | — |
| [`WordBoundary.getTextBoundaryAt`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L185) | `M L185C3` | `P position int` | — |
