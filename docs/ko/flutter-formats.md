[English](../en/flutter-formats.md) | [简体中文](../zh-CN/flutter-formats.md) | 한국어

# Flutter 날짜·숫자·복수형 데이터

[결정 경로](flutter-locales.md) · [메시지](flutter-messages.md) · [달력 제약](flutter-calendars.md) · [사례](flutter-locale-scenarios.md)

아래 측정은 순수 Dart 라이브러리 결과다. 위젯 구성, 앱 선택, 글리프, 커서 위치, 음성 안내, 제스처, 픽셀은 `unverified`다. Material과 Cupertino 패턴 두 열은 [생성 클래스](flutter-locale-index.md)에 정적으로 연결했다.

## 재현 범위

기존 Dart `3.14.4` 런타임과 [작업공간 잠금](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L585)의 [intl 0.20.3](https://pub.dev/packages/intl/versions/0.20.3)을 썼다. SHA-256은 `1ca20c894b1717686a2319b8548763d812bc0aabdac580420a44c5178c57a867`이다. 독립 프로세스 두 개에 `TZ=UTC`, `Intl.defaultLocale = en_US`, 시점 `2024-02-29T07:05:09Z`를 고정했다. ARB 접미사와 번역 클래스 로케일을 합쳐 홍콩·대만의 단축 및 문자 포함 태그를 모두 넣었다. `Intl.canonicalizedLocale`에서 입력 122개 모두 표기가 유지됐다.

| 단계 | 비교 |
| --- | --- |
| [SDK](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/utils/date_localizations.dart#L17) | 배포된 [날짜 데이터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_date_localizations.dart#L13)만 초기화한다. 대조군은 다른 프로세스에서 `date_symbol_data_local.initializeDateFormatting`을 쓴다. 기존 표와 등록 순서는 환경에 속한다. |
| [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L751) · [숫자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L779) | 날짜와 숫자 각각 `localeExists`를 전체 태그, 언어 순으로 검사하고 그다음 기본값을 쓴다. 날짜는 97 / 23 / 2, 숫자는 98 / 22 / 2다. `bo`와 `ug`는 표본 기본값에 도달한다. 이 둘의 날짜 서식 직접 생성은 여기서 실패했다. |
| [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L533) | 날짜 지원 여부로 날짜와 숫자에 같은 인자를 고른다. `es_ES`의 숫자는 이 경로가 `es`를, Material은 `es_ES`를 골랐다. `zh_Hant_HK`로 `DateFormat.yMd`를 직접 만들면 `zh_HK`가 선택됐고 SDK의 지원 검사 경로는 `zh`였다. |
| [파싱](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L183) | `yMd` 결과를 표본에서는 UTC를 켠 `parseStrict`로 읽었다. 122개 모두 기준 날짜로 돌아왔다. 공백 하나 또는 `!`를 붙인 244개는 모두 실패했다. SDK 간략 날짜 파서는 `FormatException`을 잡으며 기본은 현지 시각이다. 시간대 변경 시 달력 날짜는 따로 검증한다. |
| [요일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L192) | Material 인덱스는 `FIRSTDAYOFWEEK`에 1을 더한 뒤 7로 나눈 나머지다. 일요일 0은 40개, 월요일 1은 79개, 토요일 6은 3개다. 회전 전 요일 약자 배열을 보존하고 소비 경로에서 필요한 만큼만 돌린다. |

## 데이터에 따른 차이

SDK와 전체 날짜 표 사이에서 13개 입력의 측정 필드가 하나 이상 달랐다. 나머지 109개의 표본 필드가 같아도 전체 동등성은 미확인이다. 특히 `ar`의 간략 날짜는 아라비아 인도 숫자와 ASCII 숫자로 갈렸다. 두 `U+200F` 표시는 유지됐다. 코드 포인트와 글꼴, 방향은 별도 보존한다.

| 입력 | 다른 필드 | 첫 필드, SDK | 첫 필드, 전체 |
| --- | --- | --- | --- |
| `ar` | `yMd`, `jm`, `HH`, `m`, `mm`, `s`, `MMMEd`, `yMMMMEEEEd` | `٢٩<RLM>/٢<RLM>/٢٠٢٤` | `29<RLM>/2<RLM>/2024` |
| `as` | `jm` | `am ৭:০৫` | `পূৰ্বাহ্ন ৭:০৫` |
| `bn` | `yMMMMEEEEd` | `বৃহস্পতিবার, ২৯ ফেব্রুয়ারী, ২০২৪` | `বৃহস্পতিবার, ২৯ ফেব্রুয়ারি, ২০২৪` |
| `es_ES` | `Date argument`, `DateFormat.locale`, `Cupertino NumberFormat.locale` | `es` | `es_ES` |
| `hy` | `MMMEd` | `29 փտվ, հնգ` | `փտվ 29, հնգ` |
| `ml` | `yMMMMEEEEd` | `2024, ഫെബ്രുവരി 29, വ്യാഴാഴ്‌ച` | `2024 ഫെബ്രുവരി 29, വ്യാഴാഴ്‌ച` |
| `or` | `jm` | `7:05 ପୂ` | `7:05 AM` |
| `pa` | `jm` | `7:05 ਪੂ.ਦੁ.` | `7:05 AM` |
| `si` | `MMMEd`, `yMMMMEEEEd` | `පෙබ 29 බ්‍රහස්` | `නවම් 29 බ්‍රහස්` |
| `te` | `jm` | `7:05 ఉ` | `7:05 AM` |
| `th` | `E`, `MMMEd` | `พฤ.` | `พฤหัส` |
| `vi` | `E`, `MMMEd` | `Th 5` | `Thứ 5` |
| `zh_TW` | `MMMEd`, `yMMMMEEEEd` | `2月29日 週四` | `2月29日週四` |

## 측정표 읽는 법

`D / N`은 Material 선택 순서의 날짜·숫자 인자이며 `·`는 표본 기본값이다. 날짜와 자릿수 구분을 적용한 `1234567`은 실제 결과다. `W`는 일요일 기준 인덱스다. `<LRM>` = `U+200E`, `<RLM>` = `U+200F`, `<NBSP>` = `U+00A0`, `<NNBSP>` = `U+202F`를 보존한다. 일반 공백은 그대로다.

`M`은 강제 시각 설정 전 [기본 시각 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L442)이다. `C`는 [날짜 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L236)와 [결합 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L269)다. `A`는 `date_dayPeriod_time`, `B`는 `date_time_dayPeriod`, `—`는 Cupertino 로케일 부재다. [Material 시각 문자열](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L205)은 프레임워크가 조립한다. 첫 표의 `jm`은 대조 서식이다.

`P`는 `lib/intl.dart`의 `Intl.pluralLogic`에 모든 분기를 제공하고 명시적 숫자 처리를 끈 결과다. 입력 순서는 `0 1 2 3 4 5 6 10 11 12 20 21 22 25 99 100 101 1.5`다. `0 1 2 F M O`는 `zero one two few many other`다. 명시적 처리를 다시 켜자 122행 전부 첫 세 인자가 `012`가 됐고 120행에서 분기가 하나 이상 바뀌었다. 선택지가 null이면 고정 판본은 `two`에서 `few`, 그다음 `other`로 대체할 수 있다. 실제 키는 가능한 분기, 생성 클래스 로케일명, 서식 적용 후 치환을 다시 확인한다.

| 로케일 | D / N | `yMd` | `1234567` | W | M | C | P |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `af` | `af` / `af` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `am` | `am` / `am` | `29/2/2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `ar` | `ar` / `ar` | `٢٩<RLM>/٢<RLM>/٢٠٢٤` | `1,234,567` | 6 | `h:mm a` | `dmy/B` | `012FFFFFMMMMMMMOOO` |
| `as` | `as` / `as` | `২৯-০২-২০২৪` | `১২,৩৪,৫৬৭` | 0 | `H:mm` | `mdy/B` | `11OOOOOOOOOOOOOOOO` |
| `az` | `az` / `az` | `29.02.2024` | `1.234.567` | 1 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `be` | `be` / `be` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `mdy/B` | `M1FFFMMMMMM1FMMM1O` |
| `bg` | `bg` / `bg` | `29.02.2024<NNBSP>г.` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `bn` | `bn` / `bn` | `২৯/২/২০২৪` | `১২,৩৪,৫৬৭` | 0 | `H:mm` | `mdy/B` | `11OOOOOOOOOOOOOOOO` |
| `bo` | · / · | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `bs` | `bs` / `bs` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `ca` | `ca` / `ca` | `29/2/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `cs` | `cs` / `cs` | `29. 2. 2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `O1FFFOOOOOOOOOOOOM` |
| `cy` | `cy` / `cy` | `29/2/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `012FOOMOOOOOOOOOOO` |
| `da` | `da` / `da` | `29.2.2024` | `1.234.567` | 1 | `HH.mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `de` | `de` / `de` | `29.2.2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `de_CH` | `de_CH` / `de_CH` | `29.2.2024` | `1'234'567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `el` | `el` / `el` | `29/2/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en` | `en` / `en` | `2/29/2024` | `1,234,567` | 0 | `h:mm a` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_AU` | `en_AU` / `en_AU` | `29/02/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_CA` | `en_CA` / `en_CA` | `2024-02-29` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_GB` | `en_GB` / `en_GB` | `29/02/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_IE` | `en_IE` / `en_IE` | `29/2/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_IN` | `en_IN` / `en_IN` | `29/2/2024` | `12,34,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_NZ` | `en_NZ` / `en_NZ` | `29/02/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_SG` | `en_SG` / `en_SG` | `29/02/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_ZA` | `en_ZA` / `en_ZA` | `2024/02/29` | `1<NBSP>234<NBSP>567` | 0 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_419` | `es_419` / `es_419` | `29/2/2024` | `1,234,567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_AR` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_BO` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_CL` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_CO` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_CR` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_DO` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_EC` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_ES` | `es` / `es_ES` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_GT` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_HN` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_MX` | `es_MX` / `es_MX` | `29/2/2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_NI` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PA` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PE` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PR` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PY` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_SV` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_US` | `es_US` / `es_US` | `29/2/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_UY` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_VE` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `et` | `et` / `et` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `eu` | `eu` / `eu` | `2024/2/29` | `1.234.567` | 1 | `HH:mm` | `ymd/B` | `O1OOOOOOOOOOOOOOOO` |
| `fa` | `fa` / `fa` | `۲۰۲۴/۲/۲۹` | `۱٬۲۳۴٬۵۶۷` | 6 | `H:mm` | `ymd/B` | `11OOOOOOOOOOOOOOOO` |
| `fi` | `fi` / `fi` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH.mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `fil` | `fil` / `fil` | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `mdy/B` | `1111O1O1111111O111` |
| `fr` | `fr` / `fr` | `29/02/2024` | `1<NNBSP>234<NNBSP>567` | 1 | `HH:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `fr_CA` | `fr_CA` / `fr_CA` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 0 | `HH h mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `ga` | `ga` / `ga` | `29/02/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `O12FFFFMOOOOOOOOOO` |
| `gl` | `gl` / `gl` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `gsw` | `gsw` / `gsw` | `2024-02-29` | `1'234'567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `gu` | `gu` / `gu` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `he` | `he` / `he` | `29.2.2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `O12OOOOOOOOOOOOOOO` |
| `hi` | `hi` / `hi` | `29/2/2024` | `12,34,567` | 0 | `h:mm a` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `hr` | `hr` / `hr` | `29. 02. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `hu` | `hu` / `hu` | `2024. 02. 29.` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `ymd/A` | `O1OOOOOOOOOOOOOOOO` |
| `hy` | `hy` / `hy` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `id` | `id` / `id` | `29/2/2024` | `1.234.567` | 0 | `HH.mm` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `is` | `is` / `is` | `29.2.2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOO1OOOO1O` |
| `it` | `it` / `it` | `29/02/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ja` | `ja` / `ja` | `2024/2/29` | `1,234,567` | 0 | `H:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `ka` | `ka` / `ka` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/A` | `O1OOOOOOOOOOOOOOOO` |
| `kk` | `kk` / `kk` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `km` | `km` / `km` | `29/2/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `kn` | `kn` / `kn` | `29/2/2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `ko` | `ko` / `ko` | `2024. 2. 29.` | `1,234,567` | 0 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `ky` | `ky` / `ky` | `2024-29-02` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `lo` | `lo` / `lo` | `29/2/2024` | `1.234.567` | 0 | `H:mm` | `mdy/B` | `OOOOOOOOOOOOOOOOOO` |
| `lt` | `lt` / `lt` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `ymd/B` | `O1FFFFFOOOO1FFFO1M` |
| `lv` | `lv` / `lv` | `29.02.2024.` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `01OOOOO00001OOO01O` |
| `mk` | `mk` / `mk` | `29.2.2024<NNBSP>г.` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOO1OOOO1O` |
| `ml` | `ml` / `ml` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `mn` | `mn` / `mn` | `2024.02.29` | `1,234,567` | 1 | `HH:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `mr` | `mr` / `mr` | `२९/२/२०२४` | `१२,३४,५६७` | 0 | `h:mm a` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ms` | `ms` / `ms` | `29/2/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `my` | `my` / `my` | `၂၉/၂/၂၀၂၄` | `၁,၂၃၄,၅၆၇` | 0 | `H:mm` | `mdy/B` | `OOOOOOOOOOOOOOOOOO` |
| `nb` | `nb` / `nb` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ne` | `ne` / `ne` | `२०२४-०२-२९` | `१२,३४,५६७` | 0 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `nl` | `nl` / `nl` | `29-2-2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `no` | `no` / `no` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `or` | `or` / `or` | `2/29/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `pa` | `pa` / `pa` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `pl` | `pl` / `pl` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `M1FFFMMMMMMMFMMMMO` |
| `ps` | `ps` / `ps` | `۲۰۲۴-۰۲-۲۹` | `۱٬۲۳۴٬۵۶۷` | 6 | `HH:mm` | — | `O1OOOOOOOOOOOOOOOO` |
| `pt` | `pt` / `pt` | `29/02/2024` | `1.234.567` | 0 | `HH:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `pt_PT` | `pt_PT` / `pt_PT` | `29/02/2024` | `1<NBSP>234<NBSP>567` | 0 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ro` | `ro` / `ro` | `29.02.2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `F1FFFFFFFFOOOOOOFF` |
| `ru` | `ru` / `ru` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `M1FFFMMMMMM1FMMM1O` |
| `si` | `si` / `si` | `2024-2-29` | `1,234,567` | 1 | `H:mm` | `ymd/A` | `11OOOOOOOOOOOOOOOO` |
| `sk` | `sk` / `sk` | `29. 2. 2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `O1FFFOOOOOOOOOOOOM` |
| `sl` | `sl` / `sl` | `29. 2. 2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O12FFOOOOOOOOOOO1F` |
| `sq` | `sq` / `sq` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `sr` | `sr` / `sr` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `sr_Cyrl` | `sr` / `sr` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `sr_Latn` | `sr_Latn` / `sr_Latn` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `sv` | `sv` / `sv` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `sw` | `sw` / `sw` | `29/2/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ta` | `ta` / `ta` | `29/2/2024` | `12,34,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `te` | `te` / `te` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `th` | `th` / `th` | `29/2/2024` | `1,234,567` | 0 | `a h:mm` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `tl` | `tl` / `tl` | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `mdy/B` | `1111O1O1111111O111` |
| `tr` | `tr` / `tr` | `29.02.2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ug` | · / · | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `uk` | `uk` / `uk` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `M1FFFMMMMMM1FMMM1O` |
| `ur` | `ur` / `ur` | `29/2/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `uz` | `uz` / `uz` | `29/02/2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `vi` | `vi` / `vi` | `29/2/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh_HK` | `zh_HK` / `zh_HK` | `29/2/2024` | `1,234,567` | 0 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hans` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hant` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hant_HK` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hant_TW` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh_TW` | `zh_TW` / `zh_TW` | `2024/2/29` | `1,234,567` | 0 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zu` | `zu` / `zu` | `2024-02-29` | `1,234,567` | 0 | `H:mm` | `mdy/B` | `11OOOOOOOOOOOOOOOO` |
