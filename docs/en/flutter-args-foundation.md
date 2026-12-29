English | [简体中文](../zh-CN/flutter-args-foundation.md) | [한국어](../ko/flutter-args-foundation.md)

# Flutter arguments · `foundation`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## foundation · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AbstractNode.redepthChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/node.dart#L60) | `Mp L60C3` | `P child AbstractNode` | `a66C5` |
| `AbstractNode.redepthChildren` | `M L73C3` | — | — |
| `AbstractNode.attach` | `M L92C3` | `P owner Object` | `a102C5` |
| `AbstractNode.detach` | `M L106C3` | — | `a116C5 a118C5` |
| `AbstractNode.adoptChild` | `Mp L125C3` | `P child AbstractNode` | `a131C5 a132C5 a!+137C7` |
| `AbstractNode.dropChild` | `Mp L147C3` | `P child AbstractNode` | `a153C5 a154C5` |
| [`AggregatedTimedBlock.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L238) | `C L238C3` | `N name String` · `N duration double` · `N count int` | `a243C7` |
| `AggregatedTimedBlock.toString` | `M L257C3` | — | — |
| [`AggregatedTimings.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L192) | `C L192C3` | `P timedBlocks List<TimedBlock>` | — |
| `AggregatedTimings.getAggregated` | `M L216C3` | `P name String` | — |

