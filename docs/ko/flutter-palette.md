[English](../en/flutter-palette.md) | [简体中文](../zh-CN/flutter-palette.md) | 한국어

# Flutter 색과 서체의 출처별 결정

[테마 결정](flutter-themes.md) · [입력 색인](flutter-theme-index.md) · [텍스트 측정](flutter-text.md) · [시나리오](flutter-environment-scenarios.md)

내장 라이브러리는 아래 Flutter 3.50.4 고정 소스를 따른다. 별도 패키지에 적용하기 전에 [패키지 차이](flutter-packages.md)를 확인한다. 정적 기본값과 파생값이며 렌더링, 로드된 글꼴과 플랫폼 색상은 미검증이다.

## Material 색상 역할

이름 없는 [`ColorScheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L160)은 밝기와 색 8개가 필수다. 나머지 41개 입력이 생략되면 게터를 따른다. 표는 사용 중단된 역할을 포함해 색상 입력 49개 전부다. 값은 여덟 자리 16진 ARGB다. 네 명명 생성자는 각각 밝기와 색 10개를 지정하고 나머지는 게터를 따른다. 끝 두 열은 `ThemeData`의 Material 3 [밝은](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3380) 및 [어두운](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3434) 전체 상수다.

| 역할 | 이름 없는 생성자 대체값 | [`light`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L424) | [`dark`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L512) | [`highContrastLight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L605) | [`highContrastDark`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L694) | `M3Light` | `M3Dark` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `primary` | 필수 | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FF6750A4` | `FFD0BCFF` |
| `onPrimary` | 필수 | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF381E72` |
| `primaryContainer` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L845) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFEADDFF` | `FF4F378B` |
| `onPrimaryContainer` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L855) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF4F378B` | `FFEADDFF` |
| `primaryFixed` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L861) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFEADDFF` | `FFEADDFF` |
| `primaryFixedDim` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L866) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FFD0BCFF` | `FFD0BCFF` |
| `onPrimaryFixed` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L872) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF21005D` | `FF21005D` |
| `onPrimaryFixedVariant` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L878) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF4F378B` | `FF4F378B` |
| `secondary` | 필수 | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FF625B71` | `FFCCC2DC` |
| `onSecondary` | 필수 | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FFFFFFFF` | `FF332D41` |
| `secondaryContainer` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L894) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFE8DEF8` | `FF4A4458` |
| `onSecondaryContainer` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L904) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF4A4458` | `FFE8DEF8` |
| `secondaryFixed` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L910) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFE8DEF8` | `FFE8DEF8` |
| `secondaryFixedDim` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L915) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFCCC2DC` | `FFCCC2DC` |
| `onSecondaryFixed` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L921) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF1D192B` | `FF1D192B` |
| `onSecondaryFixedVariant` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L927) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF4A4458` | `FF4A4458` |
| `tertiary` | [`secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L934) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FF7D5260` | `FFEFB8C8` |
| `onTertiary` | [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L943) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FFFFFFFF` | `FF492532` |
| `tertiaryContainer` | [`tertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L948) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFFFD8E4` | `FF633B48` |
| `onTertiaryContainer` | [`onTertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L958) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF633B48` | `FFFFD8E4` |
| `tertiaryFixed` | [`tertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L964) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFFFD8E4` | `FFFFD8E4` |
| `tertiaryFixedDim` | [`tertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L969) | `FF03DAC6` | `FF03DAC6` | `FF66FFF9` | `FF66FFF9` | `FFEFB8C8` | `FFEFB8C8` |
| `onTertiaryFixed` | [`onTertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L975) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF31111D` | `FF31111D` |
| `onTertiaryFixedVariant` | [`onTertiary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L981) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF633B48` | `FF633B48` |
| `error` | 필수 | `FFB00020` | `FFCF6679` | `FF790000` | `FF9B374D` | `FFB3261E` | `FFF2B8B5` |
| `onError` | 필수 | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF601410` |
| `errorContainer` | [`error`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L997) | `FFB00020` | `FFCF6679` | `FF790000` | `FF9B374D` | `FFF9DEDC` | `FF8C1D18` |
| `onErrorContainer` | [`onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1007) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FF8C1D18` | `FFF9DEDC` |
| `surface` | 필수 | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF141218` |
| `onSurface` | 필수 | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF1D1B20` | `FFE6E0E9` |
| `surfaceDim` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1032) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFDED8E1` | `FF141218` |
| `surfaceBright` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1037) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF3B383E` |
| `surfaceContainerLowest` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1043) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF0F0D13` |
| `surfaceContainerLow` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1049) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFF7F2FA` | `FF1D1B20` |
| `surfaceContainer` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1061) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFF3EDF7` | `FF211F26` |
| `surfaceContainerHigh` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1067) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFECE6F0` | `FF2B2930` |
| `surfaceContainerHighest` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1073) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFE6E0E9` | `FF36343B` |
| `onSurfaceVariant` | [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1083) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF49454F` | `FFCAC4D0` |
| `outline` | [`onBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1088) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF79747E` | `FF938F99` |
| `outlineVariant` | [`onBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1094) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FFCAC4D0` | `FF49454F` |
| `shadow` | [`FF000000`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1099) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `scrim` | [`FF000000`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1104) | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `inverseSurface` | [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1111) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF322F35` | `FFE6E0E9` |
| `onInverseSurface` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1121) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFF5EFF7` | `FF322F35` |
| `inversePrimary` | [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1127) | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFD0BCFF` | `FF6750A4` |
| `surfaceTint` | [`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1133) | `FF6200EE` | `FFBB86FC` | `FF0000BA` | `FFEFB7FF` | `FF6750A4` | `FFD0BCFF` |
| `background` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1142) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFFEF7FF` | `FF141218` |
| `onBackground` | [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1155) | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF1D1B20` | `FFE6E0E9` |
| `surfaceVariant` | [`surface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1027) | `FFFFFFFF` | `FF121212` | `FFFFFFFF` | `FF121212` | `FFE7E0EC` | `FF49454F` |

