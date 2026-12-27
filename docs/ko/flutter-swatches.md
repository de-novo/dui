[English](../en/flutter-swatches.md) | [简体中文](../zh-CN/flutter-swatches.md) | 한국어

# Flutter 이름 있는 색상 비교

[Flutter 3.50.4 고정 판본](flutter-declarations.md)의 [테마 결정](flutter-themes.md)과 [역할 기본값](flutter-palette.md)을 확인한다. 값은 SDK 상수에서 얻은 여덟 자리 16진 ARGB다. 이름, 원래 색공간, 불투명도, 동적 의존성과 [페인팅 연산](flutter-paint.md)을 보존한다. 숫자가 같아도 의미 역할이 서로 대체되지는 않는다. 대상 화면을 측정하지 않았다.

## Material 색상 견본

[기본 견본 목록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1913)에는 선언 19개 중 18개가 있다. [`grey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1860)는 별도이며 `350 = FFD6D6D6`과 `850 = FF303030`을 추가한다. [강조 견본](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1938) 16개는 모두 목록에 있다. 기본 192개와 강조 64개는 여기서 서로 다른 256개 값이다. 견본 색은 키 500 또는 강조 키 200과 같다. [인덱스 조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L433)는 키가 없으면 널일 수 있다. 회색과 빨강에 350, 빨강 강조에 500을 시험한다.

| `MaterialColor` | 50 | 100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 | 900 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`red`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L536) | `FFFFEBEE` | `FFFFCDD2` | `FFEF9A9A` | `FFE57373` | `FFEF5350` | `FFF44336` | `FFE53935` | `FFD32F2F` | `FFC62828` | `FFB71C1C` |
| [`pink`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L612) | `FFFCE4EC` | `FFF8BBD0` | `FFF48FB1` | `FFF06292` | `FFEC407A` | `FFE91E63` | `FFD81B60` | `FFC2185B` | `FFAD1457` | `FF880E4F` |
| [`purple`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L691) | `FFF3E5F5` | `FFE1BEE7` | `FFCE93D8` | `FFBA68C8` | `FFAB47BC` | `FF9C27B0` | `FF8E24AA` | `FF7B1FA2` | `FF6A1B9A` | `FF4A148C` |
| [`deepPurple`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L770) | `FFEDE7F6` | `FFD1C4E9` | `FFB39DDB` | `FF9575CD` | `FF7E57C2` | `FF673AB7` | `FF5E35B1` | `FF512DA8` | `FF4527A0` | `FF311B92` |
| [`indigo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L849) | `FFE8EAF6` | `FFC5CAE9` | `FF9FA8DA` | `FF7986CB` | `FF5C6BC0` | `FF3F51B5` | `FF3949AB` | `FF303F9F` | `FF283593` | `FF1A237E` |
| [`blue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L930) | `FFE3F2FD` | `FFBBDEFB` | `FF90CAF9` | `FF64B5F6` | `FF42A5F5` | `FF2196F3` | `FF1E88E5` | `FF1976D2` | `FF1565C0` | `FF0D47A1` |
| [`lightBlue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1009) | `FFE1F5FE` | `FFB3E5FC` | `FF81D4FA` | `FF4FC3F7` | `FF29B6F6` | `FF03A9F4` | `FF039BE5` | `FF0288D1` | `FF0277BD` | `FF01579B` |
| [`cyan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1090) | `FFE0F7FA` | `FFB2EBF2` | `FF80DEEA` | `FF4DD0E1` | `FF26C6DA` | `FF00BCD4` | `FF00ACC1` | `FF0097A7` | `FF00838F` | `FF006064` |
| [`teal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1169) | `FFE0F2F1` | `FFB2DFDB` | `FF80CBC4` | `FF4DB6AC` | `FF26A69A` | `FF009688` | `FF00897B` | `FF00796B` | `FF00695C` | `FF004D40` |
| [`green`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1251) | `FFE8F5E9` | `FFC8E6C9` | `FFA5D6A7` | `FF81C784` | `FF66BB6A` | `FF4CAF50` | `FF43A047` | `FF388E3C` | `FF2E7D32` | `FF1B5E20` |
| [`lightGreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1333) | `FFF1F8E9` | `FFDCEDC8` | `FFC5E1A5` | `FFAED581` | `FF9CCC65` | `FF8BC34A` | `FF7CB342` | `FF689F38` | `FF558B2F` | `FF33691E` |
| [`lime`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1412) | `FFF9FBE7` | `FFF0F4C3` | `FFE6EE9C` | `FFDCE775` | `FFD4E157` | `FFCDDC39` | `FFC0CA33` | `FFAFB42B` | `FF9E9D24` | `FF827717` |
| [`yellow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1491) | `FFFFFDE7` | `FFFFF9C4` | `FFFFF59D` | `FFFFF176` | `FFFFEE58` | `FFFFEB3B` | `FFFDD835` | `FFFBC02D` | `FFF9A825` | `FFF57F17` |
| [`amber`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1570) | `FFFFF8E1` | `FFFFECB3` | `FFFFE082` | `FFFFD54F` | `FFFFCA28` | `FFFFC107` | `FFFFB300` | `FFFFA000` | `FFFF8F00` | `FFFF6F00` |
| [`orange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1651) | `FFFFF3E0` | `FFFFE0B2` | `FFFFCC80` | `FFFFB74D` | `FFFFA726` | `FFFF9800` | `FFFB8C00` | `FFF57C00` | `FFEF6C00` | `FFE65100` |
| [`deepOrange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1732) | `FFFBE9E7` | `FFFFCCBC` | `FFFFAB91` | `FFFF8A65` | `FFFF7043` | `FFFF5722` | `FFF4511E` | `FFE64A19` | `FFD84315` | `FFBF360C` |
| [`brown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1809) | `FFEFEBE9` | `FFD7CCC8` | `FFBCAAA4` | `FFA1887F` | `FF8D6E63` | `FF795548` | `FF6D4C41` | `FF5D4037` | `FF4E342E` | `FF3E2723` |
| [`grey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1855) | `FFFAFAFA` | `FFF5F5F5` | `FFEEEEEE` | `FFE0E0E0` | `FFBDBDBD` | `FF9E9E9E` | `FF757575` | `FF616161` | `FF424242` | `FF212121` |
| [`blueGrey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1898) | `FFECEFF1` | `FFCFD8DC` | `FFB0BEC5` | `FF90A4AE` | `FF78909C` | `FF607D8B` | `FF546E7A` | `FF455A64` | `FF37474F` | `FF263238` |

| `MaterialAccentColor` | 100 | 200 | 400 | 700 |
| --- | --- | --- | --- | --- |
| [`redAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L577) | `FFFF8A80` | `FFFF5252` | `FFFF1744` | `FFD50000` |
| [`pinkAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L653) | `FFFF80AB` | `FFFF4081` | `FFF50057` | `FFC51162` |
| [`purpleAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L732) | `FFEA80FC` | `FFE040FB` | `FFD500F9` | `FFAA00FF` |
| [`deepPurpleAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L811) | `FFB388FF` | `FF7C4DFF` | `FF651FFF` | `FF6200EA` |
| [`indigoAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L890) | `FF8C9EFF` | `FF536DFE` | `FF3D5AFE` | `FF304FFE` |
| [`blueAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L971) | `FF82B1FF` | `FF448AFF` | `FF2979FF` | `FF2962FF` |
| [`lightBlueAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1050) | `FF80D8FF` | `FF40C4FF` | `FF00B0FF` | `FF0091EA` |
| [`cyanAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1131) | `FF84FFFF` | `FF18FFFF` | `FF00E5FF` | `FF00B8D4` |
| [`tealAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1210) | `FFA7FFEB` | `FF64FFDA` | `FF1DE9B6` | `FF00BFA5` |
| [`greenAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1295) | `FFB9F6CA` | `FF69F0AE` | `FF00E676` | `FF00C853` |
| [`lightGreenAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1374) | `FFCCFF90` | `FFB2FF59` | `FF76FF03` | `FF64DD17` |
| [`limeAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1453) | `FFF4FF81` | `FFEEFF41` | `FFC6FF00` | `FFAEEA00` |
| [`yellowAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1532) | `FFFFFF8D` | `FFFFFF00` | `FFFFEA00` | `FFFFD600` |
| [`amberAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1611) | `FFFFE57F` | `FFFFD740` | `FFFFC400` | `FFFFAB00` |
| [`orangeAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1692) | `FFFFD180` | `FFFFAB40` | `FFFF9100` | `FFFF6D00` |
| [`deepOrangeAccent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L1773) | `FFFF9E80` | `FFFF6E40` | `FFFF3D00` | `FFDD2C00` |

## 고정색

| 소유자 | 이름 | ARGB |
| --- | --- | --- |
| `Colors` | [`transparent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L283) | `00000000` |
| `Colors` | [`black`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L295) | `FF000000` |
| `Colors` | [`black87`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L310) | `DD000000` |
| `Colors` | [`black54`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L326) | `8A000000` |
| `Colors` | [`black45`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L336) | `73000000` |
| `Colors` | [`black38`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L350) | `61000000` |
| `Colors` | [`black26`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L365) | `42000000` |
| `Colors` | [`black12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L377) | `1F000000` |
| `Colors` | [`white`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L396) | `FFFFFFFF` |
| `Colors` | [`white70`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L412) | `B3FFFFFF` |
| `Colors` | [`white60`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L428) | `99FFFFFF` |
| `Colors` | [`white54`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L440) | `8AFFFFFF` |
| `Colors` | [`white38`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L456) | `62FFFFFF` |
| `Colors` | [`white30`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L469) | `4DFFFFFF` |
| `Colors` | [`white24`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L482) | `3DFFFFFF` |
| `Colors` | [`white12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L495) | `1FFFFFFF` |
| `Colors` | [`white10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/colors.dart#L507) | `1AFFFFFF` |
| `CupertinoColors` | [`white`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L73) | `FFFFFFFF` |
| `CupertinoColors` | [`black`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L83) | `FF000000` |
| `CupertinoColors` | [`transparent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L90) | `00000000` |
| `CupertinoColors` | [`lightBackgroundGray`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L95) | `FFE5E5EA` |
| `CupertinoColors` | [`extraLightBackgroundGray`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L100) | `FFEFEFF4` |
| `CupertinoColors` | [`darkBackgroundGray`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L105) | `FF171717` |

