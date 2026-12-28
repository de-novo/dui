[English](../en/flutter-expressive.md) | [简体中文](../zh-CN/flutter-expressive.md) | 한국어

# Flutter 독립 패키지의 대비와 표현형 버튼

[패키지 판본](flutter-packages.md) · [호환 전달](flutter-compatibility.md) · [변경 선언](flutter-package-deltas.md) · [비교 사례](flutter-package-scenarios.md)

이 문서의 표는 [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml#L3) 원문 기준이다. 일치한 가져오기와 잠금 파일을 근거로 남긴다. 색과 크기는 후보값이다. 최종 위젯, 상태, 부모와 기기는 관측하지 않았다.

## 테마 생성과 대비

| 입력 | 조건과 결과 |
| --- | --- |
| [`contrastLevel`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L494) | 생략 시 [표준](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L234) `0.0`이다. 디버그에서는 `precisionErrorTolerance`를 고려해 `−1.0…1.0`을 검사한다. 시드가 없으면 추가 [검사](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3054)에서 `0.0 0.5 1.0`과 정확히 일치해야 한다. 각 경계 안팎을 나눠 시험한다. |
| [`colorSchemeSeed`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L524) | 시드와 색 구성표, 기본 견본색, 기본색의 동시 사용을 단언으로 제한한다. 시드가 있으면 유효 밝기와 대비로 [구성표를 생성](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L531)한다. 시드, 알고리즘과 의존성을 보존한다. 아래 고정 팔레트는 시드 없는 기본 분기에만 해당한다. |
| [`colorScheme`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L516) | 명시적 밝기의 일치 여부를 본다. 이미 구성표가 있으면 [기본 선택 위치](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L538)에서 유지한다. 시드 없는 임의 대비는 앞의 디버그 검사에서 거부된다. [테스트 원문](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L155)과 대조한다. |
| [`useMaterial3`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L492) | 기본은 참이다. 시드와 구성표가 없고 이 플래그가 참이면 [밝기와 단계](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3043)로 고정 표를 택한다. 플래그가 거짓이고 시드가 없으면 이 할당 경로를 건너뛴다. 앱의 고대비 테마 선택 및 시스템 색상 덮어쓰기는 별개다. |

## 역할별 팔레트

여덟 자리 ARGB다. `L D`는 밝음·어두움, `M H`는 중간·높은 대비다. 열마다 색 리터럴 48개와 `primary`에서 온 [`surfaceTint`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/color_scheme.dart#L1165)가 있다. 색조 출처가 달라졌지만 일반 기준 98개는 [내장 밝음·어두움 표](flutter-palette.md)와 같다. 추가 196칸은 독립 패키지의 사전 설정에서 왔다.

| 역할 | [`L`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L10) | [`D`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L62) | [`LM`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L114) | [`LH`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L167) | [`DM`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L220) | [`DH`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/color_scheme_defaults.g.dart#L273) |
| --- | --- | --- | --- | --- | --- | --- |
| `primary` | `FF6750A4` | `FFD0BCFF` | `FF4F378B` | `FF381E72` | `FFEADDFF` | `FFF6EDFF` |
| `onPrimary` | `FFFFFFFF` | `FF381E72` | `FFFFFFFF` | `FFFFFFFF` | `FF21005D` | `FF000000` |
| `primaryContainer` | `FFEADDFF` | `FF4F378B` | `FF6750A4` | `FF4F378B` | `FF9A82DB` | `FFD0BCFF` |
| `onPrimaryContainer` | `FF4F378B` | `FFEADDFF` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `primaryFixed` | `FFEADDFF` | `FFEADDFF` | `FF6750A4` | `FF4F378B` | `FFEADDFF` | `FFEADDFF` |
| `primaryFixedDim` | `FFD0BCFF` | `FFD0BCFF` | `FF4F378B` | `FF381E72` | `FFD0BCFF` | `FFD0BCFF` |
| `onPrimaryFixed` | `FF21005D` | `FF21005D` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `onPrimaryFixedVariant` | `FF4F378B` | `FF4F378B` | `FFFFFFFF` | `FFFFFFFF` | `FF381E72` | `FF000000` |
| `secondary` | `FF625B71` | `FFCCC2DC` | `FF4A4458` | `FF332D41` | `FFE8DEF8` | `FFF6EDFF` |
| `onSecondary` | `FFFFFFFF` | `FF332D41` | `FFFFFFFF` | `FFFFFFFF` | `FF1D192B` | `FF000000` |
| `secondaryContainer` | `FFE8DEF8` | `FF4A4458` | `FF625B71` | `FF4A4458` | `FF958DA5` | `FFCCC2DC` |
| `onSecondaryContainer` | `FF4A4458` | `FFE8DEF8` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `secondaryFixed` | `FFE8DEF8` | `FFE8DEF8` | `FF625B71` | `FF4A4458` | `FFE8DEF8` | `FFE8DEF8` |
| `secondaryFixedDim` | `FFCCC2DC` | `FFCCC2DC` | `FF4A4458` | `FF332D41` | `FFCCC2DC` | `FFCCC2DC` |
| `onSecondaryFixed` | `FF1D192B` | `FF1D192B` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `onSecondaryFixedVariant` | `FF4A4458` | `FF4A4458` | `FFFFFFFF` | `FFFFFFFF` | `FF332D41` | `FF000000` |
| `tertiary` | `FF7D5260` | `FFEFB8C8` | `FF633B48` | `FF492532` | `FFFFD8E4` | `FFFFECF1` |
| `onTertiary` | `FFFFFFFF` | `FF492532` | `FFFFFFFF` | `FFFFFFFF` | `FF31111D` | `FF000000` |
| `tertiaryContainer` | `FFFFD8E4` | `FF633B48` | `FF7D5260` | `FF633B48` | `FFB58392` | `FFEFB8C8` |
| `onTertiaryContainer` | `FF633B48` | `FFFFD8E4` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `tertiaryFixed` | `FFFFD8E4` | `FFFFD8E4` | `FF7D5260` | `FF633B48` | `FFFFD8E4` | `FFFFD8E4` |
| `tertiaryFixedDim` | `FFEFB8C8` | `FFEFB8C8` | `FF633B48` | `FF492532` | `FFEFB8C8` | `FFEFB8C8` |
| `onTertiaryFixed` | `FF31111D` | `FF31111D` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `onTertiaryFixedVariant` | `FF633B48` | `FF633B48` | `FFFFFFFF` | `FFFFFFFF` | `FF492532` | `FF000000` |
| `error` | `FFB3261E` | `FFF2B8B5` | `FF8C1D18` | `FF601410` | `FFF9DEDC` | `FFFCEEEE` |
| `onError` | `FFFFFFFF` | `FF601410` | `FFFFFFFF` | `FFFFFFFF` | `FF410E0B` | `FF000000` |
| `errorContainer` | `FFF9DEDC` | `FF8C1D18` | `FFB3261E` | `FF8C1D18` | `FFE46962` | `FFF2B8B5` |
| `onErrorContainer` | `FF8C1D18` | `FFF9DEDC` | `FFFFFFFF` | `FFFFFFFF` | `FF000000` | `FF000000` |
| `surface` | `FFFEF7FF` | `FF141218` | `FFFEF7FF` | `FFFEF7FF` | `FF141218` | `FF141218` |
| `onSurface` | `FF1D1B20` | `FFE6E0E9` | `FF000000` | `FF000000` | `FFFFFFFF` | `FFFFFFFF` |
| `surfaceDim` | `FFDED8E1` | `FF141218` | `FFDED8E1` | `FFDED8E1` | `FF141218` | `FF141218` |
| `surfaceBright` | `FFFEF7FF` | `FF3B383E` | `FFFEF7FF` | `FFFEF7FF` | `FF3B383E` | `FF3B383E` |
| `surfaceContainerLowest` | `FFFFFFFF` | `FF0F0D13` | `FFFFFFFF` | `FFFFFFFF` | `FF0F0D13` | `FF0F0D13` |
| `surfaceContainerLow` | `FFF7F2FA` | `FF1D1B20` | `FFF7F2FA` | `FFF7F2FA` | `FF1D1B20` | `FF1D1B20` |
| `surfaceContainer` | `FFF3EDF7` | `FF211F26` | `FFF3EDF7` | `FFF3EDF7` | `FF211F26` | `FF211F26` |
| `surfaceContainerHigh` | `FFECE6F0` | `FF2B2930` | `FFECE6F0` | `FFECE6F0` | `FF2B2930` | `FF2B2930` |
| `surfaceContainerHighest` | `FFE6E0E9` | `FF36343B` | `FFE6E0E9` | `FFE6E0E9` | `FF36343B` | `FF36343B` |
| `onSurfaceVariant` | `FF49454F` | `FFCAC4D0` | `FF322F37` | `FF000000` | `FFE7E0EC` | `FFFFFFFF` |
| `outline` | `FF79747E` | `FF938F99` | `FF49454F` | `FF322F37` | `FFAEA9B4` | `FFF5EEFA` |
| `outlineVariant` | `FFCAC4D0` | `FF49454F` | `FF79747E` | `FF49454F` | `FF938F99` | `FFCAC4D0` |
| `shadow` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `scrim` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` | `FF000000` |
| `inverseSurface` | `FF322F35` | `FFE6E0E9` | `FF322F35` | `FF322F35` | `FFE6E0E9` | `FFE6E0E9` |
| `onInverseSurface` | `FFF5EFF7` | `FF322F35` | `FFFFFFFF` | `FFFFFFFF` | `FF1D1B20` | `FF000000` |
| `inversePrimary` | `FFD0BCFF` | `FF6750A4` | `FFD0BCFF` | `FFD0BCFF` | `FF4F378B` | `FF381E72` |
| `surfaceTint` | `FF6750A4` | `FFD0BCFF` | `FF4F378B` | `FF381E72` | `FFEADDFF` | `FFF6EDFF` |
| `background` | `FFFEF7FF` | `FF141218` | `FFFEF7FF` | `FFFEF7FF` | `FF141218` | `FF141218` |
| `onBackground` | `FF1D1B20` | `FFE6E0E9` | `FF000000` | `FF000000` | `FFFFFFFF` | `FFFFFFFF` |
| `surfaceVariant` | `FFE7E0EC` | `FF49454F` | `FFE7E0EC` | `FFE7E0EC` | `FF49454F` | `FF49454F` |

## 버튼 입력과 우선순위

[Material 분기](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L766)는 아이콘 버튼 테마의 [`StyleVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L200) 또는 `material3`를 사용한다. `material3Expressive`만 아래 생성 크기에 도달한다. [스타일 병합](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L793)은 명시적 스타일이 있으면 그 값에서 시작한다. 선택자마다 [대체 순서](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L1116)는 아이콘 버튼 테마 스타일, 생성 기본값이다. 기하 비교 전에 명시적 모양, 여백, 제약, 밀도, 아이콘 크기와 상태별 최종 속성을 확인한다.

| 입력 | 값 | 기본값 |
| --- | --- | --- |
| [`sizeVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L39) | `xSmall`, `small`, `medium`, `large`, `xLarge` | `small` |
| [`iconButtonWidth`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L57) | `narrow`, `standard`, `wide` | `standard` |
| [`shapeVariant`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L69) | `round`, `square` | `round` |

## 크기와 모양

구현 4종에서 크기·너비 조합 15개의 최소 크기, 여백, 아이콘 크기, 모서리 반지름이 일치했다. 단위는 논리 픽셀이다. 여백은 시작과 위를 표시한다. 끝은 시작과 같고 아래는 위와 같다. 최종 레이아웃 상자와 입력 영역은 별개다. [기본 스타일](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L267)은 표준 밀도와 여백을 둔 입력 영역을 요청한다.

| 유형 | 여백 | 최소 | 아이콘 | 모양 |
| --- | --- | --- | --- | --- |
| `standard` | [98](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L98) | [142](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L142) | [174](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L174) | [183](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L183) |
| `filled` | [123](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L123) | [167](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L167) | [199](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L199) | [208](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L208) |
| `filledTonal` | [123](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L123) | [167](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L167) | [199](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L199) | [208](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L208) |
| `outlined` | [109](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L109) | [153](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L153) | [185](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L185) | [194](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L194) |

| 크기 | 너비 | 최소 크기 | 시작 / 위 | 아이콘 | 사각 반지름 | 누름 반지름 |
| --- | --- | --- | --- | --- | --- | --- |
| `xSmall` | `narrow` | 28 × 32 | 4 / 6 | 20 | 12 | 8 |
| `xSmall` | `standard` | 32 × 32 | 6 / 6 | 20 | 12 | 8 |
| `xSmall` | `wide` | 40 × 32 | 10 / 6 | 20 | 12 | 8 |
| `small` | `narrow` | 32 × 40 | 4 / 8 | 24 | 12 | 8 |
| `small` | `standard` | 40 × 40 | 8 / 8 | 24 | 12 | 8 |
| `small` | `wide` | 52 × 40 | 14 / 8 | 24 | 12 | 8 |
| `medium` | `narrow` | 48 × 56 | 12 / 16 | 24 | 16 | 12 |
| `medium` | `standard` | 56 × 56 | 16 / 16 | 24 | 16 | 12 |
| `medium` | `wide` | 72 × 56 | 24 / 16 | 24 | 16 | 12 |
| `large` | `narrow` | 64 × 96 | 16 / 32 | 32 | 28 | 16 |
| `large` | `standard` | 96 × 96 | 32 / 32 | 32 | 28 | 16 |
| `large` | `wide` | 128 × 96 | 48 / 32 | 32 | 28 | 16 |
| `xLarge` | `narrow` | 104 × 136 | 32 / 48 | 40 | 28 | 16 |
| `xLarge` | `standard` | 136 × 136 | 48 / 48 | 40 | 28 | 16 |
| `xLarge` | `wide` | 184 × 136 | 72 / 48 | 40 | 28 | 16 |

각 축의 아이콘 크기와 양쪽 여백을 합치면 표의 최소 크기다. [누름 상태의 모양](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L185)이 우선한다. 그 외 [선택 토글](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L204)은 경기장형과 둥근 사각형을 맞바꾼다. 기본 `round`는 경기장형, `square`는 표의 사각 반지름을 쓴다. [`isSelected`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L990)로 일반 버튼과 토글을 나눈다. [선택 아이콘](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button.dart#L799)이 있으면 자식도 바뀐다.

## 상태 색과 보간

쌍은 배경 / 전경이다. `T`는 투명이다. 비활성 전경은 `onSurface`에 알파 `0.38`을 쓴다. `D`는 `onSurface`와 알파 `0.1`이다. 비활성과 선택 상태 비트를 분리한다.

| 변형 | `null` | `false` | `true` | 비활성 배경, 일반 / 선택 |
| --- | --- | --- | --- | --- |
| [`standard`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/icon_button_defaults_m3e.g.dart#L44) | `T` / `onSurfaceVariant` | `T` / `onSurfaceVariant` | `T` / `primary` | `T` / `T` |
| [`filled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L44) | `primary` / `onPrimary` | `surfaceContainer` / `onSurfaceVariant` | `primary` / `onPrimary` | `D` / `D` |
| [`filledTonal`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_tonal_icon_button_defaults_m3e.g.dart#L44) | `secondaryContainer` / `onSecondaryContainer` | `secondaryContainer` / `onSecondaryContainer` | `secondary` / `onSecondary` | `D` / `D` |
| [`outlined`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L44) | `T` / `onSurfaceVariant` | `T` / `onSurfaceVariant` | `inverseSurface` / `onInverseSurface` | `T` / `D` |

[오버레이 분기](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_icon_button_defaults_m3e.g.dart#L74)에서는 누름, 포인터 진입, 초점 순으로 보고 대응하는 활성 전경 역할에 알파 `0.1 0.08 0.1`을 쓴다. 실제 그렸다는 판단 전에는 복합 상태를 시험한다. [외곽선](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/outlined_icon_button_defaults_m3e.g.dart#L272)은 선택된 토글이면 null, 그 밖에는 `outlineVariant` 색에 크기 순서로 너비 `1 1 1 2 3`이다.

[스타일 필드](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style.dart#L830)와 [테마 변형](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/icon_button_theme.dart#L62)은 `t = 0.5`에서 전환한다. 임계값 직전, 같은 시점, 직후를 본다. 결과 모양 애니메이션, 잉크, 글자 배율, 초점 강조와 입력 영역은 따로 비교한다. [배포 테스트](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_test.dart#L3608)와 [중간점 검사](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_test.dart#L4294)는 원문 근거다.
