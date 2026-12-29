[English](../en/flutter-registry-cases.md) | [简体中文](../zh-CN/flutter-registry-cases.md) | 한국어

# Flutter 등록 경로 대조 시나리오

[등록 입력](flutter-registry.md) · [표 사용법](flutter-registry-fields.md) · [읽기와 쓰기](flutter-registry-access.md) · [필드 경로](flutter-registry-storage.md) · [타입 변경](flutter-registry-values.md) · [모델 쓰기](flutter-registry-writes.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[등록 입력](flutter-registry.md)에 대한 검증 제안이다. 프로젝트, SDK, 로케일, 글꼴 바이트, 크기, 픽셀 비율, 시간을 고정한다. 단계마다 입력 하나만 바꾼다. 소스 연결, 호스트 관측, 모델 사실, GPUI 출력, [독립 대조](flutter-evidence.md)를 분리해 저장한다. 여기의 로컬 ID는 [시나리오 색인](flutter-scenario-index.md)을 보완한다. 여기서 실행한 사례는 없다.

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| RGP01 | `caretWidth` · `fr0139` · `fr0207` · `fr1982` · `fr2267` · `fr2759` · `fr3203` | 서로 다른 소유 타입에 같은 너비를 둔다. 한 번에 한 타입의 명시값만 뺀다. `dv121`은 선언된 곳에서만 확인한다. 픽셀이 같아도 소유 타입과 인자 위치가 맞아야 한다. |
| RGP02 | `fs04330` · `rx07673` · `rx07674` | [빌드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L216) 전과 마운트 후를 비교한다. 포커스, 비활성, 재활성 뒤 너비만 바꾼다. 입력, 빌더 캡처, 실제 커서, 깜박임 단계와 선택을 나눈다. |
| RGP03 | `fr2593` · `fs05107` · `fs04727` · `fs04728` | [공개 팩토리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1586), 선택한 [모바일 대상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L24), 제외 대안을 구분한다. 로컬 사례의 배율을 바꾼다. 다른 파일에 출처가 붙은 관측은 거부한다. |
| RGP04 | `fr3519` · `fr3520` · `fr3674` | [`RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6544)에서 기본 배율기, 예전 배율만, 비선형 배율기만 주는 경우를 대조한다. 두 비기본값을 함께 주어 단언을 확인한다. 단일 비율을 쓰기 전 글자 크기 `12`와 `24`를 따로 대조한다. |
| RGP05 | `sdk38812.55` · `rx10809` · `rx17509` | [`Semantics.onTap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871)을 켜고 끈다. `sdk33553`과 `u556:4278C29`를 따로 추적한다. 병합된 의미 노드와 명시적 접근성 동작을 확인한다. 포인터 탭과 캡처 후 호출되지 않은 콜백을 구분한다. |
| RGP06 | `fr2345` · `fr0946` | 테마 래퍼를 같은 내용의 데이터로 교체한 뒤 테두리 하나를 바꾼다. 구성요소 재정의와 상속값을 대조한다. 이름만 보고 `InputDecorationThemeData` 대신 `InputDecoration`을 쓰지 않는다. |
| RGP07 | `fr3489` · `fr3481` | 손잡이와 트랙 반지름을 다르게 둔다. 트랙이 보일 때 끌고 놓는다. 모서리별 대상 부분을 기록한다. 두 부분을 합친 경계만 대조한 근거는 표시한다. |
| RGP08 | `fr2273` · `ra185` · `ra186` | 합성 문자열로 `obscureText`를 끄고 켰다가 다시 끈다. 마스킹 표시, 접근성 노출, 선택된 마스크 해제를 확인한다. 쓰기 생략과 조건 누락을 구분한다. |
| RGP09 | `fr2921` · `sdk31448.1` | [대입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617) 뒤 전달 행렬을 변경한 다음 다시 대입한다. 복사, 그리기와 접근성 갱신 요청을 따로 관측한다. 판정 좌표 변환이 불명확하면 미검증으로 둔다. |
| RGP10 | `fr2813` · `fr2914` | 치수를 유지한 채 이미지 바이트를 바꾸고 바이트가 없는 경우를 대조한다. 별도로 표의 장식을 지운다. 리소스 부재와 `eachRow` 의존 관계를 다르게 기록한다. |
