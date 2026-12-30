[English](../en/support-matrix.md) | [简体中文](../zh-CN/support-matrix.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/support-matrix.md)을 기준으로 본다.
> 2026-12-27. 영어 표에 스크롤 논리 단축 속성, 공백 처리, 줄바꿈, 줄 수 제한의 CSS 입력 연결을 추가했다.
> 오래된 날짜: 2026-12-26. 영어 문서의 표 1에 플랫폼별 입력 열을 추가하고 GPUI의 Chrome 비교와 네이티브 호스트 비교를 구분했다. 구체적인 값의 자리표시자, CSS 초기화만 연결된 속성, 네이티브 입력의 사유별 집계와 별도 규칙도 표시했다. 그 전, 2026-12-25. 영어 문서에 Chrome 그림으로 시험할 수 있는 GPUI 스타일 칸의 수와 나머지 칸을 이유별로 적은 문단이 더해졌다. 그 전, 2026-12-21: 영어 표에 코드에서 조회한 GPUI viewer 열을 더하고, `apps/canvas` 삭제와 함께 Canvas viewer 열을 없앴다. 이 번역은 그 표를 따라가지 않았다.

# 스타일 지원 행렬

이 표와 수치는 코드와 버전 관리되는 규칙 데이터에서 생성된다. 생성 결과가 한 언어로만 유지되므로 최신 표는 [영어 스타일 지원 행렬](../en/support-matrix.md)을 본다.

[프로젝트 비교](state-machine.md#project-replay)는 `projectReplayCases`에 고정한 입력과 예상 경로를 기록한다. 선택 실행한 명령은 관찰 결과를 별도의 비공개 디렉터리에 보관한다.

## 현재 수치

`gpui-pictures cells`가 웹 열의 판정을 쓴다. 이 비교에서는 dui의 그림을 Chrome이 그린 참조 페이지와 직접 비교한다.

- 지원: 웹 열 8,941개 셀 중 4,974개.
- 같음만 확인(equality only): 764개. 그림은 Chrome과 같지만 이 장면에는 값의 효과가 나타나지 않는다. 기능이 줄었다는 뜻이 아니며, 지원으로 세지 않고 Web 릴리스 게이트도 충족하지 않는다.
- 미검증 속성과 역할: 6개. `gridRowSpan`, `fontFeatures`, `fontVariationAxes`, `strokeDashOffset`, `strokeMiterlimit`, `role.list`. 증명이 하나도 없다.
- 지원하지 않음: 새 비교에서 실패한 194개. 이유와 이슈는 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json)에 있다. 그중 79개는 제거하기로 한 속성이다([#2931](https://github.com/de-novo/dui/issues/2931)). 나머지 115개는 [#3041](https://github.com/de-novo/dui/issues/3041)에 있다.

같음만 확인된 셀뿐인 속성과 역할 25개는 이름을 적어 둔 테스트로 효과를 증명한다. 변형 원점은 SVG 도형에서만, `tileHeight`는 그리기 단계에 넘기는 값까지만 확인한다. 이 가운데 7개 속성의 테스트는 CI에서 실행하지 않는다. 속성별 목록은 [영어 표](../en/support-matrix.md#equality-only-cells)에 있다.
