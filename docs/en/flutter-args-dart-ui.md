English | [简体中文](../zh-CN/flutter-args-dart-ui.md) | [한국어](../ko/flutter-args-dart-ui.md)

# Flutter arguments · `dart:ui`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## dart:ui · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AccessibilityFeatures.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L1021) | `M L1021C3` | — | — |
| `AccessibilityFeatures.==` | `M L1060C3` | `P other Object` | — |

## dart:ui · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`CallbackHandle.fromRawHandle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/plugins.dart#L11) | `C L11C3` | `P _handle int` | — |
| `CallbackHandle.toRawHandle` | `M L19C3` | — | — |
| `CallbackHandle.==` | `M L23C3` | `P other Object` | — |
| [`Canvas.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6878) | `F L6878C3` | `P recorder PictureRecorder` · `p cullRect Rect? →∅` | — |
| `Canvas.save` | `Ma L6892C3` | — | — |
| `Canvas.saveLayer` | `Ma L6902C3` | `P bounds Rect?` · `P paint Paint` | — |
| `Canvas.restore` | `Ma L7013C3` | — | — |
| `Canvas.restoreToCount` | `Ma L7022C3` | `P count int` | — |
| `Canvas.getSaveCount` | `Ma L7033C3` | — | — |
| `Canvas.translate` | `Ma L7041C3` | `P dx double` · `P dy double` | — |
| `Canvas.scale` | `Ma L7045C3` | `P sx double` · `p sy double? ?` | — |
| `Canvas.rotate` | `Ma L7053C3` | `P radians double` | — |
| `Canvas.skew` | `Ma L7056C3` | `P sx double` · `P sy double` | — |
| `Canvas.transform` | `Ma L7062C3` | `P matrix4 Float64List` | — |
| `Canvas.getTransform` | `Ma L7066C3` | — | — |
| `Canvas.clipRect` | `Ma L7076C3` | `P rect Rect` · `n clipOp ClipOp =ClipOp.intersect` · `n doAntiAlias bool =true` | — |
| `Canvas.clipRRect` | `Ma L7091C3` | `P rrect RRect` · `n doAntiAlias bool =true` | — |
| `Canvas.clipRSuperellipse` | `Ma L7103C3` | `P rsuperellipse RSuperellipse` · `n doAntiAlias bool =true` | — |
| `Canvas.clipPath` | `Ma L7115C3` | `P path Path` · `n doAntiAlias bool =true` | — |
| `Canvas.getLocalClipBounds` | `Ma L7127C3` | — | — |
| `Canvas.getDestinationClipBounds` | `Ma L7181C3` | — | — |
| `Canvas.drawColor` | `Ma L7197C3` | `P color Color` · `P blendMode BlendMode` | — |
| `Canvas.drawLine` | `Ma L7202C3` | `P p1 Offset` · `P p2 Offset` · `P paint Paint` | — |
| `Canvas.drawPaint` | `Ma L7211C3` | `P paint Paint` | — |
| `Canvas.drawRect` | `Ma L7217C3` | `P rect Rect` · `P paint Paint` | — |
| `Canvas.drawRRect` | `Ma L7224C3` | `P rrect RRect` · `P paint Paint` | — |
| `Canvas.drawDRRect` | `Ma L7231C3` | `P outer RRect` · `P inner RRect` · `P paint Paint` | — |
| `Canvas.drawRSuperellipse` | `Ma L7238C3` | `P rsuperellipse RSuperellipse` · `P paint Paint` | — |
| `Canvas.drawOval` | `Ma L7245C3` | `P rect Rect` · `P paint Paint` | — |
| `Canvas.drawCircle` | `Ma L7253C3` | `P c Offset` · `P radius double` · `P paint Paint` | — |
| `Canvas.drawArc` | `Ma L7262C3` | `P rect Rect` · `P startAngle double` · `P sweepAngle double` · `P useCenter bool` · `P paint Paint` | — |
| `Canvas.drawPath` | `Ma L7278C3` | `P path Path` · `P paint Paint` | — |
| `Canvas.drawImage` | `Ma L7290C3` | `P image Image` · `P offset Offset` · `P paint Paint` | — |
| `Canvas.drawImageRect` | `Ma L7294C3` | `P image Image` · `P src Rect` · `P dst Rect` · `P paint Paint` | — |
| `Canvas.drawImageNine` | `Ma L7305C3` | `P image Image` · `P center Rect` · `P dst Rect` · `P paint Paint` | — |
| `Canvas.drawPicture` | `Ma L7320C3` | `P picture Picture` | — |
| `Canvas.drawParagraph` | `Ma L7324C3` | `P paragraph Paragraph` · `P offset Offset` | — |
| `Canvas.drawPoints` | `Ma L7346C3` | `P pointMode PointMode` · `P points List<Offset>` · `P paint Paint` | — |
| `Canvas.drawRawPoints` | `Ma L7359C3` | `P pointMode PointMode` · `P points Float32List` · `P paint Paint` | — |
| `Canvas.drawVertices` | `Ma L7373C3` | `P vertices Vertices` · `P blendMode BlendMode` · `P paint Paint` | — |
| `Canvas.drawAtlas` | `Ma L7403C3` | `P atlas Image` · `P transforms List<RSTransform>` · `P rects List<Rect>` · `P colors List<Color>?` · `P blendMode BlendMode?` · `P cullRect Rect?` · `P paint Paint` | — |
| `Canvas.drawRawAtlas` | `Ma L7544C3` | `P atlas Image` · `P rstTransforms Float32List` · `P rects Float32List` · `P colors Int32List?` · `P blendMode BlendMode?` · `P cullRect Rect?` · `P paint Paint` | — |
| `Canvas.drawShadow` | `Ma L7701C3` | `P path Path` · `P color Color` · `P elevation double` · `P transparentOccluder bool` | — |
| [`ChannelBuffers.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/channel_buffers.dart#L314) | `C L314C3` | — | — |
| `ChannelBuffers.push` | `M L332C3` | `P name String` · `P data ByteData?` · `P callback PlatformMessageResponseCallback void Function(ByteData?) F298` | `a344C5` |
| `ChannelBuffers.setListener` | `M L359C3` | `P name String` · `P callback ChannelCallback void Function(ByteData?, void Function(ByteData?)) F299` | `a383C5` |
| `ChannelBuffers.clearListener` | `M L389C3` | `P name String` | — |
| `ChannelBuffers.sendChannelUpdate` | `M L408C3` | `P name String` · `N listening bool` | — |
| `ChannelBuffers.drain` | `Md L411C3` | `P name String` · `P callback DrainChannelCallback Future<void> Function(ByteData?, void Function(ByteData?)) F195` | — |
| `ChannelBuffers.handleMessage` | `M L432C3` | `P data ByteData` | `t481C9 t490C13 t497C13 t504C13 t512C13 t519C13 t526C13 t535C13 t542C13 t549C13 t557C13 t566C13 t572C11 t581C9` |
| `ChannelBuffers.resize` | `M L586C3` | `P name String` · `P newSize int` | `a601C7` |
| `ChannelBuffers.allowOverflow` | `M L609C3` | `P name String` · `P allowed bool` | `a622C5 a!+625C9` |
| [`CheckedState.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1097) | `C L1097C3` | `P value int` | — |
| `CheckedState.hasConflict` | `M L1103C3` | `P other CheckedState` | — |
| `CheckedState.merge` | `M L1106C3` | `P other CheckedState` | — |
| [`clampDouble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/math.dart#L7) | `T L7C1` | `P x double` · `P min double` · `P max double` | `a+14C3` |
| [`Codec.getNextFrame`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2357) | `Ma L2357C3` | — | — |
| `Codec.dispose` | `Ma L2367C3` | — | — |
| [`Color.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L109) | `C L109C3` | `P value int` | — |
| `Color.from` | `C L135C3` | `N alpha double` · `N red double` · `N green double` · `N blue double` · `n colorSpace ColorSpace =ColorSpace.sRGB` | — |
| `Color.fromARGB` | `C L164C3` | `P a int` · `P r int` · `P g int` · `P b int` | — |
| `Color.fromRGBO` | `C L183C3` | `P r int` · `P g int` · `P b int` · `P opacity double` | — |
| `Color.toARGB32` | `M L232C3` | — | — |
| `Color.withValues` | `M L292C3` | `n alpha double?` · `n red double?` · `n green double?` · `n blue double?` · `n colorSpace ColorSpace?` | — |
| `Color.withAlpha` | `M L332C3` | `P a int` | — |
| `Color.withOpacity` | `Md L340C3` | `P opacity double` | `a346C5` |
| `Color.withRed` | `M L350C3` | `P r int` | — |
| `Color.withGreen` | `M L358C3` | `P g int` | — |
| `Color.withBlue` | `M L366C3` | `P b int` | — |
| `Color.computeLuminance` | `M L382C3` | — | `a389C5` |
| `Color.lerp` | `Ms L397C3` | `P x Color?` · `P y Color?` · `P t double` | `a425C5 a426C5` |
| `Color.alphaBlend` | `Ms L460C3` | `P foreground Color` · `P background Color` | `a469C5 a470C5 a491C7` |
| `Color.getAlphaFromOpacity` | `Ms L502C3` | `P opacity double` | — |
| `Color.==` | `M L509C3` | `P other Object` | — |
| `Color.toString` | `M L528C3` | — | — |
| [`ColorFilter.mode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4074) | `C L4074C3` | `P color Color` · `P blendMode BlendMode` | — |
| `ColorFilter.matrix` | `C L4087C3` | `P matrix List<double>` | — |
| `ColorFilter.linearToSrgbGamma` | `C L4152C3` | — | — |
| `ColorFilter.srgbToLinearGamma` | `C L4160C3` | — | — |
| `ColorFilter.saturation` | `F L4168C3` | `P saturation double` | — |
| `ColorFilter.==` | `M L4224C3` | `P other Object` | — |
| `ColorFilter.toString` | `M L4258C3` | — | — |

## dart:ui · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`DartPluginRegistrant.ensureInitialized`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/natives.dart#L10) | `Ms L10C3` | — | — |
| [`decodeImageFromList`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2646) | `T L2646C1` | `P list Uint8List` · `P callback ImageDecoderCallback void Function(Image) F161` | — |
| [`decodeImageFromPixels`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2666) | `T L2666C1` | `P pixels Uint8List` · `P width int` · `P height int` · `P format PixelFormat` · `P callback ImageDecoderCallback void Function(Image) F161` · `n rowBytes int?` · `n targetWidth int?` · `n targetHeight int?` · `n allowUpscaling bool =true` · `n targetFormat TargetPixelFormat =TargetPixelFormat.dontCare` | `a+2703C5 a+2706C5` |
| [`decodeImageFromPixelsSync`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2747) | `T L2747C1` | `P pixels Uint8List` · `P width int` · `P height int` · `P format PixelFormat` | — |
| [`Display.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L36) | `M L36C3` | — | — |
| [`DisplayCornerRadii.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2813) | `C L2813C3` | `N topLeft double` · `N topRight double` · `N bottomRight double` · `N bottomLeft double` | `a2819C8 a2820C8 a2821C8 a2822C8` |
| `DisplayCornerRadii.==` | `M L2836C3` | `P other Object` | — |
| `DisplayCornerRadii.toString` | `M L2854C3` | — | — |
| [`DisplayFeature.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2692) | `C L2692C3` | `N bounds Rect` · `N type DisplayFeatureType` · `N state DisplayFeatureState` | `a2693C7` |
| `DisplayFeature.==` | `M L2719C3` | `P other Object` | — |
| `DisplayFeature.toString` | `M L2736C3` | — | — |

## dart:ui · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`EngineLayer.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2858) | `Ma L2858C3` | — | — |

## dart:ui · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FlutterView.render`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L345) | `M L345C3` | `P scene Scene` · `n size Size?` | — |
| `FlutterView.updateSemantics` | `M L394C3` | `P update SemanticsUpdate` | — |
| `FlutterView.toString` | `M L409C3` | — | — |
| [`FontFeature.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L204) | `C L204C3` | `P feature String` · `p value int =1` | `a216C7 a217C7` |
| `FontFeature.enable` | `C L219C3` | `P feature String` | — |
| `FontFeature.disable` | `C L222C3` | `P feature String` | — |
| `FontFeature.alternative` | `C L240C3` | `P value int` | — |
| `FontFeature.alternativeFractions` | `C L265C3` | — | — |
| `FontFeature.contextualAlternates` | `C L291C3` | — | — |
| `FontFeature.caseSensitiveForms` | `C L315C3` | — | — |
| `FontFeature.characterVariant` | `F L348C3` | `P value int` | `a384C5 a385C5` |
| `FontFeature.denominator` | `C L389C3` | — | — |
| `FontFeature.fractions` | `C L409C3` | — | — |
| `FontFeature.historicalForms` | `C L436C3` | — | — |
| `FontFeature.historicalLigatures` | `C L463C3` | — | — |
| `FontFeature.liningFigures` | `C L509C3` | — | — |
| `FontFeature.localeAware` | `C L535C3` | `n enable bool =true` | — |
| `FontFeature.notationalForms` | `C L578C3` | `p value int =1` | `a607C75` |
| `FontFeature.numerators` | `C L609C3` | — | — |
| `FontFeature.oldstyleFigures` | `C L629C3` | — | — |
| `FontFeature.ordinalForms` | `C L656C3` | — | — |
| `FontFeature.proportionalFigures` | `C L678C3` | — | — |
| `FontFeature.randomize` | `C L705C3` | — | — |
| `FontFeature.stylisticAlternates` | `C L721C3` | — | — |
| `FontFeature.scientificInferiors` | `C L750C3` | — | — |
| `FontFeature.stylisticSet` | `F L773C3` | `P value int` | `a818C5 a819C5` |
| `FontFeature.subscripts` | `C L823C3` | — | — |
| `FontFeature.superscripts` | `C L849C3` | — | — |
| `FontFeature.swash` | `C L878C3` | `p value int =1` | `a907C65` |
| `FontFeature.tabularFigures` | `C L909C3` | — | — |
| `FontFeature.slashedZero` | `C L936C3` | — | — |
| `FontFeature.==` | `M L992C3` | `P other Object` | — |
| `FontFeature.toString` | `M L1003C3` | — | — |
| [`FontVariation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1030) | `C L1030C3` | `P axis String` · `P value double` | `a1040C7 a1041C7` |
| `FontVariation.italic` | `C L1052C3` | `P value double` | `a1067C7 a1068C7` |
| `FontVariation.opticalSize` | `C L1071C3` | `P value double` | `a1095C49` |
| `FontVariation.slant` | `C L1097C3` | `P value double` | `a1114C7 a1115C7` |
| `FontVariation.width` | `C L1118C3` | `P value double` | `a1129C43` |
| `FontVariation.weight` | `C L1131C3` | `P value double` | `a1147C44 a1147C64` |
| `FontVariation.==` | `M L1187C3` | `P other Object` | — |
| `FontVariation.lerp` | `Ms L1198C3` | `P a FontVariation?` · `P b FontVariation?` · `P t double` | — |
| `FontVariation.toString` | `M L1229C3` | — | — |
| [`FontWeight.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L63) | `C L63C3` | `P value int` | `a66C7 a67C7` |
| `FontWeight.==` | `M L122C3` | `P other Object` | — |
| `FontWeight.lerp` | `Ms L133C3` | `P a FontWeight?` · `P b FontWeight?` · `P t double` | — |
| `FontWeight.toString` | `M L160C3` | — | — |
| [`FragmentProgram.fromAsset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5434) | `Ms L5434C3` | `P assetKey String` | — |
| `FragmentProgram.fragmentShader` | `M L5610C3` | — | — |
| [`FragmentShader.setFloat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6023) | `M L6023C3` | `P index int` · `P value double` | `a6067C5` |
| `FragmentShader.getUniformFloat` | `M L6071C3` | `P name String` · `p index int?` | — |
| `FragmentShader.getUniformVec2` | `M L6107C3` | `P name String` | — |
| `FragmentShader.getUniformVec3` | `M L6127C3` | `P name String` | — |
| `FragmentShader.getUniformVec4` | `M L6147C3` | `P name String` | — |
| `FragmentShader.getUniformMat2` | `M L6167C3` | `P name String` | — |
| `FragmentShader.getUniformMat3` | `M L6185C3` | `P name String` | — |
| `FragmentShader.getUniformMat4` | `M L6213C3` | `P name String` | — |
| `FragmentShader.getUniformFloatArray` | `M L6276C3` | `P name String` | — |
| `FragmentShader.getUniformVec2Array` | `M L6294C3` | `P name String` | — |
| `FragmentShader.getUniformVec3Array` | `M L6319C3` | `P name String` | — |
| `FragmentShader.getUniformVec4Array` | `M L6341C3` | `P name String` | — |
| `FragmentShader.getUniformMat2Array` | `M L6368C3` | `P name String` | — |
| `FragmentShader.getUniformMat3Array` | `M L6393C3` | `P name String` | — |
| `FragmentShader.getUniformMat4Array` | `M L6429C3` | `P name String` | — |
| `FragmentShader.getImageSampler` | `M L6473C3` | `P name String` | — |
| `FragmentShader.setImageSampler` | `M L6486C3` | `P index int` · `P image Image` · `n filterQuality FilterQuality =FilterQuality.none` | `a6497C5 a6498C5` |
| `FragmentShader.dispose` | `M L6502C3` | — | — |
| [`FrameTiming.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2184) | `F L2184C3` | `N vsyncStart int` · `N buildStart int` · `N buildFinish int` · `N rasterStart int` · `N rasterFinish int` · `N rasterFinishWallTime int` · `n layerCacheCount int =0` · `n layerCacheBytes int =0` · `n pictureCacheCount int =0` · `n pictureCacheBytes int =0` · `n frameNumber int =-1` | — |
| `FrameTiming.timestampInMicroseconds` | `M L2229C3` | `P phase FramePhase` | — |
| `FrameTiming.toString` | `M L2315C3` | — | — |

## dart:ui · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`GestureSettings.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L1163) | `C L1163C3` | `n physicalTouchSlop double?` · `n physicalDoubleTapSlop double?` | — |
| `GestureSettings.copyWith` | `M L1183C3` | `n physicalTouchSlop double?` · `n physicalDoubleTapSlop double?` | — |
| `GestureSettings.==` | `M L1192C3` | `P other Object` | — |
| `GestureSettings.toString` | `M L1205C3` | — | — |
| [`GlyphInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1243) | `C L1243C3` | `P graphemeClusterLayoutBounds Rect` · `P graphemeClusterCodeUnitRange TextRange` · `P writingDirection TextDirection` | — |
| `GlyphInfo.==` | `M L1277C3` | `P other Object` | — |
| `GlyphInfo.toString` | `M L1292C3` | — | — |
| [`Gradient.linear`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5041) | `C L5041C3` | `P from Offset` · `P to Offset` · `P colors List<Color>` · `p colorStops List<double>?` · `p tileMode TileMode =TileMode.clamp` · `p matrix4 Float64List?` | `a5074C8 a5075C8 a5076C8` |
| `Gradient.radial` | `C L5088C3` | `P center Offset` · `P radius double` · `P colors List<Color>` · `p colorStops List<double>?` · `p tileMode TileMode =TileMode.clamp` · `p matrix4 Float64List?` · `p focal Offset?` · `p focalRadius double =0.0` | `a5131C8 a5132C8 a5154C7` |
| `Gradient.sweep` | `C L5173C3` | `P center Offset` · `P colors List<Color>` · `p colorStops List<double>?` · `p tileMode TileMode =TileMode.clamp` · `p startAngle double =0.0` · `p endAngle double =6.283185307179586` · `p matrix4 Float64List?` | `a5234C8 a5235C8 a5236C8` |

## dart:ui · H

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`HitTestRequest.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3310) | `C L3310C3` | `N view FlutterView` · `N offset Offset` | — |
| [`HitTestResponse.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3328) | `C L3328C3` | `N hasPlatformView bool` | — |

## dart:ui · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Image.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2012) | `M L2012C3` | — | `a2024C5 a2025C5 a2028C5` |
| `Image.toByteData` | `M L2048C3` | `n format ImageByteFormat =ImageByteFormat.rawRgba` | `a2064C5` |
| `Image.debugGetOpenHandleStackTraces` | `M L2091C3` | — | `a2097C5` |
| `Image.clone` | `M L2104C3` | — | `t2182C7 a2189C5` |
| `Image.isCloneOf` | `M L2193C3` | `P other Image` | — |
| `Image.toString` | `M L2204C3` | — | — |
| [`ImageDescriptor.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8973) | `F L8973C3` | `P buffer ImmutableBuffer` · `N width int` · `N height int` · `n rowBytes int? →∅` · `N pixelFormat PixelFormat` | — |
| `ImageDescriptor.encoded` | `Ms L8991C3` | `P buffer ImmutableBuffer` | — |
| `ImageDescriptor.dispose` | `Ma L9014C3` | — | — |
| `ImageDescriptor.instantiateCodec` | `Ma L9021C3` | `n targetWidth int? ?` · `n targetHeight int? ?` · `n targetFormat TargetPixelFormat =TargetPixelFormat.dontCare` | — |
| [`ImageFilter.blur`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4339) | `F L4339C3` | `n sigmaX double =0.0` · `n sigmaY double =0.0` · `n tileMode TileMode?` · `n bounds Rect?` | — |
| `ImageFilter.dilate` | `F L4375C3` | `n radiusX double =0.0` · `n radiusY double =0.0` | — |
| `ImageFilter.erode` | `F L4381C3` | `n radiusX double =0.0` · `n radiusY double =0.0` | — |
| `ImageFilter.matrix` | `F L4387C3` | `P matrix4 Float64List` · `n filterQuality FilterQuality =FilterQuality.medium` | `t4396C7` |
| `ImageFilter.compose` | `F L4401C3` | `N outer ImageFilter` · `N inner ImageFilter` | — |
| `ImageFilter.shader` | `F L4410C3` | `P shader FragmentShader` · `n filterQuality FilterQuality =FilterQuality.none` | `t4469C7 t4484C7` |
| [`ImageSamplerSlot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5963) | `M L5963C3` | `P val Image` | — |
| [`ImageShader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5340) | `C L5340C3` | `P image Image` · `P tmx TileMode` · `P tmy TileMode` · `P matrix4 Float64List` · `n filterQuality FilterQuality?` | `a5366C8 t5369C7 t5380C7` |
| `ImageShader.dispose` | `M L5384C3` | — | — |
| [`ImmutableBuffer.fromUint8List`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8873) | `Ms L8873C3` | `P list Uint8List` | — |
| `ImmutableBuffer.fromAsset` | `Ms L8882C3` | `P assetKey String` | `t+8896C9` |
| `ImmutableBuffer.fromFilePath` | `Ms L8902C3` | `P path String` | `t+8911C9` |
| `ImmutableBuffer.dispose` | `M L8944C3` | — | `a8954C5 a!+8955C7` |
| [`instantiateImageCodec`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2440) | `T L2440C1` | `P list Uint8List` · `n targetWidth int?` · `n targetHeight int?` · `n allowUpscaling bool =true` | — |
| [`instantiateImageCodecFromBuffer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2490) | `T L2490C1` | `P buffer ImmutableBuffer` · `n targetWidth int?` · `n targetHeight int?` · `n allowUpscaling bool =true` | — |
| [`instantiateImageCodecWithSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2544) | `T L2544C1` | `P buffer ImmutableBuffer` · `n getTargetSize TargetImageSizeCallback TargetImageSize Function(int, int)? F133` | `a+2580C5 a+2581C5` |
| [`IsolateNameServer.lookupPortByName`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/isolate_name_server.dart#L23) | `Ms L23C3` | `P name String` | — |
| `IsolateNameServer.registerPortWithName` | `Ms L33C3` | `P port SendPort` · `P name String` | — |
| `IsolateNameServer.removePortNameMapping` | `Ms L50C3` | `P name String` | — |

## dart:ui · K

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`KeyData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/key.dart#L66) | `C L66C3` | `N timeStamp Duration` · `N type KeyEventType` · `N physical int` · `N logical int` · `N character String?` · `N synthesized bool` · `n deviceType KeyEventDeviceType =KeyEventDeviceType.keyboard` | — |
| `KeyData.toString` | `M L227C3` | — | — |
| `KeyData.toStringFull` | `M L236C3` | — | — |

## dart:ui · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`lerpDouble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/lerp.dart#L7) | `T L7C1` | `P a num?` · `P b num?` · `P t double` | `a+19C3 a+20C3 a+21C3` |
| [`LineMetrics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2893) | `C L2893C3` | `N hardBreak bool` · `N ascent double` · `N descent double` · `N unscaledAscent double` · `N height double` · `N width double` · `N left double` · `N baseline double` · `N lineNumber int` | — |
| `LineMetrics.==` | `M L2984C3` | `P other Object` | — |
| `LineMetrics.toString` | `M L3014C3` | — | — |
| [`loadFontFromList`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3813) | `T L3813C1` | `P list Uint8List` · `n fontFamily String?` | — |
| [`Locale.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2879) | `C L2879C3` | `P _languageCode String` · `p _countryCode String?` | `a2912C7` |
| `Locale.fromSubtags` | `C L2915C3` | `n languageCode String ="und"` · `n scriptCode String?` · `n countryCode String?` | `a2936C7 a2938C7 a2939C7` |
| `Locale.==` | `M L3098C3` | `P other Object` | — |
| `Locale.toString` | `M L3125C3` | — | — |
| `Locale.toLanguageTag` | `M L3140C3` | — | — |
| [`LocaleStringAttribute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1767) | `C L1767C3` | `N range TextRange` · `N locale Locale` | — |
| `LocaleStringAttribute.copy` | `M L1787C3` | `N range TextRange` | — |
| `LocaleStringAttribute.toString` | `M L1792C3` | — | — |

## dart:ui · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MaskFilter.blur`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3851) | `C L3851C3` | `P _style BlurStyle` · `P _sigma double` | — |
| `MaskFilter.==` | `M L3879C3` | `P other Object` | — |
| `MaskFilter.toString` | `M L3887C3` | — | — |

## dart:ui · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Offset.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L116) | `C L116C3` | `P dx double` · `P dy double` | — |
| `Offset.fromDirection` | `F L120C3` | `P direction double` · `p distance double =1.0` | — |
| `Offset.scale` | `M L193C3` | `P scaleX double` · `P scaleY double` | — |
| `Offset.translate` | `M L213C3` | `P translateX double` · `P translateY double` | — |
| `Offset.-` | `M L228C3` | — | — |
| `Offset.-` | `M L236C3` | `P other Offset` | — |
| `Offset.+` | `M L245C3` | `P other Offset` | — |
| `Offset.*` | `M L254C3` | `P operand double` | — |
| `Offset./` | `M L263C3` | `P operand double` | — |
| `Offset.~/` | `M L272C3` | `P operand double` | — |
| `Offset.%` | `M L280C3` | `P operand double` | — |
| `Offset.&` | `M L287C3` | `P other Size` | — |
| `Offset.lerp` | `Ms L299C3` | `P a Offset?` · `P b Offset?` · `P t double` | — |
| `Offset.==` | `M L330C3` | `P other Object` | — |
| `Offset.toString` | `M L339C3` | — | — |
| [`OffsetBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L10) | `C L10C3` | `P _dx double` · `P _dy double` | — |
| `OffsetBase.<` | `M L39C3` | `P other OffsetBase` | — |
| `OffsetBase.<=` | `M L48C3` | `P other OffsetBase` | — |
| `OffsetBase.>` | `M L58C3` | `P other OffsetBase` | — |
| `OffsetBase.>=` | `M L68C3` | `P other OffsetBase` | — |
| `OffsetBase.==` | `M L78C3` | `P other Object` | — |
| `OffsetBase.toString` | `M L90C3` | — | — |

## dart:ui · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Paint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1289) | `C L1289C3` | — | — |
| `Paint.from` | `C L1293C3` | `P other Paint` | — |
| `Paint.toString` | `M L1720C3` | — | — |
| [`Paragraph.layout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3083) | `Ma L3083C3` | `P constraints ParagraphConstraints` | — |
| `Paragraph.getBoxesForRange` | `Ma L3088C3` | `P start int` · `P end int` · `n boxHeightStyle BoxHeightStyle =BoxHeightStyle.tight` · `n boxWidthStyle BoxWidthStyle =BoxWidthStyle.tight` | — |
| `Paragraph.getBoxesForPlaceholders` | `Ma L3108C3` | — | — |
| `Paragraph.getPositionForOffset` | `Ma L3117C3` | `P offset Offset` | — |
| `Paragraph.getClosestGlyphInfoForOffset` | `Ma L3130C3` | `P offset Offset` | — |
| `Paragraph.getGlyphInfoAt` | `Ma L3138C3` | `P codeUnitOffset int` | — |
| `Paragraph.getWordBoundary` | `Ma L3143C3` | `P position TextPosition` | — |
| `Paragraph.getLineBoundary` | `Ma L3157C3` | `P position TextPosition` | — |
| `Paragraph.computeLineMetrics` | `Ma L3167C3` | — | — |
| `Paragraph.getLineMetricsAt` | `Ma L3176C3` | `P lineNumber int` | — |
| `Paragraph.getLineNumberAt` | `Ma L3186C3` | `P codeUnitOffset int` | — |
| `Paragraph.dispose` | `Ma L3202C3` | — | — |
| [`ParagraphBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3491) | `F L3491C3` | `P style ParagraphStyle` | — |
| `ParagraphBuilder.pushStyle` | `Ma L3501C3` | `P style TextStyle` | — |
| `ParagraphBuilder.pop` | `Ma L3506C3` | — | — |
| `ParagraphBuilder.addText` | `Ma L3514C3` | `P text String` | — |
| `ParagraphBuilder.addPlaceholder` | `Ma L3519C3` | `P width double` · `P height double` · `P alignment PlaceholderAlignment` · `n scale double =1.0` · `n baselineOffset double? ?` · `n baseline TextBaseline? ?` | — |
| `ParagraphBuilder.build` | `Ma L3575C3` | — | — |
| [`ParagraphConstraints.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2725) | `C L2725C3` | `N width double` | — |
| `ParagraphConstraints.==` | `M L2749C3` | `P other Object` | — |
| `ParagraphConstraints.toString` | `M L2760C3` | — | — |
| [`ParagraphStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2032) | `C L2032C3` | `n textAlign TextAlign?` · `n textDirection TextDirection?` · `n maxLines int?` · `n fontFamily String?` · `n fontSize double?` · `n height double?` · `n textHeightBehavior TextHeightBehavior?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n strutStyle StrutStyle?` · `n ellipsis String?` · `n locale Locale?` · `n hyphens Hyphens?` | — |
| `ParagraphStyle.==` | `M L2142C3` | `P other Object` | — |
| `ParagraphStyle.toString` | `M L2172C3` | — | — |
| [`Path.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2906) | `F L2906C3` | — | — |
| `Path.from` | `F L2908C3` | `P source Path` | — |
| `Path.moveTo` | `Ma L2924C3` | `P x double` · `P y double` | — |
| `Path.relativeMoveTo` | `Ma L2927C3` | `P dx double` · `P dy double` | — |
| `Path.lineTo` | `Ma L2930C3` | `P x double` · `P y double` | — |
| `Path.relativeLineTo` | `Ma L2934C3` | `P dx double` · `P dy double` | — |
| `Path.quadraticBezierTo` | `Ma L2938C3` | `P x1 double` · `P y1 double` · `P x2 double` · `P y2 double` | — |
| `Path.relativeQuadraticBezierTo` | `Ma L2946C3` | `P x1 double` · `P y1 double` · `P x2 double` · `P y2 double` | — |
| `Path.cubicTo` | `Ma L2952C3` | `P x1 double` · `P y1 double` · `P x2 double` · `P y2 double` · `P x3 double` · `P y3 double` | — |
| `Path.relativeCubicTo` | `Ma L2960C3` | `P x1 double` · `P y1 double` · `P x2 double` · `P y2 double` · `P x3 double` · `P y3 double` | — |
| `Path.conicTo` | `Ma L2966C3` | `P x1 double` · `P y1 double` · `P x2 double` · `P y2 double` · `P w double` | — |
| `Path.relativeConicTo` | `Ma L2976C3` | `P x1 double` · `P y1 double` · `P x2 double` · `P y2 double` · `P w double` | — |
| `Path.arcTo` | `Ma L2984C3` | `P rect Rect` · `P startAngle double` · `P sweepAngle double` · `P forceMoveTo bool` | — |
| `Path.arcToPoint` | `Ma L3005C3` | `P arcEnd Offset` · `n radius Radius =Radius.zero` · `n rotation double =0.0` · `n largeArc bool =false` · `n clockwise bool =true` | — |
| `Path.relativeArcToPoint` | `Ma L3025C3` | `P arcEndDelta Offset` · `n radius Radius =Radius.zero` · `n rotation double =0.0` · `n largeArc bool =false` · `n clockwise bool =true` | — |
| `Path.addRect` | `Ma L3047C3` | `P rect Rect` | — |
| `Path.addOval` | `Ma L3051C3` | `P oval Rect` | — |
| `Path.addArc` | `Ma L3058C3` | `P oval Rect` · `P startAngle double` · `P sweepAngle double` | — |
| `Path.addPolygon` | `Ma L3074C3` | `P points List<Offset>` · `P close bool` | — |
| `Path.addRRect` | `Ma L3083C3` | `P rrect RRect` | — |
| `Path.addRSuperellipse` | `Ma L3088C3` | `P rsuperellipse RSuperellipse` | — |
| `Path.addPath` | `Ma L3092C3` | `P path Path` · `P offset Offset` · `n matrix4 Float64List? ?` | — |
| `Path.extendWithPath` | `Ma L3099C3` | `P path Path` · `P offset Offset` · `n matrix4 Float64List? ?` | — |
| `Path.close` | `Ma L3108C3` | — | — |
| `Path.reset` | `Ma L3112C3` | — | — |
| `Path.contains` | `Ma L3117C3` | `P point Offset` | — |
| `Path.shift` | `Ma L3126C3` | `P offset Offset` | — |
| `Path.transform` | `Ma L3130C3` | `P matrix4 Float64List` | — |
| `Path.getBounds` | `Ma L3134C3` | — | — |
| `Path.combine` | `Ms L3151C3` | `P operation PathOperation` · `P path1 Path` · `P path2 Path` | `t3162C5` |
| `Path.computeMetrics` | `Ma L3167C3` | `n forceClosed bool =false` | — |
| [`PathMetric.getTangentForOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3705) | `M L3705C3` | `P distance double` | — |
| `PathMetric.extractPath` | `M L3719C3` | `P start double` · `P end double` · `n startWithMoveTo bool =true` | — |
| `PathMetric.toString` | `M L3727C3` | — | — |
| [`PathMetricIterator.moveNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3644) | `M L3644C3` | — | — |
| [`Picture.toImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8459) | `Ma L8459C3` | `P width int` · `P height int` | — |
| `Picture.toImageSync` | `Ma L8466C3` | `P width int` · `P height int` · `n targetFormat TargetPixelFormat =TargetPixelFormat.dontCare` | — |
| `Picture.dispose` | `Ma L8493C3` | — | — |
| [`PictureRasterizationException.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9258) | `M L9258C3` | — | — |
| [`PictureRecorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8613) | `F L8613C3` | — | — |
| `PictureRecorder.endRecording` | `Ma L8627C3` | — | — |
| [`PlatformDispatcher.view`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L201) | `M L201C3` | `N id int` | — |
| `PlatformDispatcher.requestViewFocusChange` | `M L387C3` | `N viewId int` · `N state ViewFocusState` · `N direction ViewFocusDirection` | — |
| `PlatformDispatcher.resetInternalState` | `M L644C3` | — | — |
| `PlatformDispatcher.sendPlatformMessage` | `M L669C3` | `P name String` · `P data ByteData?` · `P callback PlatformMessageResponseCallback void Function(ByteData?)? F070` | `t685C7` |
| `PlatformDispatcher.sendPortPlatformMessage` | `M L704C3` | `P name String` · `P data ByteData?` · `P identifier int` · `P port SendPort` | `t715C7` |
| `PlatformDispatcher.registerBackgroundIsolate` | `M L732C3` | `P token RootIsolateToken` | — |
| `PlatformDispatcher.setSemanticsTreeEnabled` | `M L743C3` | `P enabled bool` | — |
| `PlatformDispatcher.setIsolateDebugName` | `M L849C3` | `P name String` | — |
| `PlatformDispatcher.requestDartPerformanceMode` | `M L863C3` | `P mode DartPerformanceMode` | — |
| `PlatformDispatcher.getPersistentIsolateData` | `M L876C3` | — | — |
| `PlatformDispatcher.scheduleFrame` | `M L890C3` | — | — |
| `PlatformDispatcher.scheduleWarmUpFrame` | `M L904C3` | `N beginFrame VoidCallback void Function() F003` · `N drawFrame VoidCallback void Function() F003` | — |
| `PlatformDispatcher.updateSemantics` | `Md L966C3` | `P update SemanticsUpdate` | — |
| `PlatformDispatcher.setApplicationLocale` | `M L1003C3` | `P locale Locale` | — |
| `PlatformDispatcher.computePlatformResolvedLocale` | `M L1029C3` | `P supportedLocales List<Locale>` | — |
| `PlatformDispatcher.scaleFontSize` | `M L1551C3` | `P unscaledFontSize double` | `a1569C5 a1570C5 a1582C5` |
| [`PluginUtilities.getCallbackHandle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/plugins.dart#L45) | `Ms L45C3` | `P callback Function` | — |
| `PluginUtilities.getCallbackFromHandle` | `Ms L61C3` | `P handle CallbackHandle` | — |
| [`PointerData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart#L145) | `C L145C3` | `n viewId int =0` · `n embedderId int =0` · `n timeStamp Duration =Duration.zero` · `n change PointerChange =PointerChange.cancel` · `n kind PointerDeviceKind =PointerDeviceKind.touch` · `n signalKind PointerSignalKind?` · `n device int =0` · `n pointerIdentifier int =0` · `n physicalX double =0.0` · `n physicalY double =0.0` · `n physicalDeltaX double =0.0` · `n physicalDeltaY double =0.0` · `n buttons int =0` · `n obscured bool =false` · `n synthesized bool =false` · `n pressure double =0.0` · `n pressureMin double =0.0` · `n pressureMax double =0.0` · `n distance double =0.0` · `n distanceMax double =0.0` · `n size double =0.0` · `n radiusMajor double =0.0` · `n radiusMinor double =0.0` · `n radiusMin double =0.0` · `n radiusMax double =0.0` · `n orientation double =0.0` · `n tilt double =0.0` · `n platformData int =0` · `n scrollDeltaX double =0.0` · `n scrollDeltaY double =0.0` · `n panX double =0.0` · `n panY double =0.0` · `n panDeltaX double =0.0` · `n panDeltaY double =0.0` · `n scale double =0.0` · `n rotation double =0.0` · `n onRespond PointerDataRespondCallback void Function({bool allowPlatformDefault})? F333` | — |
| `PointerData.respond` | `M L391C3` | `N allowPlatformDefault bool` | — |
| `PointerData.toString` | `M L417C3` | — | — |
| `PointerData.toStringFull` | `M L420C3` | — | — |
| [`PointerDataPacket.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/pointer.dart#L464) | `C L464C3` | `n data List<PointerData> =list[]` | — |

## dart:ui · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Radius.circular`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L938) | `C L938C3` | `P radius double` | — |
| `Radius.elliptical` | `C L944C3` | `P x double` · `P y double` | — |
| `Radius.clamp` | `M L962C3` | `n minimum Radius?` · `n maximum Radius?` | — |
| `Radius.clampValues` | `M L976C3` | `n minimumX double?` · `n minimumY double?` · `n maximumX double?` · `n maximumY double?` | — |
| `Radius.-` | `M L988C3` | — | — |
| `Radius.-` | `M L998C3` | `P other Radius` | — |
| `Radius.+` | `M L1005C3` | `P other Radius` | — |
| `Radius.*` | `M L1012C3` | `P operand double` | — |
| `Radius./` | `M L1019C3` | `P operand double` | — |
| `Radius.~/` | `M L1026C3` | `P operand double` | — |
| `Radius.%` | `M L1034C3` | `P operand double` | — |
| `Radius.lerp` | `Ms L1041C3` | `P a Radius?` · `P b Radius?` · `P t double` | — |
| `Radius.==` | `M L1073C3` | `P other Object` | — |
| `Radius.toString` | `M L1088C3` | — | — |
| [`Rect.fromLTRB`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L628) | `C L628C3` | `P left double` · `P top double` · `P right double` · `P bottom double` | — |
| `Rect.fromLTWH` | `C L634C3` | `P left double` · `P top double` · `P width double` · `P height double` | — |
| `Rect.fromCircle` | `C L645C3` | `N center Offset` · `N radius double` | — |
| `Rect.fromCenter` | `C L654C3` | `N center Offset` · `N width double` · `N height double` | — |
| `Rect.fromPoints` | `C L668C3` | `P a Offset` · `P b Offset` | — |
| `Rect.shift` | `M L747C3` | `P offset Offset` | — |
| `Rect.translate` | `M L755C3` | `P translateX double` · `P translateY double` | — |
| `Rect.inflate` | `M L769C3` | `P delta double` | — |
| `Rect.deflate` | `M L774C3` | `P delta double` | — |
| `Rect.intersect` | `M L777C3` | `P other Rect` | — |
| `Rect.expandToInclude` | `M L790C3` | `P other Rect` | — |
| `Rect.overlaps` | `M L801C3` | `P other Rect` | — |
| `Rect.contains` | `M L866C3` | `P offset Offset` | — |
| `Rect.lerp` | `Ms L876C3` | `P a Rect?` · `P b Rect?` · `P t double` | — |
| `Rect.==` | `M L913C3` | `P other Object` | — |
| `Rect.toString` | `M L931C3` | — | — |
| [`RRect.fromLTRBXY`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1519) | `C L1519C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `P radiusX double` · `P radiusY double` | — |
| `RRect.fromLTRBR` | `C L1545C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `P radius Radius` | — |
| `RRect.fromRectXY` | `C L1565C3` | `P rect Rect` · `P radiusX double` · `P radiusY double` | — |
| `RRect.fromRectAndRadius` | `C L1585C3` | `P rect Rect` · `P radius Radius` | — |
| `RRect.fromLTRBAndCorners` | `C L1605C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `n topLeft Radius =Radius.zero` · `n topRight Radius =Radius.zero` · `n bottomRight Radius =Radius.zero` · `n bottomLeft Radius =Radius.zero` | — |
| `RRect.fromRectAndCorners` | `C L1634C3` | `P rect Rect` · `n topLeft Radius =Radius.zero` · `n topRight Radius =Radius.zero` · `n bottomRight Radius =Radius.zero` · `n bottomLeft Radius =Radius.zero` | — |
| `RRect.contains` | `M L1724C3` | `P point Offset` | — |
| `RRect.lerp` | `Ms L1777C3` | `P a RRect?` · `P b RRect?` · `P t double` | — |
| `RRect.toString` | `M L1802C3` | — | — |
| [`RSTransform.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L2118) | `C L2118C3` | `P scos double` · `P ssin double` · `P tx double` · `P ty double` | — |
| `RSTransform.fromComponents` | `F L2150C3` | `N rotation double` · `N scale double` · `N anchorX double` · `N anchorY double` · `N translateX double` · `N translateY double` | — |
| [`RSuperellipse.fromLTRBXY`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1822) | `C L1822C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `P radiusX double` · `P radiusY double` | — |
| `RSuperellipse.fromLTRBR` | `C L1848C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `P radius Radius` | — |
| `RSuperellipse.fromRectXY` | `C L1868C3` | `P rect Rect` · `P radiusX double` · `P radiusY double` | — |
| `RSuperellipse.fromRectAndRadius` | `C L1888C3` | `P rect Rect` · `P radius Radius` | — |
| `RSuperellipse.fromLTRBAndCorners` | `C L1908C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `n topLeft Radius =Radius.zero` · `n topRight Radius =Radius.zero` · `n bottomRight Radius =Radius.zero` · `n bottomLeft Radius =Radius.zero` | — |
| `RSuperellipse.fromRectAndCorners` | `C L1937C3` | `P rect Rect` · `n topLeft Radius =Radius.zero` · `n topRight Radius =Radius.zero` · `n bottomRight Radius =Radius.zero` · `n bottomLeft Radius =Radius.zero` | — |
| `RSuperellipse.contains` | `M L2011C3` | `P point Offset` | — |
| `RSuperellipse.lerp` | `Ms L2020C3` | `P a RSuperellipse?` · `P b RSuperellipse?` · `P t double` | — |
| `RSuperellipse.toString` | `M L2045C3` | — | — |
| [`runOnPlatformThread`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_isolate.dart#L6) | `T L6C1` | `P computation FutureOr<R> Function() F199` | `t+31C5` |

## dart:ui · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Scene.toImageSync`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L13) | `Ma L13C3` | `P width int` · `P height int` | — |
| `Scene.toImage` | `Ma L18C3` | `P width int` · `P height int` | — |
| `Scene.dispose` | `Ma L27C3` | — | — |
| [`SceneBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L262) | `F L262C3` | — | — |
| `SceneBuilder.pushTransform` | `Ma L264C3` | `P matrix4 Float64List` · `n oldLayer TransformEngineLayer? ?` | — |
| `SceneBuilder.pushOffset` | `Ma L294C3` | `P dx double` · `P dy double` · `n oldLayer OffsetEngineLayer? ?` | — |
| `SceneBuilder.pushClipRect` | `Ma L305C3` | `P rect Rect` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipRectEngineLayer? ?` | — |
| `SceneBuilder.pushClipRRect` | `Ma L321C3` | `P rrect RRect` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipRRectEngineLayer? ?` | — |
| `SceneBuilder.pushClipRSuperellipse` | `Ma L337C3` | `P rsuperellipse RSuperellipse` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipRSuperellipseEngineLayer? ?` | — |
| `SceneBuilder.pushClipPath` | `Ma L353C3` | `P path Path` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipPathEngineLayer? ?` | — |
| `SceneBuilder.pushOpacity` | `Ma L369C3` | `P alpha int` · `n offset Offset? =Offset.zero` · `n oldLayer OpacityEngineLayer? ?` | — |
| `SceneBuilder.pushColorFilter` | `Ma L387C3` | `P filter ColorFilter` · `n oldLayer ColorFilterEngineLayer? ?` | — |
| `SceneBuilder.pushImageFilter` | `Ma L399C3` | `P filter ImageFilter` · `n offset Offset =Offset.zero` · `n oldLayer ImageFilterEngineLayer? ?` | — |
| `SceneBuilder.pushBackdropFilter` | `Ma L415C3` | `P filter ImageFilter` · `n blendMode BlendMode =BlendMode.srcOver` · `n oldLayer BackdropFilterEngineLayer? ?` · `n backdropId int? ?` | — |
| `SceneBuilder.pushShaderMask` | `Ma L447C3` | `P shader Shader` · `P maskRect Rect` · `P blendMode BlendMode` · `n oldLayer ShaderMaskEngineLayer? ?` · `n filterQuality FilterQuality =FilterQuality.low` | — |
| `SceneBuilder.pop` | `Ma L465C3` | — | — |
| `SceneBuilder.addRetained` | `Ma L473C3` | `P retainedLayer EngineLayer` | — |
| `SceneBuilder.addPerformanceOverlay` | `Ma L485C3` | `P enabledOptions int` · `P bounds Rect` | — |
| `SceneBuilder.addPicture` | `Ma L511C3` | `P offset Offset` · `P picture Picture` · `n isComplexHint bool =false` · `n willChangeHint bool =false` | — |
| `SceneBuilder.addTexture` | `Ma L539C3` | `P textureId int` · `n offset Offset =Offset.zero` · `n width double =0.0` · `n height double =0.0` · `n freeze bool =false` · `n filterQuality FilterQuality =FilterQuality.low` | — |
| `SceneBuilder.addPlatformView` | `Ma L559C3` | `P viewId int` · `n offset Offset =Offset.zero` · `n width double =0.0` · `n height double =0.0` | — |
| `SceneBuilder.build` | `Ma L582C3` | — | — |
| [`SemanticsAction.fromIndex`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L352) | `Ms L352C3` | `P index int` | — |
| `SemanticsAction.toString` | `M L354C3` | — | — |
| [`SemanticsActionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3189) | `C L3189C3` | `N type SemanticsAction` · `N viewId int` · `N nodeId int` · `n arguments Object?` | — |
| `SemanticsActionEvent.copyWith` | `M L3212C3` | `n type SemanticsAction?` · `n viewId int?` · `n nodeId int?` · `n arguments Object? =SemanticsActionEvent._noArgumentPlaceholder` | — |
| [`SemanticsFlag.fromIndex`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1077) | `Ms L1077C3` | `P index int` | — |
| `SemanticsFlag.toString` | `M L1079C3` | — | — |
| [`SemanticsFlags.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1224) | `C L1224C3` | `n isChecked CheckedState =CheckedState.none` · `n isSelected Tristate =Tristate.none` · `n isEnabled Tristate =Tristate.none` · `n isToggled Tristate =Tristate.none` · `n isExpanded Tristate =Tristate.none` · `n isRequired Tristate =Tristate.none` · `n isFocused Tristate =Tristate.none` · `n isButton bool =false` · `n isTextField bool =false` · `n isInMutuallyExclusiveGroup bool =false` · `n isHeader bool =false` · `n isObscured bool =false` · `n scopesRoute bool =false` · `n namesRoute bool =false` · `n isHidden bool =false` · `n isImage bool =false` · `n isLiveRegion bool =false` · `n hasImplicitScrolling bool =false` · `n isMultiline bool =false` · `n isReadOnly bool =false` · `n isLink bool =false` · `n isSlider bool =false` · `n isKeyboardKey bool =false` · `n isAccessibilityFocusBlocked bool =false` | — |
| `SemanticsFlags.merge` | `M L1421C3` | `P other SemanticsFlags` | — |
| `SemanticsFlags.copyWith` | `M L1451C3` | `n isChecked CheckedState?` · `n isSelected Tristate?` · `n isEnabled Tristate?` · `n isToggled Tristate?` · `n isExpanded Tristate?` · `n isRequired Tristate?` · `n isFocused Tristate?` · `n isButton bool?` · `n isTextField bool?` · `n isInMutuallyExclusiveGroup bool?` · `n isHeader bool?` · `n isObscured bool?` · `n scopesRoute bool?` · `n namesRoute bool?` · `n isHidden bool?` · `n isImage bool?` · `n isLiveRegion bool?` · `n hasImplicitScrolling bool?` · `n isMultiline bool?` · `n isReadOnly bool?` · `n isLink bool?` · `n isSlider bool?` · `n isKeyboardKey bool?` · `n isAccessibilityFocusBlocked bool?` | — |
| `SemanticsFlags.==` | `M L1506C3` | `P other Object` | — |
| `SemanticsFlags.toStrings` | `M L1564C3` | — | — |
| `SemanticsFlags.hasRepeatedFlags` | `Md L1602C3` | `P other SemanticsFlags` | — |
| `SemanticsFlags.hasConflictingFlags` | `M L1635C3` | `P other SemanticsFlags` | — |
| [`SemanticsUpdate.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L2256) | `Ma L2256C3` | — | — |
| [`SemanticsUpdateBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1804) | `F L1804C3` | — | — |
| `SemanticsUpdateBuilder.updateNode` | `Ma L1807C3` | `N id int` · `N flags SemanticsFlags` · `N actions int` · `N maxValueLength int` · `N currentValueLength int` · `N textSelectionBase int` · `N textSelectionExtent int` · `N platformViewId int` · `N scrollChildren int` · `N scrollIndex int` · `N traversalParent int` · `N scrollPosition double` · `N scrollExtentMax double` · `N scrollExtentMin double` · `N rect Rect` · `N identifier String` · `N label String` · `N labelAttributes List<StringAttribute>` · `N value String` · `N valueAttributes List<StringAttribute>` · `N increasedValue String` · `N increasedValueAttributes List<StringAttribute>` · `N decreasedValue String` · `N decreasedValueAttributes List<StringAttribute>` · `N hint String` · `N hintAttributes List<StringAttribute>` · `N tooltip String` · `N textDirection TextDirection?` · `N transform Float64List` · `N hitTestTransform Float64List` · `N childrenInTraversalOrder Int32List` · `N childrenInHitTestOrder Int32List` · `N additionalActions Int32List` · `n headingLevel int =0` · `n linkUrl String =""` · `n role SemanticsRole =SemanticsRole.none` · `N controlsNodes List<String>?` · `n validationResult SemanticsValidationResult =SemanticsValidationResult.none` · `n hitTestBehavior SemanticsHitTestBehavior =SemanticsHitTestBehavior.defer` · `N inputType SemanticsInputType` · `N locale Locale?` · `N minValue String` · `N maxValue String` | — |
| `SemanticsUpdateBuilder.updateCustomAction` | `Ma L1988C3` | `N id int` · `n label String? ?` · `n hint String? ?` · `n overrideId int =-1` | — |
| `SemanticsUpdateBuilder.build` | `Ma L2005C3` | — | — |
| [`Shader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4854) | `M L4854C3` | — | `a4864C5 a!+4865C7` |
| [`Shadow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8674) | `C L8674C3` | `n color Color =Color(4278190080)` · `n offset Offset =Offset.zero` · `n blurRadius double =0.0` | `a8688C8` |
| `Shadow.convertRadiusToSigma` | `Ms L8714C3` | `P radius double` | — |
| `Shadow.toPaint` | `M L8729C3` | — | — |
| `Shadow.scale` | `M L8745C3` | `P factor double` | — |
| `Shadow.lerp` | `Ms L8751C3` | `P a Shadow?` · `P b Shadow?` · `P t double` | — |
| `Shadow.lerpList` | `Ms L8790C3` | `P a List<Shadow>?` · `P b List<Shadow>?` · `P t double` | — |
| `Shadow.==` | `M L8815C3` | `P other Object` | — |
| `Shadow.toString` | `M L8862C3` | — | — |
| [`SingletonFlutterWindow.computePlatformResolvedLocale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L516) | `M L516C3` | `P supportedLocales List<Locale>` | — |
| `SingletonFlutterWindow.scheduleFrame` | `M L797C3` | — | — |
| `SingletonFlutterWindow.sendPlatformMessage` | `M L859C3` | `P name String` · `P data ByteData?` · `P callback PlatformMessageResponseCallback void Function(ByteData?)? F070` | — |
| `SingletonFlutterWindow.setIsolateDebugName` | `M L904C3` | `P name String` | — |
| [`Size.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L347) | `C L347C3` | `P width double` · `P height double` | — |
| `Size.copy` | `C L350C3` | `P source Size` | — |
| `Size.square` | `C L354C3` | `P dimension double` | — |
| `Size.fromWidth` | `C L362C3` | `P width double` | — |
| `Size.fromHeight` | `C L365C3` | `P height double` | — |
| `Size.fromRadius` | `C L368C3` | `P radius double` | — |
| `Size.-` | `M L427C3` | `P other OffsetBase` | `t450C5` |
| `Size.+` | `M L453C3` | `P other Offset` | — |
| `Size.*` | `M L462C3` | `P operand double` | — |
| `Size./` | `M L469C3` | `P operand double` | — |
| `Size.~/` | `M L476C3` | `P operand double` | — |
| `Size.%` | `M L484C3` | `P operand double` | — |
| `Size.topLeft` | `M L500C3` | `P origin Offset` | — |
| `Size.topCenter` | `M L507C3` | `P origin Offset` | — |
| `Size.topRight` | `M L513C3` | `P origin Offset` | — |
| `Size.centerLeft` | `M L520C3` | `P origin Offset` | — |
| `Size.center` | `M L526C3` | `P origin Offset` | — |
| `Size.centerRight` | `M L533C3` | `P origin Offset` | — |
| `Size.bottomLeft` | `M L539C3` | `P origin Offset` | — |
| `Size.bottomCenter` | `M L546C3` | `P origin Offset` | — |
| `Size.bottomRight` | `M L553C3` | `P origin Offset` | — |
| `Size.contains` | `M L560C3` | `P offset Offset` | — |
| `Size.lerp` | `Ms L573C3` | `P a Size?` · `P b Size?` · `P t double` | — |
| `Size.==` | `M L604C3` | `P other Object` | — |
| `Size.toString` | `M L614C3` | — | — |
| [`SpellOutStringAttribute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1732) | `C L1732C3` | `N range TextRange` | — |
| `SpellOutStringAttribute.copy` | `M L1747C3` | `N range TextRange` | — |
| `SpellOutStringAttribute.toString` | `M L1752C3` | — | — |
| [`StringAttribute.copy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1713) | `Ma L1713C3` | `N range TextRange` | — |
| [`StrutStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2277) | `C L2277C3` | `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n fontSize double?` · `n height double?` · `n leadingDistribution TextLeadingDistribution?` · `n leading double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n forceStrutHeight bool?` | — |
| `StrutStyle.==` | `M L2355C3` | `P other Object` | — |
| [`SystemColor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1695) | `C L1695C3` | `N name String` · `n value Color?` | — |

## dart:ui · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Tangent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3557) | `C L3557C3` | `P position Offset` · `P vector Offset` | — |
| `Tangent.fromAngle` | `F L3562C3` | `P position Offset` · `P angle double` | — |
| [`TargetImageSize.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2612) | `C L2612C3` | `n width int?` · `n height int?` | `a2617C7 a2618C7` |
| `TargetImageSize.toString` | `M L2642C3` | — | — |
| [`TextBox.fromLTRBD`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2472) | `C L2472C3` | `P left double` · `P top double` · `P right double` · `P bottom double` · `P direction TextDirection` | — |
| `TextBox.toRect` | `M L2494C3` | — | — |
| `TextBox.==` | `M L2515C3` | `P other Object` | — |
| `TextBox.toString` | `M L2534C3` | — | — |
| [`TextDecoration.combine`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1365) | `F L1365C3` | `P decorations List<TextDecoration>` | — |
| `TextDecoration.contains` | `M L1379C3` | `P other TextDecoration` | — |
| `TextDecoration.==` | `M L1396C3` | `P other Object` | — |
| `TextDecoration.toString` | `M L1404C3` | — | — |
| [`TextHeightBehavior.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1488) | `C L1488C3` | `n applyHeightToFirstAscent bool =true` · `n applyHeightToLastDescent bool =true` · `n leadingDistribution TextLeadingDistribution =TextLeadingDistribution.proportional` | — |
| `TextHeightBehavior.==` | `M L1555C3` | `P other Object` | — |
| `TextHeightBehavior.toString` | `M L1575C3` | — | — |
| [`TextPosition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2603) | `C L2603C3` | `N offset int` · `n affinity TextAffinity =TextAffinity.downstream` | — |
| `TextPosition.==` | `M L2625C3` | `P other Object` | — |
| `TextPosition.toString` | `M L2636C3` | — | — |
| [`TextRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2644) | `C L2644C3` | `N start int` · `N end int` | `a2655C7 a2656C7` |
| `TextRange.collapsed` | `C L2658C3` | `P offset int` | `a2661C43` |
| `TextRange.textBefore` | `M L2685C3` | `P text String` | `a2687C5` |
| `TextRange.textAfter` | `M L2691C3` | `P text String` | `a2693C5` |
| `TextRange.textInside` | `M L2697C3` | `P text String` | `a2699C5` |
| `TextRange.==` | `M L2703C3` | `P other Object` | — |
| `TextRange.toString` | `M L2714C3` | — | — |
| [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1742) | `C L1742C3` | `n color Color?` · `n decoration TextDecoration?` · `n decorationColor Color?` · `n decorationStyle TextDecorationStyle?` · `n decorationThickness double?` · `n fontWeight FontWeight?` · `n fontStyle FontStyle?` · `n textBaseline TextBaseline?` · `n fontFamily String?` · `n fontFamilyFallback List<String>?` · `n fontSize double?` · `n letterSpacing double?` · `n wordSpacing double?` · `n height double?` · `n leadingDistribution TextLeadingDistribution?` · `n locale Locale?` · `n background Paint?` · `n foreground Paint?` · `n shadows List<Shadow>?` · `n fontFeatures List<FontFeature>?` · `n fontVariations List<FontVariation>?` | `a1795C8` |
| `TextStyle.==` | `M L1853C3` | `P other Object` | — |
| `TextStyle.toString` | `M L1900C3` | — | — |
| [`Tristate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1132) | `C L1132C3` | `P value int` | — |
| `Tristate.hasConflict` | `M L1138C3` | `P other Tristate` | — |
| `Tristate.merge` | `M L1141C3` | `P other Tristate` | — |
| `Tristate.toBoolOrNull` | `M L1152C3` | — | — |

## dart:ui · U

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`UniformArray.[]`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5944) | `M L5944C3` | `P index int` | — |
| [`UniformFloatSlot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5642) | `M L5642C3` | `P val double` | — |
| [`UniformMat2Slot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5764) | `M L5764C3` | `P m00 double` · `P m01 double` · `P m10 double` · `P m11 double` | — |
| [`UniformMat3Slot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5806) | `M L5806C3` | `P m00 double` · `P m01 double` · `P m02 double` · `P m10 double` · `P m11 double` · `P m12 double` · `P m20 double` · `P m21 double` · `P m22 double` | — |
| [`UniformMat4Slot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5872) | `M L5872C3` | `P m00 double` · `P m01 double` · `P m02 double` · `P m03 double` · `P m10 double` · `P m11 double` · `P m12 double` · `P m13 double` · `P m20 double` · `P m21 double` · `P m22 double` · `P m23 double` · `P m30 double` · `P m31 double` · `P m32 double` · `P m33 double` | — |
| [`UniformVec2Slot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5680) | `M L5680C3` | `P x double` · `P y double` | — |
| [`UniformVec3Slot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5706) | `M L5706C3` | `P x double` · `P y double` · `P z double` | — |
| [`UniformVec4Slot.set`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5733) | `M L5733C3` | `P x double` · `P y double` · `P z double` · `P w double` | — |

## dart:ui · V

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Vertices.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6593) | `C L6593C3` | `P mode VertexMode` · `P positions List<Offset>` · `n colors List<Color>?` · `n textureCoordinates List<Offset>?` · `n indices List<int>?` | `t6643C7 t6646C7 a6648C5 t!+6652C13 t6677C7` |
| `Vertices.raw` | `C L6681C3` | `P mode VertexMode` · `P positions Float32List` · `n colors Int32List?` · `n textureCoordinates Float32List?` · `n indices Uint16List?` | `t6733C7 t6738C7 t6741C7 a6743C5 t!+6747C13 t6758C7` |
| `Vertices.dispose` | `M L6772C3` | — | `a6775C5 a6776C5` |
| [`ViewConstraints.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2572) | `C L2572C3` | `n minWidth double =0.0` · `n maxWidth double =double.infinity→Infinity` · `n minHeight double =0.0` · `n maxHeight double =double.infinity→Infinity` | — |
| `ViewConstraints.tight` | `C L2580C3` | `P size Size` | — |
| `ViewConstraints.isSatisfiedBy` | `M L2603C3` | `P size Size` | — |
| `ViewConstraints./` | `M L2614C3` | `P factor double` | — |
| `ViewConstraints.==` | `M L2624C3` | `P other Object` | — |
| `ViewConstraints.toString` | `M L2642C3` | — | — |
| [`ViewFocusEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L3237) | `C L3237C3` | `N viewId int` · `N state ViewFocusState` · `N direction ViewFocusDirection` | — |
| `ViewFocusEvent.toString` | `M L3249C3` | — | — |
| [`ViewPadding.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2539) | `M L2539C3` | — | — |
