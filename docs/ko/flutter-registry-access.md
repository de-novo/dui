[English](../en/flutter-registry-access.md) | [简体中文](../zh-CN/flutter-registry-access.md) | 한국어

# Flutter 등록 경로의 읽기와 쓰기

[등록 입력](flutter-registry.md) · [표 사용법](flutter-registry-fields.md) · [필드 경로](flutter-registry-storage.md) · [타입 변경](flutter-registry-values.md) · [모델 쓰기](flutter-registry-writes.md) · [대조 절차](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) · [`style`](../evidence/flutter/3.50.4/registry/style.tsv)

고정 SDK의 [공개 인터페이스](flutter-access-paths.md), 라이브러리와 소유 타입 식별자를 이용한다. `Flutter/` 접두사는 한 번만 뺀다. 인스턴스 이름에 읽기가 있으면 먼저 고르고, 없으면 쓰기를 고른다. 정적 멤버는 선언 타입에서 확인한다. 이 선택에서 생성자는 제외한다. 반대 방향이 있으면 함께 남긴다.

## 한 경로의 두 방향

| 출처 | 읽기 | 쓰기 | 확인 |
| --- | --- | --- | --- |
| `reader` | 3,683 | 286 | `target`을 [공개한 선언](flutter-records.md)에 연결한다. 암시적 세터는 양쪽이 필드를 공유할 수 있다. |
| `internal` | 55 | 26 | 수신 타입은 공개된다. 상위 멤버는 비공개 타입 `7`개에서 온다. [내부 대상](flutter-access-bases.md)으로 서로 다른 위치 `31`개를 해석한다. |
| `formal` | 1 | 0 | `fr2680`은 표현 멤버 [`BaselineOffset.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985)을 쓴다. `sdk29852`는 확장 타입 위치다. 표현 위치에서 `double?` 값을 읽는다. |
| 합계 | 3,739 | 312 | 읽기 전용 `3,428`개, 양쪽 `311`개, 쓰기 전용 `1`개다. `4,051`개 방향이 서로 다른 대상 `3,943`개에 이른다. |

선택된 `3,740`개 방향은 선언 위치 `3,678`개에 해당한다. 양방향 키 `311`개 중 `24`개는 선언을 공유하며 `287`개는 대상이 다르다. 인스턴스 방향 `4,040`개 모두 [수신자 조회](flutter-implementations.md)의 인터페이스 시그니처와 일치한다. 정적 방향 `11`개는 동적 선택에서 제외한다. 인스턴스 `195`행은 `typeOnly`라 구체 수신자를 별도로 확인한다. 이름이 등록돼도 `abstract`, `deprecated`, `protected`, `testing` 표시를 유지한다.

## 쓸 수 있는 값과 읽히는 값이 다를 때

수신자 타입을 대입한 뒤 쓰기 인자와 게터 반환 타입을 비교한다. 쌍을 이룬 키 `311`개 중 `309`개는 분석기에서 값 타입이 같다. 나머지 `2`개는 쓸 때만 null을 허용한다. 둘 다 읽을 때에는 null이 아닌 결과가 나온다. 의도한 입력과 이후 결과를 따로 추적한다.

| 키 | 입력 | 결과와 대조 |
| --- | --- | --- |
| `fr2756` | [`RenderEditable.cursorHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1098) · `sdk30147` → `sdk30146` | `null`, `12`, `null` 순서로 쓴다. 저장값이 달라지면 레이아웃을 요청한다. 글꼴을 바꾼 뒤 `preferredLineHeight`와 명시 높이를 비교한다. 마지막 null을 반복해 같은 값일 때 반환하는지 본다. |
| `fr2914` | [`RenderTable.rowDecorations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L537) · `sdk32787` → `sdk32786` | 행 하나가 null인 목록을 쓴 다음 지운다. 앞서 읽은 변경 불가 목록과 새로 읽은 빈 목록을 대조한다. 기존 페인터 해제와 이후 그리기를 따로 확인한다. `318`번의 `eachRow`를 검토한다. |
| `fr2921` | [`RenderTransform.transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617) · `sdk31448.1` | 이 이름으로 공개된 것은 `Matrix4` 세터뿐이다. 이동 행렬과 단위 행렬을 대조한다. 변환 후 그리기와 터치 판정 좌표를 기록한다. 별칭이 가리키는 `fr3699`는 다른 읽기 경로다. |

## 이름 충돌과 누락

`fr2583`부터 `fr2586`까지 `LinearBorder.bottom`, `end`, `start`, `top`에는 생성자와 읽기가 모두 있다. 읽기 타입은 `LinearBorderEdge?`다. `CircularProgressIndicator`와 `LinearProgressIndicator`의 `color`와 `valueColor`가 이 표의 `api` 이름 누락 `4`건이다. [상위 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L100)를 남기고 애니메이션을 확인한 뒤 최종 색을 정한다.
