[English](../en/layout.md) | [简体中文](../zh-CN/layout.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/layout.md)을 기준으로 본다.

# 공유 레이아웃 엔진

[아키텍처](architecture.md) · [소스 모델](source-model.md)

`cargo run --locked -p dui-check --example layout-inputs -- markers`로 목록 마커 입력 10건을 생성한다. 파일을 쓰지 않고 확인하려면 `--check`를 추가한다. 생성기는 브라우저 측정 기준값을 변경하지 않는다. `cargo run --locked -p dui-check --example layout-inputs -- text --out cases.json oracle.json`으로 렌더링된 요소 자체의 텍스트를 추출한다. 중복 측정은 모든 출처 이름을 입력 순서대로 유지한다.

공유 엔진은 확장된 모델의 배치와 크기를 계산한다. 각 렌더러는 플랫폼의 텍스트 측정값을 제공하고 계산된 위치에 그린다.

가로 Flex에서 기본 크기가 0이고 너비와 높이가 자동인 항목이 늘어날 때, 명시된 `aspect-ratio`가 있어도 높이가 0이 되면 배분된 너비로 한 번 더 계산할 수 있습니다. 자식의 백분율 높이에는 최소·최대 제약을 적용한 높이를 사용합니다. 교차축으로 늘어나는 항목은 제외하며 너비가 달라지면 재계산 결과를 버립니다.