사용 중단된 역할도 현재 역할에 영향을 줄 수 있다. `onBackground`를 `onSurface`와 다르게 명시하고 `outline`과 `outlineVariant`를 생략하면 둘 다 `onBackground`를 읽는다. `surfaceVariant` 게터는 `surface`로 대체한다. [교체 안내](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1024)는 `surfaceContainerHighest`를 가리킨다. 이전 권고와 이 판본의 게터를 구분한다.

## 계산하는 색상 체계

[`fromSwatch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L798) 입력은 6개다. 초기 견본은 파랑, 밝기는 밝음이다. 보조색 생략 시 밝은 모드는 주 견본, 어두운 모드는 청록 강조 200이다. 표면 기본값은 흰색 또는 회색 800, 오류는 빨강 700이다. 주색과 보조색의 전경은 각각 밝기를 추정해 고른다. 직접 지정과 사용 중단된 배경 입력을 보존한다.

[`fromSeed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L268) 입력은 53개다. 시드, 밝기, [변형과 대비](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1976), [`material_color_utilities` 0.13.0](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml#L20)과 역할별 덮어쓰기를 고정한다. 대비 기본값은 0이며 단언은 −1과 1을 포함한다. −1.01과 1.01도 따로 시험한다. 기본 밝기는 밝음, 변형은 `tonalSpot`이다. 모든 변형에 두 밝기와 −1, 0, 1을 조합해 시드당 기본 54가지를 검토한다. 생성 색은 미검증이다.

`tonalSpot`, `fidelity`, `content`, `monochrome`, `neutral`, `vibrant`, `expressive`, `rainbow`, `fruitSalad`

[`primary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L343)와 [`surfaceTint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L415) 모두 생성된 주색이 기본이다. `primary`만 덮어쓰면 생성된 틴트는 여전히 원래 체계에 의존한다. 이름 없는 생성자의 틴트 게터는 제공한 주색을 읽는다. 처음에 색이 같아도 출처를 보존한다.

## Material 텍스트 기하

[`Typography()`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L95)는 2018로 리디렉션한다. [`ThemeData` 팩터리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L505)는 보통 Material 3에 2021, 그 밖에는 2014를 택한다. [2021](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L197)에서 글자색은 체계의 표면색과 그 전경색에 의존한다. [플랫폼 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L218)은 Android와 Fuchsia, iOS, Windows, macOS와 Linux를 구분한다. [Roboto](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L376)와 [Cupertino 표시용 및 본문용 글꼴](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L995)을 대조한 뒤 사용자 글꼴, 대체 글꼴, 패키지와 테마 병합을 따른다. 실제 글꼴 파일은 따로 해석한다.

[`Theme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L129)는 Material 현지화에서 문자 체계 분류를 가져오며 대체값은 `englishLike`다. [현지화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1757)에서 기하와 기본 테마를 병합한다. 내장 현지화 파일의 직접 분류 선언 82개는 `englishLike` 58개, `dense` 8개와 `tall` 16개다. 다른 로케일 클래스는 분류를 상속할 수 있다. 지원 로케일과 위임을 선택한 뒤 [영어](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L8585), [한국어](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L26087), [중국어](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L46301)와 [태국어](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_material_localizations.dart#L42269)를 대조한다.

아래 135개 항목은 글자 배율 적용 전 논리 픽셀 크기, 요청한 숫자 굵기, 자간과 높이 배수 순이다. 줄표는 미지정이다. 모두 `inherit = false`다. 조밀한 분류는 표의문자 기준선, 나머지는 알파벳 기준선이다. 2021 항목은 행간 균등 분배를 지정한다. 실제 조판 기준선과 함께 이 필드를 보존한다.

### 2014

| 역할 | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1384) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1624) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1846) |
| --- | --- | --- | --- |
| `displayLarge` | `112.0 / 100 / — / —` | `112.0 / 100 / — / —` | `112.0 / 400 / — / —` |
| `displayMedium` | `56.0 / 400 / — / —` | `56.0 / 400 / — / —` | `56.0 / 400 / — / —` |
| `displaySmall` | `45.0 / 400 / — / —` | `45.0 / 400 / — / —` | `45.0 / 400 / — / —` |
| `headlineLarge` | `40.0 / 400 / — / —` | `40.0 / 400 / — / —` | `40.0 / 400 / — / —` |
| `headlineMedium` | `34.0 / 400 / — / —` | `34.0 / 400 / — / —` | `34.0 / 400 / — / —` |
| `headlineSmall` | `24.0 / 400 / — / —` | `24.0 / 400 / — / —` | `24.0 / 400 / — / —` |
| `titleLarge` | `20.0 / 500 / — / —` | `21.0 / 500 / — / —` | `21.0 / 700 / — / —` |
| `titleMedium` | `16.0 / 400 / — / —` | `17.0 / 400 / — / —` | `17.0 / 400 / — / —` |
| `titleSmall` | `14.0 / 500 / 0.1 / —` | `15.0 / 500 / — / —` | `15.0 / 500 / — / —` |
| `bodyLarge` | `14.0 / 500 / — / —` | `15.0 / 500 / — / —` | `15.0 / 700 / — / —` |
| `bodyMedium` | `14.0 / 400 / — / —` | `15.0 / 400 / — / —` | `15.0 / 400 / — / —` |
| `bodySmall` | `12.0 / 400 / — / —` | `13.0 / 400 / — / —` | `13.0 / 400 / — / —` |
| `labelLarge` | `14.0 / 500 / — / —` | `15.0 / 500 / — / —` | `15.0 / 700 / — / —` |
| `labelMedium` | `12.0 / 400 / — / —` | `12.0 / 400 / — / —` | `12.0 / 400 / — / —` |
| `labelSmall` | `10.0 / 400 / 1.5 / —` | `11.0 / 400 / — / —` | `11.0 / 400 / — / —` |

### 2018

| 역할 | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1499) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1737) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L1958) |
| --- | --- | --- | --- |
| `displayLarge` | `96.0 / 300 / -1.5 / —` | `96.0 / 100 / — / —` | `96.0 / 400 / — / —` |
| `displayMedium` | `60.0 / 300 / -0.5 / —` | `60.0 / 100 / — / —` | `60.0 / 400 / — / —` |
| `displaySmall` | `48.0 / 400 / 0.0 / —` | `48.0 / 400 / — / —` | `48.0 / 400 / — / —` |
| `headlineLarge` | `40.0 / 400 / 0.25 / —` | `40.0 / 400 / — / —` | `40.0 / 400 / — / —` |
| `headlineMedium` | `34.0 / 400 / 0.25 / —` | `34.0 / 400 / — / —` | `34.0 / 400 / — / —` |
| `headlineSmall` | `24.0 / 400 / 0.0 / —` | `24.0 / 400 / — / —` | `24.0 / 400 / — / —` |
| `titleLarge` | `20.0 / 500 / 0.15 / —` | `21.0 / 500 / — / —` | `21.0 / 700 / — / —` |
| `titleMedium` | `16.0 / 400 / 0.15 / —` | `17.0 / 400 / — / —` | `17.0 / 400 / — / —` |
| `titleSmall` | `14.0 / 500 / 0.1 / —` | `15.0 / 500 / — / —` | `15.0 / 500 / — / —` |
| `bodyLarge` | `16.0 / 400 / 0.5 / —` | `17.0 / 400 / — / —` | `17.0 / 700 / — / —` |
| `bodyMedium` | `14.0 / 400 / 0.25 / —` | `15.0 / 400 / — / —` | `15.0 / 400 / — / —` |
| `bodySmall` | `12.0 / 400 / 0.4 / —` | `13.0 / 400 / — / —` | `13.0 / 400 / — / —` |
| `labelLarge` | `14.0 / 500 / 1.25 / —` | `15.0 / 500 / — / —` | `15.0 / 700 / — / —` |
| `labelMedium` | `11.0 / 400 / 1.5 / —` | `12.0 / 400 / — / —` | `12.0 / 400 / — / —` |
| `labelSmall` | `10.0 / 400 / 1.5 / —` | `11.0 / 400 / — / —` | `11.0 / 400 / — / —` |

### 2021

| 역할 | [`englishLike`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2096) | [`dense`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2114) | [`tall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L2132) |
| --- | --- | --- | --- |
| `displayLarge` | `57.0 / 400 / -0.25 / 1.12` | `57.0 / 400 / -0.25 / 1.12` | `57.0 / 400 / -0.25 / 1.12` |
| `displayMedium` | `45.0 / 400 / 0.0 / 1.16` | `45.0 / 400 / 0.0 / 1.16` | `45.0 / 400 / 0.0 / 1.16` |
| `displaySmall` | `36.0 / 400 / 0.0 / 1.22` | `36.0 / 400 / 0.0 / 1.22` | `36.0 / 400 / 0.0 / 1.22` |
| `headlineLarge` | `32.0 / 400 / 0.0 / 1.25` | `32.0 / 400 / 0.0 / 1.25` | `32.0 / 400 / 0.0 / 1.25` |
| `headlineMedium` | `28.0 / 400 / 0.0 / 1.29` | `28.0 / 400 / 0.0 / 1.29` | `28.0 / 400 / 0.0 / 1.29` |
| `headlineSmall` | `24.0 / 400 / 0.0 / 1.33` | `24.0 / 400 / 0.0 / 1.33` | `24.0 / 400 / 0.0 / 1.33` |
| `titleLarge` | `22.0 / 400 / 0.0 / 1.27` | `22.0 / 400 / 0.0 / 1.27` | `22.0 / 400 / 0.0 / 1.27` |
| `titleMedium` | `16.0 / 500 / 0.15 / 1.50` | `16.0 / 500 / 0.15 / 1.50` | `16.0 / 500 / 0.15 / 1.50` |
| `titleSmall` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` |
| `bodyLarge` | `16.0 / 400 / 0.5 / 1.50` | `16.0 / 400 / 0.5 / 1.50` | `16.0 / 400 / 0.5 / 1.50` |
| `bodyMedium` | `14.0 / 400 / 0.25 / 1.43` | `14.0 / 400 / 0.25 / 1.43` | `14.0 / 400 / 0.25 / 1.43` |
| `bodySmall` | `12.0 / 400 / 0.4 / 1.33` | `12.0 / 400 / 0.4 / 1.33` | `12.0 / 400 / 0.4 / 1.33` |
| `labelLarge` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` | `14.0 / 500 / 0.1 / 1.43` |
| `labelMedium` | `12.0 / 500 / 0.5 / 1.33` | `12.0 / 500 / 0.5 / 1.33` | `12.0 / 500 / 0.5 / 1.33` |
| `labelSmall` | `11.0 / 500 / 0.5 / 1.45` | `11.0 / 500 / 0.5 / 1.45` | `11.0 / 500 / 0.5 / 1.45` |

## Cupertino 텍스트 역할

[텍스트 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L186)는 스타일 9개와 주색 입력을 제공한다. 명시한 값을 먼저 읽는다. 기본값에서 [탐색 동작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L422)은 동작 스타일을 공유한다. 아래 색은 초기 상수다. [맥락 해석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L125)과 [라벨 또는 주색 재지정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L408)으로 바뀔 수 있다. 페인트 객체와 그림자를 분리한다. 수치는 위와 같은 순서다.

| 역할 | 글꼴 | 수치 | 초기 색 |
| --- | --- | --- | --- |
| [`textStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L19) | `CupertinoSystemText` | `17.0 / — / -0.41 / —` | `CupertinoColors.label` |
| [`actionTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L34) | `CupertinoSystemText` | `17.0 / — / -0.41 / —` | `CupertinoColors.activeBlue` |
| [`actionSmallTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L49) | `CupertinoSystemText` | `15.0 / — / -0.23 / —` | `CupertinoColors.activeBlue` |
| [`tabLabelTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L63) | `CupertinoSystemText` | `10.0 / 500 / -0.24 / —` | `CupertinoColors.inactiveGray` |
| [`navTitleTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L72) | `CupertinoSystemText` | `17.0 / 600 / -0.41 / —` | `CupertinoColors.label` |
| [`navLargeTitleTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L81) | `CupertinoSystemDisplay` | `34.0 / 700 / 0.38 / —` | `CupertinoColors.label` |
| [`navActionTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L422) | `CupertinoSystemText` | `17.0 / — / -0.41 / —` | `CupertinoColors.activeBlue` |
| [`pickerTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L101) | `CupertinoSystemDisplay` | `21.0 / 400 / -0.6 / —` | `CupertinoColors.label` |
| [`dateTimePickerTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L116) | `CupertinoSystemDisplay` | `21 / 400 / 0.4 / —` | `CupertinoColors.label` |
