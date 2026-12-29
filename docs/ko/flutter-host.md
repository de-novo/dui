[English](../en/flutter-host.md) | [简体中文](../zh-CN/flutter-host.md) | 한국어

# 모바일 시뮬레이터 없는 Flutter 실행

[#1495](https://github.com/de-novo/dui/issues/1495)에서 공식 기본 위젯 테스트 러너는 데스크톱 호스트에서 선택한 Dart 진입점을 실행할 후보이다. **Flutter 기본 결과는 정적으로 유지한다.** [현재 CLI](flutter-migration.md)는 경로 선언을 찾을 수 있다. 독립적으로 빌드한 Android·iOS 앱, 위젯 테스트와 대화형 데스크톱 대상은 각각 다른 실행이다. 프로젝트 전체의 시계, 난수, 네트워크, 메모리와 종료 조건을 이 러너가 보장한다는 증거는 없다.

판본과 모드는 Flutter 3.50.4의 [빌드 기록](flutter-builds.md)을 따른다. 결과 사용 전에 [관측 가능한 사실](flutter-observations.md), [기준 호스트 목록](flutter-host-evidence.md)과 [호스트 사례](flutter-host-scenarios.md)를 본다. 정적 검토만 했다. 이번 조사에서 Flutter 호스트를 실행하거나 자원 사용을 측정하지 않았다.

## 실행 대상 구별

| 경로 | 모바일 기기 없이 | 근거 | 한계 |
| --- | --- | --- | --- |
| [Dart 분석기](flutter-index.md) | 가능 | 지정한 구성의 선언, 타입과 소스 범위 | 마운트된 엘리먼트, 배치, 플러그인 응답과 그리기 없음 |
| Dart 단위 테스트 | 순수 로직 가능 | Dart VM의 선택 함수와 데이터 | 일반 Dart VM에 Flutter 엔진 서비스 없음 |
| [위젯 테스트](https://docs.flutter.dev/cookbook/testing/widget/introduction) | 가능 | 공식 테스터에서 선택 앱 코드를 포함한 테스트 커널, 바인딩, 진행한 프레임, 조회 가능한 트리와 기하 | 진입점, 디버그 모드, 테스트 환경과 대체되거나 없는 네이티브 서비스 |
| [데스크톱 앱](https://docs.flutter.dev/platform-integration/desktop) | 조건부 | 별도 Linux, macOS 또는 Windows 빌드, 지원 러너와 플러그인이다. 가능한 공통 Dart 동작을 비교한다. | 데스크톱 창과 플랫폼 분기이며 디스플레이가 필요할 수 있다. 모바일 전용 프로젝트는 빌드되지 않을 수 있다. |
| [통합 테스트](https://docs.flutter.dev/testing/integration-tests) | 여기서는 데스크톱 대상만 | [선택한 대상 실행](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/integration_test_device.dart#L59)과 [통합 바인딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/integration_test/lib/integration_test.dart#L156) | 모바일 통합 테스트에는 모바일 대상이 필요하다. 실제 기기는 독립 검증에 쓴다. |
| 모바일 패키지 | 검사만 가능 | [컴파일 산출물](flutter-builds.md), 식별자, 리소스와 슬라이스 | 테스터가 APK, AAB 또는 IPA를 원본 모바일 앱으로 실행한다는 근거 없음 |

## 기본 위젯 테스트 과정

1. [명령](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L449)은 통합과 위젯 테스트를 구별하고 이 경로에서 [디버그를 강제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L495)한다. [테스트 리소스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L212)는 기본으로 켜져 있다. [네이티브 리소스 훅](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L563)이 위젯 코드보다 먼저 실행될 수 있다. 실행 권한과 격리 범위에 프로젝트 훅, 테스트 설정과 의존성 준비도 포함한다.
2. [테스트 플랫폼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L648)은 명시한 사전 컴파일 테스트 커널을 택하거나 리스너를 생성하고 [테스트 진입점을 컴파일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/test_compiler.dart#L310)한다. 테스트 파일, 리스너 또는 컴파일 입력, 패키지 구성, 앱 가져오기, 재지정과 해시를 기록한다. 말단 생성, 전체 앱 루트 마운트와 앱 시작 호출을 구분한다. 마운트는 초기화, 경로 선택 또는 복원을 우회할 수 있다.
3. 기본 [기기 어댑터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L495)는 [flutter_tester](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L81)를 호스트 프로세스로 시작한다. [엔진 진입점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/testing/tester_main.cc#L582)은 Dart 커널이 필요하다. ICU, 옵션, 백엔드, 패키지 파일, 리소스와 글꼴을 남긴다. [실험적 엔진 방식](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/runner.dart#L605)은 별도 변형이다.

4. [바인딩 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/_binding_io.dart#L19)은 `FLUTTER_TEST`와 이전 초기화에 의존한다. [IO 플랫폼 조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_io.dart#L30)는 디버그 단언 경로에서 해당 키 존재를 확인하며 재지정도 가능하다. 기본 테스터에서 프레임워크는 Android를 보고해도 `dart:io`는 데스크톱 OS를 본다. 상속 테마의 플랫폼, 실제 OS와 엔진을 구별한다.
5. 실행 중인 테스트의 [WidgetTester](https://api.flutter.dev/flutter/flutter_test/WidgetTester-class.html)는 마운트된 객체를 조회할 수 있다. 일반 테스트 결과 보고서만으로 전체 트리와 소스 모델 변환을 얻지 못한다. 추출에는 별도로 허용된 관측자와 독립적으로 기록한 비교 근거가 필요하다.

## 기본 경로 허용 검사

| 제약 | 고정 판본 공식 동작 | 판정과 독립 검사 |
| --- | --- | --- |
| 시간 고정 | [자동 바인딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2591)은 UTC 2015-01-01에서 가상 시계를 시작한다. [pump](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2362)는 예약 작업을 진행한다. [runAsync](https://api.flutter.dev/flutter/flutter_test/WidgetTester/runAsync.html)는 실제 비동기 작업을 수행할 수 있다. | 부분 확인이다. 바인딩 시각, 직접 읽는 실시간과 단조 시계, 아이솔레이트와 플러그인 완료 순서를 비교한다. 통제할 수 없는 의존성이 있으면 거부한다. |
| 난수 | 시드를 주지 않은 생성기, 네이티브 난수원과 다른 아이솔레이트에 프로젝트 전체 시드를 보장할 근거가 없다. | 미확인이다. 새 프로세스에서 같은 시드와 이벤트 순서로 재현하고 시드를 바꿔 의도한 차이만 있는지 확인한다. 테스트 순서 시드는 충분하지 않다. |
| 네트워크 없음 | [기본 HttpClient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/_binding_io.dart#L75)는 400으로 응답한다. 기본 러너는 [로컬 리스너](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L86)를 열고 [루프백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L46)과 [WebSocket](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_platform.dart#L282)으로 연결한다. | 소켓 전면 금지라면 충족하지 못한다. 클라이언트 대체로 프로세스 트리 격리를 입증할 수 없다. 도구 통신까지 포함해 준비와 실행의 격리를 독립 검증해야 한다. 계약이 확정되기 전까지 보류한다. |
| 메모리 | 도구, 컴파일러, 테스터, 아이솔레이트, 리소스와 네이티브 훅이 사용한다. 전체 프로세스 트리 한도는 미입증이다. | 미측정이다. 전체 작업과 프로세스별 최대 사용량을 나눈다. 통제한 한도 초과 후 정리를 확인한다. |
| 제한 시간과 취소 | [기본 테스트 안전 제한](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2348)은 10분이다. [pumpAndSettle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L692)은 기본 100 ms 간격과 별도 바인딩 시계 제한 10분을 쓴다. | 미확인이다. 준비, 시작, 프레임 표본과 종료에 실제 경과 시간 제한이 필요하다. 취소, 늦은 결과 거부와 남은 자식 프로세스가 없는지 본다. |

## 그리기와 모바일 한계

- [러너 옵션](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/test/flutter_tester_device.dart#L110)은 검사 모드와 Impeller 또는 결정적 Skia 소프트웨어 경로를 택하며 테스트 글꼴을 쓰고 자동 리소스 글꼴을 끈다. 실제 경로를 남긴다. 엔진은 [테스트 글꼴을 등록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/common/engine.cc#L186)한다. [옵션 도움말](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/common/switch_defs.h#L194)에는 Ahem이 나온다. [테스트 패밀리 선택](flutter-fonts.md)을 따로 확인한다. 근거 있는 앱 글꼴을 명시적으로 적재해 해시, 글리프 범위, 조판, 대체와 메트릭을 비교한다. [기본 자동 바인딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/binding.dart#L2342)은 그림자를 끈다. 모든 변경을 기록한다.
- 기본 러너에는 모바일 임베더와 [네이티브 플러그인 구현](https://docs.flutter.dev/testing/plugins-in-tests)이 없다. 제공한 채널 결과는 대체 응답으로 표시한다. [테스트 글자 입력](https://api.flutter.dev/flutter/flutter_test/TestTextInput-class.html)은 OS 키보드 조합, 자동 교정이나 네이티브 선택을 입증하지 못한다. 플랫폼 뷰, 외부 텍스처, 시스템 대화상자, 보조 기술, 권한, 예측 뒤로 가기, 실제 글꼴과 기기 합성은 대응하는 원본에서 확인한다.

## 라이선스와 측정 기록

고정 판본 [프레임워크 라이선스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/LICENSE)와 [엔진 라이선스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/LICENSE)는 BSD 3-Clause 조건을 쓴다. 각 문서가 명시한 소스 범위에 한한다. 도구 바이너리, 엔진 의존성, 플러그인, 글꼴, 픽스처와 재배포물은 [프로젝트 기준](../../CONTRIBUTING.md)으로 개별 검사한다. 호스트가 플랫폼 글꼴을 읽었다고 재배포할 수 있다고 가정하지 않는다. 도구 전체 또는 배포의 라이선스 확인은 끝나지 않았다.

요청된 M1 16 GB의 실측값은 이번 조사에 없다. 호스트 OS와 CPU, 도구 해시, 화면 백엔드, 동시성, 리소스 해시와 캐시 상태를 남긴다. 먼저 워커 하나로 초기 준비, 캐시 사용 준비와 반복 실행을 비교한다. 모든 표본, 실시간, CPU 시간, 프로세스 트리 최대 사용량, 제한 시간, 취소 지연과 잔류 프로세스를 기록한다. 소스 탐색, 도구 시작, 컴파일, 첫 유효 프레임, 상호작용, 내보내기와 종료를 나눈다. 표본 수, 기준값과 실패를 포함해 분포를 보고한다. 허용 여부를 판정하기 전에 한도를 정한다.

현재 판본, 상태와 환경에 대해 독립 검증된 결과만 표시된 정적 결과를 대체할 수 있다. [격리와 비교 사례](flutter-host-scenarios.md)를 기본 실행 결정의 차단 항목으로 둔다. 툴킷 이미지는 명시적 검증 전용이다.
