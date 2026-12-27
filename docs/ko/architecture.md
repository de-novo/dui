# dui 아키텍처

[English](../en/architecture.md) | [简体中文](../zh-CN/architecture.md) | 한국어

> 번역 갱신 중. 상세 규칙과 검사 명령은 [영어 원문](../en/architecture.md)을 따른다.

[실행 계약](roadmap.md)은 현재 동작과 전환 목표를 구분한다. `dui-core`는 입출력 없이 같은 입력에 같은 결과를 낸다. `dui-ports`가 경계를 정의하고 CLI가 어댑터를 연결한다. `dui-layout`이 좌표와 텍스트 위치를 결정하고 GPUI는 모델을 그린다.

[결정 사항](../en/architecture.md#4-finalized-decisions-2026-11-20) · [의존성과 검사](../en/architecture.md#6-dependency-direction-and-enforcement) · [작업 절차](workflow.md)
