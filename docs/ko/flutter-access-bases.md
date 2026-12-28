[English](../en/flutter-access-bases.md) | [简体中文](../zh-CN/flutter-access-bases.md) | 한국어

# Flutter 상속과 외부 정의

[조회](flutter-access-paths.md) · [연결 규칙](flutter-access-rules.md) · [상속한 정의](flutter-access-bases.md) · [사례](flutter-access-cases.md) · [API 색인](flutter-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

타입이 제공하는 공개 멤버의 선언 소유자는 비공개일 수 있다. 의존성에서 상속하는 SDK 소유자도 있다. `target`으로 선언을 먼저 찾아 공개 수신자를 유지한다. 대상까지의 경로 수와 무관하게 원본 본문 참조는 대상별로 한 번씩 집계한다.

## 비공개 선언 타입

[내부 대상](../evidence/flutter/3.50.4/internal-targets.tsv)은 내보낸 수신자의 경로 446개를 비공개 타입 40개에 속하는 선언 168개와 연결한다. 메서드 72개, 필드 46개, 게터 40개와 세터 10개다. 선언 99개에 SDK 본문 참조 939개가 연결된다. 참조 부재가 재정의, 앱 사용이나 외부 호출 가능성을 배제하지 않는다.

| `family` | ID | 경로 | 본문 | 독립 확인 |
| --- | --- | --- | --- | --- |
| `compose` | 7 | 13 | 3 | 동작 버튼, 메뉴 자식, 엘리먼트 생성과 갱신 |
| `collection` | 25 | 50 | 38 | 추가·삭제 항목, 구분자와 스크롤 설정 |
| `life` | 3 | 14 | 12 | 콜백 등록·제거와 레이어 해제 |
| `route` | 6 | 6 | 0 | 시트 전환 방향, 이전 경로와 시간 |
| `host` | 17 | 33 | 19 | 네이티브 뷰 인자, 적중 처리와 전달 |
| `diagnostic` | 8 | 46 | 13 | 진단 서식을 앱 콘텐츠와 분리 |
| `geometry` | 39 | 78 | 690 | 유한 경계, 보정된 반지름과 파생 사각형 |
| `clip` | 23 | 91 | 63 | 형태, 클립 갱신, 슬리버 겹침과 적중 영역 |
| `paint` | 6 | 12 | 24 | 높이, 표면색과 그림자색 |
| `pointer` | 6 | 31 | 25 | 탭 연속 상태, 콜백 등록과 응답 |
| `eventCopy` | 15 | 15 | 0 | 복사한 포인터 이벤트 하위 타입과 변경 필드 비교 |
| `restore` | 7 | 45 | 12 | 기본형 왕복, 변경 신호와 복원 후 기본값 |
| `semantics` | 6 | 12 | 40 | 하위 트리 경계, 상속 로케일과 억제한 동작 |
| Σ | 168 | 446 | 939 | — |

## 의존성과 Dart 라이브러리

[외부 대상](../evidence/flutter/3.50.4/external-targets.tsv)은 `x` ID, [소스 단위](../evidence/flutter/3.50.4/external-sources.tsv)는 분석기 토큰의 `d` 위치를 쓴다. ID 471개 중 461개는 내보내기나 멤버 대상이고 10개는 추가 선언 소유자다. 이 중 ID 180개에서 SDK 본문 연산 13,136개를 찾았다. 다른 수신자의 사용도 포함한다. `sdkPaths`는 SDK 소유자에서 출발하는 경로만 세며 `paths`는 의존성 소유자도 포함한다.

| `family` | ID | 경로 | 본문 | 독립 확인 |
| --- | --- | --- | --- | --- |
| `matrix` | 138 | 137 | 474 | 변환 순서, 역변환과 점 대응 |
| `characters` | 88 | 85 | 48 | 사용자 인식 문자 선택, 오프셋과 조합 입력 |
| `memory` | 79 | 91 | 262 | 원소 폭, 버퍼 범위, 오프셋과 바이트 순서 |
| `sequence` | 66 | 421 | 4389 | 항목 순서, 지연 순회와 재사용 전 변경 |
| `async` | 52 | 50 | 11 | 스트림 완료와 응답 데이터다. 제공된 입력만 사용 |
| `notify` | 24 | 347 | 1141 | 값 동등성, 알림 시점과 리스너 제거 |
| `metadata` | 14 | 1 | 0 | 애너테이션 범위와 분석기 진단 |
| `object` | 10 | 8410 | 6811 | 식별, 동등성과 타입이다. 별도 화면 소비자 확인 필요 |
| Σ | 471 | 9542 | 13136 | — |

[Dart 판본](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/DEPS)을 [SDK 트리](https://github.com/dart-lang/sdk/tree/d3a238dfe09ec01d7a421364e6bca21e8d677ad3/sdk/lib)와 대조한다. 소스 목록의 Dart 파일 9개는 로컬 SDK와 해당 분석 입력이 일치했다. 호스팅 패키지 아카이브는 [워크스페이스 잠금 파일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock)과 일치했고 `lib/` 아래 Dart 파일 85개도 분석 입력과 바이트 단위로 일치했다. 앱의 잠금 파일은 별도 확인한다.

| 아카이브 | 파일 | SHA-256 |
| --- | --- | --- |
| [`characters 1.4.1`](https://pub.dev/api/archives/characters-1.4.1.tar.gz) | 7 | `faf38497bda5ead2a8c7615f4f7939df04333478bf32e4173fcb06d428b5716b` |
| [`listen 1.0.1`](https://pub.dev/api/archives/listen-1.0.1.tar.gz) | 2 | `47501a08016a43fcad79252439d723f50f14f88fa7bfd8a177e0a417e5c9e1f2` |
| [`meta 1.19.0`](https://pub.dev/api/archives/meta-1.19.0.tar.gz) | 3 | `307249ce4ff29d58a18e97f6345f539382eb9c9c29ecda628900f31de0443dd9` |
| [`vector_math 2.4.3`](https://pub.dev/api/archives/vector_math-2.4.3.tar.gz) | 73 | `92b9910f66ed1057fd4da7b040ae7c74cafacf885bdc81be496928d5049b032d` |

## 표본 읽는 법

내부 선언은 [참조 규칙](flutter-record-fields.md)을 따른다. 의존성은 같은 파일과 오프셋의 분석기 기반 토큰을 맞추고 요소 종류가 호환돼야 한다. 필드는 연산의 게터 또는 세터 방향으로 연결한다. 본문 참조만 유지하고 단언, 타입, 인자 라벨, 위치 인자 전달, 초기화와 암시적 생성자 기록을 제외한다. 생성 멤버에 소유자의 본문 집계를 넘기지 않는다. `sample`은 한 위치, `bodyRefs`는 연산 수, `family`는 소유자별 검토 주제다.

[확장 해석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/widgets.dart#L15), [알림 내보내기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/foundation.dart#L14), [행렬 내보내기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/rendering.dart#L36)와 [타입 지정 데이터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L8)를 구분한다. 클래스를 다시 내보내도 의존성의 비공개 이름 공간 전체를 가져오지 않는다.
