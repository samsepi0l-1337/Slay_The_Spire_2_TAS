# AGENTS.md

## Communication

- 한국어로 짧게 답한다. 결과 먼저, 근거는 로그/응답 코드/실패 값 중심으로만 쓴다.
- 추측하지 않는다. 불확실하면 확인하고, 확인 못 한 내용은 확인 못 했다고 말한다.
- tool first. 긴 설명보다 실행, 검증, 결과를 우선한다.

## Work Rules

- 단일 사용 추상화, 미래 확장용 추상화, 의미 없는 wrapper는 만들지 않는다.
- 큰 함수에는 분기를 계속 쌓지 않는다.
- Functional Programming, SOLID, DRY, KISS, YAGNI, Clean Code principles, TDD를 따른다.
- 파일을 하나하나 생성하지 말고, 명령어를 사용 가능한 것은 사용해서 작업한다.
- test 진행후 전체 파일을 검토하여 누락된 부분이 있는지 확인한다.
- 작업이 끝나면 PR commit & push 한다.
- windows ssh 연결을 사용하여 테스트를 진행한다.

## Documentation

- 수정하거나 작성하기 전에 관련 영역 문서를 먼저 확인한다.
- 카드 가치를 직접 코딩하지 않는다.

## Project

- PR comment에는 `@codex review`, 검토할 사항, 문제, 원인, 수정 범위, 검증 결과, UI 변경 시 스크린샷을 포함한다.
