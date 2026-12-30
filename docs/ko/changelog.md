# 변경 이력 (Changelog)

[English](../../CHANGELOG.md) | 한국어 | [简体中文](../zh-CN/changelog.md)

이 프로젝트의 주요 변경 사항을 기록합니다.
형식은 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)를 따르며, 버전은 [Semantic Versioning](https://semver.org/spec/v2.0.0.html)을 준수합니다.

## [Unreleased] — v0.0.1

- `dialog` 안에 다른 `dialog`가 있거나, 두 `dialog`의 화면 이름이 같아지거나, 읽을 수 없는 스타일시트(없는 파일의 `@import`, HTTP·HTTPS가 아닌 주소)가 있어도 정적 HTML 사이트를 더 이상 거부하지 않습니다. 그런 스타일시트는 이유와 함께 읽지 못한 것으로 표시합니다. `rel="STYLESHEET"`도 `rel="stylesheet"`와 똑같이 읽습니다.
- 그래픽 카드가 없는 경우처럼 프레임 하나가 오래 걸리는 컴퓨터에서 지도의 마지막 화면들이 더 적은 프레임 만에 정확한 그림을 갖게 됩니다.
- `/orders/:id`처럼 경로에 매개변수가 있는 화면을 이제 컴포넌트 이름이 아니라 그 경로로 표시하고, `dui desktop`도 이 화면을 그립니다. 예전에 저장한 실행도 같은 방식으로 읽으며 댓글도 따라옵니다. 한 실행에서 두 화면의 이름이 같으면 예전 그대로 둡니다. 브라우저 뷰어에서 이런 화면에 저장한 값 세트는 새 경로에 나타나지 않습니다.
- 모든 화면을 담은 저장된 지도에 이제 재생이 화면을 떠난 곳을 상태, 단계, 요소와 함께 남깁니다. 두 뷰어는 카드가 그 상태를 보여 줄 때 그 링크를 관측된 것으로 표시하고, 아니면 상세 정보에 상태 이름을 표시합니다. 예전에 저장한 지도는 전과 같이 읽습니다. 추가하려면 `dui expand`를 다시 실행하세요.
- 컨테이너 쿼리나 스스로 크기를 정하는 차트처럼 페이지의 일부를 결정하는 크기나 위치를 dui가 증명하지 못하면 이제 카드에 "Page may be incomplete"를 표시합니다. 이유는 두 뷰어의 검사 패널에 있습니다.

[Unreleased]: https://github.com/de-novo/dui/commits/main
