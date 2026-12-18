# 공유 레이아웃 엔진

> 2026-12-19: 영어판에 컨테이너 쿼리 width 조건의 expand→layout bounded fixed point, layout이 증명한 content-box inline size 입력, 그리고 measurement-read guard를 미결정 규칙으로 좁히는 규칙이 추가되었다(#1519). 이 번역은 아직 반영하지 않았다.
> spec-inert unmodeled 선언의 layout-read guard 해제 규칙(페인트 전용, 초기 리터럴 값, display 적용 범위와 상속 보호)도 아직 동기화되지 않았습니다.
> 컨테이너 쿼리 길이 단위 `cqw`/`cqh`/`cqi`/`cqb`/`cqmin`/`cqmax`의 레이아웃 해석(축별 가장 가까운 적격 쿼리 컨테이너의 content box, 없으면 small-viewport 대체)은 아직 동기화되지 않았습니다.
> 또한 박스 트리에 추가된 `border`/`padding` 가장자리 크기 출력은 아직 동기화되지 않았습니다.
> 또한 줄 제한 컨테이너(`maxLines`)의 레이아웃 규칙과 박스 트리에 추가된 `blockEllipsis` 출력은 아직 동기화되지 않았습니다.

[English](../en/layout.md) | [简体中文](../zh-CN/layout.md) | 한국어

> **오래된 번역 자리 표시**: 이 문서는 아직 번역되지 않았다. [영어 원문](../en/layout.md)이 기준이다.

가로 Flex에서 기본 크기가 0이고 너비와 높이가 자동인 항목이 늘어날 때, 명시된 `aspect-ratio`가 있어도 높이가 0이 되면 배분된 너비로 한 번 더 계산할 수 있습니다. 자식의 백분율 높이에는 최소·최대 제약을 적용한 높이를 사용합니다. 교차축으로 늘어나는 항목은 제외하며 너비가 달라지면 재계산 결과를 버립니다.
