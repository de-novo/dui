English | [简体中文](../zh-CN/flutter-args-services.md) | [한국어](../ko/flutter-args-services.md)

# Flutter arguments · `services`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## services · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AndroidMotionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L454) | `C L454C3` | `N downTime int` · `N eventTime int` · `N action int` · `N pointerCount int` · `N pointerProperties List<AndroidPointerProperties>` · `N pointerCoords List<AndroidPointerCoords>` · `N metaState int` · `N buttonState int` · `N xPrecision double` · `N yPrecision double` · `N deviceId int` · `N edgeFlags int` · `N source int` · `N flags int` · `N motionEventId int` | `a471C8 a472C8` |
| `AndroidMotionEvent.toString` | `M L562C3` | — | — |
| [`AndroidPointerCoords.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L374) | `C L374C3` | `N orientation double` · `N pressure double` · `N size double` · `N toolMajor double` · `N toolMinor double` · `N touchMajor double` · `N touchMinor double` · `N x double` · `N y double` | — |
| `AndroidPointerCoords.toString` | `M L438C3` | — | — |
| [`AndroidPointerProperties.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L337) | `C L337C3` | `N id int` · `N toolType int` | — |
| `AndroidPointerProperties.toString` | `M L364C3` | — | — |
| [`AndroidViewController.pointerAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L834) | `Ms L834C3` | `P pointerId int` · `P action int` | — |
| `AndroidViewController.create` | `M L857C3` | `n size Size?` · `n position Offset?` | `a859C5 a860C5` |
| `AndroidViewController.setSize` | `M L879C3` | `P size Size` | `a894C5` |
| `AndroidViewController.setOffset` | `Ma L905C3` | `P off Offset` | — |
| `AndroidViewController.sendMotionEvent` | `M L926C3` | `P event AndroidMotionEvent` | — |
| `AndroidViewController.addOnPlatformViewCreatedListener` | `M L952C3` | `P listener PlatformViewCreatedCallback void Function(int) F184` | `a955C5` |
| `AndroidViewController.removeOnPlatformViewCreatedListener` | `M L959C3` | `P listener PlatformViewCreatedCallback void Function(int) F184` | `a961C5` |
| `AndroidViewController.setLayoutDirection` | `M L970C3` | `P layoutDirection TextDirection` | `a972C5` |
| `AndroidViewController.dispatchPointerEvent` | `M L995C3` | `P event PointerEvent` | — |
| `AndroidViewController.clearFocus` | `M L1031C3` | — | — |
| `AndroidViewController.dispose` | `M L1040C3` | — | — |
| [`ApplicationSwitcherDescription.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_chrome.dart#L71) | `C L71C3` | `n label String?` · `n primaryColor int?` | — |
| [`AssetBundle.load`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L58) | `Ma L58C3` | `P key String` | — |
| `AssetBundle.loadBuffer` | `M L69C3` | `P key String` | — |
| `AssetBundle.loadString` | `M L78C3` | `P key String` · `n cache bool =true` | — |
| `AssetBundle.loadStructuredData` | `M L107C3` | `P key String` · `P parser Future<T> Function(String) F119` | — |
| `AssetBundle.loadStructuredBinaryData` | `M L117C3` | `P key String` · `P parser FutureOr<T> Function(ByteData) F124` | — |
| `AssetBundle.evict` | `M L130C3` | `P key String` | — |
| `AssetBundle.clear` | `M L135C3` | — | — |
| `AssetBundle.toString` | `M L138C3` | — | — |
| [`AssetManifest.loadFromAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L25) | `Ms L25C3` | `P bundle AssetBundle` | — |
| `AssetManifest.listAssets` | `Ma L50C3` | — | — |
| `AssetManifest.getAssetVariants` | `Ma L61C3` | `P key String` | — |
| [`AssetMetadata.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L138) | `C L138C3` | `N key String` · `N targetDevicePixelRatio double?` · `N main bool` | — |
| [`AutofillClient.autofill`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L805) | `Ma L805C3` | `P newEditingValue TextEditingValue` | — |
| [`AutofillConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L638) | `C L638C3` | `N uniqueIdentifier String` · `N autofillHints List<String>` · `N currentEditingValue TextEditingValue` · `n hintText String?` | — |
| `AutofillConfiguration.toJson` | `M L737C3` | — | — |
| `AutofillConfiguration.==` | `M L749C3` | `P other Object` | — |
| `AutofillConfiguration.toString` | `M L776C3` | — | — |
| [`AutofillScope.getAutofillClient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L828) | `Ma L828C3` | `P autofillId String` | — |
| `AutofillScope.attach` | `Ma L841C3` | `P trigger TextInputClient` · `P configuration TextInputConfiguration` | — |
| [`AutofillScopeMixin.attach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L883) | `M L883C3` | `P trigger TextInputClient` · `P configuration TextInputConfiguration` | `a885C5` |

## services · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`BackgroundIsolateBinaryMessenger.ensureInitialized`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_io.dart#L38) | `Ms L38C3` | `P token RootIsolateToken` | — |
| `BackgroundIsolateBinaryMessenger.handlePlatformMessage` | `M L70C3` | `P channel String` · `P data ByteData?` · `P callback PlatformMessageResponseCallback void Function(ByteData?)? F070` | `t76C5` |
| `BackgroundIsolateBinaryMessenger.send` | `M L79C3` | `P channel String` · `P message ByteData?` | — |
| `BackgroundIsolateBinaryMessenger.setMessageHandler` | `M L94C3` | `P channel String` · `P handler MessageHandler Future<ByteData?>? Function(ByteData?)? F117` | `t96C5` |
| [`BackgroundIsolateBinaryMessenger.ensureInitialized`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/_background_isolate_binary_messenger_web.dart#L16) | `Msu L16C3` | `P token RootIsolateToken` | `t18C5` |
| [`BasicMessageChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L203) | `C L203C3` | `P name String` · `P codec MessageCodec<T>` · `n binaryMessenger BinaryMessenger?` | — |
| `BasicMessageChannel.send` | `M L235C3` | `P message T` | — |
| `BasicMessageChannel.setMessageHandler` | `M L243C3` | `P handler Future<T> Function(T?)? F191` | — |
| [`BinaryCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L29) | `C L29C3` | — | — |
| `BinaryCodec.decodeMessage` | `M L33C3` | `P message ByteData?` | — |
| `BinaryCodec.encodeMessage` | `M L36C3` | `P message ByteData?` | — |
| [`BinaryMessenger.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binary_messenger.dart#L24) | `C L24C3` | — | — |
| `BinaryMessenger.handlePlatformMessage` | `Mad L28C3` | `P channel String` · `P data ByteData?` · `P callback PlatformMessageResponseCallback void Function(ByteData?)? F070` | — |
| `BinaryMessenger.send` | `Ma L66C3` | `P channel String` · `P message ByteData?` | — |
| `BinaryMessenger.setMessageHandler` | `Ma L72C3` | `P channel String` · `P handler MessageHandler Future<ByteData?>? Function(ByteData?)? F117` | — |
| [`BrowserContextMenu.disableContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/browser_context_menu.dart#L43) | `Ms L43C3` | — | `a55C5` |
| `BrowserContextMenu.enableContextMenu` | `Ms L61C3` | — | `a74C5` |

## services · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`CachingAssetBundle.loadString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L190) | `M L190C3` | `P key String` · `n cache bool =true` | — |
| `CachingAssetBundle.loadStructuredData` | `M L198C3` | `P key String` · `P parser Future<T> Function(String) F119` | `a+231C13` |
| `CachingAssetBundle.loadStructuredBinaryData` | `M L250C3` | `P key String` · `P parser FutureOr<T> Function(ByteData) F124` | `a+282C13` |
| `CachingAssetBundle.evict` | `M L302C3` | `P key String` | — |
| `CachingAssetBundle.clear` | `M L309C3` | — | — |
| `CachingAssetBundle.loadBuffer` | `M L316C3` | `P key String` | — |
| [`CharacterBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_boundary.dart#L74) | `C L74C3` | `P _text String` | — |
| `CharacterBoundary.getLeadingTextBoundaryAt` | `M L79C3` | `P position int` | `a88C5` |
| `CharacterBoundary.getTrailingTextBoundaryAt` | `M L92C3` | `P position int` | `a99C5` |
| `CharacterBoundary.getTextBoundaryAt` | `M L103C3` | `P position int` | — |
| [`Clipboard.setData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/clipboard.dart#L34) | `Ms L34C3` | `P data ClipboardData` | — |
| `Clipboard.getData` | `Ms L41C3` | `P format String` | — |
| `Clipboard.hasStrings` | `Ms L59C3` | — | — |
| [`ClipboardData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/clipboard.dart#L15) | `C L15C3` | `N text String` | — |

## services · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`DarwinPlatformViewController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1580) | `C L1580C3` | `P id int` · `P layoutDirection TextDirection` | — |
| `DarwinPlatformViewController.setLayoutDirection` | `M L1594C3` | `P layoutDirection TextDirection` | `a1596C5` |
| `DarwinPlatformViewController.acceptGesture` | `M L1610C3` | — | — |
| `DarwinPlatformViewController.rejectGesture` | `M L1620C3` | — | — |
| `DarwinPlatformViewController.dispose` | `M L1630C3` | — | — |
| [`debugAssertAllServicesVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/debug.dart#L36) | `T L36C1` | `P reason String` | `a+43C3 t!+45C7 t!+48C7` |
| [`debugIsSerializableForRestoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L996) | `T L996C1` | `P object Object?` | `a+1004C3` |
| [`DefaultProcessTextService.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/process_text.dart#L91) | `C L91C3` | — | — |
| `DefaultProcessTextService.setChannel` | `Mt L100C3` | `P newChannel MethodChannel` | `a106C5` |
| `DefaultProcessTextService.queryTextActions` | `M L112C3` | — | — |
| `DefaultProcessTextService.processTextAction` | `M L136C3` | `P id String` · `P text String` · `P readOnly bool` | — |
| [`DefaultSpellCheckService.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/spell_check.dart#L126) | `C L126C3` | — | — |
| `DefaultSpellCheckService.mergeResults` | `Ms L139C3` | `P oldResults List<SuggestionSpan>` · `P newResults List<SuggestionSpan>` | — |
| `DefaultSpellCheckService.fetchSpellCheckSuggestions` | `M L183C3` | `P locale Locale` · `P text String` | — |
| [`DeferredComponent.installDeferredComponent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/deferred_component.dart#L33) | `Ms L33C3` | `N componentName String` | — |
| `DeferredComponent.uninstallDeferredComponent` | `Ms L77C3` | `N componentName String` | — |
| [`DeltaTextInputClient.updateEditingValueWithDeltas`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1546) | `Ma L1546C3` | `P textEditingDeltas List<TextEditingDelta>` | — |
| [`DocumentBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_boundary.dart#L220) | `C L220C3` | `P _text String` | — |
| `DocumentBoundary.getLeadingTextBoundaryAt` | `M L225C3` | `P position int` | — |
| `DocumentBoundary.getTrailingTextBoundaryAt` | `M L227C3` | `P position int` | — |

## services · E

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`EventChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L651) | `C L651C3` | `P name String` · `p codec MethodCodec =StandardMethodCodec()` · `p binaryMessenger BinaryMessenger?` | — |
| `EventChannel.receiveBroadcastStream` | `M L679C3` | `p arguments dynamic` | — |
| [`ExpensiveAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1182) | `M L1182C3` | `P off Offset` | — |
| `ExpensiveAndroidViewController.rejectGesture` | `M L1187C3` | `n gestureId int?` | — |

## services · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FilteringTextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L254) | `C L254C3` | `P filterPattern Pattern` · `N allow bool` · `n replacementString String =""` | — |
| `FilteringTextInputFormatter.allow` | `C L270C3` | `P filterPattern Pattern` · `n replacementString String =""` | — |
| `FilteringTextInputFormatter.deny` | `C L274C3` | `P filterPattern Pattern` · `n replacementString String =""` | — |
| `FilteringTextInputFormatter.formatEditUpdate` | `M L359C3` | `P oldValue TextEditingValue` · `P newValue TextEditingValue` | `a365C5 a370C7 a377C7 a380C7 a388C5` |
| [`FontLoader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/font_loader.dart#L17) | `C L17C3` | `P family String` | — |
| `FontLoader.addFont` | `M L30C3` | `P bytes Future<ByteData>` | `t38C7` |
| `FontLoader.load` | `M L48C3` | — | `t60C7` |
| `FontLoader.loadFont` | `Mpt L69C3` | `P list Uint8List` · `P family String` | — |

## services · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`GLFWKeyHelper.isModifierPressed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L334) | `M L334C3` | `P key ModifierKey` · `P modifiers int` · `n side KeyboardSide =KeyboardSide.any` · `N keyCode int` · `N isDown bool` | — |
| `GLFWKeyHelper.getModifierSide` | `M L357C3` | `P key ModifierKey` | — |
| `GLFWKeyHelper.numpadKey` | `M L365C3` | `P keyCode int` | — |
| `GLFWKeyHelper.logicalKey` | `M L370C3` | `P keyCode int` | — |
| [`GtkKeyHelper.isModifierPressed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L465) | `M L465C3` | `P key ModifierKey` · `P modifiers int` · `n side KeyboardSide =KeyboardSide.any` · `N keyCode int` · `N isDown bool` | — |
| `GtkKeyHelper.getModifierSide` | `M L488C3` | `P key ModifierKey` | — |
| `GtkKeyHelper.numpadKey` | `M L496C3` | `P keyCode int` | — |
| `GtkKeyHelper.logicalKey` | `M L501C3` | `P keyCode int` | — |

## services · H

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`HapticFeedback.vibrate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/haptic_feedback.dart#L16) | `Ms L16C3` | — | — |
| `HapticFeedback.lightImpact` | `Ms L27C3` | — | — |
| `HapticFeedback.mediumImpact` | `Ms L47C3` | — | — |
| `HapticFeedback.heavyImpact` | `Ms L63C3` | — | — |
| `HapticFeedback.selectionClick` | `Ms L80C3` | — | — |
| `HapticFeedback.successNotification` | `Ms L97C3` | — | — |
| `HapticFeedback.warningNotification` | `Ms L118C3` | — | — |
| `HapticFeedback.errorNotification` | `Ms L136C3` | — | — |
| [`HardwareKeyboard.lookUpLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L439) | `M L439C3` | `P physicalKey PhysicalKeyboardKey` | — |
| `HardwareKeyboard.isLogicalKeyPressed` | `M L456C3` | `P key LogicalKeyboardKey` | — |
| `HardwareKeyboard.isPhysicalKeyPressed` | `M L460C3` | `P key PhysicalKeyboardKey` | — |
| `HardwareKeyboard.addHandler` | `M L552C3` | `P handler KeyEventCallback bool Function(KeyEvent) F151` | — |
| `HardwareKeyboard.removeHandler` | `M L579C3` | `P handler KeyEventCallback bool Function(KeyEvent) F151` | — |
| `HardwareKeyboard.syncKeyboardState` | `M L597C3` | — | — |
| `HardwareKeyboard.handleKeyEvent` | `M L662C3` | `P event KeyEvent` | `a667C5 a668C5 a691C5` |
| `HardwareKeyboard.clearState` | `Mt L697C3` | — | `a708C5` |
| [`HybridAndroidViewController.checkIfSupported`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1207) | `Ms L1207C3` | — | — |
| `HybridAndroidViewController.setOffset` | `M L1248C3` | `P off Offset` | — |
| `HybridAndroidViewController.sendMotionEvent` | `M L1253C3` | `P event AndroidMotionEvent` | — |
| `HybridAndroidViewController.rejectGesture` | `M L1258C3` | `n gestureId int?` | — |

## services · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`IOSSystemContextMenuItemData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3163) | `C L3163C3` | — | — |
| `IOSSystemContextMenuItemData.==` | `M L3183C3` | `P other Object` | — |
| [`IOSSystemContextMenuItemDataCopy.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3206) | `C L3206C3` | — | — |
| [`IOSSystemContextMenuItemDataCustom.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3402) | `C L3402C3` | `N title String` · `N onPressed VoidCallback void Function() F003` | — |
| `IOSSystemContextMenuItemDataCustom.debugFillProperties` | `M L3422C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `IOSSystemContextMenuItemDataCustom.==` | `M L3433C3` | `P other Object` | — |
| [`IOSSystemContextMenuItemDataCut.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3224) | `C L3224C3` | — | — |
| [`IOSSystemContextMenuItemDataLiveText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3381) | `C L3381C3` | — | — |
| [`IOSSystemContextMenuItemDataLookUp.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3284) | `C L3284C3` | `N title String` | — |
| `IOSSystemContextMenuItemDataLookUp.debugFillProperties` | `M L3293C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IOSSystemContextMenuItemDataPaste.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3242) | `C L3242C3` | — | — |
| [`IOSSystemContextMenuItemDataSearchWeb.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3317) | `C L3317C3` | `N title String` | — |
| `IOSSystemContextMenuItemDataSearchWeb.debugFillProperties` | `M L3326C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IOSSystemContextMenuItemDataSelectAll.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3261) | `C L3261C3` | — | — |
| [`IOSSystemContextMenuItemDataShare.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3349) | `C L3349C3` | `N title String` | — |
| `IOSSystemContextMenuItemDataShare.debugFillProperties` | `M L3358C3` | `P properties DiagnosticPropertiesBuilder` | — |

## services · J

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`JSONMessageCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L94) | `C L94C3` | — | — |
| `JSONMessageCodec.encodeMessage` | `M L100C3` | `P message Object?` | — |
| `JSONMessageCodec.decodeMessage` | `M L108C3` | `P message ByteData?` | — |
| [`JSONMethodCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L135) | `C L135C3` | — | — |
| `JSONMethodCodec.encodeMethodCall` | `M L139C3` | `P methodCall MethodCall` | — |
| `JSONMethodCodec.decodeMethodCall` | `M L147C3` | `P methodCall ByteData?` | `t151C7 t156C5` |
| `JSONMethodCodec.decodeEnvelope` | `M L159C3` | `P envelope ByteData` | `t163C7 t171C7 t181C7 t188C5` |
| `JSONMethodCodec.encodeSuccessEnvelope` | `M L191C3` | `P result Object?` | — |
| `JSONMethodCodec.encodeErrorEnvelope` | `M L196C3` | `N code String` · `n message String?` · `n details Object?` | — |

## services · K

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`KeyboardInsertedContent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_inserted_content.dart#L16) | `C L16C3` | `N mimeType String` · `N uri String` · `n data Uint8List?` | — |
| `KeyboardInsertedContent.fromJson` | `C L22C3` | `P metadata Map<String, dynamic>` | — |
| `KeyboardInsertedContent.toString` | `M L42C3` | — | — |
| `KeyboardInsertedContent.==` | `M L46C3` | `P other Object` | — |
| [`KeyboardKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L30) | `C L30C3` | — | — |
| [`KeyboardLockMode.findLockByLogicalKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L102) | `Ms L102C3` | `P logicalKey LogicalKeyboardKey` | — |
| [`KeyDownEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L260) | `C L260C3` | `N physicalKey PhysicalKeyboardKey` · `N logicalKey LogicalKeyboardKey` · `n character String? ↑∅` · `N timeStamp Duration` · `n synthesized bool ↑=false` · `n deviceType KeyEventDeviceType ↑=KeyEventDeviceType.keyboard` | — |
| [`KeyEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L124) | `C L124C3` | `N physicalKey PhysicalKeyboardKey` · `N logicalKey LogicalKeyboardKey` · `n character String?` · `N timeStamp Duration` · `n deviceType KeyEventDeviceType =KeyEventDeviceType.keyboard` · `n synthesized bool =false` | — |
| `KeyEvent.debugFillProperties` | `M L239C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`KeyEventManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L950) | `Cd L950C3` | `P _hardwareKeyboard HardwareKeyboard` · `P _rawKeyboard RawKeyboard` | — |
| `KeyEventManager.handleKeyData` | `Md L1084C3` | `P data KeyData` | `a1098C9 a1108C9` |
| `KeyEventManager.handleRawKeyMessage` | `Md L1157C3` | `P message dynamic` | `a1203C9` |
| `KeyEventManager.clearState` | `Mt L1343C3` | — | `a1348C5` |
| [`KeyHelper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L197) | `Fd L197C3` | `P toolkit String` | `t208C7` |
| `KeyHelper.getModifierSide` | `Mad L217C3` | `P key ModifierKey` | — |
| `KeyHelper.isModifierPressed` | `Mad L225C3` | `P key ModifierKey` · `P modifiers int` · `n side KeyboardSide =KeyboardSide.any` · `N keyCode int` · `N isDown bool` | — |
| `KeyHelper.numpadKey` | `Ma L239C3` | `P keyCode int` | — |
| `KeyHelper.logicalKey` | `Ma L242C3` | `P keyCode int` | — |
| [`KeyMessage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L834) | `Cd L834C3` | `P events List<KeyEvent>` · `P rawEvent RawKeyEvent?` | — |
| `KeyMessage.toString` | `M L874C3` | — | — |
| [`KeyRepeatEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L305) | `C L305C3` | `N physicalKey PhysicalKeyboardKey` · `N logicalKey LogicalKeyboardKey` · `n character String? ↑∅` · `N timeStamp Duration` · `n deviceType KeyEventDeviceType ↑=KeyEventDeviceType.keyboard` | — |
| [`KeyUpEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L281) | `C L281C3` | `N physicalKey PhysicalKeyboardKey` · `N logicalKey LogicalKeyboardKey` · `N timeStamp Duration` · `n synthesized bool ↑=false` · `n deviceType KeyEventDeviceType ↑=KeyEventDeviceType.keyboard` | — |

## services · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`LengthLimitingTextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L448) | `C L448C3` | `P maxLength int?` · `n maxLengthEnforcement MaxLengthEnforcement?` | `a454C7` |
| `LengthLimitingTextInputFormatter.getDefaultMaxLengthEnforcement` | `Ms L501C3` | `p platform TargetPlatform?` | — |
| `LengthLimitingTextInputFormatter.truncate` | `Mst L536C3` | `P value TextEditingValue` · `P maxLength int` | — |
| `LengthLimitingTextInputFormatter.formatEditUpdate` | `M L565C3` | `P oldValue TextEditingValue` · `P newValue TextEditingValue` | `a573C5` |
| [`LineBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_boundary.dart#L132) | `C L132C3` | `P _textLayout TextLayoutMetrics` | — |
| `LineBoundary.getTextBoundaryAt` | `M L137C3` | `P position int` | — |
| [`LiveText.isLiveTextInputAvailable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/live_text.dart#L19) | `Ms L19C3` | — | — |
| `LiveText.startLiveTextInput` | `Ms L26C3` | — | — |
| [`LogicalKeyboardKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L71) | `C L71C3` | `P keyId int` | — |
| `LogicalKeyboardKey.==` | `M L173C3` | `P other Object` | — |
| `LogicalKeyboardKey.findKeyByKeyId` | `Ms L184C3` | `P keyId int` | — |
| `LogicalKeyboardKey.isControlCharacter` | `Ms L188C3` | `P label String` | — |
| `LogicalKeyboardKey.collapseSynonyms` | `Ms L244C3` | `P input Set<LogicalKeyboardKey>` | — |
| `LogicalKeyboardKey.expandSynonyms` | `Ms L256C3` | `P input Set<LogicalKeyboardKey>` | — |
| `LogicalKeyboardKey.debugFillProperties` | `M L267C3` | `P properties DiagnosticPropertiesBuilder` | — |

## services · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MessageCodec.encodeMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L21) | `Ma L21C3` | `P message T` | — |
| `MessageCodec.decodeMessage` | `Ma L26C3` | `P message ByteData?` | — |
| [`MethodCall.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L36) | `C L36C3` | `P method String` · `p arguments dynamic` | — |
| `MethodCall.toString` | `M L52C3` | — | — |
| [`MethodChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L292) | `C L292C3` | `P name String` · `p codec MethodCodec =StandardMethodCodec()` · `p binaryMessenger BinaryMessenger?` | — |
| `MethodChannel.invokeMethod` | `M L368C3` | `P method String` · `p arguments dynamic` | — |
| `MethodChannel.invokeListMethod` | `M L541C3` | `P method String` · `p arguments dynamic` | — |
| `MethodChannel.invokeMapMethod` | `M L555C3` | `P method String` · `p arguments dynamic` | — |
| `MethodChannel.setMethodCallHandler` | `M L572C3` | `P handler Future<dynamic> Function(MethodCall)? F194` | `a587C5` |
| [`MethodCodec.encodeMethodCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L67) | `Ma L67C3` | `P methodCall MethodCall` | — |
| `MethodCodec.decodeMethodCall` | `Ma L70C3` | `P methodCall ByteData?` | — |
| `MethodCodec.decodeEnvelope` | `Ma L73C3` | `P envelope ByteData` | — |
| `MethodCodec.encodeSuccessEnvelope` | `Ma L85C3` | `P result Object?` | — |
| `MethodCodec.encodeErrorEnvelope` | `Ma L88C3` | `N code String` · `n message String? ?` · `n details Object? ?` | — |
| [`MissingPluginException.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L206) | `C L206C3` | `p message String?` | — |
| `MissingPluginException.toString` | `M L213C3` | — | — |
| [`MouseCursor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/mouse_cursor.dart#L189) | `C L189C3` | — | — |
| `MouseCursor.createSession` | `Map L193C3` | `P device int` | — |
| `MouseCursor.toString` | `M L214C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| [`MouseCursorManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/mouse_cursor.dart#L22) | `C L22C3` | `P fallbackMouseCursor MouseCursor` | `a26C50` |
| `MouseCursorManager.debugDeviceActiveCursor` | `M L35C3` | `P device int` | `a44C5` |
| `MouseCursorManager.handleDeviceCursorUpdate` | `M L53C3` | `P device int` · `P triggeringEvent PointerEvent?` · `P cursorCandidates Iterable<MouseCursor>` | `a74C5` |
| [`MouseCursorSession.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/mouse_cursor.dart#L107) | `C L107C3` | `P cursor MouseCursor` · `P device int` | — |
| `MouseCursorSession.activate` | `Map L116C3` | — | — |
| `MouseCursorSession.dispose` | `Map L127C3` | — | — |
| [`MouseTrackerAnnotation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/mouse_tracking.dart#L50) | `C L50C3` | `n onEnter PointerEnterEventListener void Function(PointerEnterEvent)? F074` · `n onExit PointerExitEventListener void Function(PointerExitEvent)? F075` · `n cursor MouseCursor =MouseCursor.defer` · `n validForMouseTracker bool =true` | — |
| `MouseTrackerAnnotation.debugFillProperties` | `M L113C3` | `P properties DiagnosticPropertiesBuilder` | — |

## services · N

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`NetworkAssetBundle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L147) | `C L147C3` | `P baseUrl Uri` | — |
| `NetworkAssetBundle.load` | `M L156C3` | `P key String` | `t161C7` |
| `NetworkAssetBundle.toString` | `M L173C3` | — | — |

## services · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`OptionalMethodChannel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_channel.dart#L627) | `C L627C3` | `P name String` · `p codec MethodCodec ↑=StandardMethodCodec()` · `p binaryMessenger BinaryMessenger? ↑∅` | — |
| `OptionalMethodChannel.invokeMethod` | `M L630C3` | `P method String` · `p arguments dynamic` | — |

## services · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ParagraphBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_boundary.dart#L147) | `C L147C3` | `P _text String` | — |
| `ParagraphBoundary.getLeadingTextBoundaryAt` | `M L152C3` | `P position int` | — |
| `ParagraphBoundary.getTrailingTextBoundaryAt` | `M L187C3` | `P position int` | — |
| [`PhysicalKeyboardKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L3534) | `C L3534C3` | `P usbHidUsage int` | — |
| `PhysicalKeyboardKey.==` | `M L3563C3` | `P other Object` | — |
| `PhysicalKeyboardKey.findKeyByCode` | `Ms L3574C3` | `P usageCode int` | — |
| `PhysicalKeyboardKey.debugFillProperties` | `M L3578C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PlatformAssetBundle.load`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L325) | `M L325C3` | `P key String` | `t+332C13 t340C7` |
| `PlatformAssetBundle.loadBuffer` | `M L348C3` | `P key String` | `a355C5 t373C7` |
| [`PlatformException.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codec.dart#L109) | `C L109C3` | `N code String` · `n message String?` · `n details dynamic` · `n stacktrace String?` | — |
| `PlatformException.toString` | `M L191C3` | — | — |
| [`PlatformViewController.dispatchPointerEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1740) | `Ma L1740C3` | `P event PointerEvent` | — |
| `PlatformViewController.create` | `M L1743C3` | `n size Size?` · `n position Offset?` | — |
| `PlatformViewController.dispose` | `Ma L1754C3` | — | — |
| `PlatformViewController.clearFocus` | `Ma L1759C3` | — | — |
| `PlatformViewController.rejectGesture` | `M L1762C3` | `n gestureId int?` | — |
| [`PlatformViewsRegistry.getNextPlatformViewId`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L45) | `M L45C3` | — | `a59C5` |
| [`PlatformViewsService.initAndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L99) | `Ms L99C3` | `N id int` · `N viewType String` · `N layoutDirection TextDirection` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n onFocus VoidCallback void Function()? F001` | `a142C5` |
| `PlatformViewsService.initSurfaceAndroidView` | `Ms L156C3` | `N id int` · `N viewType String` · `N layoutDirection TextDirection` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n onFocus VoidCallback void Function()? F001` | `a172C5` |
| `PlatformViewsService.initExpensiveAndroidView` | `Ms L185C3` | `N id int` · `N viewType String` · `N layoutDirection TextDirection` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n onFocus VoidCallback void Function()? F001` | — |
| `PlatformViewsService.initHybridAndroidView` | `Ms L214C3` | `N id int` · `N viewType String` · `N layoutDirection TextDirection` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n onFocus VoidCallback void Function()? F001` | — |
| `PlatformViewsService.initUiKitView` | `Ms L242C3` | `N id int` · `N viewType String` · `n gestureBlockingPolicy UiKitViewGestureBlockingPolicy =UiKitViewGestureBlockingPolicy.fallbackToPluginDefault` · `N layoutDirection TextDirection` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n onFocus VoidCallback void Function()? F001` | `a266C5` |
| `PlatformViewsService.initAppKitView` | `Ms L295C3` | `N id int` · `N viewType String` · `N layoutDirection TextDirection` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n onFocus VoidCallback void Function()? F001` | `a316C5` |
| [`PredictiveBackEvent.fromMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/predictive_back_event.dart#L34) | `F L34C3` | `P map Map<String?, Object?>` | — |
| `PredictiveBackEvent.==` | `M L91C3` | `P other Object` | — |
| `PredictiveBackEvent.toString` | `M L108C3` | — | — |
| [`ProcessTextAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/process_text.dart#L12) | `C L12C3` | `P id String` · `P label String` | — |
| `ProcessTextAction.==` | `M L21C3` | `P other Object` | — |
| [`ProcessTextService.queryTextActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/process_text.dart#L36) | `Ma L36C3` | — | — |
| `ProcessTextService.processTextAction` | `Ma L42C3` | `P id String` · `P text String` · `P readOnly bool` | — |

## services · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`RawFloatingCursorPoint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L978) | `C L978C3` | `n offset Offset?` · `n startLocation (Offset, TextPosition)?` · `N state FloatingCursorDragState` | `a984C7` |
| [`RawKeyboard.addListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L780) | `M L780C3` | `P listener ValueChanged void Function(RawKeyEvent) F174` | — |
| `RawKeyboard.removeListener` | `M L796C3` | `P listener ValueChanged void Function(RawKeyEvent) F174` | — |
| `RawKeyboard.handleRawKeyEvent` | `M L848C3` | `P event RawKeyEvent` | `a862C5 a877C9` |
| `RawKeyboard.lookUpLayout` | `M L1106C3` | `P physicalKey PhysicalKeyboardKey` | — |
| `RawKeyboard.clearKeysPressed` | `Mt L1111C3` | — | — |
| [`RawKeyDownEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L679) | `Cd L679C3` | `N data RawKeyEventData` · `n character String? ↑∅` · `n repeat bool ↑=false` | — |
| [`RawKeyEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L370) | `Cd L370C3` | `N data RawKeyEventData` · `n character String?` · `n repeat bool =false` | — |
| `RawKeyEvent.fromMessage` | `Fd L378C3` | `P message Map<String, Object?>` | `t489C11 t497C12` |
| `RawKeyEvent.isKeyPressed` | `Md L501C3` | `P key LogicalKeyboardKey` | — |
| `RawKeyEvent.debugFillProperties` | `M L655C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RawKeyEventData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L148) | `Cd L148C3` | — | — |
| `RawKeyEventData.isModifierPressed` | `Mad L156C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | — |
| `RawKeyEventData.getModifierSide` | `Mad L172C3` | `P key ModifierKey` | — |
| `RawKeyEventData.shouldDispatchEvent` | `M L317C3` | — | — |
| [`RawKeyEventDataAndroid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_android.dart#L38) | `Cd L38C3` | `n flags int =0` · `n codePoint int =0` · `n plainCodePoint int =0` · `n keyCode int =0` · `n scanCode int =0` · `n metaState int =0` · `n eventSource int =0` · `n vendorId int =0` · `n productId int =0` · `n deviceId int =0` · `n repeatCount int =0` | — |
| `RawKeyEventDataAndroid.isModifierPressed` | `M L232C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | — |
| `RawKeyEventDataAndroid.getModifierSide` | `M L267C3` | `P key ModifierKey` | — |
| `RawKeyEventDataAndroid.debugFillProperties` | `M L306C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataAndroid.==` | `M L317C3` | `P other Object` | — |
| [`RawKeyEventDataFuchsia.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_fuchsia.dart#L33) | `Cd L33C3` | `n hidUsage int =0` · `n codePoint int =0` · `n modifiers int =0` | — |
| `RawKeyEventDataFuchsia.isModifierPressed` | `M L116C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | — |
| `RawKeyEventDataFuchsia.getModifierSide` | `M L148C3` | `P key ModifierKey` | — |
| `RawKeyEventDataFuchsia.debugFillProperties` | `M L182C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataFuchsia.==` | `M L190C3` | `P other Object` | — |
| [`RawKeyEventDataIos.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_ios.dart#L33) | `Cd L33C3` | `n characters String =""` · `n charactersIgnoringModifiers String =""` · `n keyCode int =0` · `n modifiers int =0` | — |
| `RawKeyEventDataIos.isModifierPressed` | `M L167C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | `a213C5` |
| `RawKeyEventDataIos.getModifierSide` | `M L220C3` | `P key ModifierKey` | — |
| `RawKeyEventDataIos.debugFillProperties` | `M L257C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataIos.==` | `M L268C3` | `P other Object` | — |
| [`RawKeyEventDataLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L33) | `Cd L33C3` | `N keyHelper KeyHelper` · `n unicodeScalarValues int =0` · `n scanCode int =0` · `n keyCode int =0` · `n modifiers int =0` · `N isDown bool` · `n specifiedLogicalKey int?` | `a46C8` |
| `RawKeyEventDataLinux.isModifierPressed` | `M L132C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | — |
| `RawKeyEventDataLinux.getModifierSide` | `M L143C3` | `P key ModifierKey` | — |
| `RawKeyEventDataLinux.debugFillProperties` | `M L148C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataLinux.==` | `M L162C3` | `P other Object` | — |
| [`RawKeyEventDataMacOs.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_macos.dart#L44) | `Cd L44C3` | `n characters String =""` · `n charactersIgnoringModifiers String =""` · `n keyCode int =0` · `n modifiers int =0` · `n specifiedLogicalKey int?` | — |
| `RawKeyEventDataMacOs.isModifierPressed` | `M L171C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | `a217C5` |
| `RawKeyEventDataMacOs.getModifierSide` | `M L224C3` | `P key ModifierKey` | — |
| `RawKeyEventDataMacOs.shouldDispatchEvent` | `M L261C3` | — | — |
| `RawKeyEventDataMacOs.debugFillProperties` | `M L272C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataMacOs.==` | `M L286C3` | `P other Object` | — |
| [`RawKeyEventDataWeb.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_web.dart#L38) | `Cd L38C3` | `N code String` · `N key String` · `n location int =0` · `n metaState int =modifierNone→0` · `n keyCode int =0` | — |
| `RawKeyEventDataWeb.isModifierPressed` | `M L137C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | — |
| `RawKeyEventDataWeb.getModifierSide` | `M L152C3` | `P key ModifierKey` | — |
| `RawKeyEventDataWeb.debugFillProperties` | `M L162C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataWeb.==` | `M L172C3` | `P other Object` | — |
| [`RawKeyEventDataWindows.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_windows.dart#L38) | `Cd L38C3` | `n keyCode int =0` · `n scanCode int =0` · `n characterCodePoint int =0` · `n modifiers int =0` | — |
| `RawKeyEventDataWindows.isModifierPressed` | `M L129C3` | `P key ModifierKey` · `n side KeyboardSide =KeyboardSide.any` | `a169C5` |
| `RawKeyEventDataWindows.getModifierSide` | `M L176C3` | `P key ModifierKey` | — |
| `RawKeyEventDataWindows.shouldDispatchEvent` | `M L212C3` | — | — |
| `RawKeyEventDataWindows.debugFillProperties` | `M L221C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawKeyEventDataWindows.==` | `M L230C3` | `P other Object` | — |
| [`RawKeyUpEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L700) | `Cd L700C3` | `N data RawKeyEventData` · `n character String? ↑∅` | — |
| [`RestorationBucket.empty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L505) | `C L505C3` | `N restorationId String` · `N debugOwner Object?` | `a515C5 a519C5` |
| `RestorationBucket.root` | `C L522C3` | `N manager RestorationManager` · `N rawData Map<Object?, Object?>?` | `a549C5 a553C5` |
| `RestorationBucket.child` | `C L556C3` | `N restorationId String` · `N parent RestorationBucket` · `N debugOwner Object?` | `a568C8 a573C5 a577C5` |
| `RestorationBucket.read` | `M L631C3` | `P restorationId String` | `a644C5` |
| `RestorationBucket.write` | `M L648C3` | `P restorationId String` · `P value P` | `a665C5 a666C5` |
| `RestorationBucket.remove` | `M L673C3` | `P restorationId String` | `a686C5` |
| `RestorationBucket.contains` | `M L698C3` | `P restorationId String` | `a707C5` |
| `RestorationBucket.claimChild` | `M L720C3` | `P restorationId String` · `N debugOwner Object?` | `a742C5 a765C5` |
| `RestorationBucket.adoptChild` | `M L775C3` | `P child RestorationBucket` | `a788C5 a797C5 a798C5` |
| `RestorationBucket.finalize` | `Mt L819C3` | — | `a825C5 a826C5 a828C5` |
| `RestorationBucket.rename` | `M L934C3` | `P newRestorationId String` | `a944C5` |
| `RestorationBucket.dispose` | `M L953C3` | — | `a966C5 a967C5` |
| `RestorationBucket.toString` | `M L977C3` | — | — |
| [`RestorationManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L159) | `C L159C3` | — | — |
| `RestorationManager.initChannels` | `Mp L168C3` | — | — |
| `RestorationManager.handleRestorationUpdateFromEngine` | `Mp L256C3` | `N enabled bool` · `N data Uint8List?` | `a272C5 a286C5` |
| `RestorationManager.sendToEngine` | `Mp L296C3` | `P encodedData Uint8List` | — |
| `RestorationManager.scheduleSerializationFor` | `Mpt L341C3` | `P bucket RestorationBucket` | `a353C5 a354C5` |
| `RestorationManager.unscheduleSerializationFor` | `Mpt L365C3` | `P bucket RestorationBucket` | `a377C5 a378C5` |
| `RestorationManager.flushData` | `M L404C3` | — | `a422C5 a427C5` |
| `RestorationManager.dispose` | `M L430C3` | — | — |
| [`runeToLowerCase`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_macos.dart#L17) | `T L17C1` | `P rune int` | — |

## services · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ScribbleClient.onScribbleFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1480) | `Ma L1480C3` | `P offset Offset` | — |
| `ScribbleClient.isInScribbleRect` | `Ma L1485C3` | `P rect Rect` | — |
| [`Scribe.isFeatureAvailable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/scribe.dart#L32) | `Ms L32C3` | — | `t65C7` |
| `Scribe.isStylusHandwritingAvailable` | `Ms L71C3` | — | `t116C7` |
| `Scribe.startStylusHandwriting` | `Ms L122C3` | — | — |
| [`SelectionRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1498) | `C L1498C3` | `N position int` · `N bounds Rect` · `n direction TextDirection =TextDirection.ltr` | — |
| `SelectionRect.==` | `M L1516C3` | `P other Object` | — |
| `SelectionRect.toString` | `M L1533C3` | — | — |
| [`SensitiveContentService.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L87) | `C L87C3` | — | — |
| `SensitiveContentService.setContentSensitivity` | `M L97C3` | `P contentSensitivity ContentSensitivity` | — |
| `SensitiveContentService.getContentSensitivity` | `M L106C3` | — | `t115C7` |
| `SensitiveContentService.isSupported` | `M L126C3` | — | — |
| [`ServicesBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L47) | `M L47C3` | — | — |
| `ServicesBinding.createBinaryMessenger` | `Mp L145C3` | — | — |
| `ServicesBinding.handleMemoryPressure` | `Mp L157C3` | — | — |
| `ServicesBinding.handleSystemMessage` | `Mp L168C3` | `P systemMessage Object` | — |
| `ServicesBinding.initLicenses` | `Mp L184C3` | — | — |
| `ServicesBinding.initServiceExtensions` | `M L246C3` | — | `a250C5` |
| `ServicesBinding.evict` | `Mp L272C3` | `P asset String` | — |
| `ServicesBinding.readInitialLifecycleStateFromNativeWindow` | `Mp L284C3` | — | — |
| `ServicesBinding.handleViewFocusChanged` | `Mp L397C3` | `P event ViewFocusEvent` | — |
| `ServicesBinding.handleRequestAppExit` | `M L459C3` | — | — |
| `ServicesBinding.exitApplication` | `M L493C3` | `P exitType AppExitType` · `p exitCode int =0` | — |
| `ServicesBinding.createRestorationManager` | `Mp L555C3` | — | — |
| `ServicesBinding.setSystemUiChangeCallback` | `M L566C3` | `P callback SystemUiChangeCallback Future<void> Function(bool)? F121` | — |
| `ServicesBinding.initializationComplete` | `Mp L583C3` | — | — |
| [`SpellCheckResults.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/spell_check.dart#L67) | `C L67C3` | `P spellCheckedText String` · `P suggestionSpans List<SuggestionSpan>` | — |
| `SpellCheckResults.==` | `M L81C3` | `P other Object` | — |
| `SpellCheckResults.toString` | `M L95C3` | — | — |
| [`SpellCheckService.fetchSpellCheckSuggestions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/spell_check.dart#L103) | `Ma L103C3` | `P locale Locale` · `P text String` | — |
| [`StandardMessageCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L264) | `C L264C3` | — | — |
| `StandardMessageCodec.encodeMessage` | `M L326C3` | `P message Object?` | — |
| `StandardMessageCodec.decodeMessage` | `M L336C3` | `P message ByteData?` | `t344C7` |
| `StandardMessageCodec.writeValue` | `M L349C3` | `P buffer WriteBuffer` · `P value Object?` | `t467C7` |
| `StandardMessageCodec.readValue` | `M L471C3` | `P buffer ReadBuffer` | `t477C7` |
| `StandardMessageCodec.readValueOfType` | `M L483C3` | `P type int` · `P buffer ReadBuffer` | `t536C9` |
| `StandardMessageCodec.writeSize` | `M L540C3` | `P buffer WriteBuffer` · `P value int` | `a546C5` |
| `StandardMessageCodec.readSize` | `M L558C3` | `P buffer ReadBuffer` | — |
| [`StandardMethodCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L593) | `C L593C3` | `p messageCodec StandardMessageCodec =StandardMessageCodec()` | — |
| `StandardMethodCodec.encodeMethodCall` | `M L599C3` | `P methodCall MethodCall` | — |
| `StandardMethodCodec.decodeMethodCall` | `M L607C3` | `P methodCall ByteData?` | `t615C7` |
| `StandardMethodCodec.encodeSuccessEnvelope` | `M L619C3` | `P result Object?` | — |
| `StandardMethodCodec.encodeErrorEnvelope` | `M L627C3` | `N code String` · `n message String?` · `n details Object?` | — |
| `StandardMethodCodec.decodeEnvelope` | `M L637C3` | `P envelope ByteData` | `t641C7 t656C7 t663C7` |
| [`StringCodec.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/message_codecs.dart#L45) | `C L45C3` | — | — |
| `StringCodec.decodeMessage` | `M L48C3` | `P message ByteData?` | — |
| `StringCodec.encodeMessage` | `M L56C3` | `P message String?` | — |
| [`SuggestionSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/spell_check.dart#L29) | `C L29C3` | `P range TextRange` · `P suggestions List<String>` | — |
| `SuggestionSpan.==` | `M L42C3` | `P other Object` | — |
| `SuggestionSpan.toString` | `M L57C3` | — | — |
| [`SurfaceAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1122) | `M L1122C3` | `P off Offset` | — |
| `SurfaceAndroidViewController.rejectGesture` | `M L1127C3` | `n gestureId int?` | — |
| [`SystemChrome.setPreferredOrientations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_chrome.dart#L443) | `Ms L443C3` | `P orientations List<DeviceOrientation>` | — |
| `SystemChrome.setApplicationSwitcherDescription` | `Ms L554C3` | `P description ApplicationSwitcherDescription` | — |
| `SystemChrome.setEnabledSystemUIMode` | `Ms L568C3` | `P mode SystemUiMode` · `n overlays List<SystemUiOverlay>?` | `a619C7` |
| `SystemChrome.setSystemUIChangeCallback` | `Ms L627C3` | `P callback SystemUiChangeCallback Future<void> Function(bool)? F121` | — |
| `SystemChrome.restoreSystemUIOverlays` | `Ms L655C3` | — | — |
| `SystemChrome.setSystemUIOverlayStyle` | `Ms L668C3` | `P style SystemUiOverlayStyle` | `a+759C7` |
| `SystemChrome.handleAppLifecycleStateChanged` | `Ms L782C3` | `P state AppLifecycleState` | — |
| [`SystemContextMenuClient.handleSystemHide`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L698) | `Ma L698C3` | — | — |
| `SystemContextMenuClient.handleCustomContextMenuAction` | `Ma L704C3` | `P actionId String` | — |
| [`SystemContextMenuController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2886) | `C L2886C3` | `n onSystemHide VoidCallback void Function()? F001` | — |
| `SystemContextMenuController.handleSystemHide` | `M L2933C3` | — | `a2935C5 a2936C5` |
| `SystemContextMenuController.handleCustomContextMenuAction` | `M L2948C3` | `P callbackId String` | `a2951C5` |
| `SystemContextMenuController.show` | `Md L2960C3` | `P targetRect Rect` | `a2985C5 a2986C5 a2996C5` |
| `SystemContextMenuController.showWithItems` | `M L3016C3` | `P targetRect Rect` · `P items List<IOSSystemContextMenuItemData>` | `a3044C5 a3045C5 a3046C5 a3059C5 a3069C9` |
| `SystemContextMenuController.hide` | `M L3098C3` | — | `a3111C5` |
| `SystemContextMenuController.debugFillProperties` | `M L3125C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `SystemContextMenuController.dispose` | `M L3142C3` | — | `a3144C5` |
| [`SystemMouseCursor.createSession`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/mouse_cursor.dart#L370) | `Mp L370C3` | `P device int` | — |
| `SystemMouseCursor.==` | `M L374C3` | `P other Object` | — |
| `SystemMouseCursor.debugFillProperties` | `M L385C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SystemNavigator.setFrameworkHandlesBack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_navigator.dart#L14) | `Ms L14C3` | `P frameworkHandlesBack bool` | — |
| `SystemNavigator.pop` | `Ms L46C3` | `n animated bool?` | — |
| `SystemNavigator.selectSingleEntryHistory` | `Ms L68C3` | — | — |
| `SystemNavigator.selectMultiEntryHistory` | `Ms L84C3` | — | — |
| `SystemNavigator.routeInformationUpdated` | `Ms L100C3` | `nd location String?` · `n uri Uri?` · `n state Object?` · `n replace bool =false` | `a129C5` |
| [`SystemSound.play`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_sound.dart#L38) | `Ms L38C3` | `P type SystemSoundType` | — |
| [`SystemUiOverlayStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/system_chrome.dart#L236) | `C L236C3` | `n systemNavigationBarColor Color?` · `n systemNavigationBarDividerColor Color?` · `n systemNavigationBarIconBrightness Brightness?` · `n systemNavigationBarContrastEnforced bool?` · `n statusBarColor Color?` · `n statusBarBrightness Brightness?` · `n statusBarIconBrightness Brightness?` · `n systemStatusBarContrastEnforced bool?` | — |
| `SystemUiOverlayStyle.copyWith` | `M L346C3` | `n systemNavigationBarColor Color?` · `n systemNavigationBarDividerColor Color?` · `n systemNavigationBarContrastEnforced bool?` · `n statusBarColor Color?` · `n statusBarBrightness Brightness?` · `n statusBarIconBrightness Brightness?` · `n systemStatusBarContrastEnforced bool?` · `n systemNavigationBarIconBrightness Brightness?` | — |
| `SystemUiOverlayStyle.==` | `M L385C3` | `P other Object` | — |
| `SystemUiOverlayStyle.debugFillProperties` | `M L401C3` | `P properties DiagnosticPropertiesBuilder` | — |

## services · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`TextBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_boundary.dart#L27) | `C L27C3` | — | — |
| `TextBoundary.getLeadingTextBoundaryAt` | `M L30C3` | `P position int` | — |
| `TextBoundary.getTrailingTextBoundaryAt` | `M L45C3` | `P position int` | — |
| `TextBoundary.getTextBoundaryAt` | `M L57C3` | `P position int` | — |
| [`TextEditingDelta.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L59) | `C L59C3` | `N oldText String` · `N selection TextSelection` · `N composing TextRange` | — |
| `TextEditingDelta.fromJSON` | `F L62C3` | `P encoded Map<String, dynamic>` | `a129C7 a133C7 a145C5 a159C5 a163C5 a272C5` |
| `TextEditingDelta.apply` | `Ma L291C3` | `P value TextEditingValue` | — |
| [`TextEditingDeltaDeletion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L360) | `C L360C3` | `N oldText String` · `N deletedRange TextRange` · `N selection TextSelection` · `N composing TextRange` | — |
| `TextEditingDeltaDeletion.apply` | `M L376C3` | `P value TextEditingValue` | `a382C5 a387C5 a391C5` |
| `TextEditingDeltaDeletion.debugFillProperties` | `M L398C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TextEditingDeltaInsertion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L300) | `C L300C3` | `N oldText String` · `N textInserted String` · `N insertionOffset int` · `N selection TextSelection` · `N composing TextRange` | — |
| `TextEditingDeltaInsertion.apply` | `M L323C3` | `P value TextEditingValue` | `a329C5 a334C5 a338C5` |
| `TextEditingDeltaInsertion.debugFillProperties` | `M L345C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TextEditingDeltaNonTextUpdate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L477) | `C L477C3` | `N oldText String` · `N selection TextSelection` · `N composing TextRange` | — |
| `TextEditingDeltaNonTextUpdate.apply` | `M L492C3` | `P value TextEditingValue` | `a497C5 a501C5` |
| `TextEditingDeltaNonTextUpdate.debugFillProperties` | `M L508C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TextEditingDeltaReplacement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L413) | `C L413C3` | `N oldText String` · `N replacementText String` · `N replacedRange TextRange` · `N selection TextSelection` · `N composing TextRange` | — |
| `TextEditingDeltaReplacement.apply` | `M L439C3` | `P value TextEditingValue` | `a445C5 a450C5 a454C5` |
| `TextEditingDeltaReplacement.debugFillProperties` | `M L461C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TextEditingValue.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1001) | `C L1001C3` | `n text String =""` · `n selection TextSelection =TextSelection.collapsed(offset -1)` · `n composing TextRange =TextRange.empty` | — |
| `TextEditingValue.fromJSON` | `F L1014C3` | `P encoded Map<String, dynamic>` | `a1027C5 a1028C5` |
| `TextEditingValue.copyWith` | `M L1077C3` | `n text String?` · `n selection TextSelection?` · `n composing TextRange?` | — |
| `TextEditingValue.replaced` | `M L1098C3` | `P replacementRange TextRange` · `P replacementString String` | `a1151C5 a1152C5` |
| `TextEditingValue.toJSON` | `M L1160C3` | — | `a1162C5 a1163C5` |
| `TextEditingValue.toString` | `M L1175C3` | — | — |
| `TextEditingValue.==` | `M L1179C3` | `P other Object` | — |
| [`TextInput.setChannel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1999) | `Mst L1999C3` | `P newChannel MethodChannel` | `a2007C5` |
| `TextInput.setInputControl` | `Ms L2028C3` | `P newControl TextInputControl?` | — |
| `TextInput.restorePlatformInputControl` | `Ms L2058C3` | — | — |
| `TextInput.ensureInitialized` | `Ms L2099C3` | — | — |
| `TextInput.attach` | `Ms L2105C3` | `P client TextInputClient` · `P configuration TextInputConfiguration` | — |
| `TextInput.updateEditingValue` | `Ms L2446C3` | `P value TextEditingValue` | — |
| `TextInput.finishAutofillContext` | `Ms L2454C3` | `n shouldSave bool =true` | — |
| `TextInput.registerScribbleElement` | `Ms L2508C3` | `P elementIdentifier String` · `P scribbleClient ScribbleClient` | — |
| `TextInput.unregisterScribbleElement` | `Ms L2517C3` | `P elementIdentifier String` | — |
| [`TextInputClient.updateEditingValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1381) | `Ma L1381C3` | `P value TextEditingValue` | — |
| `TextInputClient.performAction` | `Ma L1387C3` | `P action TextInputAction` | — |
| `TextInputClient.insertContent` | `M L1390C3` | `P content KeyboardInsertedContent` | — |
| `TextInputClient.performPrivateCommand` | `Ma L1393C3` | `P action String` · `P data Map<String, dynamic>` | — |
| `TextInputClient.updateFloatingCursor` | `Ma L1408C3` | `P point RawFloatingCursorPoint` | — |
| `TextInputClient.showAutocorrectionPromptRect` | `Ma L1416C3` | `P start int` · `P end int` | — |
| `TextInputClient.onFocusReceived` | `M L1422C3` | — | — |
| `TextInputClient.connectionClosed` | `Ma L1430C3` | — | — |
| `TextInputClient.didChangeInputControl` | `M L1435C3` | `P oldControl TextInputControl?` · `P newControl TextInputControl?` | — |
| `TextInputClient.showToolbar` | `M L1447C3` | — | — |
| `TextInputClient.insertTextPlaceholder` | `M L1452C3` | `P size Size` | — |
| `TextInputClient.removeTextPlaceholder` | `M L1460C3` | — | — |
| `TextInputClient.performSelector` | `M L1463C3` | `P selectorName String` | — |
| [`TextInputConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L530) | `C L530C3` | `n viewId int?` · `n inputType TextInputType =TextInputType.text` · `n readOnly bool =false` · `n obscureText bool =false` · `n autocorrect bool =true` · `n smartDashesType SmartDashesType?` · `n smartQuotesType SmartQuotesType?` · `n enableSuggestions bool =true` · `n enableInteractiveSelection bool =true` · `n actionLabel String?` · `n inputAction TextInputAction =TextInputAction.done` · `n keyboardAppearance Brightness =Brightness.light` · `n textCapitalization TextCapitalization =TextCapitalization.none` · `n autofillConfiguration AutofillConfiguration =AutofillConfiguration.disabled` · `n enableIMEPersonalizedLearning bool =true` · `n allowedMimeTypes List<String> =list[]` · `n enableDeltaModel bool =false` · `n hintLocales List<Locale>? =list[]` · `n enableInlinePrediction bool?` | — |
| `TextInputConfiguration.copyWith` | `M L745C3` | `n viewId int?` · `n inputType TextInputType?` · `n readOnly bool?` · `n obscureText bool?` · `n autocorrect bool?` · `n smartDashesType SmartDashesType?` · `n smartQuotesType SmartQuotesType?` · `n enableSuggestions bool?` · `n enableInteractiveSelection bool?` · `n actionLabel String?` · `n inputAction TextInputAction?` · `n keyboardAppearance Brightness?` · `n textCapitalization TextCapitalization?` · `n enableIMEPersonalizedLearning bool?` · `n allowedMimeTypes List<String>?` · `n autofillConfiguration AutofillConfiguration?` · `n enableDeltaModel bool?` · `n hintLocales List<Locale>?` · `n enableInlinePrediction bool?` | — |
| `TextInputConfiguration.toJson` | `M L817C3` | — | — |
| `TextInputConfiguration.==` | `M L843C3` | `P other Object` | — |
| `TextInputConfiguration.toString` | `M L898C3` | — | — |
| [`TextInputConnection.debugResetId`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1707) | `Mst L1707C3` | `n to int =1` | `a1713C5` |
| `TextInputConnection.show` | `M L1730C3` | — | `a1732C5` |
| `TextInputConnection.requestAutofill` | `M L1736C3` | — | `a1745C5` |
| `TextInputConnection.updateConfig` | `M L1749C3` | `P configuration TextInputConfiguration` | `a1752C5` |
| `TextInputConnection.setEditingState` | `M L1756C3` | `P value TextEditingValue` | `a1759C5` |
| `TextInputConnection.setEditableSizeAndTransform` | `M L1763C3` | `P editableBoxSize Size` · `P transform Matrix4` | — |
| `TextInputConnection.setComposingRect` | `M L1780C3` | `P rect Rect` | — |
| `TextInputConnection.setCaretRect` | `M L1797C3` | `P rect Rect` | — |
| `TextInputConnection.setSelectionRects` | `M L1808C3` | `P selectionRects List<SelectionRect>` | — |
| `TextInputConnection.setStyle` | `Md L1819C3` | `N fontFamily String?` · `N fontSize double?` · `N fontWeight FontWeight?` · `N textDirection TextDirection` · `N textAlign TextAlign` | — |
| `TextInputConnection.updateStyle` | `M L1846C3` | `P style TextInputStyle` | `a1852C5` |
| `TextInputConnection.close` | `M L1856C3` | — | `a1864C5` |
| `TextInputConnection.connectionClosedReceived` | `M L1867C3` | — | `a1872C5` |
| [`TextInputControl.attach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2552) | `M L2552C3` | `P client TextInputClient` · `P configuration TextInputConfiguration` | — |
| `TextInputControl.detach` | `M L2558C3` | `P client TextInputClient` | — |
| `TextInputControl.show` | `M L2564C3` | — | — |
| `TextInputControl.hide` | `M L2569C3` | — | — |
| `TextInputControl.updateConfig` | `M L2574C3` | `P configuration TextInputConfiguration` | — |
| `TextInputControl.setEditingState` | `M L2580C3` | `P value TextEditingValue` | — |
| `TextInputControl.setEditableSizeAndTransform` | `M L2586C3` | `P editableBoxSize Size` · `P transform Matrix4` | — |
| `TextInputControl.setComposingRect` | `M L2592C3` | `P rect Rect` | — |
| `TextInputControl.setCaretRect` | `M L2598C3` | `P rect Rect` | — |
| `TextInputControl.setSelectionRects` | `M L2604C3` | `P selectionRects List<SelectionRect>` | — |
| `TextInputControl.setStyle` | `Md L2610C3` | `N fontFamily String?` · `N fontSize double?` · `N fontWeight FontWeight?` · `N textDirection TextDirection` · `N textAlign TextAlign` | — |
| `TextInputControl.updateStyle` | `M L2626C3` | `P style TextInputStyle` | — |
| `TextInputControl.requestAutofill` | `M L2632C3` | — | — |
| `TextInputControl.finishAutofillContext` | `M L2637C3` | `n shouldSave bool =true` | — |
| [`TextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L93) | `C L93C3` | — | — |
| `TextInputFormatter.withFunction` | `F L96C3` | `P formatFunction TextInputFormatFunction TextEditingValue Function(TextEditingValue, TextEditingValue) F235` | — |
| `TextInputFormatter.formatEditUpdate` | `Ma L101C3` | `P oldValue TextEditingValue` · `P newValue TextEditingValue` | — |
| [`TextInputStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1589) | `C L1589C3` | `n fontFamily String?` · `n fontSize double?` · `n fontWeight FontWeight?` · `N textDirection TextDirection` · `N textAlign TextAlign` · `n letterSpacing double?` · `n wordSpacing double?` · `n lineHeight double?` | — |
| `TextInputStyle.==` | `M L1626C3` | `P other Object` | — |
| `TextInputStyle.toJson` | `M L1659C3` | — | — |
| `TextInputStyle.debugFillProperties` | `M L1673C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TextInputType.numberWithOptions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L105) | `C L105C3` | `n signed bool? =false` · `n decimal bool? =false` · `n password bool? =false` | — |
| `TextInputType.toJson` | `M L265C3` | — | — |
| `TextInputType.toString` | `M L275C3` | — | — |
| `TextInputType.==` | `M L284C3` | `P other Object` | — |
| [`TextLayoutMetrics.isWhitespace`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_layout_metrics.dart#L17) | `Ms L17C3` | `P codeUnit int` | — |
| `TextLayoutMetrics.isLineTerminator` | `Ms L57C3` | `P codeUnit int` | — |
| `TextLayoutMetrics.getLineAtOffset` | `Ma L76C3` | `P position TextPosition` | — |
| `TextLayoutMetrics.getWordBoundary` | `Ma L81C3` | `P position TextPosition` | — |
| `TextLayoutMetrics.getTextPositionAbove` | `Ma L84C3` | `P position TextPosition` | — |
| `TextLayoutMetrics.getTextPositionBelow` | `Ma L92C3` | `P position TextPosition` | — |
| [`TextSelection.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L14) | `C L14C3` | `N baseOffset int` · `N extentOffset int` · `n affinity TextAffinity =TextAffinity.downstream` · `n isDirectional bool =false` | — |
| `TextSelection.collapsed` | `C L25C3` | `N offset int` · `n affinity TextAffinity =TextAffinity.downstream` | — |
| `TextSelection.fromPosition` | `C L36C3` | `P position TextPosition` | — |
| `TextSelection.toString` | `M L124C3` | — | — |
| `TextSelection.==` | `M L135C3` | `P other Object` | — |
| `TextSelection.copyWith` | `M L167C3` | `n baseOffset int?` · `n extentOffset int?` · `n affinity TextAffinity?` · `n isDirectional bool?` | — |
| `TextSelection.expandTo` | `M L183C3` | `P position TextPosition` · `p extentAtIndex bool =false` | — |
| `TextSelection.extendTo` | `M L237C3` | `P position TextPosition` | — |
| [`TextSelectionDelegate.userUpdateTextEditingValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1275) | `Ma L1275C3` | `P value TextEditingValue` · `P cause SelectionChangedCause` | — |
| `TextSelectionDelegate.hideToolbar` | `Ma L1288C3` | `p hideHandles bool =true` | — |
| `TextSelectionDelegate.bringIntoView` | `Ma L1295C3` | `P position TextPosition` | — |
| `TextSelectionDelegate.cutSelection` | `Ma L1327C3` | `P cause SelectionChangedCause` | — |
| `TextSelectionDelegate.pasteText` | `Ma L1333C3` | `P cause SelectionChangedCause` | — |
| `TextSelectionDelegate.selectAll` | `Ma L1341C3` | `P cause SelectionChangedCause` | — |
| `TextSelectionDelegate.copySelection` | `Ma L1347C3` | `P cause SelectionChangedCause` | — |
| [`TextureAndroidViewController.setOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1334) | `M L1334C3` | `P off Offset` | — |
| `TextureAndroidViewController.rejectGesture` | `M L1342C3` | `n gestureId int?` | — |

## services · U

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`UndoManager.setChannel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/undo_manager.dart#L43) | `Mst L43C3` | `P newChannel MethodChannel` | `a50C5` |
| `UndoManager.setUndoState` | `Ms L70C3` | `n canUndo bool =false` · `n canRedo bool =false` | — |
| [`UndoManagerClient.handlePlatformUndo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/undo_manager.dart#L127) | `Ma L127C3` | `P direction UndoDirection` | — |
| `UndoManagerClient.undo` | `Ma L134C3` | — | — |
| `UndoManagerClient.redo` | `Ma L137C3` | — | — |
