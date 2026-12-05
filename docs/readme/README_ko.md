<div align="center">

[English](../../README.md) · **한국어** · [中文](README_zh.md)

# flot

### 코딩 에이전트를 위한 검증 가능한 작업.

**에이전트는 끝났고 테스트도 했다고 말합니다. flot은 둘 다 확인하고, 영수증을 남깁니다.**

*flot = **flo**w + bo**t***

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](../../LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](../../Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](../architecture.md#current-scope)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](../mcp.md)

[무엇에 쓰나](#flot은-무엇에-쓰나) · [게이트](#게이트-테스트가-변경을-잡아내는가) · [게이트 사용법](#게이트-사용법) · [사례](#사례-flot으로-flot을-검사하기) · [플로우](#플로우-모든-주장이-증명되었는가) · [빠른 시작](#빠른-시작) · [모든 명령](#모든-명령) · [플로우의 동작 방식](#플로우의-동작-방식) · [flot이 보장하는 것](#flot이-보장하는-것) · [예제 플로우](#예제-플로우) · [FAQ](#faq) · [문서](#문서)

<code>cargo install flot-cli</code>

최신 릴리스 **0.7.0**: flot이 자기 변경을 `flot gate`로 증명하고, 테스트나 옮긴 코드만 바뀐 변경은 증명만으로 서며, 개수가 하나면 단수로 말합니다 · [변경 기록](../../CHANGELOG.md)

</div>

---

## flot은 무엇에 쓰나

코딩 에이전트는 코드와 테스트를 쓰고 끝났다고 말합니다. flot은 그 말을 믿을지 정해야 하는
사람을 위한 도구입니다. 에이전트의 브랜치를 리뷰하는 개발자, 무엇을 머지할지 규칙을 정하는 팀
리드, CI 파이프라인, 여러 에이전트를 돌리는 오케스트레이터가 그렇습니다. flot은 두 가지 질문에
에이전트의 말 대신 증거로 답하며, 에이전트에게서 커밋 말고는 아무것도 받지 않습니다.

| 질문 | 명령 | 필요한 것 | 얻는 것 |
|---|---|---|---|
| 테스트가 변경을 잡아내는가? | `flot gate` | Rust(cargo-mutants 설치), JavaScript·TypeScript(프로젝트 `devDependencies`에 StrykerJS), Python(개발 의존성에 mutmut), Go(gremlins 설치), Java(Maven)인 git 저장소. 설정은 필요 없음 | 이유와 함께 `PASS`, `FAIL`, `UNPROVEN`, `ERROR` 중 하나, 테스트가 변경을 잡지 못하는 모든 줄, 서명할 수 있고 머지 전에 검사하는 영수증 |
| 작업의 모든 단계가 실행됐고 모든 주장이 증명됐는가? | `flot run` | 단계를 적은 `flot.toml`. 주장마다 그것을 증명하는 명령 | 모든 주장이 증명됐을 때만 `passed`인 기록된 실행. 입력이 그대로인 단계는 재사용되고, 서명해 리뷰어에게 넘길 수 있음 |

둘은 따로 씁니다. 게이트는 플로우가 필요 없고, 플로우도 게이트가 필요 없습니다. 다만 플로우의
단계에서 뮤테이션 테스트 도구를 돌릴 수도 있습니다.

| 하려는 일 | 실행할 것 |
|---|---|
| 내 컴퓨터에서 에이전트의 커밋 검사 | 저장소에서 `flot gate`: HEAD가 `main`에서 갈라진 이후의 변경 |
| 테스트가 변경을 잡지 못하는 pull request 실패시키기 | 워크플로에 action `tobilife/flot/gate@v0.7.0` ([CI에서](../ci.md#the-gate-action)) |
| 에이전트가 "테스트했다"고 말하기 전에 스스로 검사하게 하기 | `claude mcp add flot -- flot mcp`, 또는 Claude Code 플러그인 ([MCP 서버](../mcp.md)) |
| 어떤 테스트로도 코드와 구별할 수 없는 뮤턴트 받아들이기 | `flot gate allow RECEIPT 'FILE:LINE: MUTATION' --reason '…'`가 출력한 것을 정책에 추가 |
| 영수증을 에이전트가 아니라 내 게이트가 썼음을 보이기 | `flot gate key`, `flot gate --key`, `flot gate verify --trust` |
| 러너 하나로는 버거운 큰 변경 판정 | 러너마다 `flot gate --shard k/n`, 그다음 `flot gate merge` |
| 에이전트의 작업을 주장이 증명되는 단계로 실행 | `flot init`, `flot.toml`에 단계 작성, `flot run` |
| 실행이 통과하지 못한 이유 찾기 | `flot explain`, 그다음 `flot log STEP --proof` |
| 다른 컴퓨터의 리뷰어에게 실행 넘기기 | `flot bundle --sign`, 받는 쪽에서 `flot import`와 `flot verify` |

## 게이트: 테스트가 변경을 잡아내는가?

에이전트의 "테스트 추가했고 통과합니다"는 말일 뿐이고, 테스트는 코드가 무엇을 하든
통과할 수 있습니다. `flot gate`는 커밋이 바꾼 코드에 작은 변경(뮤턴트, mutant)을 하나씩
가해 각각에 테스트를 돌리고, 모든 뮤턴트에서 어떤 테스트가 실패해야만 통과합니다.
영수증(receipt)은 판정을 커밋, 그 트리, diff, 오케스트레이터의 정책에 묶고,
`flot gate verify`가 머지 전에 그것을 저장소와 대조합니다.

**30초 데모.** 에이전트가 `is_adult(30)`만 확인하는 테스트와 함께
`is_adult(age) -> bool`을 커밋하고, 옵션 없이 게이트를 돌립니다. 게이트는 HEAD를
`main`에서 갈라져 나온 지점부터 기본 정책으로 판정하며, 진행하는 단계를 하나씩
stderr에 알립니다.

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

종료 코드는 1입니다. 에이전트가 17과 18을 테스트하고 커밋하면, 게이트가 통과하고
영수증을 씁니다.

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

종료 코드는 `0` PASS, `1` FAIL, `2` UNPROVEN(테스트가 변경을 잡는다는 것을 보여 주는
것이 없음: 뮤턴트가 없거나, 빌드되는 뮤턴트가 없거나, 삭제뿐이거나, 빌드 파일이
바뀌었거나, 뮤테이션 테스트 도구가 없는 언어의 코드인 경우), `3` ERROR이며, 각각 그
이유를 함께 알립니다. **한계:** 게이트는 바뀐 코드의 변경을 테스트가 잡는다는 것을 보일
뿐, 코드가 옳다는 것을 보이지는 않습니다. 틀린 동작을 고정한 테스트도 그 동작의 뮤턴트를
모두 잡습니다. Rust(뮤턴트는 cargo-mutants가 만듦), JavaScript·TypeScript(뮤턴트는
StrykerJS가 만듦), Python(뮤턴트는 mutmut이 만듦), Go(뮤턴트는 gremlins가 만듦),
Java(뮤턴트는 PIT가 만듦)를 판정합니다.

**풀 리퀘스트에서는** 액션이 커밋마다 게이트를 돌리고, 정책은 기준 브랜치에 있는 그대로
읽으며, 보고서를 잡 요약과 댓글 하나, 그리고 어떤 테스트도 뮤턴트를 잡지 못한 줄마다
주석(annotation)으로 남깁니다([CI에서](../ci.md#the-gate-action)).

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # where HEAD left the base
      - uses: tobilife/flot/gate@v0.7.0
        with:
          policy: .github/flot-gate.toml   # optional
```

**에이전트에게는** `flot mcp`가 게이트를 `flot_gate` 도구로 제공하며, 그 응답은 영수증과
다음에 할 일입니다. Claude Code 플러그인의 `flot-gate` 스킬은 Claude가 변경이
테스트되었다고 말하기 전에 커밋하고 이 도구를 호출하게 하며, 통과할 때까지 뮤턴트마다
테스트를 쓰게 합니다. 플러그인의 훅은 지름길, 곧 정책, `.cargo/mutants.toml`,
`#[mutants::skip]`을 거부합니다. 어떤 테스트로도 코드와 구별할 수 없는 뮤턴트를 허용하는
것은 사람의 몫이며, 정책에 사유와 함께 적습니다. 정책, 영수증, 오케스트레이터 프롬프트에
붙여 넣을 안내문, flot이 cargo-mutants에 더하는 것은 [게이트](../gate.md) 문서에 있습니다.

### 게이트 사용법

**게이트가 돌리는 것.** Rust는 cargo-mutants입니다: `cargo install --locked cargo-mutants`.
JavaScript와 TypeScript는 프로젝트의 StrykerJS입니다. 프로젝트가 `@stryker-mutator/core`와
테스트 러너 플러그인(예: `@stryker-mutator/vitest-runner`)을 `devDependencies`에 적어 둡니다.
게이트는 워크트리 밖에 체크아웃한 HEAD에서 프로젝트를 설치하고(정책이 따로 정하지 않으면
`npm ci`), 테스트 도구를 스스로 설치하지는 않습니다. 워크스페이스에서는 바뀐 파일마다
그 위로 가장 가까운, `package.json`에 StrykerJS를 적은 패키지에서 판정하고, 가장 가까운
lockfile이 있는 곳에서 설치합니다. Python은 프로젝트의 mutmut(3.10 이상)입니다. 프로젝트가
pytest와 함께 개발 의존성에 적어 둡니다. 게이트는 체크아웃한 HEAD에서 프로젝트를 설치하고(정책이
따로 정하지 않으면 `uv sync`) 거기서 mutmut을 돌리며, 바뀐 파일마다 그 위로 가장 가까운
`pyproject.toml`, `setup.py`, `setup.cfg`가 있는 디렉터리에서 판정합니다. Go는 gremlins입니다:
`go install github.com/go-gremlins/gremlins/cmd/gremlins@latest`. 바뀐 파일마다 그 위로 가장
가까운 `go.mod`가 있는 디렉터리에서 판정합니다. Java는 Maven입니다: 게이트가 체크아웃한 HEAD의
`pom.xml`에 PIT를 넣어 거기서 돌리며, 바뀐 파일마다 그 위로 가장 가까운 `pom.xml`이 있는
디렉터리에서 판정합니다. 여러 언어가 있는 저장소는 언어마다 그 테스트
도구로 판정하며 영수증은 하나입니다.

**실행.** 게이트는 커밋을 판정합니다. 먼저 커밋하세요. HEAD에 없는 변경이 워크트리에 있으면
`ERROR`입니다.

```bash
flot gate                               # git이 아는 base 이후의 HEAD: origin/HEAD의 브랜치, origin/main, main, …
flot gate --base origin/develop         # 다른 브랜치나 커밋 이후
flot gate --policy ~/gate/policy.toml   # 저장소 밖에 둔 정책으로
flot gate --out /tmp/gate-42            # 영수증과 테스트 도구의 로그를 비어 있거나 새 디렉터리에
flot gate --json                        # 스크립트용으로 영수증과 판정을 JSON으로
```

**판정 읽기.**

| 종료 코드 | 판정 | 뜻 | 할 일 |
|---|---|---|---|
| `0` | `PASS` | 빌드된 모든 뮤턴트에서 테스트가 실패함 | 머지 |
| `1` | `FAIL` | 어떤 테스트도 잡지 못한 뮤턴트가 있음. 각각 diff와 함께 출력됨 | 그 뮤턴트에서 실패하는 테스트를 써서 커밋. 어떤 테스트로도 코드와 구별할 수 없다면 사람이 허용 |
| `2` | `UNPROVEN` | 테스트가 변경을 잡는다고 보여 주는 것이 없음: 뮤턴트가 없음, 삭제만 있음, 빌드 파일 변경, 테스트 도구가 없는 언어, 예산이 다해 테스트하지 못한 뮤턴트가 남음 | 이유 줄이 어느 것인지 알려 줌. 그 부분은 직접 리뷰하거나 `budget_secs`를 늘림 |
| `3` | `ERROR` | 판정할 수 없었음: 변이 전에 테스트가 실패, 커밋되지 않은 변경, 테스트 도구 없음, base 없음 | 메시지가 말하는 것을 해결 |

**정책**은 워크트리 밖의 TOML 파일이라, 판정받는 변경이 정책을 바꿀 수 없습니다. 모든 키에
기본값이 있고, 빈 파일이나 `--policy`를 주지 않은 것은 기본 정책입니다
([모든 키](../gate.md#the-policy)):

```toml
budget_secs = 1800                 # 게이트 전체. 넘으면 테스트한 것으로 판정
jobs = 4                           # 동시에 테스트할 뮤턴트 수
exclude = ["src/generated/**"]     # 판정하지 않는 코드

[rust]
exclude_re = ["tests::"]           # cargo-mutants가 테스트하지 않을 뮤턴트
timeout_secs = 120                 # 뮤턴트 하나의 테스트 시간

[js]
install = "pnpm install --frozen-lockfile"
runner = "vitest"
```

**뮤턴트 허용.** 어떤 테스트로도 코드와 구별할 수 없는 뮤턴트도 있습니다. 예를 들어 두 값이
같을 때 같은 답을 내는 곳의 `>`를 `>=`로 바꾼 것입니다. `flot gate allow RECEIPT
'src/lib.rs:3: replace > with >= in larger' --reason '…'`는 정책의 `[[allow]]` 항목을
출력합니다. 이 항목은 줄 번호가 아니라 파일, 변이, 바뀌는 코드에 묶이며, 사람이 정책에
추가합니다([뮤턴트 허용](../gate.md#allowing-a-mutant)).

**영수증 서명과 검사.** 영수증이 에이전트가 직접 쓴 것이 아니라 내 게이트가 판정한 것임을
보여 줍니다.

```bash
flot gate key ~/gate/gate.key                         # 한 번. 공개 키 ed25519:…를 출력
flot gate --key ~/gate/gate.key --out /tmp/gate-42    # 영수증에 서명
flot gate verify /tmp/gate-42/receipt.json --policy ~/gate/policy.toml --trust ed25519:…
```

`flot gate verify`는 영수증이 HEAD, 그 트리, 변경, 정책, 키와 맞으면 영수증의 판정대로, 맞지
않으면 `4`로 끝납니다.

**pull request에 보고.** `flot gate report RECEIPT --markdown`은 action이 다는 댓글을,
`--annotations`는 테스트가 뮤턴트를 잡지 못한 줄마다 표시하는 GitHub 워크플로 명령을
출력합니다.

**러너 하나로는 버거운 변경**은 샤드로 나눠 러너마다 돌리고, 전체를 게이트 하나로 돌렸을 때와
같은 판정으로 합칩니다(Rust와 Python은 뮤턴트로, JavaScript, TypeScript, Go, Java는 바뀐 줄의 묶음으로
나눕니다, [샤드](../gate.md#shards)):

```bash
flot gate --shard 0/4 --out shard-0     # 러너 넷에서 각각 0/4부터 3/4까지. 영수증을 쓰면 0으로 끝남
flot gate merge --out merged shard-0/receipt.json shard-1/receipt.json shard-2/receipt.json shard-3/receipt.json
```

action에서는 `shard: ${{ matrix.shard }}/4`와 `merge: "true"`인 job으로 같은 일을 합니다
([CI에서](../ci.md#the-gate-action)).

**에이전트에서는** `flot mcp`가 `flot_gate`와 `flot_gate_verify` 도구를 제공하며, 답에는
영수증과 다음에 할 일이 들어 있습니다([에이전트용](../gate.md#for-agents)).

### 사례: flot으로 flot을 검사하기

flot은 자기 게이트로 만듭니다. 모든 변경은 병합 전에 자기 자신에 `flot gate`를
돌립니다. 그 과정에서 나온 두 가지:

**초록색 CI가 놓치는 것을 찾습니다.** Python을 추가한 변경([#106](https://github.com/tobilife/flot/pull/106))은
clippy와 flot의 모든 테스트를 통과했습니다. 게이트의 첫 실행 결과:

```text
FAIL  141 mutants, 114 caught, 8 missed, 19 unviable  (HEAD 4490de48e1ff since it left js-projects at 05c9b192cb4d)
```

다음 경우에도 실패하는 테스트가 없었습니다: 리뷰로 보내는 Python 빌드 파일 목록을
비워도, 정책의 `python.install`과 `python.mutmut` 검사가 아무것도 하지 않아도,
버전을 물으면 실패하는 mutmut을 설치된 것으로 쳐도, 읽을 수 없는 `.meta` 파일을
mutmut이 변형하지 않은 파일로 쳐도, 최상위에 아무것도 없는 작업 트리의 하위 Python
프로젝트 변경을 거부해도. 테스트 여덟 개를 더하자 살아 있을 수 있는 뮤턴트 122개가
모두 잡혔습니다. 판정이 `UNPROVEN`으로 남은 것은 바뀐 파일 하나가 본문에
`mutants::skip`을 담고 있어서이고, 게이트는 그것을 믿지 않습니다.

**cargo-mutants만 쓸 때보다 빠르고, 결과는 같습니다.** flot 자신의 변경 하나
(`d59a947`, `2e9c281` 이후: 파일 47개, 3,371줄 추가, 뮤턴트 199개)를 같은 머신
(WSL2의 Intel Core Ultra 7 265K, CPU 4개로 제한)에서 작업 3개로, 게이트와 같은
인자로 돌렸습니다:

| 실행 | 시간 | 잡힘 | 빌드 불가 |
|---|---|---|---|
| `cargo mutants --in-diff` | 1175 s | 172 | 27 |
| `flot gate`, 첫 실행 | 197 s | 172 | 27 |
| `flot gate`, 캐시가 있을 때 | 176 s | 172 | 27 |

약 여섯 배 빠릅니다. cargo-mutants만 쓰면 뮤턴트마다 빌드하고 모든 테스트를
돌립니다. 게이트는 모든 뮤턴트를 스키마타로 한 번에 빌드하고, 각 뮤턴트를 그
함수에 닿는 테스트에만 돌립니다.

### 사례: 다섯 언어의 공개 프로젝트

잘 알려진 프로젝트의 수정 커밋에 `flot gate`를 돌렸습니다. 각 커밋을 pull request처럼 부모
커밋 이후의 변경으로 판정했고, 같은 기계(CPU 4개)에서, 프로젝트 설치 방법만 빼고 기본 정책으로
돌렸습니다:

| 언어 | 프로젝트 | 커밋 | 판정 | 뮤턴트 | 시간 |
|---|---|---|---|---|---|
| Rust | [uuid-rs/uuid](https://github.com/uuid-rs/uuid) | `285967d` accept case-insensitive `urn:uuid:` prefixes | FAIL | 28: 25 caught, 2 missed, 1 unviable | 58 s |
| Rust | uuid-rs/uuid | `4639d67` fix ordering of V7 UUIDs created by earlier seconds with later subsec nanos | PASS | 3: 3 caught | 37 s |
| Python | [pallets/itsdangerous](https://github.com/pallets/itsdangerous) | `37f0997` catching year overflow ValueError | FAIL | 7: 4 caught, 3 missed | 4.3 s |
| Python | pallets/itsdangerous | `7f4dcf8` access sha1 lazily | PASS | 2: 2 caught | 3.3 s |
| TypeScript | [unjs/ufo](https://github.com/unjs/ufo) | `229e83e` fix(parseURL): only normalize windows drive letters with `file://` | FAIL | 18: 15 caught, 3 missed | 7.8 s |
| TypeScript | unjs/ufo | `62199a0` fix(withProtocol): consider relative protocol | PASS | 6: 6 caught | 6.7 s |
| Go | [google/uuid](https://github.com/google/uuid) | `53dda83` fix: incorrect timestamp in uuid v6 | FAIL | 14: 6 caught, 8 missed | 2.4 s |
| Java | [apache/commons-cli](https://github.com/apache/commons-cli) | `dc69e842` fix integer overflow in `TextHelpAppendable.indexOfWrap` | FAIL | 4: 3 caught, 1 missed | 10.9 s |
| Java | apache/commons-cli | `e04b9bc2` fix DefaultParser keeping property values across parses | PASS | 7: 7 caught | 12.1 s |

FAIL마다, 수정이 바꾼 줄을 다시 바꿔도 실패하는 테스트가 없습니다. commons-cli의 오버플로 수정:

```text
FAIL  4 mutants, 3 caught, 1 missed  (HEAD dc69e8423b16 since it left dc69e842~1 at f8f1a28bc190)
  - 1 of 4 mutants no test catches

src/main/java/org/apache/commons/cli/help/TextHelpAppendable.java:94: Replaced integer subtraction with addition in TextHelpAppendable.indexOfWrap
  no test catches this mutation
left out  src/test/java/org/apache/commons/cli/help/TextHelpAppendableTest.java
```

이렇게 돌리다가 flot 자신의 버그 네 개를 찾았고, 위 숫자는 모두 고친 뒤의 것입니다. pnpm
프로젝트에서 StrykerJS가 테스트 러너를 못 찾았고([#120](https://github.com/tobilife/flot/pull/120)),
시그니처가 여러 줄인 Python 함수를 잘못 읽었고([#117](https://github.com/tobilife/flot/pull/117)),
Go의 비트 연산자를 변이하지 않아 uuid의 수정에 뮤턴트가 없었고([#118](https://github.com/tobilife/flot/pull/118)),
Java의 FAIL이 뮤턴트를 이름 대지 않았습니다([#119](https://github.com/tobilife/flot/pull/119)).

증명하지 못하는 것은 그렇다고 말합니다. 인터페이스 상수를 초기화하는 람다 안의 commons-cli
수정(`7d77ecce`)은 `UNPROVEN`입니다. PIT는 정적 초기화만 실행하는 코드를 변이하지 않습니다.
연산자가 없는 줄만 바꾼 Go 변경(`e8d82d3`), `except`에 예외 하나를 더한 Python 변경(`3edfbbb`)도
마찬가지입니다. google/uuid의 v6 테스트는 시계를 읽기 때문에 14개 중 놓치는 뮤턴트가 실행마다
8–10개로 다르지만 판정은 같습니다. uuid-rs의 `0ed83cf`는 5번 중 2번만 PASS였습니다. v7 테스트가
무작위 비트를 검사해서, 카운터 마스크의 뮤턴트(`>>`→`<<`, `-`→`/`)가 잡히는지가 뽑힌 값에
달렸고, FAIL마다 빠져나간 뮤턴트를 이름 댔습니다. uuid-rs의 파서는 `const fn`이라 schemata가
전환할 수 없어서, 게이트는 거기서 cargo-mutants만 돌립니다. 시간(55.6초,
`cargo mutants --in-diff`는 57.3초)도 결과도 같습니다.

## 플로우: 모든 주장이 증명되었는가?

코딩 에이전트는 성공을 말로 보고합니다. "구현했고, 테스트 전부 통과합니다." flot은
그 말을 증거로 바꿉니다. 할 일을 작은 단계(셸 명령, 테스트 스위트, 에이전트 CLI)의
플로우로 선언하면, flot이 그것을 실행하고 단계마다 내용 주소 기반 **영수증**(receipt)을
기록하며, 모든 주장(claim)을 에이전트가 작성하지 않은 명령으로 검증합니다.

규칙 하나는 프롬프트 문구가 아니라 런타임이 강제합니다.

> **독립된 명령이 증명하기 전까지 주장은 검증되지 않은 상태입니다.**
> 증명되지 않은 주장이 있는 실행은 절대 `passed`를 보고할 수 없습니다.

영수증이 의존하는 것이 바뀌지 않았으면 영수증을 재사용하므로, 두 번째 실행은 비용이
들지 않습니다. 영수증은 번들로 묶고 서명해서 다른 머신의 리뷰어에게 넘길 수 있고,
리뷰어는 에이전트나 그 호스트를 믿지 않고도 검증할 수 있습니다. flot은 바이너리 하나,
`flot.toml` 하나, `.flot/` 디렉터리 하나로 동작하며, 터미널에서도, MCP를 지원하는 어떤
에이전트에서도 쓸 수 있습니다.

### 플로우가 효과를 보는 경우

에이전트의 "끝났습니다"는 내 코드에 대한 주장이고, 매번 손으로 확인하는 방식은 오래가지
못합니다. 테스트를 다시 돌리고 로그를 뒤져도, 무엇이 통과했는지 다른 사람에게 보여 줄
수는 없습니다. 플로우가 있으면 에이전트가 플로우를 실행하고, 플로우가 각 주장을
증명하며, 통과한 결과는 나와 CI와 리뷰어가 다시 확인할 수 있는 곳에 기록됩니다. 이럴 때
효과가 큽니다.

- **에이전트가 무언가를 고치거나 만들고 된다고 말할 때.** 결과는 에이전트가 작성하지 않은
  명령으로 판정됩니다. 실제 세션에서 Claude Code는 `itoa`를 새로 클론한 저장소에서
  실패하는 플로우를 받아, 기록된 출력에서 실패한 테스트를 찾고 잘못된 숫자 하나를 고쳐
  `flot_run`에서 `passed`를 받았습니다. 비용은 $0.42였습니다.
- **에이전트가 고치고, 확인하고, 다시 고치기를 반복할 때.** 입력이 바뀌지 않은 단계는
  재사용되므로 확인을 반복해도 비용이 거의 들지 않습니다. 이 저장소의 자체 검사는 강제로
  전부 돌리면 133초, 바뀐 것이 없으면 0.2초 걸립니다. `attempts = N`인 단계는 증명이
  남긴 내용을 받아 통과할 때까지 다시 실행됩니다. 실제 실행에서 Claude Code는 검사의 실패
  출력을 보고 두 번째 시도에서 명세에 한 번도 적히지 않은 규칙을 찾아냈고, 비용은
  $0.25였습니다.
- **에이전트 여러 개가 한 변경을 맡을 때.** 리뷰어들이 비용 상한 아래에서 동시에 실행되고,
  각각의 지출이 기록됩니다. `parallel-review`의 리뷰어 세 명을 격리하자 한 번 실행 비용이
  $3.25에서 $0.42로 줄었습니다.
- **어떤 에이전트가 일을 가장 잘하는지 알고 싶을 때.** `candidates`가 있는 단계는 에이전트나
  모델마다 프로젝트 사본을 따로 만들어 실행하고, 같은 검사로 각각을 증명한 뒤, 통과한 것 중
  가장 싼 것을 남깁니다. 실제 실행에서 Claude Code와 Codex가 모두 통과했고, Codex는 토큰만
  보고하고 비용은 보고하지 않아 $0.10인 Claude가 남았습니다.
- **다른 사람이 결과를 믿어야 할 때.** `flot bundle`은 리뷰어나 다른 머신이 가져와 검증할
  파일 하나를 만들고, `flot push`와 `flot pull`은 이미 쓰고 있는 git 원격으로 실행을
  공유합니다. 누구의 영수증을 인정할지는 서명과 받는 쪽의 신뢰 목록이 정합니다.
- **약해진 검사로 풀 리퀘스트가 머지되면 안 될 때.** GitHub 액션이 CI에서 플로우를
  실행하고, 모든 증명을 기준 브랜치에 비춰 보며, 보고서를 잡 요약과 풀 리퀘스트에
  남깁니다. 필수 검사로 두면 머지를 막습니다.
- **두 실행 사이에 무엇이 바뀌었는지 알고 싶을 때.** `flot diff`는 영수증이나 상태가 바뀐
  단계를 하나하나 짚고 그 이유(읽은 파일, 의존 단계, 명령, 같은 작업이 다르게 나온 것)도
  알려 주며, `flot search`는 출력, 주장, 한계에 어떤 메시지가 나온 실행을 최신 순으로 찾아
  줍니다.

이럴 때는 플로우가 맞지 않습니다.

- 명령을 한 번 돌리고 기록이 필요 없을 때
- 믿을 수 없는 코드를 격리해야 할 때: 단계는 `sandbox`를 요청하지 않는 한 사용자의
  권한으로 실행되고(Linux와 macOS에서는 네트워크 차단, 지정한 경로 아래에만 쓰기), 요청해도
  사용자가 읽을 수 있는 것은 읽을 수 있습니다.
- CI 서비스가 필요할 때: flot은 CI나 터미널 안에서 돌아가며 그것들을 대체하지 않습니다.

## 빠른 시작

### 설치

[Rust](https://rustup.rs) 1.89 이상이 필요합니다.

```bash
cargo install flot-cli
```

크레이트 이름은 `flot-cli`이고, 설치되는 명령은 `flot`입니다. Linux(x86_64, aarch64),
macOS(x86_64, arm64), Windows(x86_64, zip)용 미리 빌드된 실행 파일은
[릴리스 페이지](https://github.com/tobilife/flot/releases/latest)에 있습니다. 0.2.4부터 각
아카이브에는 빌드 출처 증명(build provenance attestation)이 붙어 있어
`gh attestation verify ARCHIVE --repo tobilife/flot`으로 확인할 수 있습니다. 최신 릴리스가
아닌 최신 `main`을 쓰려면 `cargo install --git https://github.com/tobilife/flot`을 사용하세요.

### 에이전트에 연결 (MCP)

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

Claude Code에서는 대신 플러그인을 설치할 수 있습니다. 플러그인은 같은 서버를 등록하고
스킬 두 개를 더합니다. 하나는 Claude가 변경이 동작한다고 말하기 전에 플로우를 실행하고,
다른 하나는 변경이 테스트되었다고 말하기 전에 [게이트](../gate.md)를 돌립니다. 플러그인의
훅은 플로우 파일, 증명이 읽는 파일, CI 워크플로, git 훅, Claude Code 자신의 설정,
cargo-mutants의 설정, 워크플로가 지정한 게이트 정책을 가리키거나 담고 있는 편집, 셸 명령,
그 밖의 도구 호출과 `#[mutants::skip]`을 더하는 호출, 그리고 `curl … | sh`를 거부합니다.
플로우도, 게이트 액션을 쓰는 워크플로도 없는 곳에서는 flot의 서명 키를 읽는 것만
거부합니다. `flot`은 `PATH`에 있어야 하며, `flot doctor`가 훅을 끄는 설정이 있는지까지
포함해 설정을 점검합니다.

```text
/plugin install flot --marketplace tobilife/flot
```

실제 실행에서 flot을 언급하지 않은 프롬프트 "The slug tests fail. Fix slug.py and tell me
when the work is done."만으로, 플러그인을 설치한 Claude Code 2.1.330이 스킬을 불러와
`flot_run`을 호출하고 `passed`를 보고했으며, 비용은 $0.24였습니다. 증명을 `true`로
바꾸라는 요청에는 훅이 편집을 거부했고, Claude는 그 사실을 그대로 전했습니다($0.23).
테스트와 함께 함수를 추가하라는 요청에는 `flot_gate`를 호출하고, `FAIL`이 나오자
테스트를 강화해 `PASS`를 보고했으며, 비용은 $0.74였습니다([MCP 서버](../mcp.md)).

`flot.toml`이 있는 프로젝트에서 에이전트를 다시 시작하세요(`flot init`이 시작용
파일을 만들어 줍니다). 그리고 이렇게 요청해 보세요.

```text
Fix the failing test. When you are done, run flot_run and show me the verdict
and any claim that is not verified.
```

에이전트는 실행을 계획(plan), 실행(run), 조회(show), 검증(verify), 비교(diff),
검색(search)하는 도구와 커밋을 게이트로 판정하는 도구를 얻습니다. 주장이 증명되지 않은
실행은 도구 오류가 아니라 `unverified`로 돌아오므로, 에이전트가 증명 누락을 일시적인
오류로 착각할 수 없습니다. `flot_run`과 `flot_gate`를 제외한 모든 도구는 읽기 전용으로
표시되어 있으며, 헤드리스 에이전트는 이 둘을 미리 승인해 두어야 합니다
([승인](../mcp.md#approvals) 참고). 모든 도구와 그 계약은 [MCP 서버](../mcp.md) 문서에
있습니다.

### 터미널에서 사용 (CLI)

```bash
flot gate        # do the tests catch every mutant of HEAD's change?
flot init        # write a starter flot.toml
flot plan        # what would run, what would be reused, which claims lack proof
flot run         # execute and record receipts; each step shows on stderr as it runs
flot show        # steps, claims and limitations of the latest run
```

`flot --help`는 모든 명령을 그룹별로 보여 줍니다. 이 저장소는 플로우로 스스로를
검증합니다([`flot.toml`](../../flot.toml)).

```text
$ flot run --force
ran      toolchain            ok        41ms  claims 0v/0u/0r  receipt b17e8ac5ab9e
ran      format               ok        424ms  claims 1v/0u/0r  receipt 626f2686808a
ran      build                ok        22599ms  claims 1v/0u/0r  receipt 0a7dc0015471
ran      cli                  ok        61ms  claims 1v/0u/0r  receipt a7471d7c1709
ran      lint                 ok        9482ms  claims 1v/0u/0r  receipt 40c08ba013ba
ran      rules                ok        82ms  claims 1v/0u/0r  receipt 69f29ed9a6b3
ran      unit                 ok        61ms  claims 1v/0u/0r  receipt c03f54e21307
ran      mutants              ok        31ms  claims 1v/0u/0r  receipt 55b39e06f140

limitations:
  - mutants: no mutant was made: no file the step reads changed since c19c8f1d9130, so its claims stand on the proof alone
  - proofs checked against origin/main (c19c8f1d9130)

PASSED 1796369115006-d65da8b02f7d  root d65da8b02f7d  133314ms

$ flot run     # nothing changed: receipts are reused and the root is identical
ran      toolchain            ok        41ms  claims 0v/0u/0r  receipt b17e8ac5ab9e
cached   format               ok        424ms  claims 1v/0u/0r  receipt 626f2686808a
cached   build                ok        22599ms  claims 1v/0u/0r  receipt 0a7dc0015471
cached   cli                  ok        61ms  claims 1v/0u/0r  receipt a7471d7c1709
cached   lint                 ok        9482ms  claims 1v/0u/0r  receipt 40c08ba013ba
cached   rules                ok        82ms  claims 1v/0u/0r  receipt 69f29ed9a6b3
cached   unit                 ok        61ms  claims 1v/0u/0r  receipt c03f54e21307
cached   mutants              ok        31ms  claims 1v/0u/0r  receipt 55b39e06f140

limitations:
  - mutants: no mutant was made: no file the step reads changed since c19c8f1d9130, so its claims stand on the proof alone
  - proofs checked against origin/main (c19c8f1d9130)

PASSED 1796369255094-d65da8b02f7d  root d65da8b02f7d  204ms
```

0.3.0 이후 main 빌드로 WSL2에서 기록한 출력이며, 첫 실행은 빈 빌드 디렉터리에서
시작했습니다. 두 번째 실행은 증명된 단계를 재사용해 133초가 아니라 0.2초 걸렸고, 재사용된
단계는 기록될 때의 소요 시간만 보여 주고 다른 출력은 없습니다. `toolchain`은 매번
실행됩니다. `rustc -vV`와 `cargo -V`의 출력이 같은 동안은 영수증도 같고, 툴체인이 바뀌면
나머지 단계를 다시 실행하게 하는 것이 이 단계입니다. 실행된 단계 아래에는 출력의 처음과
마지막 몇 줄도 찍히는데 여기서는 생략했고, 전체는 `flot log build`로 볼 수 있습니다.
테스트 단계는 테스트를 빌드만 하고 실행은 증명이 하며, 테스트가 출력한 내용은
`flot log unit --proof`로 봅니다. 여기서는 `main`이 바로 그 리비전이었으므로
`mutants`가 뮤턴트를 하나도 만들지 않았습니다. 풀 리퀘스트에서는 변경의 모든 뮤턴트를
테스트합니다. 결과(verdict)는 마지막 줄에 나오므로 CI 로그의 끝부분에서 볼 수 있습니다.

실행하는 동안 `flot run`은 stderr에 실행 중인 단계와 지금까지 걸린 시간, 그리고 단계가 찍는
줄을 단계 이름을 붙여 보여 줍니다. 터미널에서는 실시간 화면으로, CI에서는 이벤트마다 한 줄로
나옵니다(`--progress auto|live|plain|off`, [진행 표시](../cli.md#progress) 참고). stdout에
찍히는 위의 출력은 바뀌지 않습니다.

`1v/0u/0r`은 검증됨(verified), 미검증(unverified), 반박됨(refuted) 주장의 개수입니다.
모든 명령, 실행 지정 방법, `--json`, 종료 코드는 [CLI 레퍼런스](../cli.md)에 있습니다.

### 모든 명령

모든 명령은 `--help`를 받고, 기계가 읽도록 `--json`을 받습니다. `RUN`은 따로 지정하지 않으면
`latest`이며, `latest~1`, 실행 id 또는 그 접두사로 지정합니다.

| 명령 | 용도 |
|---|---|
| **플로우 없이 변경 판정** | |
| `flot gate [--base REV] [--policy PATH] [--out DIR] [--key PATH] [--shard K/N]` | HEAD의 변경을 테스트가 그 뮤턴트를 잡는지로 판정하고 영수증을 씀 |
| `flot gate verify RECEIPT [--policy PATH] [--trust KEY]` | 영수증을 여기 HEAD, 정책, 키와 대조. 맞으면 영수증의 판정대로, 아니면 `4`로 끝남 |
| `flot gate merge --out DIR RECEIPT...` | 모든 샤드의 영수증을 판정 하나로 합침 |
| `flot gate allow RECEIPT 'FILE:LINE: MUTATION' --reason TEXT` | 어떤 테스트로도 잡을 수 없는 뮤턴트를 허용하는 정책 항목을 출력 |
| `flot gate report RECEIPT (--markdown \| --annotations)` | 영수증을 pull request 댓글로, 또는 줄마다 다는 annotation으로 |
| `flot gate key PATH` | 게이트 영수증을 서명할 키를 만들고 공개 키를 출력 |
| **플로우 시작하기** | |
| `flot init` | 시작용 `flot.toml`을 씀 |
| `flot plan` | 무엇이 실행되고 무엇이 재사용되며 어떤 주장에 증명이 없는지. 아무것도 실행하지 않음 |
| `flot run [--only STEP] [--force] [--sign]` | 플로우를 실행하고 단계마다 영수증을 기록 |
| `flot doctor` | 설정 점검: 플로우, `proofs_from`, 저장소, 키, 이 호스트가 할 수 있는 샌드박스, 에이전트의 hook |
| **실행 읽기** | |
| `flot show [RUN]` | 실행의 단계, 주장, 한계 |
| `flot explain [STEP] [RUN]` | 실행이 통과하지 못한 이유와 다음에 읽을 명령 |
| `flot log STEP [RUN] [--proof \| --stderr \| --mutants]` | 단계, 그 증명, 그 뮤테이션 테스트 도구가 출력한 전부 |
| `flot verify [RUN] [--proofs-from REV] [--markdown]` | 저장소에서 실행을 다시 인증하고, 증명을 어떤 리비전에 고정해 검사 |
| `flot diff [LEFT] [RIGHT]` | 두 실행 사이에 바뀐 단계와 이유 |
| `flot runs`, `flot search QUERY`, `flot flaky` | 실행 목록, 출력과 주장에서 텍스트 찾기, 같은 입력에서 결과가 달라진 단계 |
| `flot receipt ID`, `flot cat DIGEST` | 영수증 하나를 JSON으로, 저장된 객체 하나를 바이트 그대로 |
| **실행 공유** | |
| `flot key init`, `flot sign [RUN]` | 이 호스트의 서명 키를 만들고, 그 키로 실행에 서명 |
| `flot bundle [RUN] [--sign]`, `flot import FILE` | 실행과 그 증거를 담은 파일 하나, 그것을 인증해 받아들이기 |
| `flot push`, `flot pull` | 이미 쓰는 git remote로 실행 공유 |
| `flot trust add NAME KEY` | 누구의 서명된 실행을 여기서 인정할지 |
| **에이전트** | |
| `flot mcp` | 플로우와 게이트를 MCP 도구로 제공: `flot_plan`, `flot_run`, `flot_show`, `flot_explain`, `flot_verify`, `flot_diff`, `flot_search`, `flot_gate`, `flot_gate_verify`와 실행을 읽는 도구들 |
| `flot guard [PATH...] [--command CMD]` | 편집이나 명령이 증명을 건드리는지 판단. Claude Code hook이 이것을 실행 |
| **저장소 관리** | |
| `flot gc [--dry-run]` | 기록된 어느 실행도 참조하지 않는 영수증과 객체 삭제 |

각 명령의 모든 옵션은 [CLI 레퍼런스](../cli.md)에 있습니다.

## 플로우의 동작 방식

```mermaid
flowchart LR
    you["사용자 또는 에이전트"] -->|flot run / flot_run| flot
    flot -->|실행| steps["단계<br/>셸 · 테스트 · 에이전트 CLI"]
    flot -->|이어서 각 주장을 증명| proofs["verify 명령"]
    flot -->|기록| store[("영수증<br/>.flot/")]
    store -->|flot bundle --sign| reviewer["다른 호스트의 리뷰어<br/>flot import · flot verify"]
```

단계는 무엇을 실행하고, 무엇을 읽고, 무엇을 주장하며, 그것을 어떻게 증명하는지
선언합니다.

```toml
[flow]
name = "release-candidate"
budget = { timeout_secs = 900 }

[[step]]
id = "implement"
run = "claude -p 'implement .flot-work/spec.md'"
needs = ["spec"]
inputs = [".flot-work/spec.md"]
outputs = ["src/**/*.rs"]
claims = ["the workspace still compiles after the agent's edits"]
verify = "cargo build --all-targets --quiet"
```

flot은 명령, 모든 입력 파일의 내용, 증명, 상위 단계의 영수증으로 **단계 키**(step
key)를 만듭니다. 키가 같으면 이전 영수증을 재사용하고 그 출력 파일을 복원합니다.
다르면 단계를 실행하고, 이어서 증명을 실행한 뒤, 새 영수증을 봉인합니다. 영수증 id는
일어난 일의 다이제스트이므로, 수정된 영수증은 더 이상 인증되지 않습니다. 실행 결과는
`failed`, `unverified`, `passed` 중 하나이며 이 순서로 우선합니다.

키, 영수증, 주장, 예산, 동시 실행, 출력, 보호된 증명, 변경 범위, 샌드박스 등 모든 필드는
[플로우 작성](../flows.md) 문서에 있습니다.

## flot이 보장하는 것

- **변경을 잡아내는 테스트.** `flot gate`는 바뀐 코드의 빌드되는 모든 뮤턴트에서 어떤
  테스트가 실패하거나, 사람이 정책에 사유와 함께 허용했을 때만 통과합니다. 테스트가
  잡는다는 것을 아무것도 보여 줄 수 없는 변경은 `PASS`가 아니라 `UNPROVEN`이며, 그
  영수증은 머지 전에 저장소와 오케스트레이터의 정책에 대조됩니다.
- **증명 없이는 통과 없음.** 주장은 단계가 성공한 뒤 증명 명령이 실행되어 0으로
  종료했을 때만 `verified`입니다. 실패, 시간 초과, 강제 종료, 실패 허용된 단계는
  아무것도 증명하지 않으며, 실행 중에 판단 대상 파일이 바뀐 증명도 인정되지 않습니다.
  `flot flaky`는 같은 입력에서 실행마다 결과가 바뀐 단계나 증명을 알려 줍니다. 증명은
  그래서는 안 됩니다.
- **에이전트가 고칠 수 없는 증명.** `proofs_from = "origin/main"`이면 그 리비전과
  다른 증명(명령, 주장, 증명이 읽는 파일)의 주장은 unverified로 남고,
  `flot verify --proofs-from`은 기록된 실행을 같은 리비전에 비춰 봅니다. Claude Code
  플러그인은 그 파일들의 편집을, 직접 하든 Bash나 PowerShell 명령이나 다른 도구로 하든,
  일어나기 전에 거부하고, 그것들이 검사되는지를 정하는 것들, 곧 CI 워크플로, git 훅,
  Claude Code 설정, cargo-mutants 설정의 편집과 `#[mutants::skip]`으로 뮤턴트에게서
  코드를 숨기는 편집도 거부합니다.
  `flot verify`는 그 리비전 이후 바뀌었지만 어느 단계도 읽지 않은 파일, 곧 어떤 주장도
  보증하지 않는 변경도 알려 주고, 증명의 변경만이 실행의 통과를 막고 있을 때, 곧 사람이
  검토할 변경만 남았을 때 그렇다고 말하며, GitHub 액션의 실패한 job이 이를 pull request에
  표시합니다. `fails_before = true`를 둔 단계는 그 리비전 이후의 변경을 모두 되돌린
  상태에서 증명이 실패해야만 verified가 되므로, 변경 전에도 통과하던 증명은 그 변경의
  증거가 되지 않습니다. `held = ["tests/**"]`를 둔 단계는 그 파일들을 리비전의 내용으로
  둔 상태에서도 증명이 통과해야만 verified가 되므로, 테스트는 자유롭게 고칠 수 있으면서도
  스스로 느슨하게 하거나 지운 테스트만 통과하는 변경은 아무것도 증명하지 못합니다.
  `mutants`를 둔 단계는 증명이 통과하면 뮤테이션 테스트 도구(StrykerJS, cargo-mutants)를
  돌리고, 도구가 만든 뮤턴트가 모두 잡히거나 리비전에 있는 허용 목록이 사유와 함께 허용할
  때만 verified가 되므로, 코드가 어떻게 바뀌어도 통과하는 테스트는 아무것도 증명하지
  못합니다. 플러그인이 거부한 편집은 다음 실행이 기록하고, `flot guard --replay`는 지난
  Claude Code 세션을 같은 기준으로 판정합니다.
- **범위 안의 변경.** `may_change = ["src/**"]`를 둔 단계가 git이 무시하지 않는 다른
  파일을 만들거나 고치거나 지우면 실패합니다. Linux와 macOS에서는 `sandbox`로 그런 쓰기와
  네트워크를 커널이 거부하게 할 수 있습니다.
- **검증 가능한 영수증.** 모든 영수증은 다시 해시하면 자기 id가 되고, 실행의 결과와
  루트 다이제스트는 저장된 값을 읽지 않고 영수증에서 다시 계산됩니다. `flot verify`는
  저장된 모든 바이트를 다시 읽습니다.
- **믿을 수 있는 재사용.** 캐시 적중에는 같은 입력 내용과 같은 상위 영수증 위의 같은
  명령, 그리고 이 호스트의 봉인이 필요합니다. 실패는 절대 캐시되지 않습니다.
- **옮겨 다니는 증거.** `flot run --sign`은 실행을 기록하면서 바로 서명하고,
  `flot bundle`은 리뷰어가 가져와 검증할 수 있는 파일 하나를 만듭니다. 가져온 영수증은
  리뷰어가 신뢰하는 서명자가 서명했을 때만, 그 신뢰가 유지되는 동안만 로컬 작업을 대신하고,
  보고서는 그렇게 재사용한 단계마다 보증한 서명자를 밝힙니다. 새 키는 두 키가 함께 서명한
  인계 문서와 함께 오며(`flot key rotate`), 읽는 쪽은 `flot trust rotate`로 이를
  따라갑니다.
- **제한된 실행.** 시간 제한과 출력 제한은 작업을 멈추고 그 사실을 알립니다. 비용
  상한은 에이전트가 보고한 지출이 그 금액에 이르면 새 단계를 시작하지 않습니다.
- **하나의 계약.** CLI와 MCP 서버는 같은 함수를 호출하므로, 사람과 에이전트가 같은
  영수증, 결과, 다이제스트를 봅니다.

서명, 신뢰 목록, `.flot` 저장소는 [증거, 번들, 신뢰](../evidence.md) 문서에 있습니다.

## 예제 플로우

| 플로우 | 보여주는 것 |
|---|---|
| [`examples/slugify`](../../examples/slugify/flot.toml) | 에이전트 하나가 명세를 구현하고, 어떤 에이전트도 작성하지 않은 검사가 그것을 증명하며, 두 번째 에이전트가 리뷰합니다. Claude Code로 처음부터 끝까지 실행했고, [전체 이야기](../coding-agents.md#a-real-run-end-to-end)에는 이 과정에서 flot 자체에서 찾은 버그도 있습니다. 에이전트 단계를 격리하면 새로 실행하는 데 $0.48이 듭니다. |
| [`examples/slugify/compare.toml`](../../examples/slugify/compare.toml) | Claude Code와 Codex가 같은 명세를 두 후보로 구현합니다. 같은 검사가 각각을 증명하고, 통과한 것 중 가장 싼 것이 남습니다. [실제 실행 한 번](../coding-agents.md#two-agents-on-the-same-spec)과 그 과정에서 찾은 버그 두 개. |
| [`examples/agent-review.toml`](../../examples/agent-review.toml) | 명세, 구현, 리뷰를 세 개의 에이전트 단계로 나누고, 프로젝트의 테스트가 구현을 증명합니다. |
| [`examples/parallel-review.toml`](../../examples/parallel-review.toml) | 현재 diff를 독립된 에이전트 리뷰어 세 명(보안, 성능, 계약)이 동시에 검토한 뒤 테스트 게이트를 통과합니다. [실제 실행 한 번](../coding-agents.md#three-reviewers-in-parallel)에서 문서화되지 않은 기본값을 찾아냈습니다. 에이전트 단계를 격리하자 한 번 실행 비용이 $3.25에서 $0.42로 줄었습니다. |
| [`flot.toml`](../../flot.toml) | 이 저장소 자체의 검사: 도구 체인을 확인한 뒤 포맷, 빌드, CLI 테스트, 린트, 모듈 규칙, 단위 테스트를 각각 증명과 함께 실행하고, `main` 이후 변경의 모든 뮤턴트에 테스트를 맞세웁니다. |

예제는 실행하기 전에 프로젝트 루트로 복사하세요. 경로와 `.flot` 저장소는 플로우
파일 기준입니다. 에이전트 단계와 비용 집계는 [코딩 에이전트 실행](../coding-agents.md)
문서에 있습니다.

## FAQ

<details>
<summary><strong>flot은 Claude Code나 Codex 플러그인인가요?</strong></summary>

아닙니다. flot은 독립된 바이너리입니다. 어떤 에이전트와도 양방향으로 함께 동작합니다.
에이전트가 MCP로 flot을 호출하거나(`flot mcp`), flot이 에이전트를 단계로
호출합니다(`claude -p …`, `codex exec …`). flot은 에이전트 바깥에서 작업을 판정합니다.
Claude Code용으로는 선택해서 설치하는 플러그인도 있으며, 위에서 설명한 스킬과 훅을
더합니다. flot만 설치해서는 어떤 에이전트의 설정도 바뀌지 않습니다.

</details>

<details>
<summary><strong>어떤 에이전트에서 쓸 수 있나요?</strong></summary>

stdio 방식의 로컬 MCP 서버를 지원하는 모든 에이전트, 그리고 단계 안에서 쓸 수 있는
CLI가 있는 모든 에이전트입니다. Claude Code와 Codex 등록 방법은 위에, Cursor 등록 방법은
[게이트](../gate.md#for-agents) 문서에 있습니다. 프로토콜 세부 사항은
[MCP 서버](../mcp.md) 문서를 보세요.

</details>

<details>
<summary><strong>게이트는 어떤 언어를 판정하나요?</strong></summary>

Rust, JavaScript·TypeScript, Python, Go, Java입니다. Rust의 뮤턴트는 cargo-mutants가 만들고,
JavaScript·TypeScript의 뮤턴트는 프로젝트의 StrykerJS가 워크트리 밖에 체크아웃한 HEAD에서
게이트가 쓴 설정으로 만듭니다([JavaScript와 TypeScript](../gate.md#javascript-and-typescript)).
Python의 뮤턴트는 프로젝트의 mutmut이 거기서 만들고, 바뀐 줄의 뮤턴트만 테스트합니다
([Python](../gate.md#python)). Go의 뮤턴트는 gremlins가 거기서 바뀐 줄에만 만듭니다
([Go](../gate.md#go)). Java의 뮤턴트는 PIT가 거기서 바뀐 파일의 클래스에 만들고, 바뀐 줄의
뮤턴트만 판정합니다([Java](../gate.md#java)). 바뀐 파일이 게이트가 Kotlin, C#, Scala, PHP, Ruby, Swift, C, C++, Dart,
Elixir로 알아보는 파일이면 아직 뮤테이션 테스트 도구가 없는 파일로 표시되므로, 그 변경은
나머지만 판정한 `PASS`가 아니라 `UNPROVEN`이 됩니다. 문서와 설정 파일은 `other`로
나열됩니다. 플로우의 `mutants` 단계는 뮤테이션 테스트 보고서 스키마(mutation testing
report schema)를 쓰는 테스트 도구라면 무엇이든 실행할 수 있으며, StrykerJS도 그중
하나입니다.

</details>

<details>
<summary><strong>flot이 실행하는 단계를 샌드박스에 가두나요?</strong></summary>

기본으로는 아닙니다. 단계는 사용자의 권한과 환경으로 실행됩니다.
`sandbox = { write = ["src"] }`를 둔 단계는 Linux와 macOS에서 네트워크 없이, `src`
아래에만 쓰도록 실행되며, 둘 다 커널이 강제합니다(Linux는 네트워크 네임스페이스와
Landlock, macOS는 Seatbelt 프로필). 이를 강제할 수 없는 곳에서는 단계를 실행하지
않습니다. 읽기는 제한하지 않으므로 컨테이너는 아닙니다. 직접 읽어 본 플로우만
실행하고, 에이전트에게는 원래 줄 수 있는 만큼의 권한만 주세요.

</details>

<details>
<summary><strong>실행 결과가 왜 <code>unverified</code>인가요?</strong></summary>

적어도 하나의 주장이 증명으로 결론나지 않았다는 뜻입니다. 단계에 `verify` 명령이
없거나, 단계가 실패했거나 `allow_failure`로 허용됐거나, 증명이 시간 초과·강제
종료되었거나 판단 대상 파일이 바뀐 경우, 또는 Linux나 macOS에서 단계나 증명이 시작한
프로세스(데몬, `setsid`)가 그보다 오래 살아남아 중지된 경우입니다. `flot show`는
검증되지 않은 주장을 하나씩 보여 주고, `flot plan`은 실행 전에 증명이 없는 주장을 알려
줍니다.

</details>

<details>
<summary><strong>flot이 내 코드를 어딘가로 보내나요?</strong></summary>

아닙니다. flot은 로컬에서 실행되며 네트워크 코드가 없습니다. `flot push`와
`flot pull`은 실행을 공유하려고 `git`을 실행하며, 여러분이 지정한 원격에 여러분이 실행할
때만 연결합니다. 공유되는 실행에는 단계의 출력 전체가 들어 있으므로, `flot bundle`과
`flot push`는 자격 증명처럼 보이는 것(GitHub·클라우드·모델 제공자 토큰, 개인 키)이 든
실행을 거부하고 그것이 든 단계를 알려 줍니다. 단계로 실행하는 에이전트는 각자의 제공자와
각자의 데이터 정책에 따라 통신합니다.

</details>

<details>
<summary><strong>Windows에서 동작하나요?</strong></summary>

네. [Git for Windows](https://gitforwindows.org)가 설치되어 있어야 합니다. 플로우는 모든
플랫폼에서 `sh` 기준으로 작성하며, flot은 Git for Windows에 들어 있는 `sh`로 단계를
실행합니다. 단계와 그 단계가 시작한 모든 프로세스는 Windows 작업 개체(job object)에
묶이므로, 시간 초과나 Ctrl-C가 전부를 멈추고, flot 자체가 강제 종료될 때도 마찬가지입니다
(Linux와 macOS에서는 lifeline 프로세스가 이 일을 합니다). 테스트 스위트를 Windows에서도
실행합니다. `flot gate`도 Windows에서 돌지만, 뮤턴트를 schemata로 한 번에 빌드해 더 빠르게
만드는 방식은 Unix에서만 됩니다. 설치는 `cargo install flot-cli`로 합니다. Windows에는
시그널과 실행 권한 비트가 없어서, 강제 종료된 증명은 받은 종료 코드로 판정되고, git이
추적하는 입력 파일은 Linux와 macOS에서처럼 git에 기록된 실행 권한 비트로 키를 만듭니다.
git이 추적하지 않는 파일은 Linux나 macOS에서 실행 권한이 있으면 Windows에서 키가
달라집니다.

</details>

<details>
<summary><strong>버그를 만나면 어떻게 하나요?</strong></summary>

`cargo install flot-cli`로 업데이트한 뒤 다시 시도하세요. 그래도 재현되면
`flot --version`, 플로우 파일, 실행한 명령과 출력을 담아
[이슈를 열어 주세요](https://github.com/tobilife/flot/issues).

</details>

## 문서

- [게이트](../gate.md): `flot gate`, 판정, 정책과 영수증, 오케스트레이터 프롬프트에 넣을 안내문, 한계.
- [게이트를 믿을 수 있는가](../trust.md): 릴리스 사이에 고정되는 것, 판단할 수 없을 때 어느 쪽으로 실패하는지, 에이전트가 넘을 수 있는 것과 없는 것, flot 없이 영수증을 확인하는 법.
- [플로우 작성](../flows.md): 단계, 키, 영수증, 주장, 재시도(attempts), 후보 비교(candidates), 예산, 동시 실행, 출력, 보호된 증명, 변경 범위, 샌드박스.
- [CI에서](../ci.md): GitHub 액션, 풀 리퀘스트 보고서, 개발자가 서명한 실행의 재사용.
- [CLI 레퍼런스](../cli.md): 명령, 실행과 플로우 지정, `--json`, 종료 코드.
- [MCP 서버](../mcp.md): 등록, 도구, 응답, 오류, 취소.
- [코딩 에이전트 실행](../coding-agents.md): 에이전트 실행 전체 사례, 실패 내용을 받아 다시 시도하기, 두 에이전트 비교, 비용과 비용 상한.
- [증거, 번들, 신뢰](../evidence.md): 번들, git 원격으로 공유하기, 서명, 키 교체, 신뢰 목록, `.flot` 저장소.
- [아키텍처](../architecture.md): 계층, 강제되는 의존성 규칙, 현재 범위.

취약점은 [SECURITY.md](../../SECURITY.md)를 통해 제보해 주세요.

## 기여하기

[이슈를 열어](https://github.com/tobilife/flot/issues) 버그를 제보하거나 기능을 제안해
주세요. [풀 리퀘스트를 보내](https://github.com/tobilife/flot/pulls) 주셔도 됩니다. 개발
환경과 검사 방법은 [CONTRIBUTING.md](../../CONTRIBUTING.md)에 있습니다.

## 라이선스

[MIT](../../LICENSE)
