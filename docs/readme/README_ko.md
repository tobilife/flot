<div align="center">

[English](../../README.md) · **한국어** · [中文](README_zh.md) · [日本語](README_ja.md)

# flot

### 테스트가 변경을 잡아내는가?

**에이전트는 변경을 테스트했다고 말합니다. `flot gate`는 그 말을 확인하고, 영수증을 남깁니다.**

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](../../LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](../../Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](#지원-범위)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](../mcp.md)

<code>cargo install flot-cli</code>

최신 릴리스 **0.7.5**: 스키마타가 Rust 변경이 있는 모듈의 테스트를 먼저 돌리고, 그 테스트가 놓친 뮤턴트에 대해서만 전체 테스트를 돌립니다(자기 테스트가 있는 파일의 한 줄 변경: 33.6초 → 3.0초). PIT는 `javap`가 정적 초기화를 보여 주는 곳에서만 두 번째로 실행됩니다. [공개 프로젝트의 머지된 변경 100개](../case-studies.md#100-merged-changes-as-they-came)를 골라내지 않고 판정했고, 0.7.4로 다시 판정했습니다 · [변경 기록](../../CHANGELOG.md)

</div>

---

## 무엇을 하는가

테스트는 코드가 무엇을 하든 통과할 수 있습니다. `flot gate`는 커밋이 바꾼
코드에 작은 변경(뮤턴트)을 만들고, 각각에 대해 테스트를 돌려, 모든 뮤턴트에서
어떤 테스트가 실패할 때만 통과시킵니다. 이미 쓰고 있을 뮤테이션 테스트
도구(cargo-mutants, StrykerJS, mutmut, gremlins, PIT)를 실행할 뿐 대체하지
않습니다. flot은 그 위에서 도구들이 찾은 것을 머지 판단의 근거가 되는 하나의
판정으로 바꾸는 층입니다.

에이전트가 `is_adult(age) -> bool`을 커밋하면서 `is_adult(30)`만 확인하는
테스트를 붙였습니다:

```text
$ flot gate
gate  HEAD c0f66b89390d since it left main at 230a34d0e893, budget 3600 s, output /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680
diff  3 mutants in 1 file
building  3 mutants as schemata
baseline  the tests run unmutated on the schemata
mutants  1/3 on the schemata, 1 caught
mutants  3/3 on the schemata, 2 caught
cargo-mutants  1 mutant, the tests unmutated first
cargo-mutants  1/1
FAIL  3 mutants, 2 caught, 1 missed  (HEAD c0f66b89390d since it left main at 230a34d0e893)
  - 1 of 3 mutants no test catches

src/lib.rs:3: replace is_adult -> bool with true
    -    age >= 18
    +    true /* ~ changed by cargo-mutants ~ */
  no test catches this mutation

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680/receipt.json  (unsigned)
next  write or tighten a test that fails on each mutation above and passes on the code as committed, and commit it
      a mutant no test can tell apart from the code is a person's to allow: flot gate allow /home/tobilife/.local/state/flot/gate/19230cfeabd7/c0f66b89390d-1796369107680/receipt.json 'src/lib.rs:3: replace is_adult -> bool with true' --reason '…'
```

종료 코드는 1입니다. 에이전트가 17과 18을 테스트하고 커밋하면 gate가 통과합니다:

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

## 설치와 실행

```bash
cargo install flot-cli                  # 명령은 flot
cargo install --locked cargo-mutants    # Rust의 테스트 도구
flot gate                               # HEAD가 main을 떠난 지점 이후
flot gate --base origin/develop         # 다른 브랜치나 커밋 이후
```

먼저 커밋하세요. HEAD에 없는 변경이 작업 트리에 있으면 `ERROR`입니다. 미리
빌드된 바이너리는 [릴리스 페이지](https://github.com/tobilife/flot/releases/latest)에
있습니다. 언어별로 설치할 것은 [게이트](../gate.md#what-it-judges) 문서에 있습니다.

pull request에서는 action이 gate를 돌리고, 정책을 base 브랜치의 것으로 읽고,
어떤 테스트도 뮤턴트를 잡지 못한 줄마다 코멘트를 답니다:

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # HEAD가 base를 떠난 지점
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml   # 선택
```

## 결과 읽기

| 종료 코드 | 판정 | 뜻 | 할 일 |
|---|---|---|---|
| `0` | `PASS` | 바뀐 코드의 뮤턴트 중 빌드된 모든 것에서 어떤 테스트가 실패했다 | 머지 |
| `1` | `FAIL` | 어떤 테스트도 잡지 못한 뮤턴트가 있다. 각각 diff와 함께 출력된다 | 그 뮤턴트에서 실패하는 테스트를 쓰거나, 어떤 테스트로도 코드와 구분할 수 없다면 사람이 허용한다 |
| `2` | `UNPROVEN` | 테스트가 변경을 잡는다는 근거가 없다: 뮤턴트가 없거나, 삭제뿐이거나, 빌드 파일이 바뀌었거나, 테스트 도구가 없는 언어이거나, 예산이 바닥났다 | 사유에 적힌 것을 사람이 직접 검토한다 |
| `3` | `ERROR` | 판정할 수 없었다: 변경 전 코드에서 테스트가 실패하거나, 커밋하지 않은 변경이 있거나, 테스트 도구가 설치되지 않았다 | 메시지가 말하는 대로 한다 |

판정 아래의 `left out`은 테스트, 옮긴 코드, 주석, 서식으로 판단한 파일을,
`other`는 판정하는 언어가 아닌 파일을 나열합니다. 둘 다 판정에 들어가지 않으니
diff를 읽듯이 읽으세요([보지 못하는 것](../trust.md#what-it-does-not-see)).

action에서 기본으로 job을 실패시키는 것은 `FAIL`과 `ERROR`뿐입니다
(`fail-on: fail,error`). `UNPROVEN`은 경고를 남기고 통과하며, 코멘트에 사유가
적힙니다. 그것도 막으려면 `fail-on`에 `unproven`을 더합니다.

## 왜 cargo-mutants를 직접 돌리지 않는가?

`cargo mutants --in-diff`, `stryker run --incremental`, PIT용 Arcmutate git
플러그인도 이미 바뀐 부분만 뮤테이션합니다. 저장소가 한 언어이고, 변경을
사람이 쓰고, 저장소의 설정을 믿는다면 그중 하나와 그 종료 코드로 충분합니다.
flot은 변경을 쓴 쪽과 머지를 정하는 쪽이 다를 때를 위한 것입니다:

- **다섯 도구에 하나의 판정**, 모든 언어에서 같은 종료 코드.
- **아무것도 시험하지 못했으면 통과가 아닙니다.** 뮤턴트가 없는 변경, 삭제뿐인
  변경, 빌드 파일 변경, `#[mutants::skip]`, 테스트 도구가 없는 언어는 사유와
  함께 `UNPROVEN`입니다.
- **변경이 자기 심판을 고르지 못합니다.** action은 정책을 base 브랜치의 것으로
  읽고, cargo-mutants는 `--no-config`로 돕니다. 어떤 테스트로도 잡을 수 없는
  뮤턴트는 사람이 정책에 사유와 함께 허용해야만 통과합니다.
- **영수증**은 판정을 커밋, 트리, diff, 정책에 묶고, `flot gate verify`가 머지
  전에 확인합니다. 서명은 gate가 머지를 정하는 곳이 아닌 다른 곳에서 돌 때만,
  예를 들어 여러 에이전트를 돌리는 오케스트레이터에게만 의미가 있습니다. action을
  필수 체크로 쓴다면 키는 필요 없습니다.
- **Rust에서 더 빠릅니다.** 모든 뮤턴트를 schemata로 한 번에 빌드합니다. 뮤턴트
  199개인 한 변경에서 197초 걸렸고, `cargo mutants --in-diff`는 1175초였습니다
  ([사례](../case-studies.md)).

## 지원 범위

| 언어 | 테스트 도구 | Linux | macOS | Windows |
|---|---|---|---|---|
| Rust | cargo-mutants | flot 자신의 모든 pull request, 픽스처, 프로젝트 3개의 머지된 변경 20개 | 픽스처 | 픽스처, schemata 없이라 더 느림 |
| JavaScript, TypeScript | StrykerJS | 픽스처, unjs/ufo의 머지된 변경 20개 | 검증 안 됨 | 검증 안 됨 |
| Python | mutmut 3.10+ | 픽스처, 프로젝트 2개의 머지된 변경 20개 | 검증 안 됨 | 검증 안 됨 |
| Go, 실험적 | gremlins, 연산자만 뮤테이션 | 픽스처, 프로젝트 2개의 머지된 변경 20개 | 검증 안 됨 | 검증 안 됨 |
| Java, 실험적 | PIT, Maven 프로젝트만 | 픽스처, apache/commons-cli의 머지된 변경 20개 | 검증 안 됨 | 검증 안 됨 |

*픽스처*: CI가 약한 테스트와 강한 테스트를 가진 작은 프로젝트에 모든 pull
request마다 gate를 돌립니다. 머지된 변경: 언어마다 그 프로젝트들이 마지막으로
머지한 20개를 골라내지 않고 0.7.2로 한 번씩 판정했습니다. `PASS` 22, `FAIL` 21,
`UNPROVEN` 46, `ERROR` 11이었고 `ERROR`는 그 뒤 고쳤습니다
([사례](../case-studies.md#100-merged-changes-as-they-came)).

## 한계

- 테스트가 코드의 변경을 잡는다는 것을 보일 뿐, 코드가 옳다는 것은 아닙니다.
  틀린 동작을 단언하는 테스트도 그 동작의 모든 뮤턴트를 잡습니다.
- 테스트 도구가 뮤턴트를 만들지 않는 바뀐 줄은 아무것도 세지 않습니다. 그
  파일의 다른 뮤턴트가 판정합니다.
- 어떤 테스트로도 코드와 구분할 수 없는 뮤턴트는 사람이 허용할 때까지 gate를
  실패시킵니다.
- flot에는 네트워크 코드가 없습니다. 프로젝트를 위해 돌리는 설치(`npm ci`,
  `uv sync`, Maven)는 프로젝트가 의존하는 것을 내려받습니다.

## 도입하기

1. action을 `fail-on: none`으로 추가합니다. 코멘트만 달고 아무것도 실패시키지
   않습니다.
2. 몇 주 동안 `FAIL`이 얼마나 자주 나오는지, 사람이 허용해야 하는 뮤턴트가
   몇 개인지, `UNPROVEN`의 사유가 무엇인지 봅니다.
3. `fail-on`을 지우고, job을 필수 체크로 만들고, `.github/`와 정책 파일을
   `CODEOWNERS`로 보호합니다.

GitHub 러너에서 문서나 테스트만 바뀐 변경은 1초쯤, flot의 Rust 한 줄 변경은
자기 테스트가 있는 파일에서 15초, 없는 파일에서 32초 걸렸습니다
([비용](../ci.md#what-the-gate-costs)). 릴리스 사이에 고정되는
것, gate가 어느 쪽으로 실패하는지, 에이전트가 넘을 수 없는 것은
[게이트를 믿을 수 있는가](../trust.md)에 있습니다.

## 에이전트에서 쓰기

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

`flot_gate` 도구는 영수증과 다음에 할 일을 답합니다. Claude Code에서는
플러그인(`/plugin install flot --marketplace tobilife/flot`)이 변경을
테스트했다고 말하기 전에 그것을 부르게 하는 스킬과, 정책, `.cargo/mutants.toml`,
`#[mutants::skip]` 편집을 거부하는 훅을 더합니다. 훅은 flot이 실행되지 못하면
호출을 통과시키므로, 실제로 지키는 검사는 CI의 것입니다.
[게이트](../gate.md#for-agents) 문서에 오케스트레이터 프롬프트에 붙일 문단이
있습니다.

## 플로우

flot은 플로우도 돌립니다. 에이전트의 작업을 단계로 나누고, 각 주장을 명령이
증명하게 하고, 기록하고 서명합니다. gate와는 별개이며, gate는 플로우가 필요
없습니다: [플로우](../flows-overview.md).

## 문서

- [게이트](../gate.md): 판정, 정책, 영수증, 언어별 설명, 한계.
- [게이트를 믿을 수 있는가](../trust.md): 고정되는 것, 실패하는 방향, 에이전트가 넘을 수 있는 것과 없는 것, flot 없이 영수증 확인하기.
- [CI에서](../ci.md): action, 단계적 도입, 비용.
- [사례](../case-studies.md): flot 자신의 변경과 다섯 언어의 공개 프로젝트.
- [MCP 서버](../mcp.md): 도구, 응답, 오류.
- [플로우](../flows-overview.md), [플로우 작성](../flows.md), [코딩 에이전트 실행](../coding-agents.md), [증거, 번들, 신뢰](../evidence.md).
- [CLI 레퍼런스](../cli.md): 모든 명령, `--json`, 종료 코드.
- [아키텍처](../architecture.md): 계층과 의존 규칙.

취약점은 [SECURITY.md](../../SECURITY.md)에 따라 알려 주세요.

## 기여

[이슈를 열거나](https://github.com/tobilife/flot/issues)
[pull request를 보내 주세요](https://github.com/tobilife/flot/pulls).
설정과 검사는 [CONTRIBUTING.md](../../CONTRIBUTING.md)에 있습니다.

## 라이선스

[MIT](../../LICENSE)