## Cupertino 맥락 조합표

동적 이름 41개 중 아래 4개는 별칭이다. 정의 상수 37개 중 18개는 [전체 변형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L751), 18개는 [높이 변화에도 기본값 반복](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L779), 1개는 [밝기만 지정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L800)한다. 여덟 맥락에서 순서 있는 고유 조합 36개와 서로 다른 색 105개가 나온다. `tertiaryLabel`과 `placeholderText`는 모든 맥락에서 일치한다.

| 별칭 | 정의 |
| --- | --- |
| [`activeBlue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L51) | `systemBlue` |
| [`activeGreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L58) | `systemGreen` |
| [`activeOrange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L63) | `systemOrange` |
| [`destructiveRed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L126) | `systemRed` |

[의존성 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L961)는 [환경 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1012) 전에 차원별 값을 비교한다. `B`는 밝기 차이, `C`는 고대비, `E`는 높아진 인터페이스 수준이다. 밝기는 37개 전부, 대비는 33개, 수준은 7개에 작용한다. 특정 전이에서 픽셀 변화가 없어도 차이를 기록한다. 조건이 없으면 밝음, 일반 대비와 기본 수준을 쓴다.

열 순서는 [변형 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1024)을 대조한다. `L`과 `D`는 밝음과 어두움, `+`는 고대비, `↑`는 높아진 수준이다. 열 순서의 입력은 다음과 같다.

