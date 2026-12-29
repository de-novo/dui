[English](../en/flutter-record-fields.md) | [简体中文](../zh-CN/flutter-record-fields.md) | 한국어

# Flutter 소스 기록의 열

[전체 선언 표](flutter-records.md) · [인벤토리 판정](flutter-roles.md) · [미결 효과](flutter-use-gaps.md)

[dui `4c1b3ecc1`](https://github.com/de-novo/dui/tree/4c1b3ecc1c96b51a2786585e7e941bec8e514c62) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[원본 판독 결과](flutter-audit.md)에서 시작해 [탭 구분 파일](flutter-records.md)을 연결한다. 소스 위치는 첫 항목을 하나로 센다. 예를 들어 `u339:646C16`은 단위 `u339`의 `646`행 `16`열이다. 선언은 문서 주석이나 애너테이션에서 시작할 수도 있다. 참조 위치는 사용하는 파일 안의 토큰이다. 줄표는 이번 대조에 해당 기록이 없음을 뜻한다.

[소스 파일](../evidence/flutter/3.50.4/sources.tsv)은 각 수집 집합 안에서 원본 파일 경로순이다. `u`는 SDK 단위 714개, `e`는 공식 예제 581개, `t`는 공식 테스트 998개다. 각 항목에 고정한 Flutter 커밋의 경로, 행 수, 소스 바이트의 SHA-256과 소스 링크가 있다. `bin/cache/pkg/sky_engine/lib/ui/`는 `engine/src/flutter/lib/ui/`에서 찾는다.

| 열 | 읽는 법 |
| --- | --- |
| `id` · `path` · `form` · `site` | 이 판본에서는 `id`로 연결한다. 원본 식별자는 소스 파일표와 행·열로 복원한다. `form`은 공통 접두사 `dart-`를 생략한다. |
| `parent` | 인자에는 선언 생성자, 멤버에는 선언 타입이다. 소유자가 같은 생성자를 구별하려면 두 단계를 모두 따라간다. |
| `exported` · `mobile` | [내보내기 근거](flutter-index.md)와 [파일 도달](flutter-mobile-scope.md)의 독립 표시다. 사용 위치에서 가시성과 플랫폼 분기를 다시 확인한다. |
| `area` · `inventory` · `reason` · `review` | [소스 영역](flutter-areas.md), [기존 판정과 사유](flutter-roles.md), 해석된 타입에 따른 검토 항목 순이다. 입증된 효과는 별도다. |
| `type` | 호출 대상은 분석기가 표시한 시그니처, 게터는 결과, 세터는 입력, 필드와 인자는 값 타입이다. 클래스는 선언 종류, 별칭은 판독한 대상 타입을 쓴다. 순서, 필수 인자, 기본값과 제약은 [인자별 표](flutter-arguments.md)를 본다. |
| `trace` · `field` | [인자 대조](flutter-values.md)를 따른다. 별도로 필드 초기화 인자와 상위 생성자 인자 전달을 따라간다. 마지막 필드는 9,712건에서 다른 판독 ID, 200건에서 판독 범위 밖 소스 위치다. 2,486건은 이 경로에 필드가 없다. 다른 초기화와 [전달](flutter-field-uses.md)을 확인한다. |
| `registration` · `receivers` | 이 선언을 선택한 기존 [스타일 판정](flutter-declarations.md)의 종류와 수신자 표기다. 여러 표기가 한 선언에 연결될 때는 원래 수신자를 각각 확인한다. [별칭](flutter-alias-types.md)을 보존한다. |

## 참조 근거

[참조 분석](flutter-consumers.md)과 같이 토큰, 요소 종류와 인자 소유자를 대조한다. 기록된 참조마다 센다. `first`는 파일 내 등장 순서와 무관하게 표 순서에서 처음 비어 있지 않은 분류다. 앞의 네 분류는 같은 이름의 단수형 열에 첫 연산과 위치도 남긴다. 고정한 판독기의 [진단 한계](flutter-declarations.md)를 보존한다.

| `first` | 개수 열 | 연산 | 참조 수 | 우선 분류 | `unclassified` 우선 분류 |
| --- | --- | --- | --- | --- | --- |
| `read` | `reads` | 읽기, 호출, 연산이나 생성 | 164,099 | 17,636 | 12,109 |
| `write` | `writes` | 쓰기 또는 패턴 쓰기 | 2,712 | 517 | 417 |
| `supply` | `supplies` | 인자 라벨, 위치 인자 입력 또는 초기화 | 118,744 | 4,980 | 1,100 |
| `guard` | `guards` | 단언 참조 | 11,537 | 915 | 196 |
| `type` | `types` | 본문의 타입 사용 또는 타입 선언 참조 | 88,259 | 1,760 | 0 |
| `declared` | `declarations` | 기타 선언 맥락 | 52,031 | 688 | 9 |
| `absent` | — | 이 SDK 참조 집합에 일치 없음 | 0 | 21,168 | 6,867 |
| 합계 | — | — | 437,382 | 47,664 | 20,698 |

`example`과 `test`는 인자라면 외부 인자 전달, 그 밖에는 본문 연산을 기록한다. 각 3,874개와 16,940개 식별자 집합은 겹친다. 합집합은 17,430개이며 원래 20,698개 중 8,011개가 포함된다. 단언이 그 값을 검사했는지는 알 수 없다. [외부 사용](flutter-sample-uses.md), [재정의 후보](flutter-dispatch.md)와 [추가 호출](flutter-effect-checks.md)은 각각 확인한다.

원래 판정은 다른 근거와 독립적이다. 20,698개 중 2,112개에는 등록된 수신자 표기가 있다. 같은 20,698개 중 20,145개는 선언이나 소유자가 내보내졌고 417개는 파일에 도달했지만 그 노출이 없으며 136개는 선택한 모바일 가져오기 범위 밖이다. 소스별 판정으로 한계를 설명할 때까지 모든 행을 보존한다.

## 저장소 루트에서 재집계

첫 명령 결과는 `47664 20698`이다. 둘째 명령은 `material.Switch.value` 인자 두 행과 필드 한 행을 반환한다.

```sh
awk -F '\t' 'FNR > 1 {n += 1; m += ($9 == "unclassified")} END {print n, m}' docs/evidence/flutter/3.50.4/declarations/*.tsv
grep -F 'material.Switch.value' docs/evidence/flutter/3.50.4/declarations/material-12.tsv
```
