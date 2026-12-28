[English](../en/flutter-images.md) | [简体中文](../zh-CN/flutter-images.md) | 한국어

# Flutter 이미지 선택, 디코딩과 캐시 근거

[자산 포함](flutter-assets.md) · [페인팅](flutter-paint.md) · [레이아웃](flutter-layout.md) · [시나리오](flutter-resource-scenarios.md)

[`Image.asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L736)에 `scale`을 주면 [`ExactAssetImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1890)를 택한다. 생략하면 [`AssetImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L272)가 메타데이터를 읽는다. 명시한 패키지가 키에 접두사를 더한다. 명시적 번들, 설정 번들, 루트 순으로 선택한다. [지역 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L68)은 주변 자산 번들과 기기 배율을 쓰고 배율이 없으면 1.0을 쓴다. 번들, 선택한 키와 배율을 [해석된 캐시 키](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L710)로 기록한다.

## 배율 선택


1. [도구](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L954)는 직속 부모 디렉터리에서 배율을 추출한다. [디렉터리 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L111)는 소문자 `x`로 끝나는 숫자 접미사를 사용한다. 관례 밖 접미사를 포함해 실제 일치를 기록한다. 파일명이나 임의의 조상에서 배율을 추론하지 않는다.
2. [후보 맵](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L328)에서 후보 배율이 없으면 1.0이다. 같은 배율에서는 뒤의 후보가 앞 항목을 덮는다. 후보 목록이 없거나 비었거나 설정의 배율이 널이면 기본 키를 1.0으로 요청한다. 해당 키 로드는 여전히 실패할 수 있다.
3. [정확한 일치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L360)가 우선한다. 범위 밖은 유일한 인접 끝점을 쓴다. 두 값 사이에서는 기기 배율 2.0 미만이면 상한을 선택한다. 2.0 이상은 가까운 쪽을 고르며 동률이면 하한이다. 기기 배율이 높아져도 작은 자산으로 바뀔 수 있다.

| 변형 / DPR | 0.5 | 1 | 1.01 | 1.5 | 1.99 | 2 | 2.01 | 2.5 | 2.51 | 3 | 5 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `1, 3` | 1 | 1 | 3 | 3 | 3 | 1 | 3 | 3 | 3 | 3 | 3 |
| `1, 4` | 1 | 1 | 4 | 4 | 4 | 1 | 1 | 1 | 4 | 4 | 4 |
| `1, 1.5, 2, 3, 4` | 1 | 1 | 1.5 | 1.5 | 2 | 2 | 2 | 2 | 3 | 3 | 4 |
| `2, 3` | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 | 3 |
| `1, 2.5, 3` | 1 | 1 | 2.5 | 2.5 | 2.5 | 2.5 | 2.5 | 2.5 | 2.5 | 3 | 3 |

고정 판본에서 인접 구간 선택을 정렬 후 올림 또는 거리 최소화와 독립 대조했다. `0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4`의 비어 있지 않은 부분집합 255개에 0.25부터 5까지 0.25 간격의 배율 20개를 적용한 정적 비교 5,100건이 모두 일치했다. 정확한 일치 1,024건, 하한 미만 749건, 상한 초과 1,514건, 저밀도 내부 689건, 기타 내부 1,124건이다. 공개 [두 변형 기대값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/painting/image_resolution_test.dart#L211) 6건도 모두 일치했다. Flutter를 실행한 결과는 아니다.

## 디코딩 목표와 기하


[`ResizeImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1269)는 단언으로 한 축 이상을 요구한다. `Image.asset`, `Image.file`, `Image.memory`, `Image.network`는 양수인 캐시 치수를 선택적으로 받고 `useLogicalCacheSize` 기본값은 거짓이다. 두 축을 모두 생략하면 [도우미](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1329)가 원래 제공자를 반환한다. 논리 크기를 쓰면 [유효 치수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1477)는 설정 배율 또는 1.0을 곱해 올림한다. 키에는 제공자 키, 유효 치수, 정책, 확대 옵션이 들어간다.

| 원본 | 요청 | 계산 목표 | 사유 |
| --- | --- | --- | --- |
| `400 × 200` | `exact · 600 × 100` | `400 × 100` | [기본](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1400)은 확대가 꺼지면 각 지정 축을 따로 제한한다. |
| `400 × 200` | `fit · 600 × 100` | `200 × 100` | [맞춤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1414)은 반올림 오차 범위에서 비율을 유지한다. |
| `400 × 200` | `fit · 600 × 600 · allowUpscaling` | `600 × 300` | [양쪽 상한](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1431)이 결과를 제한한다. |
| `400 × 200` | `exact · 41 × ∅ · DPR 2.5 · useLogicalSize` | `103 × 51` | `102.5 → 103` 이후 누락된 높이의 소수 부분을 버린다. |
| `300 × 200` | `exact · ∅ × 51` | `77 × 51` | [디스크립터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9113)가 누락된 폭 76.5를 반올림한다. |
| `400 × 1` | `fit · 1 × ∅` | `1 × 0` | 절삭으로 [양수 목표 단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2580) 전에 영이 나올 수 있다. 해당 진단과 단언 비활성 동작을 별도로 기록한다. |

