English | [简体中文](../zh-CN/react-native-companions.md) | [한국어](../ko/react-native-companions.md)

# React Native UI packages used by RNTester

[UI map](react-native-ui.md) · [Release inputs](react-native-companions.md) · [Starter screen](react-native-starter.md) · [Popup menu](react-native-popup.md)

[RNTester dependencies](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L29) and its [Metro workspace](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/metro.config.js#L30) identify two separate UI packages. Check the [starter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewAppScreen/NewAppScreenExample.js#L15) on both mobile platforms and the [popup](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L17) on Android. These add no core export and no extra [example position](react-native-catalog.md#totals). The two modules already account for `3` platform registrations.

<a id="releases"></a>

## Compare the published files with the repository

Both registry manifests report `0.89.1`, `MIT` and `gitHead` `83347d9dad0e9049beaa0ed77826832534af0bc2`. Verify the archive bytes against each registry's SHA-512 integrity value. The independent SHA-256 values below identify the downloads used here. The dui cross-reference revision is `0559353dac40cbea4e3e523e52030ef95e282468`. No dependencies were installed.

| Registry | SHA-256 | Source | Published | Identical |
| --- | --- | --- | --- | --- |
| [`@react-native/new-app-screen`](https://registry.npmjs.org/@react-native/new-app-screen/0.89.1) | `8c65f1888a93057a99568bfa0b20d9c57d39ea24f0e261686716f4a0b4e53f0c` | 9 | 9 | 9 |
| [`@react-native/popup-menu-android`](https://registry.npmjs.org/@react-native/popup-menu-android/0.89.1) | `e3acd729559cd030de05023ea782976a1868c7de7324e6a32c2284484284f470` | 31 | 29 | 28 |

Use [the file comparison](../evidence/react-native/0.89.1/companion/files.tsv). For the archive path replace the package directory with `package/`. Each row stores both sizes and byte hashes when present. The menu has two files only in source, [`index.d.ts`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/index.d.ts#L10) and [the publishing script](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/scripts/prepublish-popup-menu-android.js#L39). The [Gradle file](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/build.gradle.kts#L14) differs at `4` lines. In the published file compile SDK `37`, tools `37.0.0` and minimum SDK `24` replace catalog references. The source project dependency becomes `com.facebook.react:react-android`. Check actual resolution before comparing a local RNTester build to an installed package.

<a id="lookup"></a>

## Entry points and type evidence

- [Starter exports](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/package.json#L16) lead to the named [`NewAppScreen`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/index.js#L13). The [adjacent declaration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/index.d.ts#L12) and [implementation](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L39) both list the file name and safe insets. Defaults apply to an omitted or undefined whole input. A partial or null inset record is outside this contract.
- [Menu entry](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/package.json#L10) re-exports [a default and instance type](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/index.js#L11). The published [nested declaration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.d.ts#L16) has a mutable array, required `onDismiss`, possibly undefined children and a parameter named `number` without a type annotation in `(number) => void`. The [Android Flow form](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L33) takes a read-only array, optional dismissal, a node, a nullable target ref and a numeric selection. The declaration file ends at a class declaration without an explicit export. Confirm module and callback types only through the consuming project's official compiler.

Neither package establishes default execution on a host. Preserve [the isolation and toolchain limits](react-native-host.md#limits). Record missing registrations, fonts, resources and platform services. All runtime, accessibility and visual results in this group are `unverified`.
