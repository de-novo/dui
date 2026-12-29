English | [简体中文](../zh-CN/flutter-logical-keys.md) | [한국어](../ko/flutter-logical-keys.md)

# Flutter logical key identities

[Key events](flutter-key-events.md) · [Logical keys](flutter-logical-keys.md) · [Physical keys](flutter-physical-keys.md) · [Shortcuts](flutter-shortcuts.md)

Inverse index for Flutter 3.50.4. All 444 [known logical keys](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2581) by hexadecimal ID, with decimal [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L17) and [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1531) key codes. A dash means no such entry. Also show [Android keypad](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L519) (`A`), [iOS keypad](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1503) (`I`) and [iOS strings](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_maps.g.dart#L1476) (`S`). A derived character can still yield a logical key.


## Both numeric maps (60)

| `LogicalKeyboardKey` | ID | Android | iOS | A / I / S |
| --- | --- | --- | --- | --- |
| [`backspace`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L700) | `0x100000008` | 67 | 42 | — |
| [`tab`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L705) | `0x100000009` | 61 | 43 | — |
| [`enter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L710) | `0x10000000d` | 66 | 40 | `S UIKeyInputEnd` |
| [`escape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L715) | `0x10000001b` | 111 | 41 | `S UIKeyInputEscape` |
| [`delete`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L720) | `0x10000007f` | 112 | 76 | — |
| [`capsLock`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L735) | `0x100000104` | 115 | 57 | — |
| [`numLock`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L755) | `0x10000010a` | 143 | 83 | — |
| [`arrowDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L785) | `0x100000301` | 20 | 81 | `S UIKeyInputDownArrow` |
| [`arrowLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L790) | `0x100000302` | 21 | 80 | `S UIKeyInputLeftArrow` |
| [`arrowRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L795) | `0x100000303` | 22 | 79 | `S UIKeyInputRightArrow` |
| [`arrowUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L800) | `0x100000304` | 19 | 82 | `S UIKeyInputUpArrow` |
| [`end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L805) | `0x100000305` | 123 | 77 | — |
| [`home`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L810) | `0x100000306` | 122 | 74 | `S UIKeyInputHome` |
| [`pageDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L815) | `0x100000307` | 93 | 78 | `S UIKeyInputPageDown` |
| [`pageUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L820) | `0x100000308` | 92 | 75 | `S UIKeyInputPageUp` |
| [`insert`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L855) | `0x100000407` | 124 | 73 | — |
| [`contextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L895) | `0x100000505` | 82 | 101 | — |
| [`f1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1145) | `0x100000801` | 131 | 58 | `S UIKeyInputF1` |
| [`f2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1150) | `0x100000802` | 132 | 59 | `S UIKeyInputF2` |
| [`f3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1155) | `0x100000803` | 133 | 60 | `S UIKeyInputF3` |
| [`f4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1160) | `0x100000804` | 134 | 61 | `S UIKeyInputF4` |
| [`f5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1165) | `0x100000805` | 135 | 62 | `S UIKeyInputF5` |
| [`f6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1170) | `0x100000806` | 136 | 63 | `S UIKeyInputF6` |
| [`f7`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1175) | `0x100000807` | 137 | 64 | `S UIKeyInputF7` |
| [`f8`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1180) | `0x100000808` | 138 | 65 | `S UIKeyInputF8` |
| [`f9`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1185) | `0x100000809` | 139 | 66 | `S UIKeyInputF9` |
| [`f10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1190) | `0x10000080a` | 140 | 67 | `S UIKeyInputF10` |
| [`f11`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1195) | `0x10000080b` | 141 | 68 | `S UIKeyInputF11` |
| [`f12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1200) | `0x10000080c` | 142 | 69 | `S UIKeyInputF12` |
| [`audioVolumeDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1370) | `0x100000a0f` | 25 | 129 | — |
| [`audioVolumeUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1375) | `0x100000a10` | 24 | 128 | — |
| [`audioVolumeMute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1380) | `0x100000a11` | 164 | 127 | — |
| [`intlRo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2246) | `0x200000021` | 217 | 135 | — |
| [`intlYen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2251) | `0x200000022` | 216 | 137 | — |
| [`controlLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2256) | `0x200000100` | 113 | 224 | — |
| [`controlRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2261) | `0x200000101` | 114 | 228 | — |
| [`shiftLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2266) | `0x200000102` | 59 | 225 | — |
| [`shiftRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2271) | `0x200000103` | 60 | 229 | — |
| [`altLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2276) | `0x200000104` | 57 | 226 | — |
| [`altRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2281) | `0x200000105` | 58 | 230 | — |
| [`metaLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2286) | `0x200000106` | 117 | 227 | — |
| [`metaRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2291) | `0x200000107` | 118 | 231 | — |
| [`numpadEnter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2324) | `0x20000020d` | 160 | 88 | — |
| [`numpadMultiply`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2339) | `0x20000022a` | 155 | 85 | `A 155`, `I 85` |
| [`numpadAdd`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2344) | `0x20000022b` | 157 | 87 | `A 157`, `I 87` |
| [`numpadComma`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2349) | `0x20000022c` | 159 | 133 | `A 159`, `I 133` |
| [`numpadSubtract`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2354) | `0x20000022d` | 156 | 86 | `A 156`, `I 86` |
| [`numpadDecimal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2359) | `0x20000022e` | 158 | 99 | `A 158`, `I 99` |
| [`numpadDivide`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2364) | `0x20000022f` | 154 | 84 | `A 154`, `I 84` |
| [`numpad0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2369) | `0x200000230` | 144 | 98 | `A 144`, `I 98` |
| [`numpad1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2374) | `0x200000231` | 145 | 89 | `A 145`, `I 89` |
| [`numpad2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2379) | `0x200000232` | 146 | 90 | `A 146`, `I 90` |
| [`numpad3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2384) | `0x200000233` | 147 | 91 | `A 147`, `I 91` |
| [`numpad4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2389) | `0x200000234` | 148 | 92 | `A 148`, `I 92` |
| [`numpad5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2394) | `0x200000235` | 149 | 93 | `A 149`, `I 93` |
| [`numpad6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2399) | `0x200000236` | 150 | 94 | `A 150`, `I 94` |
| [`numpad7`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2404) | `0x200000237` | 151 | 95 | `A 151`, `I 95` |
| [`numpad8`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2409) | `0x200000238` | 152 | 96 | `A 152`, `I 96` |
| [`numpad9`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2414) | `0x200000239` | 153 | 97 | `A 153`, `I 97` |
| [`numpadEqual`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2419) | `0x20000023d` | 161 | 103 | `A 161`, `I 103` |

## Android (200)

| `LogicalKeyboardKey` | ID | Android | iOS | A / I / S |
| --- | --- | --- | --- | --- |
| [`space`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L350) | `0x20` | 62 | — | — |
| [`quote`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L360) | `0x22` | 75 | — | — |
| [`numberSign`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L365) | `0x23` | 18 | — | — |
| [`asterisk`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L400) | `0x2a` | 17 | — | — |
| [`add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L405) | `0x2b` | 81 | — | — |
| [`comma`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L410) | `0x2c` | 55 | — | — |
| [`minus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L415) | `0x2d` | 69 | — | — |
| [`period`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L420) | `0x2e` | 56 | — | — |
| [`slash`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L425) | `0x2f` | 76 | — | — |
| [`digit0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L430) | `0x30` | 7 | — | — |
| [`digit1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L435) | `0x31` | 8 | — | — |
| [`digit2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L440) | `0x32` | 9 | — | — |
| [`digit3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L445) | `0x33` | 10 | — | — |
| [`digit4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L450) | `0x34` | 11 | — | — |
| [`digit5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L455) | `0x35` | 12 | — | — |
| [`digit6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L460) | `0x36` | 13 | — | — |
| [`digit7`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L465) | `0x37` | 14 | — | — |
| [`digit8`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L470) | `0x38` | 15 | — | — |
| [`digit9`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L475) | `0x39` | 16 | — | — |
| [`semicolon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L485) | `0x3b` | 74 | — | — |
| [`equal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L495) | `0x3d` | 70 | — | — |
| [`at`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L510) | `0x40` | 77 | — | — |
| [`bracketLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L515) | `0x5b` | 71 | — | — |
| [`backslash`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L520) | `0x5c` | 73 | — | — |
| [`bracketRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L525) | `0x5d` | 72 | — | — |
| [`backquote`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L540) | `0x60` | 68 | — | — |
| [`keyA`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L545) | `0x61` | 29 | — | — |
| [`keyB`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L550) | `0x62` | 30 | — | — |
| [`keyC`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L555) | `0x63` | 31 | — | — |
| [`keyD`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L560) | `0x64` | 32 | — | — |
| [`keyE`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L565) | `0x65` | 33 | — | — |
| [`keyF`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L570) | `0x66` | 34 | — | — |
| [`keyG`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L575) | `0x67` | 35 | — | — |
| [`keyH`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L580) | `0x68` | 36 | — | — |
| [`keyI`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L585) | `0x69` | 37 | — | — |
| [`keyJ`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L590) | `0x6a` | 38 | — | — |
| [`keyK`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L595) | `0x6b` | 39 | — | — |
| [`keyL`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L600) | `0x6c` | 40 | — | — |
| [`keyM`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L605) | `0x6d` | 41 | — | — |
| [`keyN`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L610) | `0x6e` | 42 | — | — |
| [`keyO`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L615) | `0x6f` | 43 | — | — |
| [`keyP`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L620) | `0x70` | 44 | — | — |
| [`keyQ`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L625) | `0x71` | 45 | — | — |
| [`keyR`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L630) | `0x72` | 46 | — | — |
| [`keyS`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L635) | `0x73` | 47 | — | — |
| [`keyT`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L640) | `0x74` | 48 | — | — |
| [`keyU`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L645) | `0x75` | 49 | — | — |
| [`keyV`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L650) | `0x76` | 50 | — | — |
| [`keyW`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L655) | `0x77` | 51 | — | — |
| [`keyX`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L660) | `0x78` | 52 | — | — |
| [`keyY`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L665) | `0x79` | 53 | — | — |
| [`keyZ`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L670) | `0x7a` | 54 | — | — |
| [`fn`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L740) | `0x100000106` | 119 | — | — |
| [`scrollLock`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L760) | `0x10000010c` | 116 | — | — |
| [`symbol`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L770) | `0x10000010f` | 63 | — | — |
| [`clear`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L825) | `0x100000401` | 28 | — | — |
| [`copy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L830) | `0x100000402` | 278 | — | — |
| [`cut`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L840) | `0x100000404` | 277 | — | — |
| [`paste`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L860) | `0x100000408` | 279 | — | — |
| [`help`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L910) | `0x100000508` | 259 | — | — |
| [`pause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L915) | `0x100000509` | 121 | — | — |
| [`select`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L930) | `0x10000050c` | 23 | — | — |
| [`zoomIn`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L935) | `0x10000050d` | 168 | — | — |
| [`zoomOut`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L940) | `0x10000050e` | 169 | — | — |
| [`brightnessDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L945) | `0x100000601` | 220 | — | — |
| [`brightnessUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L950) | `0x100000602` | 221 | — | — |
| [`camera`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L955) | `0x100000603` | 27 | — | — |
| [`eject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L960) | `0x100000604` | 129 | — | — |
| [`power`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L970) | `0x100000606` | 26 | — | — |
| [`printScreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L980) | `0x100000608` | 120 | — | — |
| [`wakeUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L995) | `0x10000060b` | 224 | — | — |
| [`convert`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1020) | `0x100000705` | 214 | — | — |
| [`groupNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1040) | `0x100000709` | 204 | — | — |
| [`modeChange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1050) | `0x10000070b` | 95 | — | — |
| [`nonConvert`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1060) | `0x10000070d` | 213 | — | — |
| [`eisu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1095) | `0x100000714` | 212 | — | — |
| [`hiraganaKatakana`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1110) | `0x100000717` | 215 | — | — |
| [`kanjiMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1120) | `0x100000719` | 218 | — | — |
| [`zenkakuHankaku`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1140) | `0x10000071d` | 211 | — | — |
| [`close`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1305) | `0x100000a01` | 128 | — | — |
| [`mediaPlayPause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1325) | `0x100000a05` | 85 | — | — |
| [`mediaStop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1330) | `0x100000a07` | 86 | — | — |
| [`mediaTrackNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1335) | `0x100000a08` | 87 | — | — |
| [`mediaTrackPrevious`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1340) | `0x100000a09` | 88 | — | — |
| [`launchCalendar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1390) | `0x100000b02` | 208 | — | — |
| [`launchMail`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1395) | `0x100000b03` | 65 | — | — |
| [`launchMusicPlayer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1405) | `0x100000b05` | 209 | — | — |
| [`launchWebBrowser`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1425) | `0x100000b09` | 64 | — | — |
| [`launchContacts`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1440) | `0x100000b0c` | 207 | — | — |
| [`launchAssistant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1450) | `0x100000b0e` | 219 | — | — |
| [`browserFavorites`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1465) | `0x100000c02` | 174 | — | — |
| [`browserForward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1470) | `0x100000c03` | 125 | — | — |
| [`browserSearch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1485) | `0x100000c06` | 84 | — | — |
| [`avrInput`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1530) | `0x100000d08` | 182 | — | — |
| [`avrPower`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1535) | `0x100000d09` | 181 | — | — |
| [`channelDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1540) | `0x100000d0a` | 167 | — | — |
| [`channelUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1545) | `0x100000d0b` | 166 | — | — |
| [`colorF0Red`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1550) | `0x100000d0c` | 183 | — | — |
| [`colorF1Green`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1555) | `0x100000d0d` | 184 | — | — |
| [`colorF2Yellow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1560) | `0x100000d0e` | 185 | — | — |
| [`colorF3Blue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1565) | `0x100000d0f` | 186 | — | — |
| [`closedCaptionToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1580) | `0x100000d12` | 175 | — | — |
| [`guide`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1660) | `0x100000d22` | 172 | — | — |
| [`info`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1675) | `0x100000d25` | 165 | — | — |
| [`mediaFastForward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1710) | `0x100000d2c` | 90 | — | — |
| [`mediaLast`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1715) | `0x100000d2d` | 229 | — | — |
| [`mediaPause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1720) | `0x100000d2e` | 127 | — | — |
| [`mediaPlay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1725) | `0x100000d2f` | 126 | — | — |
| [`mediaRecord`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1730) | `0x100000d30` | 130 | — | — |
| [`mediaRewind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1735) | `0x100000d31` | 89 | — | — |
| [`settings`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1825) | `0x100000d43` | 176 | — | — |
| [`stbInput`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1835) | `0x100000d45` | 180 | — | — |
| [`stbPower`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1840) | `0x100000d46` | 179 | — | — |
| [`teletext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1850) | `0x100000d48` | 233 | — | — |
| [`tv`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1855) | `0x100000d49` | 170 | — | — |
| [`tvInput`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1860) | `0x100000d4a` | 178 | — | — |
| [`tvPower`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1865) | `0x100000d4b` | 177 | — | — |
| [`zoomToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1880) | `0x100000d4e` | 255 | — | — |
| [`dvr`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1885) | `0x100000d4f` | 173 | — | — |
| [`mediaAudioTrack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1890) | `0x100000d50` | 222 | — | — |
| [`mediaSkipBackward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1895) | `0x100000d51` | 273 | — | — |
| [`mediaSkipForward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1900) | `0x100000d52` | 272 | — | — |
| [`mediaStepBackward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1905) | `0x100000d53` | 275 | — | — |
| [`mediaStepForward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1910) | `0x100000d54` | 274 | — | — |
| [`mediaTopMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1915) | `0x100000d55` | 226 | — | — |
| [`navigateIn`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1920) | `0x100000d56` | 262 | — | — |
| [`navigateNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1925) | `0x100000d57` | 261 | — | — |
| [`navigateOut`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1930) | `0x100000d58` | 263 | — | — |
| [`navigatePrevious`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1935) | `0x100000d59` | 260 | — | — |
| [`pairing`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1940) | `0x100000d5a` | 225 | — | — |
| [`microphoneVolumeMute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1980) | `0x100000e09` | 91 | — | — |
| [`appSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1995) | `0x100001001` | 187 | — | — |
| [`call`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2000) | `0x100001002` | 5 | — | — |
| [`cameraFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2005) | `0x100001003` | 80 | — | — |
| [`endCall`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2010) | `0x100001004` | 6 | — | — |
| [`goBack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2015) | `0x100001005` | 4 | — | — |
| [`goHome`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2020) | `0x100001006` | 3 | — | — |
| [`headsetHook`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2025) | `0x100001007` | 79 | — | — |
| [`notification`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2035) | `0x100001009` | 83 | — | — |
| [`mannerMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2040) | `0x10000100a` | 205 | — | — |
| [`tv3DMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2050) | `0x100001101` | 206 | — | — |
| [`tvAntennaCable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2055) | `0x100001102` | 242 | — | — |
| [`tvAudioDescription`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2060) | `0x100001103` | 252 | — | — |
| [`tvAudioDescriptionMixDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2066) | `0x100001104` | 254 | — | — |
| [`tvAudioDescriptionMixUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2071) | `0x100001105` | 253 | — | — |
| [`tvContentsMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2076) | `0x100001106` | 256 | — | — |
| [`tvDataService`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2081) | `0x100001107` | 230 | — | — |
| [`tvInputComponent1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2086) | `0x100001108` | 249 | — | — |
| [`tvInputComponent2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2091) | `0x100001109` | 250 | — | — |
| [`tvInputComposite1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2096) | `0x10000110a` | 247 | — | — |
| [`tvInputComposite2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2101) | `0x10000110b` | 248 | — | — |
| [`tvInputHDMI1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2106) | `0x10000110c` | 243 | — | — |
| [`tvInputHDMI2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2111) | `0x10000110d` | 244 | — | — |
| [`tvInputHDMI3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2116) | `0x10000110e` | 245 | — | — |
| [`tvInputHDMI4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2121) | `0x10000110f` | 246 | — | — |
| [`tvInputVGA1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2126) | `0x100001110` | 251 | — | — |
| [`tvNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2136) | `0x100001112` | 241 | — | — |
| [`tvNumberEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2141) | `0x100001113` | 234 | — | — |
| [`tvRadioService`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2146) | `0x100001114` | 232 | — | — |
| [`tvSatellite`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2151) | `0x100001115` | 237 | — | — |
| [`tvSatelliteBS`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2156) | `0x100001116` | 238 | — | — |
| [`tvSatelliteCS`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2161) | `0x100001117` | 239 | — | — |
| [`tvSatelliteToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2166) | `0x100001118` | 240 | — | — |
| [`tvTerrestrialAnalog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2171) | `0x100001119` | 235 | — | — |
| [`tvTerrestrialDigital`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2176) | `0x10000111a` | 236 | — | — |
| [`tvTimer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2181) | `0x10000111b` | 258 | — | — |
| [`sleep`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2206) | `0x200000002` | 223 | — | — |
| [`numpadParenLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2329) | `0x200000228` | 162 | — | `A 162`, `I 182` |
| [`numpadParenRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2334) | `0x200000229` | 163 | — | `A 163`, `I 183` |
| [`gameButton1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2424) | `0x200000301` | 188 | — | — |
| [`gameButton2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2429) | `0x200000302` | 189 | — | — |
| [`gameButton3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2434) | `0x200000303` | 190 | — | — |
| [`gameButton4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2439) | `0x200000304` | 191 | — | — |
| [`gameButton5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2444) | `0x200000305` | 192 | — | — |
| [`gameButton6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2449) | `0x200000306` | 193 | — | — |
| [`gameButton7`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2454) | `0x200000307` | 194 | — | — |
| [`gameButton8`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2459) | `0x200000308` | 195 | — | — |
| [`gameButton9`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2464) | `0x200000309` | 196 | — | — |
| [`gameButton10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2469) | `0x20000030a` | 197 | — | — |
| [`gameButton11`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2474) | `0x20000030b` | 198 | — | — |
| [`gameButton12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2479) | `0x20000030c` | 199 | — | — |
| [`gameButton13`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2484) | `0x20000030d` | 200 | — | — |
| [`gameButton14`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2489) | `0x20000030e` | 201 | — | — |
| [`gameButton15`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2494) | `0x20000030f` | 202 | — | — |
| [`gameButton16`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2499) | `0x200000310` | 203 | — | — |
| [`gameButtonA`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2504) | `0x200000311` | 96 | — | — |
| [`gameButtonB`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2509) | `0x200000312` | 97 | — | — |
| [`gameButtonC`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2514) | `0x200000313` | 98 | — | — |
| [`gameButtonLeft1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2519) | `0x200000314` | 102 | — | — |
| [`gameButtonLeft2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2524) | `0x200000315` | 104 | — | — |
| [`gameButtonMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2529) | `0x200000316` | 110 | — | — |
| [`gameButtonRight1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2534) | `0x200000317` | 103 | — | — |
| [`gameButtonRight2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2539) | `0x200000318` | 105 | — | — |
| [`gameButtonSelect`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2544) | `0x200000319` | 109 | — | — |
| [`gameButtonStart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2549) | `0x20000031a` | 108 | — | — |
| [`gameButtonThumbLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2554) | `0x20000031b` | 106 | — | — |
| [`gameButtonThumbRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2559) | `0x20000031c` | 107 | — | — |
| [`gameButtonX`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2564) | `0x20000031d` | 99 | — | — |
| [`gameButtonY`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2569) | `0x20000031e` | 100 | — | — |
| [`gameButtonZ`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2574) | `0x20000031f` | 101 | — | — |

## iOS (13)

| `LogicalKeyboardKey` | ID | Android | iOS | A / I / S |
| --- | --- | --- | --- | --- |
| [`f13`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1205) | `0x10000080d` | — | 104 | — |
| [`f14`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1210) | `0x10000080e` | — | 105 | — |
| [`f15`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1215) | `0x10000080f` | — | 106 | — |
| [`f16`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1220) | `0x100000810` | — | 107 | — |
| [`f17`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1225) | `0x100000811` | — | 108 | — |
| [`f18`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1230) | `0x100000812` | — | 109 | — |
| [`f19`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1235) | `0x100000813` | — | 110 | — |
| [`f20`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1240) | `0x100000814` | — | 111 | — |
| [`lang1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2216) | `0x200000010` | — | 144 | — |
| [`lang2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2221) | `0x200000011` | — | 145 | — |
| [`lang3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2226) | `0x200000012` | — | 146 | — |
| [`lang4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2231) | `0x200000013` | — | 147 | — |
| [`lang5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2236) | `0x200000014` | — | 148 | — |

## Neither main numeric map (171)

| `LogicalKeyboardKey` | ID | Android | iOS | A / I / S |
| --- | --- | --- | --- | --- |
| [`exclamation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L355) | `0x21` | — | — | — |
| [`dollar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L370) | `0x24` | — | — | — |
| [`percent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L375) | `0x25` | — | — | — |
| [`ampersand`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L380) | `0x26` | — | — | — |
| [`quoteSingle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L385) | `0x27` | — | — | — |
| [`parenthesisLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L390) | `0x28` | — | — | — |
| [`parenthesisRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L395) | `0x29` | — | — | — |
| [`colon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L480) | `0x3a` | — | — | — |
| [`less`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L490) | `0x3c` | — | — | — |
| [`greater`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L500) | `0x3e` | — | — | — |
| [`question`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L505) | `0x3f` | — | — | — |
| [`caret`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L530) | `0x5e` | — | — | — |
| [`underscore`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L535) | `0x5f` | — | — | — |
| [`braceLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L675) | `0x7b` | — | — | — |
| [`bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L680) | `0x7c` | — | — | — |
| [`braceRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L685) | `0x7d` | — | — | — |
| [`tilde`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L690) | `0x7e` | — | — | — |
| [`unidentified`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L695) | `0x100000001` | — | — | — |
| [`accel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L725) | `0x100000101` | — | — | — |
| [`altGraph`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L730) | `0x100000103` | — | — | — |
| [`fnLock`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L745) | `0x100000107` | — | — | — |
| [`hyper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L750) | `0x100000108` | — | — | — |
| [`superKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L765) | `0x10000010e` | — | — | — |
| [`symbolLock`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L775) | `0x100000110` | — | — | — |
| [`shiftLevel5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L780) | `0x100000111` | — | — | — |
| [`crSel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L835) | `0x100000403` | — | — | — |
| [`eraseEof`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L845) | `0x100000405` | — | — | — |
| [`exSel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L850) | `0x100000406` | — | — | — |
| [`redo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L865) | `0x100000409` | — | — | — |
| [`undo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L870) | `0x10000040a` | — | — | — |
| [`accept`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L875) | `0x100000501` | — | — | — |
| [`again`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L880) | `0x100000502` | — | — | — |
| [`attn`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L885) | `0x100000503` | — | — | — |
| [`cancel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L890) | `0x100000504` | — | — | — |
| [`execute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L900) | `0x100000506` | — | — | — |
| [`find`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L905) | `0x100000507` | — | — | — |
| [`play`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L920) | `0x10000050a` | — | — | — |
| [`props`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L925) | `0x10000050b` | — | — | — |
| [`logOff`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L965) | `0x100000605` | — | — | — |
| [`powerOff`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L975) | `0x100000607` | — | — | — |
| [`hibernate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L985) | `0x100000609` | — | — | — |
| [`standby`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L990) | `0x10000060a` | — | — | — |
| [`allCandidates`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1000) | `0x100000701` | — | — | — |
| [`alphanumeric`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1005) | `0x100000702` | — | — | — |
| [`codeInput`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1010) | `0x100000703` | — | — | — |
| [`compose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1015) | `0x100000704` | — | — | — |
| [`finalMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1025) | `0x100000706` | — | — | — |
| [`groupFirst`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1030) | `0x100000707` | — | — | — |
| [`groupLast`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1035) | `0x100000708` | — | — | — |
| [`groupPrevious`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1045) | `0x10000070a` | — | — | — |
| [`nextCandidate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1055) | `0x10000070c` | — | — | — |
| [`previousCandidate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1065) | `0x10000070e` | — | — | — |
| [`process`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1070) | `0x10000070f` | — | — | — |
| [`singleCandidate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1075) | `0x100000710` | — | — | — |
| [`hangulMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1080) | `0x100000711` | — | — | — |
| [`hanjaMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1085) | `0x100000712` | — | — | — |
| [`junjaMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1090) | `0x100000713` | — | — | — |
| [`hankaku`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1100) | `0x100000715` | — | — | — |
| [`hiragana`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1105) | `0x100000716` | — | — | — |
| [`kanaMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1115) | `0x100000718` | — | — | — |
| [`katakana`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1125) | `0x10000071a` | — | — | — |
| [`romaji`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1130) | `0x10000071b` | — | — | — |
| [`zenkaku`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1135) | `0x10000071c` | — | — | — |
| [`f21`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1245) | `0x100000815` | — | — | — |
| [`f22`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1250) | `0x100000816` | — | — | — |
| [`f23`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1255) | `0x100000817` | — | — | — |
| [`f24`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1260) | `0x100000818` | — | — | — |
| [`soft1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1265) | `0x100000901` | — | — | — |
| [`soft2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1270) | `0x100000902` | — | — | — |
| [`soft3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1275) | `0x100000903` | — | — | — |
| [`soft4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1280) | `0x100000904` | — | — | — |
| [`soft5`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1285) | `0x100000905` | — | — | — |
| [`soft6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1290) | `0x100000906` | — | — | — |
| [`soft7`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1295) | `0x100000907` | — | — | — |
| [`soft8`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1300) | `0x100000908` | — | — | — |
| [`mailForward`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1310) | `0x100000a02` | — | — | — |
| [`mailReply`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1315) | `0x100000a03` | — | — | — |
| [`mailSend`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1320) | `0x100000a04` | — | — | — |
| [`newKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1345) | `0x100000a0a` | — | — | — |
| [`open`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1350) | `0x100000a0b` | — | — | — |
| [`print`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1355) | `0x100000a0c` | — | — | — |
| [`save`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1360) | `0x100000a0d` | — | — | — |
| [`spellCheck`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1365) | `0x100000a0e` | — | — | — |
| [`launchApplication2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1385) | `0x100000b01` | — | — | — |
| [`launchMediaPlayer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1400) | `0x100000b04` | — | — | — |
| [`launchApplication1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1410) | `0x100000b06` | — | — | — |
| [`launchScreenSaver`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1415) | `0x100000b07` | — | — | — |
| [`launchSpreadsheet`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1420) | `0x100000b08` | — | — | — |
| [`launchWebCam`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1430) | `0x100000b0a` | — | — | — |
| [`launchWordProcessor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1435) | `0x100000b0b` | — | — | — |
| [`launchPhone`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1445) | `0x100000b0d` | — | — | — |
| [`launchControlPanel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1455) | `0x100000b0f` | — | — | — |
| [`browserBack`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1460) | `0x100000c01` | — | — | — |
| [`browserHome`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1475) | `0x100000c04` | — | — | — |
| [`browserRefresh`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1480) | `0x100000c05` | — | — | — |
| [`browserStop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1490) | `0x100000c07` | — | — | — |
| [`audioBalanceLeft`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1495) | `0x100000d01` | — | — | — |
| [`audioBalanceRight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1500) | `0x100000d02` | — | — | — |
| [`audioBassBoostDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1505) | `0x100000d03` | — | — | — |
| [`audioBassBoostUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1510) | `0x100000d04` | — | — | — |
| [`audioFaderFront`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1515) | `0x100000d05` | — | — | — |
| [`audioFaderRear`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1520) | `0x100000d06` | — | — | — |
| [`audioSurroundModeNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1525) | `0x100000d07` | — | — | — |
| [`colorF4Grey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1570) | `0x100000d10` | — | — | — |
| [`colorF5Brown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1575) | `0x100000d11` | — | — | — |
| [`dimmer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1585) | `0x100000d13` | — | — | — |
| [`displaySwap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1590) | `0x100000d14` | — | — | — |
| [`exit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1595) | `0x100000d15` | — | — | — |
| [`favoriteClear0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1600) | `0x100000d16` | — | — | — |
| [`favoriteClear1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1605) | `0x100000d17` | — | — | — |
| [`favoriteClear2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1610) | `0x100000d18` | — | — | — |
| [`favoriteClear3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1615) | `0x100000d19` | — | — | — |
| [`favoriteRecall0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1620) | `0x100000d1a` | — | — | — |
| [`favoriteRecall1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1625) | `0x100000d1b` | — | — | — |
| [`favoriteRecall2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1630) | `0x100000d1c` | — | — | — |
| [`favoriteRecall3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1635) | `0x100000d1d` | — | — | — |
| [`favoriteStore0`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1640) | `0x100000d1e` | — | — | — |
| [`favoriteStore1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1645) | `0x100000d1f` | — | — | — |
| [`favoriteStore2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1650) | `0x100000d20` | — | — | — |
| [`favoriteStore3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1655) | `0x100000d21` | — | — | — |
| [`guideNextDay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1665) | `0x100000d23` | — | — | — |
| [`guidePreviousDay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1670) | `0x100000d24` | — | — | — |
| [`instantReplay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1680) | `0x100000d26` | — | — | — |
| [`link`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1685) | `0x100000d27` | — | — | — |
| [`listProgram`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1690) | `0x100000d28` | — | — | — |
| [`liveContent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1695) | `0x100000d29` | — | — | — |
| [`lock`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1700) | `0x100000d2a` | — | — | — |
| [`mediaApps`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1705) | `0x100000d2b` | — | — | — |
| [`mediaSkip`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1740) | `0x100000d32` | — | — | — |
| [`nextFavoriteChannel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1745) | `0x100000d33` | — | — | — |
| [`nextUserProfile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1750) | `0x100000d34` | — | — | — |
| [`onDemand`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1755) | `0x100000d35` | — | — | — |
| [`pInPDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1760) | `0x100000d36` | — | — | — |
| [`pInPMove`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1765) | `0x100000d37` | — | — | — |
| [`pInPToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1770) | `0x100000d38` | — | — | — |
| [`pInPUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1775) | `0x100000d39` | — | — | — |
| [`playSpeedDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1780) | `0x100000d3a` | — | — | — |
| [`playSpeedReset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1785) | `0x100000d3b` | — | — | — |
| [`playSpeedUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1790) | `0x100000d3c` | — | — | — |
| [`randomToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1795) | `0x100000d3d` | — | — | — |
| [`rcLowBattery`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1800) | `0x100000d3e` | — | — | — |
| [`recordSpeedNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1805) | `0x100000d3f` | — | — | — |
| [`rfBypass`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1810) | `0x100000d40` | — | — | — |
| [`scanChannelsToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1815) | `0x100000d41` | — | — | — |
| [`screenModeNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1820) | `0x100000d42` | — | — | — |
| [`splitScreenToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1830) | `0x100000d44` | — | — | — |
| [`subtitle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1845) | `0x100000d47` | — | — | — |
| [`videoModeNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1870) | `0x100000d4c` | — | — | — |
| [`wink`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1875) | `0x100000d4d` | — | — | — |
| [`mediaClose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1945) | `0x100000d5b` | — | — | — |
| [`audioBassBoostToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1950) | `0x100000e02` | — | — | — |
| [`audioTrebleDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1955) | `0x100000e04` | — | — | — |
| [`audioTrebleUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1960) | `0x100000e05` | — | — | — |
| [`microphoneToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1965) | `0x100000e06` | — | — | — |
| [`microphoneVolumeDown`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1970) | `0x100000e07` | — | — | — |
| [`microphoneVolumeUp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1975) | `0x100000e08` | — | — | — |
| [`speechCorrectionList`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1985) | `0x100000f01` | — | — | — |
| [`speechInputToggle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L1990) | `0x100000f02` | — | — | — |
| [`lastNumberRedial`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2030) | `0x100001008` | — | — | — |
| [`voiceDial`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2045) | `0x10000100b` | — | — | — |
| [`tvMediaContext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2131) | `0x100001111` | — | — | — |
| [`key11`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2186) | `0x100001201` | — | — | — |
| [`key12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2191) | `0x100001202` | — | — | — |
| [`suspend`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2196) | `0x200000000` | — | — | — |
| [`resume`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2201) | `0x200000001` | — | — | — |
| [`abort`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2211) | `0x200000003` | — | — | — |
| [`intlBackslash`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2241) | `0x200000020` | — | — | — |
| [`control`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2298) | `0x2000001f0` | — | — | — |
| [`shift`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2305) | `0x2000001f2` | — | — | — |
| [`alt`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2312) | `0x2000001f4` | — | — | — |
| [`meta`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L2319) | `0x2000001f6` | — | — | — |