계산 목표는 소스 산술값이다. 실제 디코더 치수와 [렌더 제약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L353)을 독립 확인한다. 제약이 없을 때 배율 3으로 디코딩한 300 × 150 자산은 논리 단위 100 × 50을 요청할 수 있다. 페인팅 맞춤과 잘림은 이후 [목적 영역](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L424)에 달렸다.

## 제공자와 프레임 수명

| 계층 | 근거와 반례 |
| --- | --- |
| [`FileImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1686) · [`MemoryImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1766) · [`NetworkImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L175) | 타입 검사 뒤 각각 파일 경로와 배율, 바이트 목록 동등성과 배율, URL·배율·헤더 맵 동등성을 비교한다. 같은 경로의 파일 내용이 바뀔 수 있고 같은 내용의 별도 바이트 목록은 다르게 비교될 수 있다. 실제 콘텐츠 식별은 분리한다. 비공개 헤더를 저장하거나 누락을 메우려고 네트워크 요청을 보내지 않는다. |
| [`ScrollAwareImageProvider`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_aware_image_provider.dart#L85) · [`ImageCache`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L320) | 이미 해석한 스트림이나 `containsKey`에 있는 키는 바로 제공자로 갈 수 있다. 컨텍스트가 사라지면 새 요청이 중단될 수 있다. 빠른 스크롤 중에는 새 해석을 다음 프레임으로 미룰 수 있다. 리스너 연결 전후의 캐시 상태를 비교한다. |
| [제한](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L18) · [표시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L447) | 기본 보관 한도는 항목 1,000개와 100 MiB다. [용량 계산](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L113)는 폭 × 높이 × 4다. `pending`, `keepAlive`, `live`를 따로 확인한다. 활성 참조만 있는 항목은 `putIfAbsent`가 재사용해도 `containsKey`에는 없을 수 있다. [큰 이미지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L285)는 보관 없이 표시될 수 있다. 이 수치는 전체 프로세스 메모리 한도가 아니다. |
| [스트림 교체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1318) · [빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1476) | 스트림 키가 같으면 교체를 건너뛸 수 있다. `gaplessPlayback` 기본값은 거짓이다. 새 스트림은 표시 이미지를 지우거나 요청에 따라 이전 내용을 유지한다. 첫 프레임, 동기 전달, 청크를 기록한다. 프레임 빌더가 로딩 빌더보다 먼저다. [오류 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1418)는 다른 하위 트리를 반환할 수 있다. |

[다중 프레임 이미지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L1059)는 코덱 프레임 수, 반복 횟수, 디코딩된 프레임 지속 시간, 리스너, 경과 시간, 표시 인덱스를 수집한다. 반복 횟수 -1은 무한 반복을 허용한다. 디코딩은 [테스트 시계](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/flutter-host/test/host_test.dart#L89) 밖에서 완료될 수 있다. 안정된 위젯 트리만으로 표시 프레임을 알 수 없다.

## dui 검증 도구의 전달 범위


[고정 콘텐츠 표](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/input/content.v1.json#L26)에서 이미지 입력은 제공자와 래퍼를 거친다. [검증용 리더](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/content-actions.mjs#L119)는 중첩된 그림이나 비어 있지 않은 텍스트 소스를 처리한다. 자산 번들, 패키지, 명시적 배율, 네트워크 헤더, 크기 조절 치수, 기존 표시 유지 플래그는 이 표에서 별도 동작이 없다. 해당 제공자 행에는 `ResizeImage.useLogicalSize`도 없다. `FadeInImage` 대체 표시와 이미지 시맨틱에도 별도 근거가 필요하다. 널 동작은 이 표만의 사실이다. 손실로 보고하기 전에 다른 근거 경로를 확인한다.

[변환](flutter-conversion.md) 반례로 두 패키지에서 같은 자산명을 다른 배율로 제공한다. 서로 다른 바이트와 배율, 버전 모델의 이미지 참조, [레이아웃](flutter-layout.md), [GPUI](flutter-traces.md), 독립 호스트 이미지를 비교한다. 소스 문자열만 남으면 변형 식별은 미해결이다. 캡처한 프레임에서 사라진 선택 과정을 복구할 수 없다.
