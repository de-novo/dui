[English](../en/ios-owner-evidence.md) | [简体中文](../zh-CN/ios-owner-evidence.md) | 한국어

# iOS · 상위 문서에서 확인할 수 있는 범위

[탐색 색인](ios-visual-index.md) · [SwiftUI](../evidence/ios/owners/swiftui.tsv) · [UIKit](../evidence/ios/owners/uikit.tsv) · [QuartzCore](../evidence/ios/owners/quartzcore.tsv) · [출처](../evidence/ios/owners/sources.tsv) · [대체 선언](../evidence/ios/owners/alternatives.tsv) · [멤버 근거](ios-screen-members.md)

**상위 타입의 버전을 멤버에 그대로 쓰면 안 된다.** [`UIButton`](https://developer.apple.com/documentation/uikit/uibutton)은 iOS 2.0을, [구성 속성](ios-control-inputs.md)은 15.0을 표시한다. Objective-C 생성자 `buttonWithConfiguration:primaryAction:`는 같은 소유자의 대체 주제 목록에 있다. 제목, 동작이나 강조를 확인하기 전에 실제 멤버, 언어와 빌드 대상을 찾는다.

## 경로 16,251개 재대조

2026-12-29의 [고정한 색인](https://github.com/de-novo/dui/blob/3d72595715457a6501f95c87743de2152b3d06e6/docs/evidence/ios/navigation/indexes.tsv)에서 기존 응답이 없던 경로로 시작한다. [`9a4c69bcd`](https://github.com/de-novo/dui/tree/9a4c69bcd33d303fee9818c57b6e9e1d4e52cd01)에서 원래 수치를 유지한다. 기존 응답 4,976개, [컨트롤 검토](ios-control-inputs.md)에서 추가된 51개, 소유자·구역·중첩 문서 1,928개를 쓴다. 선택한 1,930개 중 두 문서는 컨트롤 검토에 이미 있었다. 서로 다른 응답은 6,955개다.

| `evidence` | SwiftUI | UIKit | QuartzCore | 합계 | 근거 한계 |
| --- | --- | --- | --- | --- | --- |
| `response` | 776 | 1,124 | 78 | 1,978 | 경로 자체의 응답이다. 자체 플랫폼 항목을 읽는다. |
| `main` | 4,256 | 2,177 | 43 | 6,476 | 대조한 구역에서 기본 주제 목록에만 있다. 기본 언어 자체가 Objective-C일 수 있다. |
| `override` | 0 | 483 | 24 | 507 | 대체 주제 목록에만 있다. 언어별 선택자를 확인한다. |
| `both` | 2 | 6,529 | 370 | 6,901 | 두 목록에서 같은 경로로 연결된다. 언어별 위치를 유지한다. |
| `reference` | 61 | 29 | 2 | 92 | 참조 사전에만 있다. 심볼이나 선택된 구현까지 추적한다. |
| `index` | 265 | 32 | 0 | 297 | 탐색 색인만 있다. iOS 적용이나 API 판정은 없다. |
| 합계 | 5,360 | 10,374 | 517 | 16,251 | 정확한 경로별로 한 번씩 센다. |

응답 1,978개 중 1,447개는 iOS 도입 버전이 있고 162개는 버전 없이 iOS가 표시된다. 172개는 다른 플랫폼만 표시하고 197개는 플랫폼 목록이 없다. 직접 응답이 없고 구역 근거가 있는 경로 13,884개는 21,438곳에 나온다. 응답이 있는 경로의 위치까지 합치면 24,459곳이다. 다른 타입의 멤버를 참조할 수 있으므로 실제 수신 타입과 오버로드는 확인 전까지 미결이다.

## 실제 화면 선택

`review`로 조사 대상을 고른다. 다음에 무엇을 확인할지 정한 값이다. 같은 근거도 프로젝트마다 다른 화면으로 이어질 수 있다. 모든 행에 [구역 검증 23가지](ios-visual-index.md)를 참조한다.

| `review` | 경로 | 첫 판단 |
| --- | --- | --- |
| `receipt` | 1,978 | 실제 역할, 플랫폼과 버전을 읽는다. 구역이나 프로토콜은 여러 컨트롤로 연결될 수 있다. |
| `screen` | 11,486 | 잠재 입력을 먼저 살핀다. 사례를 세기 전 프로젝트에 연결한다. 상태 설정이 이후 배치, 접근성이나 다음 이벤트에 영향을 줄 수 있다. |
| `legacy` | 770 | 소속 위치에 사용 중단 표기가 있다. 실제 호출, 배포 대상과 대체 항목을 확인한 뒤 표시를 대조한다. |
| `other-owner` · `other-host` | 590 · 289 | iOS 확장이나 공유 대상을 확인한다. iOS가 없는 상위 타입, 데스크톱·몰입형·도구 구역은 별도로 적용 근거가 필요하다. |
| `conditional` · `keyboard-code` | 433 · 181 | 생명주기, 데이터 전달, 저장이나 하드웨어는 구체적인 효과까지만 추적한다. 키에 연결된 실제 명령과 대상을 기록한다. 기기 서비스 목록은 만들지 않는다. |
| `type-support` · `guide` | 293 · 231 | 타입이나 매크로는 프로젝트 공식 도구 체인으로 확인한다. 예제나 글은 실행 가능한 입력을 찾고 시각 결과를 검증한다. |

탐색에만 있는 297개는 다른 호스트나 도구 265개, 기존 항목 15개, 조건부 기기 입력 8개, 가이드 8개와 타입 의존성 1개다. `screen`에는 SwiftUI 3,377개, UIKit 7,736개, QuartzCore 373개 경로가 있다. 70개는 구역 항목 없이 참조만 있다. 기본값, 범위나 가용성은 개별 문서를 확인한 뒤 적용한다.

## 연결된 대체 선언을 끝까지 확인하기

응답 6,955개에서 `otherDeclarations`를 따라 새 대상이 없을 때까지 확인한다. [연결 1,871개](../evidence/ios/owners/alternatives.tsv)는 서로 다른 대상 585개로 이어진다. 탐색 색인에 9개, 기존 근거에 추가 386개가 있었다. 다음 2번의 대조로 189개와 1개를 더 찾았다. 추가 대상 190개 중 179개는 iOS가 표시된다.

190개 중 189개의 `sameForm`은 외부 식별자가 `::OverloadGroup`으로 끝나는 그룹을 가리킨다. 접미사를 뺀 식별자, 표시 선언, 제목, iOS 도입과 사용 중단 버전이 일치한다. 두 식별자를 보존한다. iOS 27을 표시한 추가 경로 12개도 [이미 센 형식](ios-versioned-controls.md)과 일치한다. 이를 별도 동작으로 세면 같은 표시 선언을 중복 계산한다.

| 출처 | 한 가지 차이 확인 |
| --- | --- |
| [`IO1225`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29) → [`IX034`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29-3iqmu) → [`IX035`](https://developer.apple.com/documentation/swiftui/layout/explicitalignment%28of:in:proposal:subviews:cache:%29-8ofeu) | 원점이 0이 아닌 부모 안에 사용자 레이아웃을 둔다. 그룹과 마지막 링크에는 수평 가이드, 중간 링크에는 수직 가이드가 있다. 두 형식은 16.0이다. 먼저 수직 위치만, 다음에는 수평 위치만 바꾼다. 해당 축의 부모 내 배치와 자식 사이 상대 위치 유지를 비교한다. `nil`과 명시적 영점을 대조하고 글자를 키워 다시 잰다. |
| [`IO4169ov4.1`](https://developer.apple.com/documentation/uikit/uibutton) | 구성과 기본 동작이 있는 Objective-C 버튼으로 시작한다. 구성을 바꾸고 비활성화한 뒤 복원한다. 실제 수신자, 제목, 이미지, 적용 색조, 활성과 동작 전달을 Swift 사례와 대조한다. 두 진입 경로로 화면 컨트롤이 중복되지 않는지 본다. |
| [`IS22`](ios-input-relationships.md) · [Apple](https://developer.apple.com/documentation/updates/swiftui) | [2023-06 제스처 기록](../evidence/ios/owners/updates.tsv)은 확대와 회전의 속도 정보 제공을 확인한다. 정확한 멤버 선언, 타입, 단위와 표본 시점은 미결이다. 이동 거리를 고정하고 속도를 바꾼다. 최종 변환, 취소와 이어지는 동작을 따로 확인한다. 위치 일치로 속도를 검증할 수 없다. |

## 항목 재검사

[출처 표](../evidence/ios/owners/sources.tsv)에서 `IO`는 보존한 응답, `platformEntry`는 자체 iOS 정보다. `nearestOwner`는 슬래시 경로의 가장 가까운 보존 상위 항목이다. `ownerEntry`는 그 문서 값이다. `listed`는 iOS 도입 버전 미표기, `other`는 목록에 iOS 없음, `no-platforms`는 목록 없음이다. `-`는 해당 필드의 값 부재다. `IX`는 추가 대체 선언이다. `https://developer.apple.com/tutorials/data/documentation/` 뒤에 `topic`과 `.json`을 붙여 SHA-256을 확인한다.

`sections`는 출처 ID, 언어(`s` Swift 또는 `o` Objective-C), 목록(`m` 기본 또는 `variantOverrides`의 대체 `v`), 1부터 시작하는 구역과 항목 순서로 읽는다. `reference`는 해당 응답의 참조를 직접 본다. 정적 단서다. [실행, 모델 변환과 두 렌더러](mobile-comparison.md)는 별도 근거가 필요하다. 앱은 실행하지 않았다.