## foundation · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`binarySearch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/collections.dart#L109) | `T L109C1` | `P sortedList List<T>` · `P value T` | — |
| [`BindingBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/binding.dart#L145) | `C L145C3` | — | `a155C5 a160C5 a165C5 a167C5 a169C5` |
| `BindingBase.initInstances` | `Mp L247C3` | — | `a288C5 a289C5` |
| `BindingBase.checkInstance` | `Msp L323C3` | `P instance T?` | `a336C5 t!+338C9 a!+360C9 t!+361C9 t!+382C11 t!+400C11 t!+413C9` |
| `BindingBase.debugBindingType` | `Ms L429C3` | — | — |
| `BindingBase.debugCheckZone` | `M L478C3` | `P entryPoint String` | `a518C5 a!+519C7 t!+538C11` |
| `BindingBase.initServiceExtensions` | `Mp L553C3` | — | `a574C5 a576C5 a608C5 a653C5` |
| `BindingBase.lockEvents` | `Mp L669C3` | `P callback Future<void> Function() F053` | — |
| `BindingBase.unlocked` | `Mp L715C3` | — | `a721C5` |
| `BindingBase.reassembleApplication` | `M L724C3` | — | — |
| `BindingBase.performReassemble` | `Mp L746C3` | — | — |
| `BindingBase.registerSignalServiceExtension` | `Mp L763C3` | `N name String` · `N callback AsyncCallback Future<void> Function() F053` | — |
| `BindingBase.registerBoolServiceExtension` | `Mp L781C3` | `N name String` · `N getter AsyncValueGetter Future<bool> Function() F040` · `N setter AsyncValueSetter Future<void> Function(bool) F197` | — |
| `BindingBase.registerNumericServiceExtension` | `Mp L813C3` | `N name String` · `N getter AsyncValueGetter Future<double> Function() F193` · `N setter AsyncValueSetter Future<void> Function(double) F198` | — |
| `BindingBase.postEvent` | `Mp L862C3` | `P eventKind String` · `P eventData Map<String, dynamic>` | — |
| `BindingBase.registerStringServiceExtension` | `Mp L872C3` | `N name String` · `N getter AsyncValueGetter Future<String> Function() F189` · `N setter AsyncValueSetter Future<void> Function(String) F196` | — |
| `BindingBase.registerServiceExtension` | `Mp L902C3` | `N name String` · `N callback ServiceExtensionCallback Future<Map<String, dynamic>> Function(Map<String, String>) F118` | `a+958C7 a+959C7` |
| `BindingBase.toString` | `M L1003C3` | — | — |
| [`BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L12) | `Cu L12C3` | `P _length int` | `a13C28` |
| `BitField.filled` | `Cu L15C3` | `P _length int` · `P value bool` | `a17C7` |
| `BitField.[]` | `Mu L28C3` | `P index T` | `a31C5` |
| `BitField.[]=` | `Mu L35C3` | `P index T` · `P value bool` | `a38C5` |
| `BitField.reset` | `Mu L46C3` | `p value bool =false` | — |
| [`BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart#L18) | `Cu L18C3` | `P length int` | — |
| `BitField.filled` | `Cu L23C3` | `P length int` · `P value bool` | — |
| `BitField.[]` | `Mu L28C3` | `P index T` | `t30C5` |
| `BitField.[]=` | `Mu L33C3` | `P index T` · `P value bool` | `t35C5` |
| `BitField.reset` | `Mu L38C3` | `p value bool =false` | `t40C5` |
| [`BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/bitfield.dart#L21) | `F L21C3` | `P length int` | — |
| `BitField.filled` | `F L26C3` | `P length int` · `P value bool` | — |
| `BitField.[]` | `Ma L34C3` | `P index T` | — |
| `BitField.[]=` | `Ma L37C3` | `P index T` · `P value bool` | — |
| `BitField.reset` | `Ma L43C3` | `p value bool =false` | — |

## foundation · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`CachingIterable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/basic_types.dart#L108) | `C L108C3` | `P _prefillIterator Iterator<E>` | — |
| `CachingIterable.map` | `M L145C3` | `P toElement T Function(E) F230` | — |
| `CachingIterable.where` | `M L150C3` | `P test bool Function(E) F098` | — |
| `CachingIterable.expand` | `M L155C3` | `P toElements Iterable<T> Function(E) F208` | — |
| `CachingIterable.take` | `M L160C3` | `P count int` | — |
| `CachingIterable.takeWhile` | `M L165C3` | `P test bool Function(E) F098` | — |
| `CachingIterable.skip` | `M L170C3` | `P count int` | — |
| `CachingIterable.skipWhile` | `M L175C3` | `P test bool Function(E) F098` | — |
| `CachingIterable.elementAt` | `M L186C3` | `P index int` | `t191C9` |
| `CachingIterable.toList` | `M L197C3` | `n growable bool =true` | — |
| [`Category.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L41) | `C L41C3` | `P sections List<String>` | — |
| [`compute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_isolates_io.dart#L13) | `Tu L13C1` | `P callback ComputeCallback FutureOr<R> Function(M) F082` · `P message M` · `n debugLabel String?` | — |
| [`compute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_isolates_web.dart#L9) | `Tu L9C1` | `P callback ComputeCallback FutureOr<R> Function(M) F082` · `P message M` · `n debugLabel String?` | — |
| [`compute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/isolates.dart#L30) | `T L30C1` | `P callback ComputeCallback FutureOr<R> Function(M) F082` · `P message M` · `n debugLabel String?` | — |
| [`consolidateHttpClientResponseBytes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/consolidate_response.dart#L31) | `T L31C1` | `P response HttpClientResponse` · `n autoUncompress bool =true` · `n onBytesReceived BytesReceivedCallback void Function(int, int?)? F330` | — |

## foundation · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugAssertAllFoundationVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/debug.dart#L23) | `T L23C1` | `P reason String` · `n debugPrintOverride DebugPrintCallback void Function(String?, {int? wrapWidth}) F320 =fn debugPrintThrottled` | `a+40C3 t!+45C7` |
| [`debugDefaultTargetPlatformOverride`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106) | `S L106C1` | `P value TargetPlatform?` | `t+108C5` |
| [`debugFormatDouble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/debug.dart#L109) | `T L109C1` | `P value double?` | — |
| [`debugInstrumentAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/debug.dart#L68) | `T L68C1` | `P description String` · `P action Future<T> Function() F190` | `a+84C3` |
| [`debugMaybeDispatchCreated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/debug.dart#L138) | `T L138C1` | `P flutterLibrary String` · `P className String` · `P object Object` | — |
| [`debugMaybeDispatchDisposed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/debug.dart#L161) | `T L161C1` | `P object Object` | — |
| [`debugPrintStack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L1198) | `T L1198C1` | `n stackTrace StackTrace?` · `n label String?` · `n maxFrames int?` | — |
| [`debugPrintSynchronously`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/print.dart#L54) | `T L54C1` | `P message String?` · `n wrapWidth int?` | — |
| [`debugPrintThrottled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/print.dart#L70) | `T L70C1` | `P message String?` · `n wrapWidth int?` | — |
| [`debugWordWrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/print.dart#L130) | `T L130C1` | `P message String` · `P width int` · `n wrapIndent String =""` | `a+205C13 a+210C11` |
| [`describeEnum`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2983) | `Td L2983C1` | `P enumEntry Object` | `a+3021C3` |
| [`describeIdentity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2971) | `T L2971C1` | `P object Object?` | — |
| [`Diagnosticable.toStringShort`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3084) | `M L3084C3` | — | — |
| `Diagnosticable.toString` | `M L3092C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | `a3095C5` |
| `Diagnosticable.toDiagnosticsNode` | `M L3103C3` | `n name String?` · `n style DiagnosticsTreeStyle?` | — |
| `Diagnosticable.debugFillProperties` | `Mp L3116C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DiagnosticableNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2899) | `C L2899C3` | `n name String? ↑∅` · `N value T` · `N style DiagnosticsTreeStyle?` | — |
| `DiagnosticableNode.getProperties` | `M L2936C3` | — | — |
| `DiagnosticableNode.getChildren` | `M L2940C3` | — | — |
| `DiagnosticableNode.toDescription` | `M L2945C3` | `n parentConfiguration TextTreeConfiguration?` | `a2948C5` |
| [`DiagnosticableTree.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3345) | `C L3345C3` | — | — |
| `DiagnosticableTree.toStringShallow` | `M L3349C3` | `n joiner String =", "` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` | `a3368C5` |
| `DiagnosticableTree.toStringDeep` | `M L3383C3` | `n prefixLineOne String =""` · `n prefixOtherLines String?` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` · `n wrapWidth int =65` | — |
| `DiagnosticableTree.toStringShort` | `M L3418C3` | — | — |
| `DiagnosticableTree.toDiagnosticsNode` | `M L3421C3` | `n name String?` · `n style DiagnosticsTreeStyle?` | — |
| `DiagnosticableTree.debugDescribeChildren` | `Mp L3426C3` | — | — |
| [`DiagnosticableTreeMixin.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3451) | `M L3451C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| `DiagnosticableTreeMixin.toStringShallow` | `M L3456C3` | `n joiner String =", "` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` | `a3459C5` |
| `DiagnosticableTreeMixin.toStringDeep` | `M L3474C3` | `n prefixLineOne String =""` · `n prefixOtherLines String?` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` · `n wrapWidth int =65` | — |
| `DiagnosticableTreeMixin.toStringShort` | `M L3489C3` | — | — |
| `DiagnosticableTreeMixin.toDiagnosticsNode` | `M L3492C3` | `n name String?` · `n style DiagnosticsTreeStyle?` | — |
| `DiagnosticableTreeMixin.debugDescribeChildren` | `M L3497C3` | — | — |
| `DiagnosticableTreeMixin.debugFillProperties` | `M L3500C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DiagnosticableTreeNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2958) | `C L2958C3` | `n name String? ↑∅` · `N value DiagnosticableTree` · `N style DiagnosticsTreeStyle?` | — |
| `DiagnosticableTreeNode.getChildren` | `M L2961C3` | — | — |
| [`DiagnosticPropertiesBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3031) | `C L3031C3` | — | — |
| `DiagnosticPropertiesBuilder.fromProperties` | `C L3035C3` | `P properties List<DiagnosticsNode>` | — |
| `DiagnosticPropertiesBuilder.add` | `M L3038C3` | `P property DiagnosticsNode` | `a3040C5` |
| [`DiagnosticsBlock.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3509) | `C L3509C3` | `n name String? ↑∅` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.whitespace` · `n showName bool =true` · `n showSeparator bool ↑=true` · `n linePrefix String? ↑∅` · `n value Object?` · `n description String?` · `n level DiagnosticLevel =DiagnosticLevel.info` · `n allowTruncate bool =false` · `n children List<DiagnosticsNode> =list[]` · `n properties List<DiagnosticsNode> =list[]` | — |
| `DiagnosticsBlock.getChildren` | `M L3540C3` | — | — |
| `DiagnosticsBlock.getProperties` | `M L3543C3` | — | — |
| `DiagnosticsBlock.toDescription` | `M L3546C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| [`DiagnosticsNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L1464) | `C L1464C3` | `N name String?` · `n style DiagnosticsTreeStyle?` · `n showName bool =true` · `n showSeparator bool =true` · `n linePrefix String?` | `a1474C8` |
| `DiagnosticsNode.message` | `F L1484C3` | `P message String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel =DiagnosticLevel.info` · `n allowWrap bool =true` | — |
| `DiagnosticsNode.toDescription` | `Ma L1514C3` | `n parentConfiguration TextTreeConfiguration? ?` | — |
| `DiagnosticsNode.isFiltered` | `M L1528C3` | `P minLevel DiagnosticLevel` | — |
| `DiagnosticsNode.getProperties` | `Ma L1574C3` | — | — |
| `DiagnosticsNode.getChildren` | `Ma L1580C3` | — | — |
| `DiagnosticsNode.toTimelineArguments` | `M L1590C3` | — | `t1606C9` |
| `DiagnosticsNode.toJsonMap` | `M L1627C3` | `P delegate DiagnosticsSerializationDelegate` | `a1641C5` |
| `DiagnosticsNode.toJsonMapIterative` | `M L1672C3` | `P delegate DiagnosticsSerializationDelegate` | `a1684C5` |
| `DiagnosticsNode.toJsonList` | `Ms L1692C3` | `P nodes List<DiagnosticsNode>?` · `P parent DiagnosticsNode?` · `P delegate DiagnosticsSerializationDelegate` | — |
| `DiagnosticsNode.toString` | `M L1721C3` | `n parentConfiguration TextTreeConfiguration?` · `n minLevel DiagnosticLevel =DiagnosticLevel.info` | `a1739C5 a1740C5` |
| `DiagnosticsNode.toStringDeep` | `M L1783C3` | `n prefixLineOne String =""` · `n prefixOtherLines String?` · `n parentConfiguration TextTreeConfiguration?` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` · `n wrapWidth int =65` | `a1814C5` |
| [`DiagnosticsProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2561) | `C L2561C3` | `P name String?` · `P value T?` · `n description String?` · `n ifNull String?` · `n ifEmpty String?` · `n showName bool ↑=true` · `n showSeparator bool ↑=true` · `n defaultValue Object? =kNoDefaultValue` · `n tooltip String?` · `n missingIfNull bool =false` · `n linePrefix String? ↑∅` · `n expandableValue bool =false` · `n allowWrap bool =true` · `n allowNameWrap bool =true` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel =DiagnosticLevel.info` | — |
| `DiagnosticsProperty.lazy` | `C L2591C3` | `P name String?` · `P computeValue ComputePropertyValueCallback T? Function() F233` · `n description String?` · `n ifNull String?` · `n ifEmpty String?` · `n showName bool ↑=true` · `n showSeparator bool ↑=true` · `n defaultValue Object? =kNoDefaultValue` · `n tooltip String?` · `n missingIfNull bool =false` · `n expandableValue bool =false` · `n allowWrap bool =true` · `n allowNameWrap bool =true` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel =DiagnosticLevel.info` | `a2616C8` |
| `DiagnosticsProperty.toJsonMap` | `M L2636C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| `DiagnosticsProperty.valueToString` | `M L2688C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| `DiagnosticsProperty.toDescription` | `M L2709C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| `DiagnosticsProperty.getProperties` | `M L2867C3` | — | — |
| `DiagnosticsProperty.getChildren` | `M L2881C3` | — | — |
| [`DiagnosticsSerializationDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3556) | `F L3556C3` | `n subtreeDepth int →=0` · `n includeProperties bool →=false` | — |
| `DiagnosticsSerializationDelegate.additionalNodeProperties` | `Ma L3565C3` | `P node DiagnosticsNode` · `n fullDetails bool =true` | — |
| `DiagnosticsSerializationDelegate.filterChildren` | `Ma L3572C3` | `P nodes List<DiagnosticsNode>` · `P owner DiagnosticsNode` | — |
| `DiagnosticsSerializationDelegate.filterProperties` | `Ma L3584C3` | `P nodes List<DiagnosticsNode>` · `P owner DiagnosticsNode` | — |
| `DiagnosticsSerializationDelegate.truncateNodesList` | `Ma L3598C3` | `P nodes List<DiagnosticsNode>` · `P owner DiagnosticsNode?` | — |
| `DiagnosticsSerializationDelegate.delegateForNode` | `Ma L3610C3` | `P node DiagnosticsNode` | — |
| `DiagnosticsSerializationDelegate.copyWith` | `Ma L3647C3` | `n subtreeDepth int ?` · `n includeProperties bool ?` | — |
| [`DiagnosticsStackTrace.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L1238) | `C L1238C3` | `P name String` · `P stack StackTrace?` · `n stackFilter IterableFilter Iterable<String> Function(Iterable<String>)? F085` · `n showSeparator bool ↑=true` | — |
| `DiagnosticsStackTrace.singleFrame` | `C L1259C3` | `P name String` · `N frame String` · `n showSeparator bool ↑=true` | — |
| [`DocumentationIcon.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L76) | `C L76C3` | `P url String` | — |
| [`DoubleProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2045) | `C L2045C3` | `P name String` · `P value double?` · `n ifNull String? ↑∅` · `n unit String? ↑∅` · `n tooltip String? ↑∅` · `n defaultValue Object? ↑=kNoDefaultValue` · `n showName bool ↑=true` · `n style DiagnosticsTreeStyle ↑=DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `DoubleProperty.lazy` | `C L2058C3` | `P name String` · `P computeValue ComputePropertyValueCallback double? Function() F292` · `n ifNull String? ↑∅` · `n showName bool ↑=true` · `n unit String? ↑∅` · `n tooltip String? ↑∅` · `n defaultValue Object? ↑=kNoDefaultValue` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `DoubleProperty.numberToString` | `M L2073C3` | — | — |

## foundation · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`EnumProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2340) | `C L2340C3` | `P name String` · `P value T?` · `n defaultValue Object? ↑=kNoDefaultValue` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `EnumProperty.valueToString` | `M L2345C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| [`ErrorDescription.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L248) | `C L248C3` | `P message String` | — |
| [`ErrorHint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L323) | `C L323C3` | `P message String` | — |
| [`ErrorSpacer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L343) | `C L343C3` | — | — |
| [`ErrorSummary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L287) | `C L287C3` | `P message String` | — |
| [`ErrorToConsoleDumper.dump`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_error_dumper_io.dart#L9) | `Ms L9C3` | `P message String` | — |
| `ErrorToConsoleDumper.addWebDumpListener` | `Ms L12C3` | `P listener void Function(String) F178` | — |
| `ErrorToConsoleDumper.clearWebDumpListeners` | `Ms L15C3` | — | — |
| [`ErrorToConsoleDumper.dump`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_error_dumper_web.dart#L13) | `Msu L13C3` | `P message String` | — |
| `ErrorToConsoleDumper.addWebDumpListener` | `Msu L25C3` | `P listener void Function(String) F178` | — |
| `ErrorToConsoleDumper.clearWebDumpListeners` | `Msu L30C3` | — | — |

## foundation · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Factory.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/basic_types.dart#L246) | `C L246C3` | `P constructor ValueGetter T Function() F065` | — |
| `Factory.toString` | `M L255C3` | — | — |
| [`FlagProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2174) | `C L2174C3` | `P name String` · `N value bool?` · `n ifTrue String?` · `n ifFalse String?` · `n showName bool =false` · `n defaultValue Object?` · `n level DiagnosticLevel =DiagnosticLevel.info` | `a2186C8` |
| `FlagProperty.toJsonMap` | `M L2189C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| `FlagProperty.valueToString` | `M L2214C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| [`FlagsSummary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2476) | `C L2476C3` | `P name String` · `P value Map<String, T?>` · `n ifEmpty String? ↑∅` · `n showName bool ↑=true` · `n showSeparator bool ↑=true` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `FlagsSummary.valueToString` | `M L2493C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| `FlagsSummary.toJsonMap` | `M L2522C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| [`FlutterError.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L754) | `F L754C3` | `P message String` | — |
| `FlutterError.fromParts` | `C L783C3` | `P diagnostics List<DiagnosticsNode>` | `a833C7 a837C5 a860C5 t!+896C9` |
| `FlutterError.resetErrorCount` | `Ms L987C3` | — | — |
| `FlutterError.dumpErrorToConsole` | `Ms L1001C3` | `P details FlutterErrorDetails` · `n forceReport bool =false` | `a1015C5` |
| `FlutterError.addDefaultStackFilter` | `Ms L1048C3` | `P filter StackFilter` | — |
| `FlutterError.defaultStackFilter` | `Ms L1059C3` | `P frames Iterable<String>` | — |
| `FlutterError.debugFillProperties` | `M L1148C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `FlutterError.toStringShort` | `M L1153C3` | — | — |
| `FlutterError.toString` | `M L1156C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| `FlutterError.reportError` | `Ms L1167C3` | `P details FlutterErrorDetails` | — |
| [`FlutterErrorDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L375) | `C L375C3` | `N exception Object` · `n stack StackTrace?` · `n library String? ="Flutter framework"` · `n context DiagnosticsNode?` · `n stackFilter IterableFilter Iterable<String> Function(Iterable<String>)? F085` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` · `n silent bool =false` | — |
| `FlutterErrorDetails.copyWith` | `M L390C3` | `n context DiagnosticsNode?` · `n exception Object?` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` · `n library String?` · `n silent bool?` · `n stack StackTrace?` · `n stackFilter IterableFilter Iterable<String> Function(Iterable<String>)? F085` | — |
| `FlutterErrorDetails.exceptionAsString` | `M L572C3` | — | — |
| `FlutterErrorDetails.debugFillProperties` | `M L655C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `FlutterErrorDetails.toStringShort` | `M L730C3` | — | — |
| `FlutterErrorDetails.toString` | `M L735C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| `FlutterErrorDetails.toDiagnosticsNode` | `M L740C3` | `n name String?` · `n style DiagnosticsTreeStyle?` | — |
| [`FlutterMemoryAllocations.addListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/memory_allocations.dart#L141) | `M L141C3` | `P listener ObjectEventListener void Function(ObjectEvent) F165` | — |
| `FlutterMemoryAllocations.removeListener` | `M L167C3` | `P listener ObjectEventListener void Function(ObjectEvent) F165` | — |
| `FlutterMemoryAllocations.dispatchObjectEvent` | `M L229C3` | `P event ObjectEvent` | — |
| `FlutterMemoryAllocations.dispatchObjectCreated` | `M L281C3` | `N library String` · `N className String` · `N object Object` | — |
| `FlutterMemoryAllocations.dispatchObjectDisposed` | `M L295C3` | `N object Object` | — |
| [`FlutterTimeline.startSync`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L59) | `Ms L59C3` | `P name String` · `n arguments Map<String, Object?>?` · `n flow Flow?` | — |
| `FlutterTimeline.finishSync` | `Ms L73C3` | — | — |
| `FlutterTimeline.instantSync` | `Ms L83C3` | `P name String` · `n arguments Map<String, Object?>?` | — |
| `FlutterTimeline.timeSync` | `Ms L90C3` | `P name String` · `P function TimelineSyncFunction T Function() F065` · `n arguments Map<String, Object?>?` · `n flow Flow?` | — |
| `FlutterTimeline.debugCollect` | `Ms L120C3` | — | `t130C7 t133C7` |
| `FlutterTimeline.debugReset` | `Ms L140C3` | — | `t149C7` |

## foundation · H

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`HashedObserverList.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/observer_list.dart#L111) | `M L111C3` | `P item T` | — |
| `HashedObserverList.remove` | `M L118C3` | `P item T` | — |
| `HashedObserverList.clear` | `M L136C3` | — | — |
| `HashedObserverList.contains` | `M L139C3` | `P element Object?` | — |
| `HashedObserverList.toList` | `M L151C3` | `n growable bool =true` | — |

## foundation · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`IntProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2081) | `C L2081C3` | `P name String` · `P value int?` · `n ifNull String? ↑∅` · `n showName bool ↑=true` · `n unit String? ↑∅` · `n defaultValue Object? ↑=kNoDefaultValue` · `n style DiagnosticsTreeStyle ↑=DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `IntProperty.numberToString` | `M L2093C3` | — | — |
| [`IterableProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2252) | `C L2252C3` | `P name String` · `P value Iterable<T>?` · `n defaultValue Object? ↑=kNoDefaultValue` · `n ifNull String? ↑∅` · `n ifEmpty String? ="[]"` · `n style DiagnosticsTreeStyle ↑=DiagnosticsTreeStyle.singleLine` · `n showName bool ↑=true` · `n showSeparator bool ↑=true` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `IterableProperty.valueToString` | `M L2271C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| `IterableProperty.toJsonMap` | `M L2316C3` | `P delegate DiagnosticsSerializationDelegate` | — |

## foundation · K

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Key.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L41) | `F L41C3` | `P value String` | — |
| `Key.empty` | `Cp L46C3` | — | — |

## foundation · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`lerpDuration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/basic_types.dart#L261) | `T L261C1` | `P a Duration` · `P b Duration` · `P t double` | — |
| [`LicenseEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/licenses.dart#L52) | `C L52C3` | — | — |
| [`LicenseEntryWithLineBreaks.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/licenses.dart#L129) | `C L129C3` | `P packages List<String>` · `P text String` | — |
| [`LicenseParagraph.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/licenses.dart#L21) | `C L21C3` | `P text String` · `P indent int` | — |
| [`LicenseRegistry.addLicense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/licenses.dart#L303) | `Ms L303C3` | `P collector LicenseEntryCollector Stream<LicenseEntry> Function() F227` | — |
| `LicenseRegistry.reset` | `Mst L335C3` | — | — |
| [`listEquals`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/collections.dart#L43) | `T L43C1` | `P a List<T>?` · `P b List<T>?` | — |
| [`LocalKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L63) | `C L63C3` | — | — |

## foundation · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`mapEquals`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/collections.dart#L76) | `T L76C1` | `P a Map<T, U>?` · `P b Map<T, U>?` | — |
| [`mergeSort`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/collections.dart#L135) | `T L135C1` | `P list List<T>` · `n start int =0` · `n end int?` · `n compare int Function(T, T)? F296` | — |
| [`MessageProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L1920) | `C L1920C3` | `P name String` · `P message String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel =DiagnosticLevel.info` | — |

## foundation · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ObjectCreated.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/memory_allocations.dart#L59) | `C L59C3` | `N library String` · `N className String` · `N object Object` | — |
| `ObjectCreated.toMap` | `M L71C3` | — | — |
| [`ObjectDisposed.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/memory_allocations.dart#L85) | `C L85C3` | `N object Object` | — |
| `ObjectDisposed.toMap` | `M L88C3` | — | — |
| [`ObjectEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/memory_allocations.dart#L33) | `C L33C3` | `N object Object` | — |
| `ObjectEvent.toMap` | `Ma L42C3` | — | — |
| [`ObjectFlagProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2374) | `C L2374C3` | `P name String` · `P value T?` · `n ifPresent String?` · `n ifNull String? ↑∅` · `n showName bool =false` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | `a2386C8` |
| `ObjectFlagProperty.has` | `C L2388C3` | `P name String` · `P value T?` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `ObjectFlagProperty.valueToString` | `M L2403C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| `ObjectFlagProperty.toJsonMap` | `M L2444C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| [`objectRuntimeType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/object.dart#L5) | `T L5C1` | `P object Object?` · `P optimizedValue String` | `a+14C3` |
| [`ObserverList.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/observer_list.dart#L32) | `M L32C3` | `P item T` | — |
| `ObserverList.remove` | `M L40C3` | `P item T` | — |
| `ObserverList.clear` | `M L54C3` | — | — |
| `ObserverList.contains` | `M L61C3` | `P element Object?` | — |
| `ObserverList.toList` | `M L84C3` | `n growable bool =true` | — |

## foundation · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`PartialStackFrame.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L57) | `C L57C3` | `N package Pattern` · `N className String` · `N method String` | — |
| `PartialStackFrame.matches` | `M L83C3` | `P stackFrame StackFrame` | — |
| [`PercentProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2100) | `C L2100C3` | `P name String` · `P fraction double?` · `n ifNull String? ↑∅` · `n showName bool ↑=true` · `n tooltip String? ↑∅` · `n unit String? ↑∅` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `PercentProperty.valueToString` | `M L2116C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| `PercentProperty.numberToString` | `M L2124C3` | — | — |
| [`PersistentHashMap.empty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/persistent_hash_map.dart#L26) | `C L26C3` | — | — |
| `PersistentHashMap.put` | `M L33C3` | `P key K` · `P value V` | — |
| `PersistentHashMap.[]` | `M L45C3` | `P key K` | — |

## foundation · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ReadBuffer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L174) | `C L174C3` | `P data ByteData` | — |
| `ReadBuffer.getUint8` | `M L186C3` | — | — |
| `ReadBuffer.getUint16` | `M L191C3` | `n endian Endian?` | — |
| `ReadBuffer.getUint32` | `M L198C3` | `n endian Endian?` | — |
| `ReadBuffer.getInt32` | `M L205C3` | `n endian Endian?` | — |
| `ReadBuffer.getInt64` | `M L212C3` | `n endian Endian?` | — |
| `ReadBuffer.getFloat64` | `M L219C3` | `n endian Endian?` | — |
| `ReadBuffer.getUint8List` | `M L227C3` | `P length int` | — |
| `ReadBuffer.getInt32List` | `M L234C3` | `P length int` | — |
| `ReadBuffer.getInt64List` | `M L242C3` | `P length int` | — |
| `ReadBuffer.getFloat32List` | `M L250C3` | `P length int` | — |
| `ReadBuffer.getFloat64List` | `M L258C3` | `P length int` | — |
| [`RepetitiveStackFrameFilter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L125) | `C L125C3` | `N frames List<PartialStackFrame>` · `N replacement String` | — |
| `RepetitiveStackFrameFilter.filter` | `M L143C3` | `P stackFrames List<StackFrame>` · `P reasons List<String?>` | — |

## foundation · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`setEquals`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/collections.dart#L10) | `T L10C1` | `P a Set<T>?` · `P b Set<T>?` | — |
| [`shortHash`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2965) | `T L2965C1` | `P object Object?` | — |
| [`StackFilter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L103) | `C L103C3` | — | — |
| `StackFilter.filter` | `Ma L107C3` | `P stackFrames List<StackFrame>` · `P reasons List<String?>` | — |
| [`StackFrame.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/stack_frame.dart#L23) | `C L23C3` | `N number int` · `N column int` · `N line int` · `N packageScheme String` · `N package String` · `N packagePath String` · `n className String =""` · `N method String` · `n isConstructor bool =false` · `N source String` | — |
| `StackFrame.fromStackTrace` | `Ms L64C3` | `P stack StackTrace` | — |
| `StackFrame.fromStackString` | `Ms L71C3` | `P stack String` | — |
| `StackFrame.fromStackTraceLine` | `Ms L194C3` | `P line String` | `a211C5` |
| `StackFrame.==` | `M L305C3` | `P other Object` | — |
| `StackFrame.toString` | `M L320C3` | — | — |
| [`StringProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L1939) | `C L1939C3` | `P name String` · `P value String?` · `n description String? ↑∅` · `n tooltip String? ↑∅` · `n showName bool ↑=true` · `n defaultValue Object? ↑=kNoDefaultValue` · `n quoted bool =true` · `n ifEmpty String? ↑∅` · `n style DiagnosticsTreeStyle ↑=DiagnosticsTreeStyle.singleLine` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` | — |
| `StringProperty.toJsonMap` | `M L1956C3` | `P delegate DiagnosticsSerializationDelegate` | — |
| `StringProperty.valueToString` | `M L1963C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| [`Summary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L113) | `C L113C3` | `P text String` | — |
| [`SynchronousFuture.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/synchronous_future.dart#L20) | `C L20C3` | `P _value T` | — |
| `SynchronousFuture.asStream` | `M L30C3` | — | — |
| `SynchronousFuture.catchError` | `M L38C3` | `P onError Function` · `n test bool Function(Object)? F152` | — |
| `SynchronousFuture.then` | `M L42C3` | `P onValue FutureOr<R> Function(T) F200` · `n onError Function?` | — |
| `SynchronousFuture.timeout` | `M L50C3` | `P timeLimit Duration` · `n onTimeout FutureOr<T> Function()? F203` | — |
| `SynchronousFuture.whenComplete` | `M L55C3` | `P action FutureOr<dynamic> Function() F204` | — |

## foundation · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`TextTreeConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L235) | `C L235C3` | `N prefixLineOne String` · `N prefixOtherLines String` · `N prefixLastChildLineOne String` · `N prefixOtherLinesRootNode String` · `N linkCharacter String` · `N propertyPrefixIfChildren String` · `N propertyPrefixNoChildren String` · `n lineBreak String =U+000A` · `n lineBreakProperties bool =true` · `n afterName String =":"` · `n afterDescriptionIfBody String =""` · `n afterDescription String =""` · `n beforeProperties String =""` · `n afterProperties String =""` · `n mandatoryAfterProperties String =""` · `n propertySeparator String =""` · `n bodyIndent String =""` · `n footer String =""` · `n showChildren bool =true` · `n addBlankLineIfNoChildren bool =true` · `n isNameOnOwnLine bool =false` · `n isBlankLineBetweenPropertiesAndChildren bool =true` · `n beforeName String =""` · `n suffixLineOne String =""` · `n mandatoryFooter String =""` | — |
| [`TextTreeRenderer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L1086) | `C L1086C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.debug` · `n wrapWidth int =100` · `n wrapWidthProperties int =65` · `n maxDescendentsTruncatableNode int =-1` | — |
| `TextTreeRenderer.render` | `M L1124C3` | `P node DiagnosticsNode` · `n prefixLineOne String =""` · `n prefixOtherLines String?` · `n parentConfiguration TextTreeConfiguration?` | — |
| [`TimedBlock.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L159) | `C L159C3` | `N name String` · `N start double` · `N end double` | `a164C7` |
| `TimedBlock.toString` | `M L183C3` | — | — |

## foundation · U

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`UniqueKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L73) | `C L73C3` | — | — |
| `UniqueKey.toString` | `M L81C3` | — | — |

## foundation · V

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ValueKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L138) | `C L138C3` | `P value T` | — |
| `ValueKey.==` | `M L144C3` | `P other Object` | — |
| `ValueKey.toString` | `M L155C3` | — | — |

## foundation · W

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`WriteBuffer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L18) | `F L18C3` | `n startCapacity int =8` | `a24C5` |
| `WriteBuffer.putUint8` | `M L74C3` | `P byte int` | `a76C5` |
| `WriteBuffer.putUint16` | `M L80C3` | `P value int` · `n endian Endian?` | `a82C5` |
| `WriteBuffer.putUint32` | `M L87C3` | `P value int` · `n endian Endian?` | `a89C5` |
| `WriteBuffer.putInt32` | `M L94C3` | `P value int` · `n endian Endian?` | `a96C5` |
| `WriteBuffer.putInt64` | `M L101C3` | `P value int` · `n endian Endian?` | `a103C5` |
| `WriteBuffer.putFloat64` | `M L108C3` | `P value double` · `n endian Endian?` | `a110C5` |
| `WriteBuffer.putUint8List` | `M L116C3` | `P list Uint8List` | `a118C5` |
| `WriteBuffer.putInt32List` | `M L122C3` | `P list Int32List` | `a124C5` |
| `WriteBuffer.putInt64List` | `M L129C3` | `P list Int64List` | `a131C5` |
| `WriteBuffer.putFloat32List` | `M L136C3` | `P list Float32List` | `a138C5` |
| `WriteBuffer.putFloat64List` | `M L143C3` | `P list Float64List` | `a145C5` |
| `WriteBuffer.done` | `M L158C3` | — | `t161C7` |