`color`, `darkColor`, `highContrastColor`, `darkHighContrastColor`, `elevatedColor`, `darkElevatedColor`, `highContrastElevatedColor`, `darkHighContrastElevatedColor`

| `CupertinoColors` | 축 | L | D | L+ | D+ | L↑ | D↑ | L+↑ | D+↑ |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`inactiveGray`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L113) | `B` | `FF999999` | `FF757575` | `FF999999` | `FF757575` | `FF999999` | `FF757575` | `FF999999` | `FF757575` |
| [`systemBlue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L134) | `BC` | `FF007AFF` | `FF0A84FF` | `FF0040DD` | `FF409CFF` | `FF007AFF` | `FF0A84FF` | `FF0040DD` | `FF409CFF` |
| [`systemGreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L148) | `BC` | `FF34C759` | `FF30D158` | `FF248A3D` | `FF30DB5B` | `FF34C759` | `FF30D158` | `FF248A3D` | `FF30DB5B` |
| [`systemMint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L162) | `BC` | `FF00C7BE` | `FF63E6E2` | `FF0C817B` | `FF66D4CF` | `FF00C7BE` | `FF63E6E2` | `FF0C817B` | `FF66D4CF` |
| [`systemIndigo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L176) | `BC` | `FF5856D6` | `FF5E5CE6` | `FF3634A3` | `FF7D7AFF` | `FF5856D6` | `FF5E5CE6` | `FF3634A3` | `FF7D7AFF` |
| [`systemOrange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L190) | `BC` | `FFFF9500` | `FFFF9F0A` | `FFC93400` | `FFFFB340` | `FFFF9500` | `FFFF9F0A` | `FFC93400` | `FFFFB340` |
| [`systemPink`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L204) | `BC` | `FFFF2D55` | `FFFF375F` | `FFD30F45` | `FFFF6482` | `FFFF2D55` | `FFFF375F` | `FFD30F45` | `FFFF6482` |
| [`systemBrown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L218) | `BC` | `FFA2845E` | `FFAC8E68` | `FF7F6545` | `FFB59469` | `FFA2845E` | `FFAC8E68` | `FF7F6545` | `FFB59469` |
| [`systemPurple`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L232) | `BC` | `FFAF52DE` | `FFBF5AF2` | `FF8944AB` | `FFDA8FFF` | `FFAF52DE` | `FFBF5AF2` | `FF8944AB` | `FFDA8FFF` |
| [`systemRed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L246) | `BC` | `FFFF3B30` | `FFFF453A` | `FFD70015` | `FFFF6961` | `FFFF3B30` | `FFFF453A` | `FFD70015` | `FFFF6961` |
| [`systemTeal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L260) | `BC` | `FF5AC8FA` | `FF64D2FF` | `FF0071A4` | `FF70D7FF` | `FF5AC8FA` | `FF64D2FF` | `FF0071A4` | `FF70D7FF` |
| [`systemCyan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L274) | `BC` | `FF32ADE6` | `FF64D2FF` | `FF0071A4` | `FF70D7FF` | `FF32ADE6` | `FF64D2FF` | `FF0071A4` | `FF70D7FF` |
| [`systemYellow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L288) | `BC` | `FFFFCC00` | `FFFFD60A` | `FFA05A00` | `FFFFD426` | `FFFFCC00` | `FFFFD60A` | `FFA05A00` | `FFFFD426` |
| [`systemGrey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L302) | `BC` | `FF8E8E93` | `FF8E8E93` | `FF6C6C70` | `FFAEAEB2` | `FF8E8E93` | `FF8E8E93` | `FF6C6C70` | `FFAEAEB2` |
| [`systemGrey2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L316) | `BC` | `FFAEAEB2` | `FF636366` | `FF8E8E93` | `FF7C7C80` | `FFAEAEB2` | `FF636366` | `FF8E8E93` | `FF7C7C80` |
| [`systemGrey3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L330) | `BC` | `FFC7C7CC` | `FF48484A` | `FFAEAEB2` | `FF545456` | `FFC7C7CC` | `FF48484A` | `FFAEAEB2` | `FF545456` |
| [`systemGrey4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L344) | `BC` | `FFD1D1D6` | `FF3A3A3C` | `FFBCBCC0` | `FF444446` | `FFD1D1D6` | `FF3A3A3C` | `FFBCBCC0` | `FF444446` |
| [`systemGrey5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L358) | `BC` | `FFE5E5EA` | `FF2C2C2E` | `FFD8D8DC` | `FF363638` | `FFE5E5EA` | `FF2C2C2E` | `FFD8D8DC` | `FF363638` |
| [`systemGrey6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L372) | `BC` | `FFF2F2F7` | `FF1C1C1E` | `FFEBEBF0` | `FF242426` | `FFF2F2F7` | `FF1C1C1E` | `FFEBEBF0` | `FF242426` |
| [`label`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L382) | `B` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` |
| [`secondaryLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L396) | `BC` | `993C3C43` | `99EBEBF5` | `AD3C3C43` | `ADEBEBF5` | `993C3C43` | `99EBEBF5` | `AD3C3C43` | `ADEBEBF5` |
| [`tertiaryLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L410) | `BC` | `4C3C3C43` | `4CEBEBF5` | `603C3C43` | `60EBEBF5` | `4C3C3C43` | `4CEBEBF5` | `603C3C43` | `60EBEBF5` |
| [`quaternaryLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L424) | `BC` | `2D3C3C43` | `28EBEBF5` | `423C3C43` | `3DEBEBF5` | `2D3C3C43` | `28EBEBF5` | `423C3C43` | `3DEBEBF5` |
| [`systemFill`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L438) | `BC` | `33787880` | `5B787880` | `47787880` | `70787880` | `33787880` | `5B787880` | `47787880` | `70787880` |
| [`secondarySystemFill`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L452) | `BC` | `28787880` | `51787880` | `3D787880` | `66787880` | `28787880` | `51787880` | `3D787880` | `66787880` |
| [`tertiarySystemFill`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L466) | `BC` | `1E767680` | `3D767680` | `33767680` | `51767680` | `1E767680` | `3D767680` | `33767680` | `51767680` |
| [`quaternarySystemFill`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L480) | `BC` | `14747480` | `2D767680` | `28747480` | `42767680` | `14747480` | `2D767680` | `28747480` | `42767680` |
| [`placeholderText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L494) | `BC` | `4C3C3C43` | `4CEBEBF5` | `603C3C43` | `60EBEBF5` | `4C3C3C43` | `4CEBEBF5` | `603C3C43` | `60EBEBF5` |
| [`systemBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L510) | `BCE` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF000000` | `FFFFFFFF` | `FF1C1C1E` | `FFFFFFFF` | `FF242426` |
| [`secondarySystemBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L526) | `BCE` | `FFF2F2F7` | `FF1C1C1E` | `FFEBEBF0` | `FF242426` | `FFF2F2F7` | `FF2C2C2E` | `FFEBEBF0` | `FF363638` |
| [`tertiarySystemBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L542) | `BCE` | `FFFFFFFF` | `FF2C2C2E` | `FFFFFFFF` | `FF363638` | `FFFFFFFF` | `FF3A3A3C` | `FFFFFFFF` | `FF444446` |
| [`systemGroupedBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L558) | `BCE` | `FFF2F2F7` | `FF000000` | `FFEBEBF0` | `FF000000` | `FFF2F2F7` | `FF1C1C1E` | `FFEBEBF0` | `FF242426` |
| [`secondarySystemGroupedBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L574) | `BCE` | `FFFFFFFF` | `FF1C1C1E` | `FFFFFFFF` | `FF242426` | `FFFFFFFF` | `FF2C2C2E` | `FFFFFFFF` | `FF363638` |
| [`tertiarySystemGroupedBackground`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L590) | `BCE` | `FFF2F2F7` | `FF2C2C2E` | `FFEBEBF0` | `FF363638` | `FFF2F2F7` | `FF3A3A3C` | `FFEBEBF0` | `FF444446` |
| [`separator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L604) | `BCE` | `493C3C43` | `99545458` | `5E3C3C43` | `AD545458` | `493C3C43` | `99D2D2D2` | `5E3C3C43` | `AD545458` |
| [`opaqueSeparator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L618) | `B` | `FFC6C6C8` | `FF38383A` | `FFC6C6C8` | `FF38383A` | `FFC6C6C8` | `FF38383A` | `FFC6C6C8` | `FF38383A` |
| [`link`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L632) | `B` | `FF007AFF` | `FF0984FF` | `FF007AFF` | `FF0984FF` | `FF007AFF` | `FF0984FF` | `FF007AFF` | `FF0984FF` |
