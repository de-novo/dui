[English](../en/platform-inventory.md) | [简体中文](../zh-CN/platform-inventory.md) | 한국어

# 플랫폼 목록

데모 사용 여부와 무관하게 [참조 자료](../../scripts/platforms/sources.json)로 수집 범위를 정한다. 선택 사항인 스냅샷 생성에는 Python 3.10 이상, Xcode SDK 26.5와 Cargo 캐시의 GPUI 0.3.0이 필요하다. 기존 입력은 건너뛴다. 최신 자료를 받으려면 새 디렉터리를 사용한다. SDK 자료는 로컬에 보관한다.

```sh
python3 scripts/platforms/snapshot.py target/sdk-inputs
python3 scripts/platforms/catalog.py target/sdk-inputs target/platforms
python3 -B scripts/platforms/test_catalog.py
node --test scripts/platforms/convert.test.mjs scripts/support-matrix.test.mts
```

오프라인 단계에서 Webref·Chromium 자료와 SDK 스냅샷을 합쳐 출처별 해시, 후보 목록, [변환 규칙](../../rules/input/native.v1.json) 보고서를 생성한다. 후보에는 메서드, 오버로드, 화면 표시와 무관한 API도 포함된다. 수집 범위는 제한적이다. Apple은 플랫폼별 모듈 4개를 대상으로 iOS 공개 심볼 그래프와 macOS 선언을 읽는다. Compose는 모듈 9개, Qt와 WinUI는 타입 색인과 일부 기본 타입 멤버를 수집한다. 이름이 누락돼도 미지원이라고 단정할 수 없다. 마크업, 어노테이션과 SDK 변경이 추출에 영향을 줄 수 있다.

`unchecked`는 미판정, `unmapped`는 측정된 CSS 중 대응이 없는 항목이다. 네이티브 규칙에는 허용하는 값 형식이 지정돼 있다. 렌더러별 분수는 해당 개념의 [기존 모델 테스트](support-matrix.md) 중 지원하는 항목의 비율이다. 빈칸은 기록된 테스트가 없다는 뜻이다. 이 수치로 앱 실행 여부나 픽셀 일치도를 판단할 수 없다.

`concepts.csv`의 한 행은 dui 스타일 속성 하나다. 입력 열에는 CSS 간접 적용을 포함한 경로가, 렌더러 열에는 등록 테스트 중 지원하는 건수의 비율이 나온다. 빈칸은 기록이 없다는 뜻이다. `concept-inputs.csv`에서 각 연결을 원본 선언까지 추적한다. 후보 하나가 여러 속성에 영향을 줄 수 있다. 후보 ID는 플랫폼, 종류, 경로, 선언 식별자, 출처 파일을 해시하므로 이 값이 바뀌면 다시 확인한다. 구현 이슈는 공통 모델 개념별로 묶는다. 미판정 후보는 근거가 확인될 때까지 별도로 관리한다.

## 오프라인 변환

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node scripts/platforms/convert.mjs < facts.json
```

Android 명령은 UTF-8 레이아웃 XML의 계층, 미대응 속성, 원문 범위를 보존한다. 등록된 필드의 리소스 참조는 미확정으로 남긴다. 두 번째 명령은 요소 하나의 입력 배열을 순서대로 받는다. 각 입력은 플랫폼, 소속이 명시된 경로, 값, 선택적 단위와 [스타일 출처](source-model.md)인 `from`을 제공한다. 길이는 확인된 모델 단위로, 색상은 RGBA 4바이트로 전달한다. 미확정 입력에는 원문과 이유가 남는다. 두 명령은 선언 조각을 스키마로 검증한다. 기본 매핑 경로에는 연결되지 않았으며 네이티브 레이아웃, 캐스케이드, 수정자 순서와 렌더링은 검증하지 않는다.

CSS `word-spacing`과 Flutter `painting.TextStyle.wordSpacing`은 모델의 `wordSpacing`에 연결된다. 웹은 `normal`과 음수를 포함한 길이를 지원하며 백분율은 미확정으로 남긴다. Flutter 오프라인 변환에는 `dp` 단위를 명시해야 한다. GPUI는 공백 처리 후 줄 너비를 측정할 때와 글리프를 배치할 때 모두 단어 구분자에 간격을 적용한다.
