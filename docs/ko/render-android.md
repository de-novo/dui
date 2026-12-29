> 선택적 비교 검증용 문서다. 기본 뷰어는 GPUI를 사용한다. [실행 계약](roadmap.md)을 따른다.

[English](../en/render-android.md) | [简体中文](../zh-CN/render-android.md) | 한국어

> **오래된 번역 안내**: 영어판에 Android shared-layout rollout 세부 내용이 추가되었지만 이 번역은 아직 동기화되지 않았다. [영어 원문](../en/render-android.md)을 기준으로 한다.

# Android 렌더 어댑터

`adapters/render-android/`는 플랫폼 id `android`를 위한 어댑터 스캐폴드다. 버전 관리된 소스 모델을 읽어 Jetpack Compose로 그린다. Android 소스 코드에서 모델을 추출하지는 않는다.

## 상태

> 아래 수치는 당시 1,453개 셀의 실행 기록이다. `68fb2fd41`의 [열 비교](android-host.md#column)에서 전체는 1,648개이며 지원 키 217개는 그대로다. 저장된 예제는 여전히 1,453개를 다룬다. 이 선택적 렌더러와 Android 앱 실행은 구분한다.

Android 에뮬레이터에서 네이티브 Compose layout으로 공식 렌더러 증명을 실행했다. **1,453개 셀 중 217개가 supported**다. style 셀 1,428개 중 211개, `when` 셀 5개 전부, `node.layer` 셀 1개가 지원된다. role과 motion 셀은 증명되지 않았다. 나머지 1,236개는 완전한 네이티브 layout 의미 프로브가 아직 구현되지 않아 unsupported다.

측정한 렌더러 환경은 `dui-compose-api37` AVD, 에뮬레이터 device `emu64a16k`, 모델 `sdk_gphone16k_arm64`, Android 17/API 37 `arm64-v8a`다. 물리 패널은 density 420의 1080x2400이고, 캡처 viewport는 density override 160(배율 1.0)의 390x844와 1440x920이다. font scale은 1.0이며 `sp` 셀에는 1.3도 사용한다. 캡처 결과물과 `proof-report.json`은 `adapters/render-android/build/captures/` 아래에 생성되며 커밋하지 않는다.

## 구성

| 경로 | 목적 |
|---|---|
| `tools/cells.py` | `schemas/source-model.v1.schema.json`과 모델 검증기의 답(`adapters/render-web/model-validator/acceptance.py`)에서 전체 셀 목록을 파생한다. 목록은 모델과 함께 늘어나며, 커밋된 열에는 셀 1,648개가 있다. |
| `tools/generate_fixtures.py` | 셀마다 독립적으로 지정할 수 있는 컴포넌트를 담은 schema-v1 모델 하나인 `fixtures/cells.json`과 `fixtures/expectations.json`을 쓴다. |
| `tools/generate_column.py` | 정직한 bootstrap 열을 쓰고 파생된 셀 목록과 동기화되는지 확인한다. |
| `tools/model-validator/` | `dui_core::source_model::SourceModel::from_json`으로 픽스처를 검증하는 작은 Rust 명령이다. 자체 workspace 표와 lock 파일을 가진다. |
| `app/` | Gradle Android 프로젝트다. `MainActivity`는 intent extra에서 모델 경로와 컴포넌트 id를 읽는다. Compose 렌더러는 선언, 토큰, 조건, 길이, flex/grid류 배치, 페인트 순서, 텍스트, transform, 결정적 motion 입력을 해석한다. 이 구현은 스캐폴드이며 지원 증명이 아니다. |
| `tools/check.py` | 열과 픽스처를 검증한 뒤 부팅 볼륨 여유가 20 GiB 미만이면 무거운 증명을 거부한다. 디스크와 부팅된 에뮬레이터가 있으면 APK를 빌드하고 설치하고 캡처 루프를 실행한다. 의미 프로브 구현은 하네스에 명시되어 있다. PNG 존재는 절대 증명이 아니다. |
| `rules/render/android.json` | 플랫폼 열이다. 플랫폼 차이는 `dui-core`의 분기가 아니라 여기 데이터로 둔다. |

## Schema v1 페인팅 따라잡기

Compose 렌더러는 추가된 schema-v1 페인팅 필드를 직접 소비한다:

- 고유 `svg` 요소는 명시적 크기 선언이 없을 때 고유 뷰포트 크기를 유지하고, `viewBox` 내용을 해당 뷰포트에 맞게 scale하며, bounded `path`, `circle`, `ellipse`, `line`, `polygon`, `polyline`, `rect` 기하를 그린다. 지원하지 않는 SVG 페인트나 기하는 렌더링하지 않고 unresolved-property marker를 유지한다;
- placeholder 노드는 추가된 `subject`를 짧은 레이블로 우선 사용하고 없으면 `placeholder`로 fallback한다. placeholder의 fill, border, hatch, glyph, ink 색상은 명시적 호출자 scheme, 확장 문서 scheme, light 순서를 따른다;
- `fillLayers`는 `drawBehind`에서 bottom-to-top 레이어 순서로 그린다. solid fill, 반복하지 않는 linear gradient, bounded circular 또는 centered farthest-corner elliptical radial gradient, conic gradient는 Compose shader로 매핑한다. Compose가 표현할 수 있는 경우 정확한 tile 크기, 정렬 위치, `repeat`/`noRepeat`, border/padding/content origin 및 clip box를 적용한다.

Compose에는 임의 shader paint에 대한 정확한 일반 반복 또는 space/round tile 모드가 없고, cover/contain sizing에 필요한 intrinsic gradient ratio가 없으며, expanded-model 렌더러에는 project 또는 URL image reference의 오프라인 이미지 바이트가 없다. 이러한 입력은 근사하지 않는다. 레이어는 렌더링하지 않고 소유 요소는 dashed unresolved-property outline과 count badge를 유지한다.

## 보조 정렬 (`Secondary alignment`)

`adapters/render-android`는 지원하지 않는 키워드를 위장하지 않고 두 렌더링 모드 모두에서 `justifyItems`, `justifySelf`, `alignSelf`, `alignContent`를 구현한다:

- **Shared-layout 모드(`SharedLayout.kt`)**: `justifyItems`(`start`, `center`, `end`, `stretch`), `justifySelf`(`auto`, `start`, `center`, `end`, `stretch`), `alignSelf`(`auto`, `start`, `center`, `end`, `stretch`), `alignContent`(`start`, `center`, `end`, `stretch`, `spaceBetween`, `spaceAround`, `spaceEvenly`)에 대해 미리 계산된 `dui-layout` 기하를 그대로 그린다.
- **네이티브 Compose 모드(`Native.kt`, `SecondaryAlignment.kt`)**: `justifyItems`와 `justifySelf`는 `GridContent` 셀 `Box` 정렬(및 `block` `Column` 가로 정렬)로, `alignSelf`는 `RowScope`/`ColumnScope` `Modifier.align`과 `DuiFlexLayout`/`GridContent` 개별 자식 배치로, `alignContent`는 `DuiFlexLayout` 교차축 줄 분배(`start`, `center`, `end`, `stretch`, `spaceBetween`, `spaceAround`, `spaceEvenly`)로 매핑한다.
- **명시적 미지원 / fallback 마커**: 네 속성의 `baseline`(`style.justifyItems=baseline`, `style.justifySelf=baseline`, `style.alignSelf=baseline`, `style.alignContent=baseline`), 알 수 없는 키워드, 비키워드 값, 비 flex 컨테이너(`grid` 등)의 네이티브 `alignContent`, `overlay` 컨테이너의 네이티브 `justifyItems`는 `unrenderable` 이슈를 보고한다(`rules/render/android.json`에서 `baseline`은 `platform-lacks`). `unresolved` 선언은 그대로 `unresolved`로 유지된다.
- **증명 상태**: `fixtures/cells.json`의 픽스처와 `tools/check.py`의 픽셀 assertion이 구현된 모든 보조 정렬 값을 격리 검증하며, Android 에뮬레이터 캡처로 증명되기 전까지 `rules/render/android.json`에서는 `no-official-renderer-proof`로 유지된다.

## 명령

```sh
python3 adapters/render-android/tools/cells.py
python3 adapters/render-android/tools/generate_fixtures.py --check
python3 adapters/render-android/tools/check.py --structure-only
python3 adapters/render-android/tools/check.py
```

전체 명령은 열에 기록된 check 문자열이다. 먼저 구조 검사를 수행한다. 디스크 하한을 만족하지 않으면 `no-official-renderer-proof`로 멈춘다.

작은 검증기를 빌드한 뒤 dui-core 검증 바이너리를 쓰려면:

```sh
cargo build --locked --manifest-path adapters/render-android/tools/model-validator/Cargo.toml
DUI_MODEL_VALIDATOR=adapters/render-android/tools/model-validator/target/debug/dui-render-android-model-validator \
  python3 adapters/render-android/tools/check.py --structure-only
```

## 증명 뒤에 기록할 렌더러 환경

통과한 증명은 실제 환경을 `rules/render/android.json`과 pull request에 기록해야 한다: Android OS와 API 레벨, SDK build-tools, Kotlin, Android Gradle Plugin, Compose BOM, 에뮬레이터 이미지, 기기 정의, density, 캡처 scale factor, font scale. `sp` 증명은 font scale 1과 1이 아닌 값에서의 캡처를 요구한다. 캡처는 `adb exec-out screencap -p`를 쓴다. 이것은 명시적 픽셀 검증 경로이며 기본 경로 fallback이 아니다.

## 알려진 source-model 검증기 경계

파생된 공통 규칙 셀 네 개는 현재 검증되는 픽스처로 표현할 수 없다:

- `style.gridTemplateColumns=inherit`
- `style.gridTemplateRows=inherit`
- `style.transform=inherit`
- `style.fillLayers=inherit`

설계 규칙은 `inherit`이 모든 속성에 허용된다고 말한다. 병합된 `accepts` 구현은 두 grid track 속성, `transform`, `fillLayers`에서 `inherit` 키워드를 허용하지 않은 채 early return한다. 이 플랫폼 스레드는 `crates/`를 고칠 수 없으므로 생성기는 이 네 대상 선언을 픽스처에서 빼고 셀은 미지원으로 둔다. 이것은 이 PR 밖에서 해결해야 할 코어 검증기 불일치이며 어댑터가 숨기지 않는다.

## 증명 원칙

셀은 다음이 모두 참일 때만 `supported`로 바꿀 수 있다:

1. 픽스처가 `dui-core`를 통해 dui source model v1로 검증된다;
2. 어댑터가 Android 에뮬레이터의 Jetpack Compose로 그린다;
3. 캡처가 `adb exec-out screencap -p`로 그 에뮬레이터에서 나온다;
4. 의미 문장에서 파생한 자동 assertion이 통과한다. RGB 채널 허용 차이는 최대 2이고 기하학은 캡처 scale에서 정확해야 한다;
5. 열이 mapping, fixture, 정확한 check 명령을 기록한다.

에이전트 주장, 분석 표, PNG 존재, placeholder 수, JSON 트리, `dui model` 종료 상태, 비슷해 보이는 스크린샷은 증거가 아니다.
