[English](README.md) | [简体中文](README.zh-CN.md) | 한국어

# 기대 항목 추가하기

18개 항목은 `src/seen/` 아래에 파일이 하나씩 있습니다. 6번은 `line_06.rs`의 임시 구현을 교체합니다. 해당 항목의 보조 함수와 테스트도 같은 파일에 둡니다. 18개 파일이 모두 등록되어 있으므로 목록이나 공통 모듈을 수정할 필요가 없습니다.

1. `check`에서 앱은 `check.plan`으로 확인하고 시작 프레임은 `check.baseline(&screens)?`로 정확히 그려진 상태에서 가져옵니다. 종료 시 `Saved`로 파일을 복구합니다. 일회용 앱 복사본에만 저장합니다.
2. 쓰기 전에 `Trace::new(&frame, now()?)`로 기록을 시작합니다. `check.read(&mut trace)?`로 매번 그려진 결과를 확인하고 `check.changed`로 내용이 일치하는 정확한 그림을 확인합니다. 서버 번호나 시간만으로는 판정할 수 없습니다.
3. 기대와 다른 결과는 `check.verdict.wrong`, 검증하지 못한 조건은 `missing`, 근거는 `details`에 기록합니다. 근거를 구할 수 없으면 오류를 반환합니다. 계획의 부하 한도 미만에서 수집한 릴리스 표본 다섯 개에 `times`를 사용합니다. 반드시 실패해야 하는 경우를 테스트합니다.
4. 릴리스 CLI와 뷰어를 빌드한 뒤 저장소 루트에서 선택한 항목을 실행합니다. `DUI_CHROMIUM`은 헤드리스 셸 경로로, `DUI_GPUI_WEB_DIR`은 뷰어 빌드 디렉터리의 절대 경로로 설정합니다.

```sh
cargo test --locked -p dui-live-check
cargo run --locked --release -p dui-live-check -- tools/live-check/plans/shadcn-admin.json --dui target/release/dui --app "$APP" --seen 6
```

항목 번호를 생략하면 18개 모두 실행합니다. 종료 코드 1에는 검증 미완료도 포함됩니다. `--seen`을 생략하면 서버 전송만 확인합니다.

## 저장과 복구 확인

같은 환경에서 의존성을 설치한 로컬 shadcn-admin 복제본으로 다음 명령을 실행합니다.

```sh
target/release/dui-live-check tools/live-check/plans/shadcn-admin.json --dui target/release/dui --app "$APP" --seen --saves
```

크기별로(390×844, 1440×920) 별도의 임시 복사본을 사용합니다. 고유한 제목을 저장하고 구문 오류를 만든 뒤 직전 화면이 유지되면서 오류가 표시된 것을 확인해야 다른 제목으로 저장합니다. GPUI가 완전히 그린 각 화면을 같은 번호의 모델과 대조합니다. 다른 제목, 누락되거나 추가된 화면, 일시적인 빈 화면이 있으면 실패합니다. 뷰어 보고와 모델 내용을 확인하며 픽셀 비교와 지연 시간 판정은 하지 않습니다. 공유 파일 편집, 다시 로드, 연속 저장은 번호별 검사를 따로 실행합니다.
