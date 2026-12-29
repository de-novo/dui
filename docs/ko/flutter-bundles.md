[English](../en/flutter-bundles.md) | [简体中文](../zh-CN/flutter-bundles.md) | 한국어

# Flutter 테마와 스타일 입력

[화면 사례](flutter-bundle-cases.md) · [선택 규칙](flutter-bundle-controls.md) · [추가 UI 입력](flutter-bundle-extra.md) · [표 읽기](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**화면에 어떤 값이 반영되는가?** 화면 차이부터 찾는다. 인스턴스와 그 부위, 프레임을 하나로 고정한다. 적용할 테마와 상태를 고른 다음 속성을 비교한다. 여러 경로가 같은 속성의 후보가 될 수 있다.

| 차이 | 먼저 확인 | 근거 |
| --- | --- | --- |
| 테마 변경 후 낮은 대비 | 선택한 루트를 확인한다. 유효 조건 `64`개 중 `18`개에서 프레임워크가 현재 앱 루트 선택기에 없는 고대비 테마를 고른다. | [`FB01`](flutter-bundle-cases.md) · [`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) |
| 입력 방향이나 외곽선 틈이 잘못됨 | 테마 기본값과 필드 장식은 멤버가 다르다. 이동하는 라벨을 실제로 측정한다. | [`FB02–03`](flutter-bundle-cases.md) · [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) |
| 글리프 색·크기 오류 | 앱 바 아이콘, 액션, 아이콘 테마, 위젯 설정을 구분한다. 원래 크기에 적용한 확대 함수를 기록한다. | [`FB04–05`](flutter-bundle-cases.md) · [`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) |
| 누르기·선택 피드백 오류 | 상태 집합별 결과를 비교한다. 다음 출처로 넘기는 널도 포함한다. | [`FB06–08`](flutter-bundle-cases.md) · [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv) |
| 그리드·모서리·배경 이미지 오류 | 멤버를 읽기 전에 실제 델리게이트, 장식 하위 타입, 현재 애니메이션 값을 확인한다. | [`FB09–10`](flutter-bundle-cases.md) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv) |
| 누락된 문구·동작·안내·움직임 | 스타일과 함께 콘텐츠, 문맥과 상호작용을 확인한다. 게터가 없는 이름 있는 인자도 포함한다. | [`FA01–16`](flutter-bundle-extra.md) · [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) |

## 결과 하나 읽기

[`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv)의 `fp07451`은 `MaterialApp.theme`(`fr1478`)에서 `ThemeData.inputDecorationTheme`(`fr2345`)를 거쳐 `TextField/hint`의 `hintTextDirection`(`fr1292`)을 찾는다. [등록표](flutter-registry.md)는 `writingDirection`에 쓸 수 있다. 두 번째 단계 `fe2468`에서는 `InputDecorationThemeData`에 해당 게터가 없다. 실제 장식 또는 결정된 방향을 확인한다. 기록 규칙이 있다는 이유로 누락된 힌트 방향을 테마에서 얻었다고 처리하면 안 된다.

## 중첩 입력 범위

[`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) · [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) · [`paths-01`](../evidence/flutter/3.50.4/bundles/paths-01.tsv) · [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv)

| 단위 | 합계 | 구분 |
| --- | --- | --- |
| 바깥 입력 | 218 | `85`개 그룹이 `63`개 타입을 대상으로 한다. 다른 입력에서 도달하더라도 각각 독립적인 추적 시작점으로 둔다. |
| 등록 멤버 | 788 | 중첩 `85`개, 기록 후보 `622`개, 직접 기록 없음 `1`개, 미변환 `80`개 |
| 직접 연결 | 3,145 | 중첩 `461`개, 마지막 `2,684`개. 감싼 값을 꺼낸 후 타입 일치 `2,902`개, 대상만 널 허용 `36`개, 게터 없음 `207`개. |
| 깊이별 경로 | 11,618 | `1 → 2,684` · `2 → 5,222` · `3 → 3,460` · `4 → 252` |
| 출력별 경로 | 11,618 | `10,309 linked` · `125 noWrites` · `1,184 unconverted`. 서로 다른 마지막 입력 `703`개가 가리키는 모델 속성은 총 `118`가지다. |
| 멤버 접근별 경로 | 11,618 | `10,279 same` · `240 rightNull` · `1,099 absent`. 접근 누락은 `893 linked`와 `206 unconverted` 경로에 걸친다. `899`개는 실제 타입, `200`개는 입력 장식 대응을 확인한다. |

**근거 한계.** 고정한 표와 SDK에서 가능한 경로다. 앱 실행은 하지 않았다. 선언, 유효한 게터, 관측한 값, 변환에서 채택된 값, GPUI 출력, 독립 검증을 구분한다. 후속 결과는 `unverified`로 둔다. [선택 규칙](flutter-bundle-controls.md), [재현](flutter-bundle-fields.md), [호스트 한계](flutter-observations.md)를 참고한다.
