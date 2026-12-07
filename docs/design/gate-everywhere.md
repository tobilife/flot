# 설계: `flot gate`를 누구나 쓰고 싶은 머지 게이트로

상태: 설계 초안 (2026-11-29, flot 0.2.15 기준). M1–M5는 0.3.0으로 나갔다(§3). 사용자 승인 필요 항목은 §10.
이 문서만 읽고 새 세션에서 작업을 시작할 수 있도록 썼다. 코드 위치는 0.2.15
(`2b0cde7`) 기준이며, 작업 전 `git log`로 그 뒤 바뀐 것을 확인한다.

## 목차

0. [새 세션 시작 절차](#0-새-세션-시작-절차)
1. [현재 상태 (사실)](#1-현재-상태-사실)
2. [목표, 비목표, 원칙](#2-목표-비목표-원칙)
3. [실행 순서와 마일스톤](#3-실행-순서와-마일스톤)
4. [P1 한 줄 실행과 배포](#4-p1-한-줄-실행과-배포)
5. [P2 에이전트 자기 루프](#5-p2-에이전트-자기-루프)
6. [P3 다른 언어](#6-p3-다른-언어)
7. [P4 예측 가능한 시간](#7-p4-예측-가능한-시간)
8. [P5 동등 뮤턴트](#8-p5-동등-뮤턴트)
9. [P6 실측 보고서](#9-p6-실측-보고서)
10. [사용자 결정 항목](#10-사용자-결정-항목)
11. [위험](#11-위험)
12. [용어](#12-용어)

---

## 0. 새 세션 시작 절차

### 0.1 저장소와 작업 위치

- 저장소: <https://github.com/tobilife/flot>, crate 이름 `flot-cli`, 바이너리 `flot`.
- `/mnt/d/dev/flot`는 Windows 드라이브(느림, 대소문자 구분 없음: `docs/AGENTS.md`와
  `docs/agents.md`가 같은 파일로 보인다). 빌드와 테스트는 ext4 클론에서 한다:

  ```sh
  git clone https://github.com/tobilife/flot ~/flot-<작업이름>
  cd ~/flot-<작업이름>
  git switch -c <브랜치>
  export CARGO_TARGET_DIR=/home/tobilife/moved/target   # 공유 빌드 디렉터리
  ```

- `gh`는 `export PATH=$HOME/bin:$PATH` 뒤에 쓴다.
- 커밋은 `git -c commit.gpgsign=false commit ...`.

### 0.2 기계 부하 규칙 (어기면 사용자 PC가 멈춘다)

- 무거운 작업(전체 테스트, cargo-mutants, 게이트 측정)은 **한 번에 하나만**. self-check와
  mutants를 동시에 돌리지 않는다. 컴파일을 서브에이전트에 맡기지 않는다.
- 로컬 컴파일: `nice -n 19 cargo ... -j 4` (백그라운드 작업이 돌 때는 `-j 2`).
- 백그라운드 작업은 스크립트 파일로 만들어 4코어/8GB로 묶는다:

  ```sh
  systemd-run --user --unit=<이름> --collect -p CPUQuota=400% -p MemoryHigh=8G \
    -p MemoryMax=8G -p OOMPolicy=continue -p Nice=19 \
    --setenv=PATH=/home/tobilife/.cargo/bin:/home/tobilife/bin:/usr/local/bin:/usr/bin:/bin \
    --setenv=HOME=/home/tobilife bash /tmp/<스크립트>.sh
  ```

  스크립트는 로그 끝에 `echo "exit $?"`를 남기고, 15초 간격으로 로그를 확인한다. 긴
  `sleep`으로 막지 않는다. 히어독은 `<<'XEOF'`로 쓰고, 쓰기 전에 `mkdir -p`.

### 0.3 로컬 검증 (PR마다)

`/tmp`는 세션마다 사라지므로 아래를 그대로 쓴다 (`gate-lite`):

```sh
set -e
cargo fmt --check
cargo clippy -q --locked --all-targets -- -D warnings
cargo clippy -q --locked --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo clippy -q --locked --all-targets --target aarch64-apple-darwin -- -D warnings
RUSTUP_TOOLCHAIN=1.89 cargo check -q --locked --all-targets
echo GATE_OK
```

그 뒤 `nice -n 19 cargo test -q --locked -j 4 -- --test-threads=4`. 바뀐 코드는
`cargo mutants --in-diff <diff> --exclude-re "tests::" -j 3 -- -- --test-threads=4`로
돌려서 놓친 뮤턴트(MISSED)를 0으로 만든다. 놓친 뮤턴트는 테스트로 잡거나, 테스트할 수
있게 구조를 바꾼다. 허용 목록(`mutants.allow.toml`)은 사람만 쓰며 지금은 없다.
동등 뮤턴트로 보이면 사용자에게 보고한다.

### 0.4 프로젝트 규칙 (어기면 `rules` 단계나 리뷰에서 막힌다)

- **300줄 제한**: `.rs` 파일은 테스트를 포함해 300줄 이하. 넘기 전에 역할별로 나눈다.
  자식 모듈은 `src/<path>/<module>/`에 두고 부모 파일은 남긴다 (`mod.rs` 금지).
  `tests/architecture.rs`의 `LONG`은 내리기만 한다.
- **계층**: `core` → `store` → `engine` → `service` → `adapters`, 아래 방향으로만 의존한다.
  `core`는 IO를 하지 않는다. adapters는 engine을 import하지 않고, 서로를 import하지 않는다
  (`crate::adapters::...` 경로 금지). 하위 모듈 공개 범위는 `args/actions.rs`처럼
  `pub(in super::super)`.
- **테스트 위치**: `tests/**`는 self-check에서 main에 고정(held)된다. `tests/`를 고치거나
  새 파일을 만들면 `cli`/`rules` 단계가 UNVERIFIED가 되어 사람이 머지해야 한다. 그래서
  게이트 테스트는 `src/service/gate/tests*`, `src/adapters/cli/gate/tests.rs`처럼 `src/`
  안의 lib 테스트로 둔다. `src/engine/runner/tests.rs` 아래 모듈에는 `#[cfg(unix)]`.
- **진짜 테스트만**: 기본값이나 동어반복을 테스트하지 않는다. 분기, 경계, 오류를 테스트한다.
- **문서**: 동작이 바뀌면 `docs/gate.md`(또는 해당 문서), `docs/cli.md`, `CHANGELOG.md`의
  `## Unreleased`를 같은 PR에서 고친다. README 첫 화면을 바꾸면 `docs/readme/README_ko.md`와
  `README_zh.md`도 같이 고친다.
- **`flot.toml`을 고치지 않는다** (drift로 잡힌다).
- **지어내지 않는다**: 측정한 숫자만 쓴다. 계산한 값은 계산했다고 적는다. 서드파티 도구의
  동작은 이 문서에서 `[확인 필요]`로 표시한 곳은 작업 전에 실제로 확인한다.
- **포지셔닝**: 게이트가 증명하는 것은 *테스트가 바뀐 코드의 변경을 잡는다*는 것이지 코드가
  옳다는 것이 아니다. 문서와 출력에서 절대 과장하지 않는다.

### 0.5 머지 흐름

PR을 만들고 CI(check 3개 OS, msrv, action)를 본다. main은 일자 이력을 유지한다:
`git push origin <브랜치>:main` 뒤 브랜치를 지운다. 쌓인 PR은 base를 main으로 바꾼다.
**머지는 사용자가 지시한 PR만** 한다. 릴리스 절차는 `Release 0.2.15` 커밋(`2b0cde7`)을
본보기로 한다: Cargo.toml, Cargo.lock, action.yml `default`, docs/ci.md `uses`,
plugin.json `version`, CHANGELOG `## Unreleased`→버전, README 3개의 최신 릴리스 줄. 그다음
`v<버전>` 태그를 push하면 release.yml이 check, 빌드 5개, GitHub release, crates.io 게시를 한다.

---

## 1. 현재 상태 (사실)

### 1.1 게이트 코드 (0.2.15)

| 계층 | 파일 | 하는 일 |
|---|---|---|
| core | `src/core/gate.rs` | 재수출: `parse_policy, Policy, BUDGET_SECS, Base, Envelope, Head, Mutant, Receipt, Signature, Signed, Unsigned, SCHEMA, hides_mutants, scope, Scope, Unproven, judge, Verdict` |
| core | `src/core/gate/policy.rs` (153줄) | `Policy`(`deny_unknown_fields`). 키: `code`(기본 `**/*.rs`), `review`(build.rs, `.cargo/**`, rust-toolchain*), `exclude`, `exclude_re`, `all_features`(기본 true), `features`, `cap_lints`(true), `timeout_secs`, `build_timeout_secs`, `jobs`, `memory_mb`, `allow_timeouts`(false), `budget_secs`(3600), `test_args`. `args()`는 `--no-config`로 시작한다. glob은 `require_literal_separator` |
| core | `src/core/gate/scope.rs` (91줄) | 파일 분류 순서: review→unproven, 코드 아님→other, 삭제→deleted, 제외→excluded, 판정 diff에 없음→left_out, 추가 0줄→deleted, cargo-mutants가 안 봄→unproven, `mutants::skip` 있음→unproven, 나머지→judged |
| core | `src/core/gate/verdict.rs` (96줄) | `Verdict{Pass,Fail,Unproven,Error}`, 종료 코드 0/1/2/3. FAIL이 UNPROVEN보다 우선. 타임아웃/OOM은 `allow_timeouts`가 아니면 FAIL |
| core | `src/core/gate/receipt.rs` (155줄) | `SCHEMA`=`flot-gate-receipt-v1`. `Receipt{schema,tool,engine,base,head,diff_digest,policy_digest,verdict,reasons,mutants,timed_out,unviable,scope,jobs,duration_ms}`, `Envelope{receipt,digest,signature}`, 서명은 ed25519(`Signed{key,signature}`) 또는 `"unsigned"` |
| core | `src/core/mutants/cargo.rs` (213줄) | cargo-mutants `outcomes.json`+`mutants.json` 읽기. `CargoMutant{name,file,span}`, `Tested{Caught,Missed,Timeout,OutOfMemory,Unviable}`, `Outcome`, `outcomes()` |
| core | `src/core/mutants/schema.rs` (129줄) | Stryker 등이 쓰는 mutation-testing-report-schema v1/v2 읽기(flow의 mutants 단계용). 게이트는 아직 안 쓴다 |
| core | `src/core/mutants/changes.rs` (+`changes/`) | diff에서 옮긴 줄, 주석/서식만 바뀐 줄, 테스트 줄을 빼는 필터. `changes(diff)`, `files(diff) -> Vec<Changed{path,deleted,added}>`. **이미 여러 언어를 안다**: `inert.rs`의 `is_test`(`tests/`, `__tests__/`, `x_test.go`, `x.test.ts`, `x.spec.js`, `test_x.py`…)와 `BRACED` 확장자 목록 |
| core | `src/core/mutants/allow.rs` (50줄) | flow용 허용 목록: `[[allow]]`, `Allowed{file,mutation,code(치환되는 코드의 digest),line,reason}`, `judge()`. P5에서 재사용한다 |
| engine | `src/engine/gate.rs` (238줄) | `change(root, base)`(최상위, 깨끗한 트리, merge-base..HEAD), `ITS_VARIABLES`(cargo-mutants 환경변수 해제), `environment()`(debug info 끔), `engine()`, `visited()`(`--list-files --json`), `listed()`(`--in-diff --list --json --diff`), `Run`, `test()` |
| engine | `src/engine/git/commits.rs` | `commit_of`, `tree_of`, `merge_base`, `top`, `uncommitted`, `diff_between`, `raw_between`, `committed_only` |
| engine | `src/engine/capacity.rs` | 동시 job 수: `jobs(cores, available, memory)`, `MOST_JOBS=8`, `MEMORY`=3 GiB |
| service | `src/service/gate.rs` (221줄) | `Request{root,base,policy,out,key}`, `gate()`: policy/out/key가 워크트리 밖인지 확인, change, out 비어 있는지, changes.diff 쓰기, scope, 목록, jobs, test, judge, receipt.json 쓰기 |
| service | `src/service/gate/verify.rs` (109줄) | `verify(root,path,policy,trust)`: schema, 서명자, `--trust`, policy digest, 깨끗한 트리, HEAD, tree, merge base, raw diff digest |
| adapters | `src/adapters/cli/args/gate.rs` (44줄) | `GateArgs{base,policy,out,key,action}` — **`--base`, `--policy`, `--out` 모두 필수**. `GateAction::{Verify{receipt,policy,trust}, Key{path}}` |
| adapters | `src/adapters/cli/gate.rs` (216줄) | 사람용 출력과 `--json`(Envelope 그대로). 오류는 `ERROR …`/`{"verdict":"ERROR","error":…}` 종료 3, verify 거부는 종료 4(`REFUSED`) |
| adapters | `src/adapters/cli.rs` | `Command::Gate`는 `Workspace::locate` 전에 처리된다(flow 없이 동작) |

테스트: `src/core/gate/tests*`, `src/service/gate/tests.rs`(`Fixture`: 임시 crate+git),
`tests/verdicts.rs`, `tests/scope.rs`, `src/engine/gate/tests.rs`, `src/engine/git/commits/tests.rs`,
`src/adapters/cli/gate/tests.rs`.

### 1.2 배포와 통합 (0.2.15)

- 릴리스 바이너리 5개: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
  `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`. 이름은
  `flot-v<버전>-<target>.tar.gz`(Windows `.zip`)와 `.sha256`, 빌드 출처 attestation 포함.
- GitHub Action `action.yml`(composite): **flow 전용**(`flot run`/`flot verify`). 설치 단계가
  target 판별, 다운로드, sha256, `gh attestation verify`를 한다. 게이트용 Action은 없다.
- MCP 서버(`src/adapters/mcp/`): 도구 `flot_plan, flot_run, flot_show, flot_explain,
  flot_verify, flot_diff, flot_receipt, flot_read_object, flot_step_output, flot_runs,
  flot_search`. `serve_mcp(&Workspace)`라서 flow(`flot.toml`)가 있어야 뜬다. 게이트 도구는 없다.
- Claude Code 플러그인(`plugins/claude-code/`): `skills/flot/SKILL.md`(flow용),
  `hooks/hooks.json`(`PreToolUse`에서 `flot guard --hook`), `.mcp.json`.
- 의존성은 적다: anyhow, clap, ed25519-dalek, getrandom, glob, hex, ignore, serde,
  serde_json, sha2, toml (+libc, windows-sys). C 빌드 의존성은 없다.

### 1.3 측정한 값 (이 값만 문서에 인용한다)

| 무엇 | 조건 | 결과 |
|---|---|---|
| 데모 FAIL (`is_adult`) | 디버그 빌드, `jobs = 1` | 뮤턴트 3개, 2개 잡음 1개 놓침, 종료 1, 0.92초 |
| 데모 PASS | 위와 같음 | 3개 모두 잡음, `duration_ms` 919 |
| flot 자기 자신 `2e9c281` vs `73c686d` | 4코어 제한, Intel Core Ultra 7 265K, WSL2, `jobs = 3`, `exclude_re = ["tests::"]` | 뮤턴트 39개(32 잡음, 7 빌드 안 됨), PASS, 2분 57초, 기준 빌드 14초+테스트 15초, 최대 RSS 867 MB |
| PR #79 diff (cargo-mutants 직접) | 위와 같은 기계, `-j 3` | 뮤턴트 199개, 18분(벽시계 19분 14초), 19개 놓침 |
| CI self-check mutants 단계, PR #79 | GitHub runner | 23분 20초로 추정, 예산 20분 초과로 **한 개도 테스트하지 않음** → UNVERIFIED |

### 1.4 오늘 드러난 약점 (이 설계가 고치려는 것)

1. 첫 실행에 플래그 3개(`--base --policy --out`)가 필수다.
2. Rust만 판정한다(cargo-mutants 고정).
3. 큰 diff는 예산을 넘으면 아무것도 판정하지 못한다.
4. 동등 뮤턴트 하나면 영원히 FAIL이고, 출구는 `exclude_re`(정책 수정)뿐이다.
5. 에이전트가 직접 부를 통로(MCP, 플러그인 skill, Action)가 flow 전용이다.
6. "써야 하는 이유"를 보여줄 데이터가 없다.

---

## 2. 목표, 비목표, 원칙

### 목표

- G1: 아무 저장소에서나 `flot gate` 한 줄로 30초 안에 첫 판정을 본다(작은 diff 기준).
- G2: 에이전트(Claude Code, Codex, Cursor 등)가 "완료"라고 말하기 전에 스스로 게이트를 돌리고,
  FAIL 출력을 보고 테스트를 보강하는 루프가 기본 동작이 된다.
- G3: 판정 대상을 Rust 밖으로 넓힌다. 순서: TS/JS → 배포 → C#, Scala(Stryker 계열) → Python →
  Java, Kotlin(PIT) → Go → PHP, Ruby, Swift, C/C++, Dart, Elixir. 전체 표는 §6.4.
- G4: 머지 조건으로 쓸 수 있게, 정해진 시간 예산 안에서 항상 판정이 나온다. "판정 못 함"으로
  끝나지 않는다.
- G5: 동등 뮤턴트를 사람이 검토해 허용할 수 있고, 그 허용도 영수증에 묶인다.
- G6: 공개 데이터로 문제의 크기를 보여준다.

### 비목표

- 다른 언어로 flot을 다시 짜기. 구현은 Rust 단일 바이너리를 유지한다.
- flow 기능 확장. flow는 "고급"으로 내리고 게이트 문서와 README에서 앞세우지 않는다.
- 정확성 증명. 게이트는 테스트 효과성만 보인다.
- 실행할 때 `curl | sh` 설치. `flot guard`가 막는 패턴이고, 우리 배포도 그 원칙을 지킨다.

### 설계 원칙 (모든 단계에 적용)

- **보수적 판정**: 확신이 없으면 PASS가 아니라 UNPROVEN이다. 테스트한 뮤턴트 중 하나라도 놓치면
  FAIL이다(놓친 뮤턴트는 실제로 존재하는 반례이므로, 일부만 테스트했어도 FAIL은 옳다).
- **게이트가 정책을 가진다**: 저장소 안의 설정(cargo-mutants config, Stryker config 등)은 판정을
  넓히지 못한다. 외부 도구를 돌릴 때는 게이트가 만든 설정만 쓰도록 강제한다.
- **결정적 동작**: 같은 HEAD, 같은 정책, 같은 엔진 버전이면 같은 뮤턴트 목록, 같은 shard 배정.
- **영수증 하나**: 무엇을 했든 결과는 한 영수증으로 모이고 `verify`가 저장소와 대조한다.
- **0개 = 증명 없음**: 뮤턴트가 없거나 전부 빌드되지 않으면 UNPROVEN.

---

## 3. 실행 순서와 마일스톤

사용자가 말한 1–6번을 이 문서는 P1–P6으로 부른다. 의존 관계 때문에 실행 순서는 번호와 다르다.

```
M1  P1a 한 줄 실행 (기본 base/policy/out)                 ── 의존 없음  [완료, PR #80 머지 2026-12-04]
M2  P1b 게이트 Action + PR 코멘트/주석                       ── M1  [완료, PR #82 + #83 머지 2026-12-04]
M3  P2  MCP flot_gate + 플러그인 skill                      ── M1  [완료, PR #85 + #86 main에 넣음 2026-12-04]
M4  P3a 엔진 추상화 + 영수증/정책 v2 (cargo-mutants만)       ── M1  [완료, PR #87 + #88 + #89 머지 2026-12-04. Tester trait는 M7로]
M5  P5  동등 뮤턴트 허용 목록                               ── M4 (Mutant.code 필요)  [완료, PR #90 머지 2026-12-04]
M6  P4a 예산 안 부분 판정 + P4b shard/merge                  ── M4
M7  P3b Stryker 엔진(TS/JS) + 스크래치 체크아웃              ── M4, M6
M8  P1c npm/PyPI/Homebrew 배포                             ── M7 (비 Rust 사용자가 쓸 게 있어야 의미)
M9  P3d Stryker 계열 확장: C#(Stryker.NET), Scala(Stryker4s) ── M7 (리포트 형식 공유)
M10 P3c 자체 엔진(tree-sitter): Python                      ── M7
M11 P3e PIT 어댑터: Java, Kotlin                            ── M7
M12 P3c 자체 엔진 확장: Go                                  ── M10
M13 P3f 나머지: PHP, Ruby, Swift, C/C++, Dart, Elixir        ── M10 (언어마다 PR 따로)
M14 P6  실측 보고서                                        ── M2, M7 (Python, Java 뒤 표본 확대)
```

자체 엔진의 언어 순서는 Python → Go다(사용자 결정, 2026-11-29: Python 사용자가 더 많다).

각 마일스톤은 PR 1–3개로 나눈다. 한 PR은 한 가지 행동 변화와 그 테스트, 문서, CHANGELOG를
담는다. 릴리스는 사용자가 정한다. 추천: M1+M2+M3을 묶어 0.3.0, M4–M6을 0.4.0, M7–M8을
0.5.0("TS 지원"), M9–M10을 0.6.0, M11–M12를 0.7.0, M13은 언어마다 마이너 릴리스.

**실제 릴리스 (2026-12-04, 사용자 승인)**: M1–M5와 두 차례 QA 수정(PR #91–#93)을 0.3.0으로 냈다.
0.2.x 사용자에게 바로 닿아야 할 수정(trust 동시 편집, 동시 run의 id, push 경합, SIGKILL 뒤 남는
자식, MCP stdin EOF)이 며칠짜리 M6에 묶이지 않게 하려는 것이다. M6은 0.4.0으로 내고, 영수증은
그때 v3로 올린다(D5 수정).

---

## 4. P1 한 줄 실행과 배포

### 4.1 P1a: `flot gate`의 기본값 (M1)

**목표 동작**

```sh
$ flot gate
FAIL  3 mutants, 2 caught, 1 missed  (HEAD 18996edad9e8 since origin/main at 76ef5fe8b2c8)
...
receipt  ~/.local/state/flot/gate/<repo>/<head12>-<ms>/receipt.json  (unsigned)
```

**계약**

- `--base` 생략 시, 아래 순서로 처음 해석되는 것을 쓴다. 영수증의 `base.rev`에는 해석된
  이름(예: `origin/main`)을 적는다. 다 실패하면 ERROR로 끝내고, 시도한 이름을 모두 알리며
  `--base`를 쓰라고 안내한다.
  1. `git symbolic-ref --quiet refs/remotes/origin/HEAD` → `origin/<branch>`
  2. `origin/main`
  3. `origin/master`
  4. `main`
  5. `master`

  HEAD 자신과 같은 커밋이면 건너뛴다. 예를 들어 main에서 `main`을 base로 쓰면 diff가 비기 때문이다.
- `--policy` 생략 시 내장 기본값(`parse_policy("")`)을 쓴다. `policy_digest`는 **빈 바이트열의
  digest**다. 빈 정책 파일과 내장 기본값은 의미가 같으므로 digest도 같다. `verify`도
  `--policy`를 생략하면 빈 바이트열로 대조한다. 영수증 스키마는 바뀌지 않는다.
- `--out` 생략 시 상태 디렉터리 아래 새 디렉터리를 만든다.
  - Linux/macOS: `${XDG_STATE_HOME:-$HOME/.local/state}/flot/gate/<repo-id>/<head12>-<unix_ms>`
  - Windows: `%LOCALAPPDATA%\flot\gate\...`
  - `<repo-id>`는 워크트리 최상위 절대경로의 digest 앞 12자다.
  - 의존성을 늘리지 않도록 환경변수만으로 정한다. `dirs` crate는 쓰지 않는다.
  - 이 경로도 기존 `outside()` 검사를 통과해야 한다. 워크트리 안이면 ERROR다.
- `--key` 생략 시 지금처럼 `"unsigned"`.
- Rust 외 저장소: M4 전까지는 `Cargo.toml`이 최상위에 없으면 ERROR로 끝낸다. 메시지:
  "flot gate judges Rust for now: no Cargo.toml at the top of the work tree". cargo-mutants가 내는
  모호한 실패 대신 분명하게 알린다.
- `flot gate verify RECEIPT`도 `--policy`를 생략할 수 있다(위 규칙).

**바꿀 파일**

- `src/adapters/cli/args/gate.rs`: `required = true` 제거, `base: Option<String>`.
- `src/engine/git/commits.rs` 또는 새 `src/engine/git/base.rs`: `fn default_base(&self) -> Result<String>`.
  commits.rs가 300줄에 가까워지면 새 파일로 둔다.
- `src/service/gate.rs`: `Request.base: Option<&str>`, `Request.policy: Option<&Path>`,
  `Request.out: Option<&Path>`. 기본 out 경로 계산은 `service/gate/out.rs`(새 파일, IO 포함)에 둔다.
  service/gate.rs는 지금 221줄이므로 늘리지 말고 나눈다.
- `src/service/gate/verify.rs`: policy 선택적.
- `src/adapters/cli/gate.rs`: 출력에 해석된 base 이름과 out 경로를 표시한다.
- 문서: `docs/gate.md`("A run" 절의 첫 명령을 `flot gate`로), `docs/cli.md`, README 3개 첫 화면의
  데모 명령, CHANGELOG.

**테스트** (`src/service/gate/tests/`에 새 파일 `defaults.rs`)

- `origin/HEAD`가 없고 `main`만 있으면 `main`을 쓴다. 영수증 `base.rev == "main"`.
- `origin/main`과 `main`이 둘 다 있으면 `origin/main`을 쓴다. fixture에 bare remote를 만들어
  `git push`로 확인한다.
- 후보가 하나도 없으면 ERROR이고, 메시지에 시도한 이름이 모두 나온다.
- 정책을 생략한 영수증과 빈 정책 파일로 만든 영수증의 `policy_digest`가 같다. 생략으로 만든
  영수증을 `verify`에서 `--policy` 없이 대조하면 통과하고, `allow_timeouts = true` 정책으로
  대조하면 거부된다.
- out을 생략하면 `XDG_STATE_HOME`(테스트에서 임시 디렉터리로 설정) 아래 만들어진다.
  `XDG_STATE_HOME`이 워크트리 안이면 거부된다.
- 환경변수를 바꾸는 테스트는 서로 간섭한다. 그래서 out 경로 계산을
  `fn out_dir(env: impl Fn(&str) -> Option<OsString>, top, head, now)` 순수 함수로 두고,
  env를 클로저로 주입해 테스트한다(`engine/gate.rs`의 `environment(set)`과 같은 패턴).

**수용 기준**: 위 테스트가 통과한다. `/tmp/gatefix` 같은 데모 저장소에서 `flot gate`만으로 FAIL과
PASS가 나온다. 문서의 모든 예시 명령이 플래그 없이도 동작한다.

### 4.2 P1b: 게이트 GitHub Action (M2)

**목표 사용법**

```yaml
# .github/workflows/gate.yml
on: pull_request
permissions: { contents: read, pull-requests: write }
jobs:
  gate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with: { fetch-depth: 0 }
      - uses: tobilife/flot/gate@v0.3.0
        with:
          policy: .github/flot-gate.toml   # 생략하면 내장 기본값
```

**정책 파일 위치 문제**: 게이트 원칙은 "정책은 워크트리 밖". Action에서는 체크아웃한 PR의 파일이
곧 워크트리다. PR이 정책 파일을 고칠 수 있으면 원칙이 깨진다. 해결:

- Action은 `policy` 입력으로 받은 경로를 **base 커밋에서** 읽는다
  (`git show <merge-base>:<path> > $RUNNER_TEMP/policy.toml`). PR이 고친 정책은 그 PR의 판정에
  쓰이지 않는다.
- 이것은 flow의 `proofs_from`과 같은 생각이다. 문서에 "정책 변경은 머지된 뒤부터 적용된다"고 쓴다.
- 정책이 base에 없으면(처음 도입하는 PR) 내장 기본값을 쓰고 경고 주석을 단다.

**입력과 출력**

| 입력 | 기본값 | 뜻 |
|---|---|---|
| `version` | 릴리스 버전 | 설치할 flot. `path`면 PATH의 flot |
| `base` | PR이면 `origin/${{ github.base_ref }}`, 아니면 비움(P1a 규칙) | 판정 기준 |
| `policy` | 비움(내장 기본값) | base 커밋에서 읽을 정책 경로 |
| `signing-key` | 비움 | 서명 키 내용(secret). `$RUNNER_TEMP`에 0600으로 쓴다 |
| `fail-on` | `fail,error` | 이 판정이면 job을 실패시킨다. `unproven`을 넣으면 엄격 모드 |
| `comment` | `true` | PR 코멘트 하나를 만들고 갱신한다 |
| `install-tester` | `true` | cargo-mutants 설치(`taiki-e/install-action@v2`, `tool: cargo-mutants`) |

| 출력 | 뜻 |
|---|---|
| `verdict` | `PASS`/`FAIL`/`UNPROVEN`/`ERROR` |
| `receipt` | 영수증 경로. `actions/upload-artifact`로 `flot-gate-receipt` 이름으로 올린다 |

**구조**

- 새 composite action `gate/action.yml`을 둔다. `uses: tobilife/flot/gate@<tag>`로 쓴다.
- 설치 스크립트를 루트 `action.yml`과 공유해야 한다. composite action은 같은 저장소의 다른
  action을 상대 경로로 `uses:` 할 수 없다. 확인함(2026-12-04): `uses: ./x`는 action 디렉터리가 아니라
  `$GITHUB_WORKSPACE` 기준이고, `uses:`는 식(`${{ github.action_path }}`)을 받지 않는다
  (actions/runner#2101 미구현). `run:`에서 `$GITHUB_ACTION_PATH`는 쓸 수 있다.
  그래서 설치 로직을 `scripts/install-flot.sh`로 옮기고, 두 action이 모두
  `bash "${{ github.action_path }}/../scripts/install-flot.sh"` 형태로 부른다. 루트 action은
  `${{ github.action_path }}/scripts/...`.
- `tests/readme.rs`의 `the_github_action_installs_the_release_being_built`가 `action.yml`의
  `default` 버전을 검사한다. `gate/action.yml`의 기본 버전도 이 검사를 받게 하려면 `tests/`를
  고쳐야 하고, 그러면 사람이 머지해야 한다. 이 PR은 사람 머지 대상으로 계획한다.
- base가 얕은 클론이라 merge-base가 없으면, `fetch-depth: 0`을 쓰라는 오류로 끝낸다.
  자동 deepen은 하지 않는다. 결정적이지 않기 때문이다.

**PR 코멘트와 인라인 주석**

- 새 렌더러 `flot gate report RECEIPT [--markdown | --annotations]`
  (`src/adapters/cli/gate/report.rs`, 새 파일). Action은 이것만 부른다. 셸에서 JSON을 파싱하지 않는다.
- `--markdown` 형식:
  - 첫 줄: 판정과 집계. 예: `**FAIL** · 3 mutants, 2 caught, 1 missed`
  - 놓친 뮤턴트마다 `file:line`, 변이 설명, diff(-/+ 줄만), "no test catches this mutation"
  - unproven 파일과 그 이유
  - 맨 끝에 "This shows the tests catch changes to the changed code, not that the code is right."
  - 코멘트를 갱신할 때 찾을 표식 `<!-- flot-gate -->`
- `--annotations`: 놓친 뮤턴트마다 `::error file=<f>,line=<l>,title=flot gate: no test catches this::<mutation>`.
  PR diff에 줄 단위로 표시된다. unproven 파일은 `::warning file=<f>::<reason>`.
- 코멘트 게시는 기존 `action.yml`이 하는 방식을 따른다. 작업 전에 `action.yml`의 comment 단계를 읽는다.

**테스트**

- `src/adapters/cli/gate/tests.rs`: 고정 Envelope로 markdown과 annotations 출력을 검사한다.
  파일명에 `,`나 `:`가 있으면 annotation 속성 이스케이프(`%2C`, `%3A`)를 해야 한다
  확인함(2026-12-04, actions/toolkit `packages/core/src/command.ts`): 메시지는 `escapeData`로 `%`→`%25`,
  CR→`%0D`, LF→`%0A`, 속성 값은 `escapeProperty`로 여기에 `:`→`%3A`, `,`→`%2C`를 더한다. `%`를 먼저 바꾼다.
- Action 자체는 CI에 새 job `gate-action`을 두어 검사한다. job은 `act` 없이 이 저장소의 테스트용
  작은 crate(`examples/gate-demo`, 새로 만듦)에 약한 테스트 커밋과 고친 커밋을 만들고 action을
  돌린다. `fail-on` 동작은 출력 `verdict`로 확인한다.
  ci.yml 수정은 리뷰가 필요하다. 이 PR도 사람 머지 대상이다.

**수용 기준**: 데모 PR에서 FAIL이면 job이 빨갛게 되고, 놓친 줄에 인라인 주석이 달리고, 코멘트 하나가
갱신된다. 고친 뒤 PASS가 되고 영수증 artifact가 올라간다.

### 4.3 P1c: npm, PyPI, Homebrew (M8)

비 Rust 사용자가 쓸 기능(P3b)이 생긴 다음에 한다. 그 전에 배포하면 설치하자마자 "Rust만
판정합니다"를 보게 된다.

- **이름**: npm의 `flot`은 jQuery 차트 라이브러리 Flot이 쓰고 있을 가능성이 높다
  `[확인 필요: npm view flot]`. PyPI `flot`도 확인해야 한다. 후보는 `flot-cli`(crates.io와 같음)
  또는 `@tobilife/flot`. 사용자 결정 D3.
- **npm**: esbuild와 biome가 쓰는 방식이다.
  - 메인 패키지 `flot-cli`에 `bin/flot.js` 런처를 두고, `optionalDependencies`에 플랫폼 패키지
    5개(`@flot-cli/linux-x64-musl` 등, `os`/`cpu` 필드로 고름)를 둔다.
  - 런처는 해당 패키지의 바이너리를 `child_process.spawnSync`로 실행하고 종료 코드를 그대로 넘긴다.
    종료 코드 0–4 계약이 유지되어야 한다.
  - 패키지 내용은 릴리스 산출물에서 만든다(다시 빌드하지 않는다).
  - npm provenance(`npm publish --provenance`)를 켠다.
- **PyPI**: maturin의 `bindings = "bin"`으로 플랫폼 wheel을 만든다
  `[확인 필요: maturin이 이미 빌드된 바이너리를 감싸는지, 아니면 다시 빌드해야 하는지]`.
  다시 빌드해야 하면 release.yml의 빌드 매트릭스에 wheel 단계를 붙인다. Trusted Publishing(OIDC)을 쓴다.
- **Homebrew**: `tobilife/homebrew-flot` tap에 formula 하나를 둔다. release job이 버전과 sha256을
  갱신하는 커밋을 tap에 push한다.
- **release.yml**: `release` job 뒤에 `npm`, `pypi`, `homebrew` job을 추가한다. 각각 secret이나
  OIDC 설정이 필요하므로 사용자 작업이 필요하다(D4).
- **테스트**: CI에서 만든 npm tarball을 `npm install ./flot-cli-*.tgz`로 설치한 뒤
  `npx flot --version`과 종료 코드 전달(`flot gate`가 ERROR일 때 3)을 확인한다.
- **수용 기준**: 다음 세 명령이 깨끗한 Linux, macOS, Windows runner에서 모두 동작한다.
  - `npx flot-cli gate --help`
  - `pipx run flot-cli gate --help`
  - `brew install tobilife/flot/flot`

---

## 5. P2 에이전트 자기 루프 (M3)

### 5.1 MCP 도구 `flot_gate`

**구현 기록 (PR #85, 2026-12-04)**: 아래 설계와 다른 점.
- "flow가 없으면 서버가 뜨지 않는다"는 틀렸다. `Workspace::locate`는 `--file` 없이는 실패하지 않아
  서버는 이미 떴고, flow 도구는 "cannot read flow file …"을 돌려준다. 바꾼 것 없음.
- 게이트 도구는 서버 디렉터리를 담은 git 작업 트리의 최상위에서 돈다(`service::gate::top`).
  인자의 경로도 그 최상위 기준이다.
- `timeout_secs`는 빼었다(예산은 정책의 것). 진행 알림도 뺐다(`flot_run`도 보내지 않는다).
- 응답에 `verdict`를 최상위에 더했다. `flot_gate_verify`(`receipt`, `policy?`, `trust?`)도 넣었다.
- 취소: `Request.stop`이 cargo-mutants 목록/테스트, schemata 빌드/테스트까지 간다. schemata의
  테스트 실행별 stop은 `StopSignal::part()`로 호출의 stop 아래에 둔다.
- `tests/cli/mcp.rs`의 도구 수(11→13)를 고쳐야 해서 사람 머지 대상이다.

- **(설계 당시) 지금 상태**: `serve_mcp(&Workspace)`라서 flow가 없으면 MCP 서버가 뜨지 않는다.
- **계약 변경**: `flot mcp`는 flow가 없어도 뜬다.
  - flow 도구들은 flow가 없으면 도구 오류 "no flot.toml at or above <dir>"를 돌려준다.
  - `flot_gate`와 `flot_gate_verify`는 flow 없이 항상 동작한다.
  - 작업 전에 `src/adapters/cli.rs`의 `main(serve_mcp)`와 `src/main.rs`가 Workspace를 언제
    만드는지 읽는다. 바꿀 곳은 `Workspace::locate`가 실패할 때 MCP만은 계속 가는 분기다.
- **`flot_gate` 입력**: `{ base?: string, policy?: string, out?: string, timeout_secs?: number }`.
  `key`는 받지 않는다. 에이전트 루프에서 서명은 의미가 없고, 키를 에이전트에 노출하지 않는다.
- **`flot_gate` 출력**: `flot gate --json`과 같은 Envelope에 `receipt_path`를 더한다.
  에이전트용으로 `next` 필드를 추가한다.
  - FAIL이면 "write a test that fails on each missed mutant; do not change the policy, exclude
    code, or add mutants::skip"
  - UNPROVEN이면 reasons를 그대로 둔다
- **취소**: `calls.rs`의 cancel이 게이트까지 전달되어야 한다.
  - 지금 `engine/gate.rs`의 `printed()`와 `test()`는 `StopSignal::default()`를 쓴다.
  - `Request`에 `stop: &StopSignal`을 더해 두 곳에 넘긴다. CLI는 Ctrl-C에 연결하거나 default를 쓴다.
- **진행 알림**: 오래 걸리므로 MCP progress notification을 보낸다(cargo-mutants 로그 줄 수를
  센다). 기존 `flot_run`이 진행을 보내는 방식이 있으면 따르고, 없으면 이번 범위에서 빼고
  timeout만 둔다.
- **바꿀 파일**:
  - `src/adapters/mcp/catalog.rs`(도구 정의)
  - `src/adapters/mcp/tools.rs`(호출. 지금 164줄)
  - 게이트 호출은 `src/adapters/mcp/gate.rs`(새 파일)에 둔다. service만 부르고 engine은 import하지 않는다.
- **테스트**: `src/adapters/mcp/tests/`에 둔다.
  - `tools/list`에 `flot_gate`가 있다.
  - flow 없는 디렉터리에서 `flot_gate`가 ERROR Envelope(cargo-mutants 없음, 깨끗하지 않은 트리 등)를
    돌려준다. 이때도 JSON-RPC 오류가 아니라 도구 결과(`isError`)로 돌려준다.
  - 실제 판정은 service 테스트가 이미 다룬다. 중복하지 않는다.

### 5.2 커밋 전 루프: `flot gate --worktree` (D2, 사용자 승인 필요)

- **문제**: 사용자 결정(2026-11-29)은 "HEAD만 판정하고, 더러운 트리는 ERROR"다. 그런데 에이전트는
  보통 커밋 전에 반복한다. 매번 커밋하게 하면 이력이 지저분해진다.
- **제안**: `--worktree` 모드를 따로 둔다.
  - HEAD 대신 작업 트리(추적 안 되는 파일 포함)를 판정한다. 방법은 `Git::diff_since`가 이미 쓰는
    index 복사 + intent-to-add다.
  - **영수증을 쓰지 않는다.** 출력 첫 줄에 `LOCAL CHECK (no receipt)`를 적는다.
  - 종료 코드는 같다.
  - `verify`할 것이 없으므로 머지 조건으로는 쓸 수 없다. 문서에 그렇게 쓴다.
- 이렇게 하면 "판정은 HEAD만, 영수증은 커밋에만"이라는 원칙이 그대로 지켜진다.
- 승인되지 않으면 skill에 "커밋한 뒤 돌린다(fixup 커밋을 써도 된다)"고 쓴다.

### 5.3 Claude Code 플러그인 skill

**구현 기록 (PR #86, 2026-12-04)**: skill `flot-gate`를 넣었다. D2가 정해지지 않아 "커밋한 뒤 돌린다
(fixup 커밋 가능)"로 썼다. skill이 부르는 도구가 서버에 있는지는 `tests/cli/mcp.rs`가 모든 skill에 대해
검사한다(`unit` 단계 inputs가 `skills/flot/SKILL.md`만 담고 `flot.toml`은 고치지 않으므로 `cli` 단계 쪽).
남은 것: guard 규칙(낮은 우선순위), Codex/Cursor 설정 예시(`[확인 필요]` 그대로). 둘 다 PR #95에서 했다(아래).

- 새 파일 `plugins/claude-code/skills/flot-gate/SKILL.md`. 지금 `skills/flot/SKILL.md`는 flow 전용이다.
- 내용(`docs/gate.md`의 "For agents" 절을 기반으로):
  1. 코드를 바꾸고 테스트를 추가했다고 말하기 전에 `flot_gate`를 부른다.
  2. FAIL: 놓친 뮤턴트마다 그 변이에서 실패하는 테스트를 쓴다. 정책 파일, `exclude`,
     `#[mutants::skip]`, `.cargo/mutants.toml`을 건드리지 않는다. PASS가 될 때까지 반복한다.
  3. UNPROVEN: reasons를 사용자에게 그대로 보고한다. 지어내서 PASS라고 말하지 않는다.
  4. ERROR: 오류를 보고한다(cargo-mutants 미설치면 설치 명령을 안내한다).
  5. 동등 뮤턴트로 보이면 테스트를 억지로 만들지 말고 사용자에게 허용 여부를 묻는다(P5).
- **guard 연계**: `flot guard`가 에이전트의 다음 편집을 막게 한다.
  - `#[mutants::skip]` 추가
  - `.cargo/mutants.toml` 생성
  - 게이트 정책 파일 수정

  게이트는 이미 skip을 UNPROVEN으로, cargo-mutants 설정을 무시로 처리하므로 판정은 안전하다.
  하지만 에이전트가 헛수고하는 것은 막는다. guard 규칙 추가는 `tests/guard_corpus.toml`을
  고쳐야 하므로 사람 머지 대상이다. 우선순위는 낮다.
- **Codex, Cursor**: 각자의 MCP 설정 예시를 `docs/gate.md` "For agents"에 추가한다
  `[확인 필요: 각 도구의 MCP 설정 파일 형식]`.

**구현 기록 (PR #95, 2026-12-04)**: guard 규칙과 Codex/Cursor 예시를 넣었다. 설계와 다른 점.
- 범위: flow가 있는 곳만 지키던 guard가, flow 없이 게이트만 쓰는 저장소에서는 아무것도 막지 못했다.
  그래서 `.github/workflows/*.y(a)ml` 중 `tobilife/flot/gate`를 쓰는 것이 있으면 "게이트 저장소"로 보고,
  그 저장소의 workflow, 그 workflow가 action에 주는 `policy:` 경로, `.cargo/mutants.toml`을 지키고
  `#[mutants::skip]` 추가를 막는다. 로컬 `flot gate --policy PATH`의 정책은 guard가 알 길이 없어 빠졌다.
- `.cargo/mutants.toml`은 flow가 있는 곳에서도 지킨다. 게이트는 `--no-config`로 무시하지만 flow의
  mutants step은 사용자가 쓴 `cargo mutants` 명령이 읽으므로, 이것은 실제로 증거를 바꾼다.
- `#[mutants::skip]`: Edit/MultiEdit/Write는 `.rs` 파일에서 바뀐 뒤 개수가 늘 때만 거부한다(옮기기,
  이미 있는 것 유지, 문서의 언급은 통과). 명령 줄은 그 이름을 담고 `.rs`나 확장자 없는 경로(디렉터리,
  실행 시 만들어지는 이름)를 쓸 때 거부한다. `xargs sed -i`처럼 쓰는 파일을 읽어 내지 못하는 명령은 통과한다.
- Codex/Cursor: `docs/gate.md` "For agents"에 등록 명령과 `.cursor/mcp.json`을 넣었다. Cursor는 시험한
  호스트가 아니라고 적었다. 두 도구 모두 flot의 skill/hook이 없으므로 프롬프트를 지침 파일에 붙이라고 썼다.
- `tests/guard_corpus.toml`에 7줄(닫힘 5, 허용 2), `tests/cli/guard/gated.rs`. D9 대상이지만 사용자가
  직접 머지를 지시했다(2026-12-04).

### 5.4 수용 기준

**결과 (2026-12-04, `docs/mcp.md`에 기록)**: Claude Code 2.1.332, `--setting-sources project`. flot을
말하지 않은 프롬프트로 skill을 불러 `flot_gate` FAIL → 테스트 보강 → 커밋 → ERROR(자기 `cargo test`가
만든 추적 안 된 `Cargo.lock`) → 삭제 → PASS, $0.74. 사용자 설정 그대로 돌린 첫 시도는 사용자 훅이 명령을
바꿔 `Bash(git:*)` 승인이 안 맞았고, skill 273개 중 flow skill을 골라 게이트에 닿지 못했다($1.21).

Claude Code에서 플러그인을 켠 상태로 약한 테스트를 쓰게 시킨다. 에이전트가 스스로 `flot_gate`를
부르고, FAIL을 본 뒤 테스트를 보강해 PASS를 얻는지 확인한다. 이 시연은 한 번 실제로 돌려서
기록한다(`docs/agents.md`의 "A real run" 형식).

---

## 6. P3 다른 언어

### 6.1 P3a: 엔진 추상화, 영수증/정책 v2 (M4)

동작은 바꾸지 않고(Rust만), 다음 언어를 꽂을 자리를 만든다.

**core 타입** (IO 없음):

```rust
// src/core/gate/language.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Rust, JavaScript, Python, Go, Java, Kotlin, CSharp, Scala,
    Php, Ruby, Swift, C, Cpp, Dart, Elixir,
}

// src/core/gate/planned.rs — 엔진과 무관한 뮤턴트 계획과 결과
pub struct Planned {
    pub id: String,          // 엔진 안에서 고유: cargo-mutants의 name, Stryker의 id
    pub language: Language,
    pub file: String,        // 워크트리 최상위 기준 상대경로
    pub line: u32,
    pub mutation: String,    // 사람이 읽을 설명
    pub code: String,        // 치환되는 원래 코드의 digest (P5의 허용 키)
    pub diff: Option<String>,
}
pub struct Outcome { pub id: String, pub tested: Tested }
```

- `Tested`는 `core::mutants::cargo`에서 `core::mutants`(공용)로 옮긴다.
- `Unviable`의 뜻을 넓힌다: "빌드나 로드가 안 돼서 테스트하지 못함". 컴파일 언어는 빌드 실패,
  TS는 타입 검사 실패, Python은 import 실패다.

**engine trait** (`src/engine/gate/tester.rs`, 새 파일):

```rust
pub trait Tester {
    fn language(&self) -> Language;
    /// `cargo-mutants 27.1.0`, `@stryker-mutator/core 9.x` 같은 이름과 버전.
    fn engine(&self, root: &Path) -> Result<String>;
    /// 이 엔진이 변이할 수 있는 파일(scope의 "visited").
    fn visited(&self, root: &Path, policy: &Policy, budget: Duration) -> Result<BTreeSet<String>>;
    /// `changes`(diff) 안의 뮤턴트 목록. 시간을 쓰기 전에 몇 개인지 알기 위해 필요하다.
    fn plan(&self, root: &Path, policy: &Policy, changes: &Path, budget: Duration) -> Result<Vec<Planned>>;
    /// `plan`의 부분집합 `ids`를 테스트한다. 반환은 ids와 같은 집합이어야 한다(빠지면 오류).
    fn test(&self, root: &Path, run: &Run, ids: &[String]) -> Result<Vec<Outcome>>;
}
```

- `ids`를 받는 것은 P4(부분 판정, shard)를 위해서다.
  - cargo-mutants: `--shard`는 집합을 직접 지정하지 못하므로 `--re`로 이름을 고른다.
    27.1.0에서 확인한 사실: `--re`(별칭 `-F`)는 여러 번 줄 수 있고(`Vec<String>` → `RegexSet`),
    `Options::allows_mutant`가 `mutant.name(true)`, 즉 `--list`가 보여 주는 `file:line:col: 설명`
    전체에 대해 매칭한다(`options.rs`). 그래서 id마다 `^<이스케이프한 이름>$`를 `--re`로 넘긴다.
    regex crate를 추가하지 않도록 정규식 메타문자(`\ . + * ? ( ) | [ ] { } ^ $ # & - ~`)를 직접
    이스케이프하는 함수를 core에 두고 테스트한다. 배치가 크면 명령줄 길이(Windows 약 32K자)를
    넘을 수 있으니 배치 크기로 제한한다.
- 현재 `engine/gate.rs`의 cargo-mutants 코드는 `src/engine/gate/cargo.rs`로 옮겨
  `CargoMutants: Tester`가 되게 한다. `engine/gate.rs`에는 공통 부분(`change`, 환경, 실행 도우미)만
  남긴다. 지금 238줄이므로 이 분리로 줄어든다.

**언어 감지** (`src/service/gate/detect.rs`):

- 언어는 **파일 확장자**로 정하고, 패키지 루트는 그 언어 생태계의 **가장 가까운 상위 manifest**로
  정한다(표는 §6.4). Java와 Kotlin은 같은 `pom.xml`/`build.gradle*`을 쓰므로, manifest로는
  언어를 정할 수 없다.
- 묶음 키는 `(Language, package root)`다. 묶음마다 해당 Tester를 돌린다. Tester가 언어 여럿을 맡으면
  (PIT의 Java+Kotlin, Stryker의 JS+TS) 같은 패키지 루트의 묶음을 한 번에 돈다.
- `Language` enum에는 Tester가 아직 없는 언어도 들어 있다. 감지가 "flot gate has no mutation
  tester for Swift yet"처럼 언어 이름을 대야 하기 때문이다. 표에 없는 확장자(Haskell 등)는
  "no mutation tester for `.hs` files"로 이름 대신 확장자를 댄다.
- 지원하지 않는 언어의 코드 파일은 unproven이다. 이유는 "flot gate has no mutation tester for
  <lang> yet". 조용히 빼지 않는다.
- M4에서는 Rust 묶음만 Tester가 있다. 다른 언어 파일이 섞이면 위 이유로 UNPROVEN이 된다.
  지금은 `code = ["**/*.rs"]`라서 다른 언어 파일이 other로 빠지는데, 이것을 바꾼다. 기본 `code`가
  모든 언어의 소스 확장자를 포함하게 된다. **이것은 판정이 바뀌는 변경이다.** Rust와 문서만 있는
  PR은 그대로지만, 같은 PR에 `.ts` 파일이 있으면 PASS 대신 UNPROVEN이 된다. CHANGELOG에 분명히 적는다.

**정책 v2** (`deny_unknown_fields`는 유지하고 v1 호환은 두지 않는다. 엔지니어링 원칙: 하위호환 없음):

```toml
# 공통
budget_secs = 3600
jobs = 4                    # 생략하면 capacity로 계산
memory_mb = 3072
allow_timeouts = false
exclude = []                # 판정하지 않을 코드 파일 glob (모든 언어)
review = [...]              # 생략하면 언어별 기본 review 목록의 합집합

[rust]
code = ["**/*.rs"]
all_features = true
features = []
cap_lints = true
exclude_re = []
timeout_secs = 0            # 0이나 생략은 엔진 기본
build_timeout_secs = 0
test_args = []
test_tool = "cargo"         # 또는 "nextest" (P4)

[javascript]
code = ["**/*.{ts,tsx,js,jsx,mjs,cjs,mts,cts}"]
test_runner = "command"     # "vitest" | "jest" | "mocha" | "command"
command = "npm test"        # test_runner = "command"일 때
install = "npm ci"          # 스크래치 체크아웃에서 의존성 설치 (§6.2)
exclude_mutators = []

[python]
code = ["**/*.py"]
command = "python -m pytest -x -q"
install = "uv sync --frozen"
```

- 기본 review 목록:
  - Rust: 지금 목록
  - JS: `package.json`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `tsconfig*.json`,
    `babel.config.*`, `.babelrc*`, `vite.config.*`, `vitest.config.*`, `jest.config.*`,
    `stryker.conf.*`, `.npmrc`
  - Python: `pyproject.toml`, `setup.py`, `setup.cfg`, `requirements*.txt`, `uv.lock`,
    `poetry.lock`, `pytest.ini`, `tox.ini`, `conftest.py`
  - `conftest.py`는 테스트 코드이지만 테스트 동작 자체를 바꿀 수 있어 review에 둔다.
- 정책 파서는 `src/core/gate/policy.rs`(153줄)에서 `policy/rust.rs`, `policy/javascript.rs`,
  `policy/python.rs`로 나눈다.

**영수증 v2** (`SCHEMA = "flot-gate-receipt-v2"`, 서명 도메인도 v2):

- `engine: String` → `engines: Vec<String>`. 실제로 돈 엔진만 정렬해서 넣는다.
- `Mutant`에 `language`와 `code`(digest)를 더한다.
- P4/P5에서 더할 필드(`untested`, `shard`, `allowed`)도 이 버전에서 한 번에 정한다. 스키마를
  여러 번 올리지 않도록, M4 PR에서 P4/P5 필드를 `Vec`이나 `Option`으로 미리 넣고 비워 둔다.
  단 쓰지 않는 필드를 미리 넣는 것은 "추측성 추상화"이므로, P4/P5를 같은 릴리스에 넣을 때만
  이렇게 한다. 그렇지 않으면 v3로 올린다. 사용자 결정 D5.
- `verify`는 v1 영수증을 "schema flot-gate-receipt-v1 is not read by this flot; re-run the gate"로
  거부한다(하위호환 없음).

**테스트**:

- 기존 게이트 테스트가 모두 그대로 통과해야 한다(동작 불변).
- 감지 단위 테스트(core 순수 함수로 만든다. manifest 목록은 service에서 읽어 넘긴다):
  - `crates/a/src/x.rs`에서 가장 가까운 `crates/a/Cargo.toml`을 찾는다.
  - `web/src/x.ts`에서 `web/package.json`을 찾는다.
  - manifest가 없으면 지원 안 함으로 분류된다.
- Rust+TS가 섞인 diff는 M4에서 UNPROVEN이고 이유에 TS 파일이 이름으로 나온다(fixture 테스트).

**구현 기록 (PR #87–#89, 2026-12-04)**: 위 설계와 다른 점.

- 정책 v2(#87): `schemata`도 `[rust]`로 옮겼다(Rust 스키마타 빠른 길이라서). `timeout_secs`는 "0이면
  엔진 기본" 대신 생략만 엔진 기본이다. `test_tool`(nextest)은 P4에서 넣는다. 파서는
  `policy.rs`와 `policy/rust.rs`로 나눴다. `[javascript]`, `[python]`은 그 Tester가 생길 때 넣는다.
- 언어 감지(#88): `src/core/gate/language.rs`의 `Language`(§6.4의 15개)와 확장자 표. manifest 감지와
  `(Language, package root)` 묶음은 Tester가 둘이 되는 M7로 미뤘다. 그래서 감지는 service가 아니라
  core `scope`에 있다. `rust.code` 밖의 `.rs`와 표에 없는 확장자는 지금처럼 `other`다(§6.4.6, D12).
  삭제되거나 `exclude`에 걸린 다른 언어 파일은 Rust처럼 deleted, excluded다. 이유 문구는
  "flot gate has no mutation tester for <언어> yet"이고, JS/TS는 "JavaScript and TypeScript"다.
- 영수증 v2(#89): `Mutant.code`는 flow 허용 목록과 같은 `CargoMutant::code`(치환되는 원문의
  digest)로 계산한다. `language`는 소문자(`"rust"`, `"javascript"`, `"csharp"`, `"cpp"`)로
  직렬화한다. v1 거부 문구는 "its schema flot-gate-receipt-v1 is not read by this flot, which reads
  flot-gate-receipt-v2; run the gate again"이고 `verify`와 `report` 둘 다 `Envelope::parse`로 읽는다.
  M5·M6 필드는 미리 넣지 않았다(D5 결정: 그 마일스톤에서 v2에 더한다).
- `Tester` trait, `Planned`/`Outcome`, `engine/gate/cargo.rs` 분리는 M7로 미뤘다(§10). 구현이 하나뿐일 때
  만들면 추측성 추상화이고, 스키마타 빠른 길이 cargo-mutants의 span과 함수 정보에 기대어 엔진 중립
  모양을 먼저 정하기 어렵다.

### 6.2 P3b: TS/JS — Stryker 엔진과 스크래치 체크아웃 (M7)

**왜 Stryker인가**

- 가장 성숙한 JS/TS 변이 도구다.
- 테스트별 커버리지(`coverageAnalysis: "perTest"`)를 이미 해서 뮤턴트마다 관련 테스트만 돌린다
  `[확인 필요: 현재 StrykerJS 메이저 버전과 옵션 이름]`.
- flot은 이미 그 리포트 형식(mutation-testing-report-schema)을 읽는다(`core/mutants/schema.rs`).

**격리: 스크래치 체크아웃**

- Stryker는 기본으로 워크트리 안에 `.stryker-tmp`를 만들고 저장소의 `stryker.conf.*`를 읽는다.
  둘 다 게이트 원칙(출력은 워크트리 밖, 정책은 게이트 소유)에 어긋난다.
- 해법은 일반적이고 모든 비 Rust 엔진에 쓴다:
  1. `git worktree add --detach <scratch> <HEAD>`로 HEAD를 워크트리 밖 임시 디렉터리
     (`<out>/scratch`)에 체크아웃한다. 끝나면 `git worktree remove --force`한다. 실패하더라도
     `Drop`에서 정리한다.
  2. 정책의 `install`(예: `npm ci`)을 스크래치에서 실행한다. 의존성은 lockfile로 고정된다. 에이전트가
     워크트리의 `node_modules`를 바꿨더라도 판정에 영향이 없다.
  3. 게이트가 Stryker 설정 파일을 `<out>/stryker.config.json`에 직접 만들고, Stryker를 그 설정으로만
     실행한다.
     - 저장소 설정은 읽지 않는다. 설정 파일 경로를 명시하면 탐색하지 않는지 `[확인 필요]`.
     - 설정 내용:
       - `mutate`: diff의 바뀐 줄 범위. 형식 `"src/a.ts:12-20"` `[확인 필요: 줄 범위 문법]`
       - `testRunner`
       - `reporters: ["json"]`
       - `jsonReporter.fileName`: out 아래
       - `tempDirName`: out 아래 `[확인 필요: 절대경로 허용 여부]`
       - `incremental: false`
       - `concurrency`: jobs
       - `timeoutMS`
       - `coverageAnalysis: "perTest"`
       - `disableTypeChecks`: 기본값 그대로
       - `checkers: ["typescript"]`: TS이고 `@stryker-mutator/typescript-checker`가 설치돼
         있을 때. 타입 오류 뮤턴트를 CompileError(unviable)로 거르기 위해서다.
  4. Stryker 자체는 프로젝트에 설치된 것을 쓴다(구현 기록 (PR #108, 2026-12-05): `npx --no-install stryker`가 아니라
     프로젝트에서 위로 가장 가까운 `node_modules/.bin/stryker`. npm 10의 `npx`는 워크스페이스의 패키지에서 루트의
     `node_modules`만 본다). 없으면 ERROR다. 안내:
     "add @stryker-mutator/core and the runner plugin to devDependencies". 게이트가 몰래 설치하지
     않는다(버전이 영수증 `engines`에 들어가야 하므로).
- 스크래치 비용(설치 시간)은 측정해서 문서에 적는다. 캐시(같은 lockfile digest면 `node_modules`를
  재사용)는 측정 뒤에 결정한다. 캐시 키는 lockfile digest와 Node 버전이다.

**상태 대응** (mutation-testing-report-schema → `Tested`)

| 리포트 status | `Tested` | 근거 |
|---|---|---|
| `Killed` | Caught | |
| `Survived` | Missed | |
| `NoCoverage` | Missed | 어떤 테스트도 그 줄을 실행하지 않음 = 잡지 못함 |
| `Timeout` | Timeout | 지금 규칙대로 FAIL, `allow_timeouts`면 통과 |
| `CompileError` | Unviable | |
| `RuntimeError` | Unviable | Stryker 점수 계산에서도 "invalid"로 분류됨 `[확인 필요]` |
| `Ignored` | 계획에서 제외(정책 `exclude_mutators`) | 영수증 scope에 수를 기록 |
| `Pending` | ERROR | 끝나지 않은 실행 |

**계획(`plan`)**

- Stryker에는 "목록만" 모드가 없다 `[확인 필요: --dryRunOnly가 뮤턴트 목록을 리포트에 쓰는지]`.
  목록 모드가 없으면 tree-sitter 기반 자체 계획기(P3c)로 개수만 추정하고, 실제 목록은 실행 결과
  리포트에서 얻는다.
- 완결성은 리포트에 `Pending`이 없는지, `mutate` 범위의 파일이 모두 리포트에 있는지로 확인한다.

**테스트**

- 단위 테스트: 상태 대응과 diff→`mutate` 범위 변환. 범위 변환은 core 순수 함수다(이미
  `changes::files`/`parse`가 hunk를 안다).
- 통합 테스트: Node와 Stryker가 있어야 한다.
  - `#[cfg]`가 아니라 실행 시 확인으로, `npx --no-install stryker --version`이 실패하면 이유를 출력하고
    통과시키는 방식은 **쓰지 않는다**(건너뛴 테스트가 통과로 보이면 안 된다).
  - 대신 CI에 `gate-js` job을 두고 거기서만 `FLOT_GATE_JS_TESTS=1`로 켠다. 로컬 기본 실행에서는
    `#[ignore]`로 표시해 "ignored"로 보이게 한다.
  - fixture: 작은 TS 패키지(vitest)에 약한 테스트 → FAIL, 고친 테스트 → PASS, 타입 오류 뮤턴트 →
    unviable, `stryker.conf.json`에 `mutate: []`를 심어도 무시된다.

**수용 기준**: TS 데모 저장소에서 `flot gate`가 FAIL과 PASS를 낸다. 영수증 `engines`에 Stryker
버전이 있고, 워크트리에 아무 파일도 생기지 않는다(`git status --porcelain`이 비어 있음).

구현 기록 (PR #99, 2026-12-04): StrykerJS 10.1.1로 확인한 것과 계획과 다른 점.
- `mutate`의 줄 범위 문법 `"src/a.ts:12-20"`, 설정 파일 경로를 `stryker run <path>`로 주면 저장소의
  `stryker.config.json`을 읽지 않는 것, `jsonReporter.fileName` 절대경로를 확인했다.
- 스크래치는 `git worktree`가 아니라 `git archive HEAD | tar -x`로 `<out>/scratch`에 만든다: 저장소에
  worktree 기록을 남기지 않고 `Drop`에서 디렉터리만 지우면 된다. (PR #151에서 `git clone --shared`로 바꿨다:
  `.git`이 없으면 setuptools-scm·hatch-vcs로 버전을 정하는 Python 프로젝트가 설치되지 않는다. 공유 클론도
  원래 저장소에 아무것도 쓰지 않는다.)
- Stryker를 `inPlace: true`로 돌린다. 스크래치가 게이트 소유라 제자리 변이가 안전하고, 샌드박스 복사가
  없어 빠르며(데모 5.0 s → 2.1 s), TypeScript 7에서 core의 `TSConfigPreprocessor`가
  `ts.parseConfigFileTextToJson`이 없어 죽는 문제(stryker-js #6110, #6231)를 피한다. 같은 이유로
  typescript-checker는 켜지 않는다.
- 계획(`plan`) 단계는 없다: 뮤턴트 목록은 리포트에서 얻고, 완결성은 `Pending`/모르는 상태를 ERROR로
  본다. `Ignored`는 세지 않는다. 그래서 예산은 부분 판정 없이 넘으면 ERROR이고, `--shard`는 JS가
  판정 대상이면 거부한다.
- Tester trait은 다음 PR(#100)에서 만들었다(아래 기록).
- 러너는 정책 `js.runner`, 없으면 `package.json`이 이름을 댄 `@stryker-mutator/<runner>-runner`,
  없으면 `command`(`npm test`).
- 통합 테스트는 `#[ignore]`이고 CI `gate-js` job이 `FLOT_GATE_JS_MODULES`(저장소 밖에 설치한
  node_modules)를 `js.install = "ln -s …"`로 연결해 돌린다. 저장소의 `stryker.config.json`에
  `mutate: []`를 심어도 FAIL→PASS가 나오고 `git status --ignored`가 비어 있다.

구현 기록 (PR #100, 2026-12-04): `Tester` trait. §6.1의 `plan`/`test(ids)` 모양이 아니라
`service/gate/tester.rs`의 `language()`와 `test(&Job) -> Tried`다.
- 이유: StrykerJS에는 목록만 내는 모드가 없고 id 부분집합을 받지 못한다. cargo-mutants 쪽은 스키마타
  빠른 길, 예산 부분 판정, shard가 목록과 얽혀 있다. 두 엔진이 실제로 공유하는 계약은 "판정할 파일과
  예산을 받아 영수증 모양의 `Mutant`, `untested`, `engines`, `jobs`, `shard`를 낸다"이다.
- 위치: 스키마타와 예산 조율이 service에 있으므로 trait도 service에 두고, 구현 `CargoMutants`와
  `StrykerJs`는 engine 함수를 부른다(어댑터→service→engine 방향 유지).
- `judged.rs`는 언어별 분기 없이 testers를 돌며 `scope.judged`에서 그 언어 파일이 있는 것만 실행한다.
  StrykerJS를 먼저 돌려 shard 거부가 cargo-mutants 시간을 쓰기 전에 나게 했다.
- 영수증 쪽 변환(놓친 뮤턴트만 diff와 허용 이유를 갖는다)은 `Made::mutant` 하나로 합쳤다.
- 다음 언어(M10 Python)는 `Tester` 구현 하나와 `Language`별 `code`/`review` 정책을 더하면 된다.

**구현 기록 (PR #105, 2026-12-04): 워크스페이스와 JS 부분 판정.** 바뀐 JS/TS 파일의 프로젝트는 위로 가장
가까운, `package.json`에 `@stryker-mutator/core`를 적은 디렉터리, 없으면 가장 가까운 `package.json`
디렉터리다. 워크스페이스 최상위가 StrykerJS를 적었으면 예전처럼 최상위에서 판정하므로 기존 저장소의
동작은 그대로다. 설치는 프로젝트에서 위로 가장 가까운 lockfile 디렉터리(없으면 프로젝트)에서 한 번씩 한다.
부분 판정은 StrykerJS 내장 `event-recorder` reporter로 한다. 이벤트를 오는 대로 파일로 쓰므로, 예산으로
멈췄을 때 `onMutationTestingPlanReady`(계획, 줄은 0부터)와 `onMutantTested`(결과, 줄은 1부터)로 테스트한 것과
안 한 것을 가른다. 중간에 잘린 이벤트 파일은 테스트 안 한 것으로 센다. 실제 StrykerJS 10.1.1로 확인:
예산 14초, 뮤턴트 11개 중 7개 테스트, FAIL과 untested 4개. 프로젝트가 여럿일 때 시작도 못 한 프로젝트가
남으면 ERROR다. `--shard`는 여전히 Rust만이다(StrykerJS가 뮤턴트 목록을 받지 않는다).

### 6.3 P3c: 자체 엔진 (tree-sitter), Python 먼저 (M10), Go (M12)

**왜 직접 만드는가**

- 게이트에 필요한 것은 범위가 작다: 바뀐 줄만, 적은 연산자, 프로젝트의 테스트 명령 하나.
- 기존 Python 도구들(mutmut, cosmic-ray)은 프로젝트 전체 중심이고 줄 범위 지정이 약하거나 없다
  `[확인 필요: mutmut 3의 경로/이름 필터, Windows 지원]`.
- 언어마다 다른 도구를 붙이면 설정, 상태, 출력이 제각각이 된다. 자체 엔진이면 모든 언어가 같은
  계약(`Tester`)과 같은 연산자 이름을 갖는다.

**구조** (`src/engine/gate/native/`):

- 파서: `tree-sitter` crate와 문법 crate(`tree-sitter-python`, 이후 `-go`, `-typescript`)를 쓴다.
  **C 컴파일 의존성이 생긴다.** musl, aarch64, Windows 릴리스 빌드에서 `cc`가 동작하는지 M10 첫
  PR에서 release 워크플로를 브랜치 태그 없이 돌려 확인한다(빌드 job만 `workflow_dispatch`로).
  바이너리 크기 증가도 측정해 적는다.
- 연산자(1차, 모든 언어 공통 이름):
  - `binary`: `+`↔`-`, `*`↔`/`, `%`→`*`
  - `compare`: `<`↔`<=`, `>`↔`>=`, `==`↔`!=`
  - `boolean`: `and`↔`or`, `not x`→`x`, `True`↔`False`
  - `return`: 반환값을 타입 기본값으로(Python은 `None`)
  - `call`: 반환값을 쓰지 않는 호출문 삭제
  - `constant`: 정수 `n`→`n+1`, `0`↔`1`, 문자열→`""`
- 바뀐 줄과 겹치는 AST 노드에만 적용한다(줄 범위는 `changes::files`의 hunk에서).
- 원래 코드 digest(`Planned.code`)는 치환되는 노드의 원문으로 계산한다.
- 실행:
  - 스크래치 체크아웃을 `jobs`개 만든다(`git worktree add`를 여러 번).
  - 뮤턴트마다 파일 하나를 바꾸고, 정책의 `command`를 timeout과 memory 제한으로 실행한 뒤 원복한다.
  - 테스트 명령의 종료 코드 0은 missed, 0 아님은 caught, 시간 초과는 timeout이다.
  - 기준선(원본)에서 명령이 실패하면 ERROR다.
- Unviable: 파이썬은 `python -c "import ast; ast.parse(open(f).read())"` 수준이 아니라 AST에서
  만들기 때문에 구문 오류는 생기지 않는다. import 시점 오류는 테스트 실패(caught)로 보이는데, 이는
  정확하지 않다. 그래서 정책에 선택적 `check = "python -m compileall -q {file}"` 또는 `mypy`를 두고,
  실패하면 unviable로 분류한다.
- 테스트 선택(P4): 1차는 전체 `command`다. 커버리지 기반 선택은 측정 뒤에 한다(§7.4).
- 파일 크기: native 엔진은 `plan.rs`, `operators/`(언어별), `apply.rs`, `run.rs`로 나눈다. 각 파일은
  300줄 이하.

**테스트**

- 연산자 단위 테스트(core: 원문+노드 범위 → 치환문). tree-sitter 파싱은 engine 계층이므로, 연산자
  선택 로직은 core에 "노드 종류와 원문을 받아 치환 후보를 내는 순수 함수"로 둔다.
- 통합 테스트: Python fixture(pytest)에 약한 테스트 → FAIL, 고친 테스트 → PASS, 기준선 실패 →
  ERROR, 무한 루프 뮤턴트 → timeout. CI `gate-py` job에서만 켠다(위 JS와 같은 방식).

**Go (M12)**

- 자체 엔진 위에 `tree-sitter-go` 문법과 Go 연산자 규칙을 더한다. `binary`, `compare`, `boolean`은
  위와 같다. `return`은 zero value(`0`, `""`, `nil`, `false`)로 바꾼다. `if err != nil { return … }`
  블록 삭제도 연산자로 둘지는 Python 결과를 본 뒤 정한다.
- `command = "go test ./..."`. 빌드 실패는 unviable이다. `go vet`은 쓰지 않는다. vet 실패를
  unviable로 보면 진짜 뮤턴트까지 버리게 된다.
- Go의 테스트 캐시는 바뀐 패키지와 그 패키지에 의존하는 패키지만 다시 돌리고 나머지는 캐시 결과를 쓴다.
  그래서 전체 명령을 그대로 두어도 테스트 선택이 건전하게 일어난다
  `[확인 필요: 뮤턴트마다 원복할 때 캐시가 맞게 무효화되는지. 파일 mtime과 내용 기준]`. 측정해서
  "Speed"에 적는다.

Java와 Kotlin은 PIT 어댑터(§6.4, M11)로 한다. 자체 엔진보다 생태계 표준을 따르는 편이 낫다.

**구현 기록 (PR #106, 2026-12-04): Python은 자체 엔진 대신 mutmut 3.10.** 위의 `[확인 필요]`를
확인했다. mutmut 3.10은 뮤턴트를 이름(과 glob)으로 골라 돌리고(`mutmut run <names>`), 파일마다
`mutants/<path>.meta`에 각 뮤턴트의 위치(`source_span_by_key`, 줄 1부터, 열 0부터)와 결과
(`exit_code_by_key`)를 뮤턴트 하나가 끝날 때마다 쓴다. Windows는 `spawn`으로 돈다. 게다가 이미
"트램폴린"(모든 뮤턴트를 한 사본에 넣고 환경 변수로 고르는 스키마타), 테스트별 도달 함수 기록,
뮤턴트마다 fork, 도달한 테스트만 실행을 갖고 있어, 자체 엔진의 1차 설계(뮤턴트마다 파일 교체 후
전체 `command`)보다 빠르다. 그래서 Python은 TS/JS와 같은 어댑터로 했다. `mutmut run`이 이름을
받기 전에 뮤턴트를 만들지 않으므로 두 번 부른다: 아무 이름도 맞지 않는 이름으로 한 번(뮤턴트
생성, 기준 테스트와 도달 기록 후 "nothing matches"로 끝남), `.meta`에서 바뀐 줄과 겹치는 뮤턴트를
골라 이름으로 한 번. 뮤턴트 이름의 번호는 코드가 바뀌면 달라지므로, 영수증의 mutation은 mutmut이
쓴 사본에서 원래 함수(`…__mutmut_orig`)와 뮤턴트 함수를 줄 단위로 비교한 문장
(`replace a with b in f`)으로 하고, code digest는 `source_span`의 원문으로 한다. `.meta`가 없는
바뀐 파일(`source_paths` 밖 등)은 `Tried.unproven`으로 UNPROVEN이 된다. D8(tree-sitter)은 Go(M12)
때 다시 정한다. 측정: 실제 mutmut 3.10.0, uv 프로젝트, 바뀐 함수 2개(뮤턴트 5개)에서 게이트 전체
1.9초, 약한 테스트 FAIL(4개 missed), 고친 테스트 PASS.

**구현 기록 (PR #114, 2026-12-05): Go도 자체 엔진 대신 gremlins 0.7.0.** 자체 엔진(D8, tree-sitter)은
계속 보류한다. gremlins는 Go에서 가장 많이 쓰이는 diff 기반 뮤테이션 도구다. `--diff REF`로
`git diff --relative --merge-base REF`가 **추가한** 줄만 변형하고(0.7.0은 한 hunk 안의 여러 변경도
나눠 읽는다), 커버리지를 먼저 모아 덮이지 않은 뮤턴트는 돌리지 않으며, 모듈을 작업 디렉터리로 복사해
병렬로 돈다. 스크래치 체크아웃은 git 저장소가 아니므로, 모듈 디렉터리에 저장소를 만들고 바뀐
파일마다 **바뀐 줄을 뺀** 내용을 한 커밋으로 넣은 뒤 파일을 HEAD 내용으로 되돌린다. 그러면 그
커밋 대비 diff는 바뀐 줄만 추가한 것이 되어, 줄 범위를 정확히 넘길 수 있다(base 내용을 재구성할
필요가 없다). gremlins는 뮤턴트 목록을 받지 않고 JSON 보고서는 끝에만 쓰므로, 출력의 한 줄
(`KILLED CONDITIONALS_NEGATION at age/age.go:6:13`)을 읽는다: `--dry-run`으로 한 번(커버리지,
목록), 테스트로 한 번. 예산이 끊으면 목록에서 보고되지 않은 것이 untested다. 출력에 치환 결과가
없으므로 mutation 문장(`replace >= with > in IsAdult`)은 그 열의 연산자와 gremlins의 종류별
치환표(0.7.0 `mappings.go`와 같음)로 만들고, 표에 없는 조합은 ERROR로 알린다. code digest는 그
줄이다. 기본 mutator에 `&&`/`||`, `break`/`continue` 교환을 더했다. shard는 JS처럼 바뀐 줄의
연속 구간 단위이고 `planned`에 세지 않는다. gremlins는 연산자만 바꾸므로 연산자가 없는 바뀐
줄(함수 호출만 등)은 뮤턴트가 없다. 측정: 실제 gremlins 0.7.0, Go 1.27, 함수 하나(뮤턴트 2개)에서
게이트 전체 1.2초, 약한 테스트 FAIL(경계 뮤턴트 missed), 고친 테스트 PASS.

**구현 기록 (PR #115, 2026-12-05): Java는 PIT 1.30.2, Maven 프로젝트만.** PIT는 줄 범위를 받지
않고 클래스(`targetClasses`)를 받는다. 그래서 바뀐 파일의 클래스(패키지 선언 + 파일 이름, 안쪽
클래스는 `$*`)를 변형하게 하고, `mutations.xml`에서 바뀐 줄의 뮤턴트만 판정한다. 프로젝트의
`pom.xml`을 건드리지 않으려 스크래치 체크아웃의 POM에만 `flot-gate` 프로필을 넣는다:
`pitest-maven`과 `pitest-junit5-plugin`(정책의 버전), `<configuration combine.self="override">`로
프로젝트 자신의 PIT 설정을 덮고, XML 보고서, `timestampedReports=false`, `threads`=jobs,
`reportsDirectory=${flot.reports}`. 실행은 `mvn -B -Pflot-gate test-compile
org.pitest:pitest-maven:mutationCoverage`. 상태 매핑: KILLED→caught, SURVIVED·NO_COVERAGE→missed,
TIMED_OUT→timeout, MEMORY_ERROR→out of memory, NON_VIABLE·RUN_ERROR→unviable, NOT_STARTED·STARTED는
예산이 끊었을 때만 untested이고 아니면 ERROR. 클래스가 없는 파일(`package-info.java`)이나 PIT가
뮤턴트를 만들지 않은 파일은 unproven이다. mutation 문장은 PIT의 설명에서 ` for pkg/Class::method`를
떼고 `in Class.method`를 붙인다(`replaced boolean return with true in Age.isAdult`). PIT는
뮤턴트에 diff를 주지 않으므로 `diff`는 없다. shard는 Go처럼 바뀐 줄의 연속 구간 단위다. Gradle은
아직 아니다(플러그인을 init script로 넣어야 하고, 판정은 같다). 측정: 실제 Maven 3.10.2, Java 17,
PIT 1.30.2, 함수 하나(바뀐 줄의 뮤턴트 3개)에서 약한 테스트 FAIL(경계, `return true` missed)과 고친
테스트 PASS까지 두 게이트를 합쳐 4.7초(PIT·JUnit은 미리 받은 상태).

**구현 기록 (PR #118, 2026-12-05): Go는 gremlins의 mutator를 모두 켠다.** gremlins의 기본값은
비트 연산자(`&`, `|`, `<<`, `>>`)와 그 대입, 대입 연산자를 바꾸지 않는다. 공개 저장소 google/uuid의
`53dda83`(UUID v6 타임스탬프 수정, 바뀐 줄이 모두 비트 연산)에 기본값으로 게이트를 돌리면 뮤턴트
0개로 UNPROVEN이었다. 실제 Go 변경이 이런 것이므로 `--invert-bitwise`, `--invert-bwassign`,
`--invert-assignments`, `--remove-self-assignments`를 더해 모두 켰다. 측정: 같은 커밋이 뮤턴트
14개, 잡힘 6, 놓침 8의 FAIL, 게이트 전체 1.5초. 놓친 것은 `time.go` 117–118, `version6.go`
42–43의 `&`→`|`, `>>`→`<<`, `|=`→`&=`. 다섯 번 돌리면 놓침이 8–10개로 흔들린다: uuid의
`TestVersion6`이 현재 시각으로 만든 UUID 둘을 비교해, 시각의 비트에 따라 같은 뮤턴트가 잡히기도
놓치기도 한다. 게이트의 결함이 아니라 시각에 기대는 테스트의 성질이고, 판정(FAIL)은 매번 같다.

**구현 기록 (PR #120, 2026-12-05): pnpm 프로젝트의 StrykerJS 플러그인을 게이트가 이름 댄다.**
StrykerJS는 플러그인을 기본값 `@stryker-mutator/*`로 찾는데, 그 디렉터리를 자기 패키지의 실제
경로 옆(`core/../`)에서 읽는다. pnpm은 패키지를 `.pnpm/<이름>@<버전>/node_modules`에 따로 두므로
그 옆에는 core와 그 의존성뿐이어서 "Cannot find TestRunner plugin"으로 실패했다. 공개 저장소
unjs/ufo(pnpm, vitest)의 세 커밋이 모두 ERROR였다. 게이트가 쓰는 설정의 `plugins`에, 프로젝트와
그 위 디렉터리의 `node_modules/@stryker-mutator`에 있는 각 패키지(core, api, util, instrumenter
제외, 같은 이름은 가까운 것)의 진입 파일 절대 경로를 넣는다. 진입 파일은 `package.json`의
`exports`의 `.`을 Node의 `import`가 만족하는 첫 조건(`import`, `node`, `default`)으로 따라가고,
없으면 `main`, 없으면 `index.js`. 플러그인이 하나도 없으면 `plugins`를 쓰지 않아 StrykerJS의
기본 동작 그대로다. 측정(StrykerJS 9.6, vitest 2–3; vitest 1인 커밋은 StrykerJS 8.7): `62199a0` PASS
6/6, 4.9초; `229e83e` FAIL 18개 중 3개 놓침, 10.5초; `7959de5` FAIL 2개 중 1개 놓침, 4.9초.

**구현 기록 (PR #121, 2026-12-05): 다섯 언어의 공개 프로젝트 측정을 README에 싣는다.** uuid-rs/uuid
(Rust), pallets/itsdangerous(Python), unjs/ufo(TypeScript), google/uuid(Go), apache/commons-cli(Java)의
수정 커밋을 부모 이후의 변경으로 게이트했다. 그러다 찾은 flot의 결함 넷(#117 mutmut 여러 줄 시그니처,
#118 gremlins 비트 연산자, #119 Java 뮤턴트 이름, #120 pnpm 플러그인)을 고친 뒤 main 빌드로 다시 쟀다.
판정이 흔들리는 곳은 숨기지 않는다: google/uuid의 v6 테스트는 시계를, uuid-rs의 v7 테스트는 난수를
읽어서 놓치는 뮤턴트가 실행마다 다르고, uuid-rs `0ed83cf`는 5번 중 2번 PASS였다. uuid-rs의 파서는
`const fn`이라 schemata에 들지 못해 게이트가 cargo-mutants만 돌리며, 시간도 같다(55.6초 대 57.3초).

**구현 기록 (PR #125, 2026-12-05): `cfg`가 빼는 Rust 파일은 놓침이 아니라 UNPROVEN이다.** flot 자신의
macOS 탈출 코드 변경(#124)을 Linux에서 게이트하니 `macos.rs`의 뮤턴트 8개가 모두 "놓침"으로 FAIL이었다.
그 파일은 `#[cfg(target_os = "macos")]`라 Linux의 `cargo test`가 컴파일조차 하지 않으므로 어떤 테스트도
잡을 수 없고, cargo-mutants는 이를 구별하지 못한다. schemata 빌드 뒤 rustc가 크레이트마다 쓰는
dep-info(`target/**/*.d`, incremental과 fingerprint 제외)를 읽어 컴파일된 파일을 안다. 작업 공간의 파일은
cargo가 실행된 곳(복사본) 기준 상대 경로로, 나머지는 절대 경로로 적힌다. 변경된 파일이 이번 빌드가 테스트를
빌드한 패키지에 속하고, 그 패키지의 다른 파일은 dep-info에 있는데 그 파일만 없으면 `cfg`가 뺀 것으로
본다. 그 뮤턴트는 cargo-mutants에 넘기지 않고, 파일은 Unproven(이유: 여기서 `cargo test`가 빌드하지 않음)이
된다. 패키지의 다른 파일도 안 보이면(작업 공간이 복사본 루트가 아닌 경우 등) 아무것도 빼지 않는다.
파일 안의 함수나 블록에 붙은 `cfg`는 보지 못한다. 측정(#124, 17개 뮤턴트): 전 573초 FAIL(놓침 8개),
후 349초 UNPROVEN(`macos.rs`), cargo-mutants에 간 뮤턴트 9개에서 1개.

**구현 기록 (PR #126, 2026-12-05): flot 자신의 mutants 단계를 `flot gate`로 돌린다.** 사용자 승인(2026-12-05)으로
`flot.toml`을 바꾼다. 이전 단계는 cargo-mutants만 돌려 20분 예산에 큰 변경(뮤턴트 88개, 약 1236초)이 넘쳤고,
macOS `cfg` 코드의 뮤턴트를 Linux에서 "놓침"으로 보고해 #124가 D9로 머지됐다. 이제 단계의 `run`이 정책을
직접 쓰고(`budget_secs = 1080`, `review = []`, `rust.exclude_re = ["tests::"]`) `flot gate --base
"$FLOT_PROOFS_FROM"`을 돌리며, `report`는 게이트의 receipt다. 흐름의 mutants 리더는 receipt를 세 번째 형식으로
읽는다: missed는 survived, timeout과 out of memory는 그대로, unviable은 untested. 게이트가 변경 전체를 증명하지
못한 receipt(Unproven 파일, 예산으로 남은 뮤턴트)는 이유를 대며 거부해 주장이 unverified로 남는다. 허용
목록과 겹치는 경우에도 구멍이 없도록 놓친 뮤턴트가 있어도 거부가 먼저다. `review = []`는 이전 단계와 같은 뜻을
지킨다: cargo-mutants는 빌드 파일을 변이하지 않았고, 그 검토는 guard와 held의 몫이다. 게이트는 커밋된 HEAD만
판정하므로 CI의 `action` 잡은 `fetch-depth: 0`으로 체크아웃한다. `proofs_from = "origin/main"`이라 이 PR 자신은
main의 이전 단계로 검사되고, 새 단계는 머지 뒤 PR부터 쓰인다.

**구현 기록 (PR #130, 2026-12-05): 테스트만 바꾼 변경은 흐름에서 증명 위에 선다.** #128(테스트 환경만 바꾼
#122 수정)의 `action`이 빨갛게 끝났다: 게이트는 뮤턴트 0개로 UNPROVEN, 흐름은 "뮤턴트가 하나도 만들어지지
않았다"며 주장을 unverified로 남겼다. 흐름은 원래 소스 파일이 바뀌었는데 뮤턴트가 없으면 거부했다.
cargo-mutants의 리포트로는 주석·레이아웃·테스트·이동만 바뀐 경우와 뮤턴트를 만들지 않는 코드(상수 등)가 바뀐
경우를 가를 수 없었기 때문이다. 게이트 receipt는 가른다: `scope.judged`, `deleted`, `excluded`가 비고
`left_out`만 있으면 바뀐 코드는 전부 이동·주석·레이아웃·테스트다. 이때만 흐름은 문서만 바뀐 변경처럼 주장을
증명 위에 세우고 그 파일들을 한계로 적는다. 이동한 코드는 게이트가 섞인 변경에서도 변이하지 않고 PASS를 주므로,
변경 전체가 이동일 때만 거부하는 것은 일관되지 않았다. 게이트 자신의 판정은 그대로 UNPROVEN이다. 기댈 증명이
없기 때문이며, gate action의 기본 `fail-on`도 UNPROVEN을 경고로 통과시킨다. 같은 PR에서 스키마타의
충실도 구멍도 막는다: 스키마타는 테스트 바이너리를 직접 돌리면서 `CARGO_MANIFEST_DIR`과 `CARGO_PKG_NAME`만
주고 cargo 설정의 `[env]`는 주지 않았다. #128이 `.cargo/config.toml`로 git maintenance를 끄고 그것을 확인하는
테스트를 더하자, 그 테스트가 스키마타 기준선에서만 실패해 뮤턴트 29개가 전부 cargo-mutants로 넘어갔고 CI에서
1080초 예산을 넘겼다(같은 변경이 스키마타로는 이 기계에서 213초). 이제 스키마타는 작업 트리와 그 위의
`.cargo/config.toml`, 이어서 cargo 자신의 것에서 `[env]`를 읽어 `cargo test`처럼 준다(`force`, `relative` 포함).

**구현 기록 (PR #145, 2026-12-06): 스키마타는 바이너리의 테스트를 libtest가 그 바이너리에서 돌리는 만큼 한꺼번에
돌린다.** CI 시간을 줄이는 첫 안은 main에서 만든 "어떤 테스트가 어떤 함수에 닿는가" 추적을 PR에서 다시 쓰는
것이었다. 추적이 낡아 틀려도 결과는 뮤턴트를 놓치는 쪽으로만 틀리고, 놓친 뮤턴트는 지금처럼 다시 판정하면
되기 때문이다. 하지만 추적은 변경이 있는 함수만 계측하므로, 다시 쓰려면 main이 크레이트의 모든 함수(flot은
1198개)를 계측해야 한다. 또 이 저장소에서 뮤턴트가 있는 최근 커밋 26개 중 바꾼 함수가 모두 부모 커밋에 이미
있던 것은 5개뿐이었다. 나머지 80%는 효과 없이 전체 계측의 위험과 비용만 진다. 그래서 그 안은 버렸다. 대신
시간이 어디로 가는지 쟀다. 4코어에서 테스트 단독 실행은 코어마다 하나씩 돌았고, 뮤턴트의 테스트는
코어/jobs(3개 jobs면 1) 스레드로 돌았다. flot의 테스트는 대부분 기다리는 테스트라 `.cargo/config.toml`이
`RUST_TEST_THREADS = "16"`을 준다. 이제 단독 실행은 그 수만큼 한꺼번에 돌고, 뮤턴트의 테스트는 그 수를 동시에
도는 뮤턴트 수로 나눈 만큼(최소 1) 돈다. 어느 테스트가 어느 뮤턴트에 돌지는 그대로라 판정은 바뀌지 않는다.
테스트를 하나씩만 돌려야 하는 프로젝트(`1`)는 이제 게이트에서도 하나씩 돈다. 전에는 여럿이 함께 돌았다.
`2489d22`(25 뮤턴트)에서 캐시가 있을 때 130초가 75초가 됐고, 판정과 잡힌 뮤턴트는 같았다.

**구현 기록 (PR #154, 2026-12-06): 파일 안에서 `cfg`가 뺀 함수의 뮤턴트는 놓친 것이 아니라 증명할 수 없는
것이다.** 공개 변경 100개 연구에서 잘못된 FAIL이 하나 나왔다. httparse `a51172d`의 뮤턴트 4개는
`#[cfg(target_feature = "avx2")]` 모듈 안에 있어 테스트 빌드에 들어가지 않는데도, cargo-mutants는 그 뮤턴트를
빌드하고 놓쳤다고 했다. 파일 전체가 빠진 경우는 dep-info로 이미 가렸지만, 빌드되는 파일 안의 함수는 가리지
못했다. 스키마타가 잡지 못한 뮤턴트가 남으면, 그 함수의 본문 맨 앞과 파일 끝에 이름을 붙인
`compile_error!`를 넣고 `cargo check --all-targets --keep-going`을 돌린다. 컴파일러는 컴파일하는 코드의 매크로만
펼치므로, 파일의 표시는 나왔는데 함수의 표시는 나오지 않았다면 그 함수는 이 플랫폼과 이 feature로는
빠진 것이다. 파일의 표시가 아예 나오지 않으면(크레이트가 먼저 실패하는 경우 등) 아무것도 결론 내리지
않는다. 그래서 검사가 틀려도 결과는 cargo-mutants가 예전처럼 시험하는 쪽으로만 틀린다. 그런 뮤턴트는
시험하지 않고 파일을 이유와 줄 번호와 함께 unproven으로 적는다. 함수 안의 블록이나 문장에 붙은 `cfg`는
여전히 보지 못한다. httparse는 FAIL에서 UNPROVEN이 됐고 50초가 20초로 줄었다. 판정이 바뀌지 않은
uuid-rs에서는 검사에 2.5초가 들었다.

**구현 기록 (PR #155, 2026-12-06): "어디가 컴파일되는가" 대신 "뮤턴트를 감싼 `cfg`가 여기서 참인가"를
묻는다.** #154는 함수마다 `compile_error!` 표시를 넣었기 때문에 함수 안의 `#[cfg]` 문장·블록·arm·필드와
`if cfg!(..)`로 죽은 코드를 보지 못했다. 표시가 에러라 lib가 실패하면 그 lib를 쓰는 bin·예제·통합 테스트가
검사되지 않았고, 맨 위 `#![cfg]`로 통째로 빠지는 파일은 파일 표시까지 사라져 결론이 나지 않았다. 이제는
파일 텍스트를 토큰으로 읽어(`lex`를 토크나이저로 바꾸고 `body`도 그 위에서 찾는다) 각 `cfg`가 걸리는 범위를
구한다. `#[cfg]`는 붙은 요소까지, `#![cfg]`는 감싼 괄호까지 걸리고, `if cfg!`는 블록과 `else` 사슬에 걸린다.
뮤턴트마다 걸린 조건들의 논리곱을 만들고, 파일 끝에 쓰이지 않는 `macro_rules!`를
`#[cfg(all(..))] #[warn(unused_macros)]`로 붙인다. 컴파일러는 그 조건이 참인 컴파일마다 경고하고,
에러가 아니므로 모든 타깃이 검사된다. 어휘 분석이 틀리면 범위가 줄어드는 쪽으로만 틀리게 했다(같은
깊이의 `;`·`,`, 이어지지 않는 블록, 감싼 괄호에서 끝남). 크레이트 355개, 파일 13,018개의 `cfg` 속성
62,917개를 `syn`이 파싱한 소유 노드와 비교해, 범위를 넘어선 경우는 0이었다. 조건이 걸린 뮤턴트가 없으면
검사를 하지 않으므로, 흔한 경우의 비용은 0이다(uuid-rs `24483df`). httparse `a51172d`에서는 검사에
4.4초가 들었다.

**구현 기록 (PR #156, 2026-12-07): PIT의 static initializer 필터(FSTATI)가 가린 코드를 두 번째 실행에서
비대칭으로 판정한다.** PIT 1.30.2 소스를 보면 FSTATI는 `<clinit>`과 그것에서만 불리는 private 메서드를
변형하지 않는다. invokedynamic으로 만든 람다도 여기에 들어간다. 정적 필드에 저장된 람다는 필드 타입이 내장
함수형 인터페이스 목록에 있을 때만 예외다. 그래서 commons-cli `Converter`(`@FunctionalInterface`인 사용자
타입)의 람다 본문은 테스트가 평범하게 실행하는 코드인데도 변형되지 않았다. 필터를 그냥 끄면 진짜 초기화
코드의 뮤턴트가 거짓으로 살아남는다. JVM은 클래스를 한 번만 초기화하는데, 그 시점이 뮤턴트를 넣기 전이기
때문이다. 실험에서 `max * 2`→`/` 뮤턴트가 테스트에 잡혀야 하는데도 SURVIVED였다. 그래서 바뀐 줄에
뮤턴트가 하나도 없는 파일에 대해서만 그 클래스들로 PIT를 `-FSTATI`로 한 번 더 돌린다. KILLED(테스트가 실제로
차이를 봄)와 NO_COVERAGE(어떤 테스트도 그 줄을 돌리지 않음)는 그대로 믿는다. SURVIVED는 증명하지 못한
것으로 보고 줄 번호와 함께 unproven으로 둔다. 같은 메서드에서 다른 뮤턴트가 잡혔다는 증거로 SURVIVED를
missed로 올리는 방법도 검토했다. 하지만 초기화 중에만 불리는 메서드는 minion마다 초기화 순서가 달라 잡힘과
생존이 섞일 수 있어서, 그 방법은 건전하지 않다. 이를 위해 `Status`에 `Survived`를 따로 두었다. 첫 실행에서는
예전처럼 missed다. commons-cli의 Converter 변경 4건 중 2건은 PASS가 됐고, 1건은 잡힌 뮤턴트 5개와 생존한 줄
3개를 보고한다. 나머지 1건은 주석만 바꾼 변경이다.

**구현 기록 (PR #158, 2026-12-07): 스키마타는 변경 근처의 테스트를 먼저 돌린다.** #146 측정에서 Rust 한 줄
변경에 걸린 88초 중 70초는 변형 없는 전체 테스트를 트레이스와 함께 한 번 돌리는 데 쓰였다. 어떤 테스트가
어떤 함수에 닿는지 알기 위한 실행이다. 예전에 승인받은 "main에서 측정한 trace 재사용"은 버렸다. 스키마타는
뮤턴트가 있는 함수만 계측하므로, main의 캐시 실행이 남기는 trace에는 그 변경의 함수만 들어 있고 PR이 바꾼
함수에 대한 정보는 없다. 대신 libtest가 테스트 이름을 모듈 경로로 준다는 점을 쓴다. 테스트 바이너리 루트
파일(cargo의 `target.src_path`)에서 뮤턴트 파일의 모듈 경로를 구하고, 그 모듈 안의 테스트만 먼저 트레이스와
함께 돌린 뒤 뮤턴트를 돌린다. 이 테스트들이 변형 없이 통과했고 뮤턴트에서 실패했으므로 잡힘은 건전하다.
잡지 못한 뮤턴트가 있을 때만 예전 경로(전체 baseline, alone, 뮤턴트)를 돌린다. 테스트가 실패하거나 돌릴 수
없으면 아무것도 결론 내리지 않는다. 대가는 하나다. 근처 테스트가 모든 뮤턴트를 잡으면 다른 곳의 실패하는
테스트는 돌리지 않으므로, 예전처럼 ERROR가 나지 않는다. 게이트는 뮤턴트를 판정하고, 테스트 통과 여부는 CI의
테스트 단계가 본다. 측정 결과, 자기 테스트가 있는 파일(`src/core/mutants/pit.rs`)의 한 줄 변경은 33.6초에서
3.0초가 됐다. 자기 테스트가 없는 파일(`src/core/words.rs`)은 그대로다. flot `src`의 279개 파일 중 111개에
자기 테스트가 있다.

**구현 기록 (PR #166, 2026-12-07): 테스트를 혼자 돌리기 전에 뮤턴트를 먼저 시도한다.** 자기
테스트가 없는 파일의 게이트를 줄이는 두 단계 중 앞 단계다. 뒷 단계는 바이너리를 하나씩 돌리는 것이다. `words.rs` 한 줄 변경(뮤턴트 3개)에서 근처
테스트가 없으면, 변형 없는 전체 테스트 뒤에 CLI 바이너리의 테스트 946개를 하나씩 혼자 돌렸다(27.6초).
CLI 테스트는 하위 프로세스로 함수에 닿아서 이름이 남지 않기 때문이다. 그런데 혼자 돌린 뒤에도 그 함수에
닿는 테스트가 165개라 100개 한도를 넘었고, 뮤턴트는 결국 바이너리 전체 실행 한 번(1.3초)에 잡혔다. 그래서
바이너리를 전체로 돌게 될 뮤턴트를, 혼자 돌리기 전에 지금의 도달 정보대로 먼저 시도한다. 이 시도 전체에는
마감을 둔다. 변형 없는 테스트에 걸린 시간의 합과 2초 중 큰 값이다. 마감은 실행 시간을 자르는 것으로 걸리고,
끊긴 실행은 `timed_out`이라 잡힘이 될 수 없다. 잡힌 뮤턴트는 그대로 잡힘이고(판정 술어는 바뀌지 않음),
나머지만 예전처럼 혼자 돌리기와 뮤턴트 실행을 거친다. 시도에서 잡지 못한 뮤턴트의 기록은 버리고 다시
시험한다. 늘어나는 비용은 시도의 마감, 곧 변형 없는 전체 테스트 한 번 남짓이 상한이다. 측정(4 CPU, 캐시
있음): `words.rs`는 65.9초에서 34.7초, `pit.rs`(근처 테스트가 다 잡음)는 2.94초와 2.95초로 같았다. 두 경우
모두 판정과 뮤턴트별 결과가 main과 같았다. 이름 붙은 테스트를 `--exact`로 돌리는 시도는, 전체 실행에서
통과한 테스트는 일부만 돌려도 통과한다는 기존 가정(`run.rs`의 이름 붙은 실행과 같음)에 기댄다.

**구현 기록 (PR #167, 2026-12-07): 변형 없는 테스트를 바이너리 하나씩 돌린다.** #166 뒤에도 `words.rs` 한 줄
변경의 34.2초 중 27초는 변형 없는 전체 테스트였고, 그 대부분은 뮤턴트에 닿지도 않는 lib 바이너리(745개)였다.
뮤턴트를 잡은 것은 CLI 바이너리(213개)였다. 그래서 테스트 바이너리를 나열된 테스트 수가 적은 것부터 하나씩
변형 없이 돌리고, 하나가 끝날 때마다 그 바이너리가 닿은 뮤턴트를 그 바이너리에서 곧바로 시도한다. 시도의
마감은 그 바이너리가 변형 없이 걸린 시간과 2초 중 큰 값이다. 다음 바이너리는 뮤턴트가 남았을 때만 돈다.
모든 바이너리를 돌고도 남은 뮤턴트 중, 시도가 마감에 끊겼거나 돌지 못한 것에만 혼자 돌리기와 뮤턴트
실행을 쓴다. 닿은 모든 바이너리를 끝까지 돌고도 잡히지 않은 뮤턴트는 다시 돌려도 알 수 있는 것이 없어서 바로
cargo-mutants로 넘긴다(`catches`가 잡힘, 끝까지 통과, 끊김을 구분한다). 잡힘의 술어는 그대로이고, 순서는
비용에만 영향을 준다. `rust.timeout_secs`는 바이너리마다 새로 주지 않고 변형 없는 실행에 쓴 시간의 합에 건다.
동작이 하나 바뀐다(사용자 승인). 앞 바이너리가 모든 뮤턴트를 잡으면 뒤 바이너리는 변형 없이도 돌지 않으므로,
거기서 실패하는 테스트가 있어도 예전처럼 "the tests do not pass unmutated"로 끝나지 않고 PASS가 날 수 있다.
#158이 근처 테스트에 대해 받아들인 것을 다른 바이너리까지 넓힌 것이다. 함께 고친 것: 마감이 지난 뒤에도
타임아웃 0으로 테스트를 띄우던 것을, 남은 시간이 0이면 띄우지 않도록 했다. 판정은 같았지만(끊기기 전에 나온
실패는 실제 실패), #166의 단위 테스트가 부하에서 흔들렸다. 측정(4 CPU, 캐시 있음): `words.rs`는 34.2초에서
9.9초, `pit.rs`는 늘지 않았다(2.8초). 두 경우 모두 판정과 뮤턴트별 결과가 main과 같았다.

### 6.4 전체 언어 표와 언어별 설계 (M9–M13)

사용자 수가 많은 순으로 대략 줄 세웠다. 공개 통계로 매긴 순서가 아니며, 이 순서로 확정한 것도
아니다. 실행 순서는 §3의 마일스톤을 따른다.

| 언어 | 확장자 | 패키지 루트 manifest | 엔진 | 통합 | 리포트 | 마일스톤 |
|---|---|---|---|---|---|---|
| TS/JS | `.ts .tsx .mts .cts .js .jsx .mjs .cjs` | `package.json` | StrykerJS | 어댑터 | mutation-testing-report-schema | M7 |
| C# | `.cs` | 가장 가까운 `*.csproj` (없으면 `*.sln`) | Stryker.NET | 어댑터 | 같은 schema `[확인 필요: JSON reporter 이름]` | M9 |
| Scala | `.scala` | `build.sbt` | Stryker4s | 어댑터 | 같은 schema | M9 |
| Python | `.py` | `pyproject.toml`, `setup.py`, `setup.cfg` | 자체 | native | 영수증 직접 | M10 |
| Java | `.java` | `pom.xml`, `build.gradle(.kts)` | PIT | 어댑터 | PIT `mutations.xml` | M11 |
| Kotlin | `.kt .kts` | `pom.xml`, `build.gradle(.kts)` | PIT `[확인 필요: Kotlin 지원이 상용 플러그인을 요구하는지]` | 어댑터 또는 native | PIT XML | M11 |
| Go | `.go` | `go.mod` | 자체 | native | 영수증 직접 | M12 |
| PHP | `.php` | `composer.json` | Infection | 어댑터 | Infection JSON 로그 `[확인 필요: 형식]` | M13 |
| Ruby | `.rb` | `Gemfile`, `*.gemspec` | mutant `[확인 필요: 비공개 저장소 상용 라이선스]` 또는 자체 | 어댑터 또는 native | `[확인 필요]` | M13 |
| Swift | `.swift` | `Package.swift`, `*.xcodeproj` | Muter `[확인 필요: Linux 지원]` | 어댑터 | `[확인 필요]` | M13 |
| C/C++ | `.c .h .cc .cpp .cxx .hpp .hh` | `CMakeLists.txt`, `meson.build`, `Makefile`, `compile_commands.json` | Mull (LLVM) | 어댑터 | Mull "Elements" reporter = 같은 schema `[확인 필요]` | M13 |
| Dart | `.dart` | `pubspec.yaml` | 자체 (기존 도구 관리 상태 `[확인 필요]`) | native | 영수증 직접 | M13 |
| Elixir | `.ex .exs` | `mix.exs` | 자체 (Muzak은 Pro가 유료 `[확인 필요]`) | native | 영수증 직접 | M13 |
| Rust | `.rs` | `Cargo.toml` | cargo-mutants | 완료 | `outcomes.json` | — |

#### 6.4.1 모든 어댑터가 지켜야 할 체크리스트

언어 하나를 붙이는 PR은 아래를 모두 갖춘다. 하나라도 빠지면 그 언어를 "지원"이라고 쓰지 않는다.

1. **엔진 버전**: `engines`에 들어갈 이름과 버전을 실제 실행으로 얻는다(`--version` 등). 설치가 안 돼
   있으면 ERROR이고, 설치 명령을 안내한다. 게이트가 몰래 설치하지 않는다.
2. **게이트 소유 설정**: 저장소의 도구 설정(`stryker-config.json`, `infection.json5`, `.mutant.yml`,
   `pom.xml`의 PIT 설정, `muter.conf.yml`, `mull.yml` 등)을 읽지 않게 한다. 게이트가 설정을
   `<out>` 아래에 만들고 그 경로를 명시해 실행한다. 명시해도 저장소 설정을 탐색하는 도구라면
   스크래치 체크아웃에서 그 파일을 지운 뒤 실행한다(스크래치는 게이트 소유이므로 고쳐도 된다).
3. **diff 범위**: 바뀐 줄만 변이한다. 도구가 줄 범위를 받으면 넘기고, 받지 못하면(PIT처럼 클래스
   단위) 바뀐 파일의 단위로 좁혀 실행한 뒤, 바뀐 줄 밖의 결과는 **버린다**. 버린 수는 영수증 scope에
   적는다. 바뀐 줄 범위 계산은 `changes::files`/hunk에서 얻는 core 순수 함수 하나를 모든 어댑터가
   같이 쓴다.
4. **완결성**: 계획한 뮤턴트가 모두 결과를 가졌는지 확인한다. 중간에 멈춘 실행을 완료로 읽지 않는다
   (`core/mutants/cargo.rs`가 `mutants.json`과 대조하는 것과 같다).
5. **상태 대응표**: 도구의 모든 상태를 `Tested`에 대응시키는 표를 코드 주석과 `docs/gate.md`에 둔다.
   모르는 상태는 ERROR다(`schema.rs`의 "unknown status"와 같다).
6. **unviable**: 빌드, 컴파일, 로드 실패를 unviable로 분류한다. 런타임 오류는 caught로 볼지 unviable로
   볼지 언어마다 근거를 적는다.
7. **timeout과 memory**: 정책의 `timeout_secs`, `memory_mb`가 그 도구에 전달된다. 전달할 수 없으면
   게이트의 `run_confined` 제한으로 감싸고, 그 사실을 문서에 적는다.
8. **격리**: 스크래치 체크아웃에서만 돈다. 끝난 뒤 원래 워크트리의 `git status --porcelain`이 비어
   있어야 한다. 이것도 테스트한다.
9. **테스트**: 약한 테스트 → FAIL, 고친 테스트 → PASS, 빌드 안 되는 뮤턴트 → unviable, 심어 둔 저장소
   설정이 무시됨, 워크트리가 깨끗하게 남음. 통합 테스트는 그 언어 툴체인이 있는 CI job
   `gate-<lang>`에서만 켠다(`#[ignore]` + `FLOT_GATE_<LANG>_TESTS=1`, §6.2와 같은 방식). 도구 버전은
   job에서 고정한다.
10. **diff 필터**: `core/mutants/changes/inert.rs`의 `is_test`와 `BRACED`에 그 언어를 더한다(§6.4.2).
11. **문서**: `docs/gate.md`에 언어 절(설치, 정책 키, 상태 대응, 한계)을 쓰고 CHANGELOG에 적는다.
    처음 측정한 시간을 "Speed"에 더한다.

#### 6.4.2 diff 필터(테스트 줄, 주석/서식 줄)의 언어별 보강

현재(`inert.rs`): `is_test`는 디렉터리 `tests`/`test`/`__tests__`와 파일 `tests.*`, `test.*`,
`*_test.*`, `test_*.*`, `*.test.*`, `*.spec.*`를 안다. `BRACED` = `rs`, `java`, `cs`다. 주석/서식만
바뀐 줄 판정은 중괄호 언어에만 한다.

| 언어 | `is_test`에 더할 것 | 주석/서식 판정 |
|---|---|---|
| TS/JS | 없음(이미 `*.test.*`, `*.spec.*`, `__tests__`) | `BRACED`에 `ts tsx mts cts js jsx mjs cjs` 추가. 템플릿 리터럴(`` ` ``)과 `'` 문자열을 새로 다뤄야 한다(확인함: 지금 `inert.rs`의 `code()`는 `"`만 문자열로 본다. 그래서 그 안의 공백 변화를 서식 변화로 잘못 볼 수 있다) |
| C# | `*Tests.cs`, `*Test.cs`, 디렉터리 `*.Tests` | 이미 `cs` |
| Scala | 디렉터리 `src/test` (이미 `test`), `*Spec.scala`, `*Suite.scala` | `scala` 추가 |
| Python | 이미 `test_*.py`, `*_test.py`, `tests/`. `conftest.py`는 review(§6.1) | `#` 주석과 docstring용 판정을 새로 만든다(중괄호 판정 재사용 불가). 들여쓰기가 의미를 가지므로 "서식만 바뀜"을 넓게 잡지 않는다 |
| Java | `*Test.java`, `*Tests.java`, `*IT.java` (`src/test`는 이미 `test`) | 이미 `java` |
| Kotlin | `*Test.kt`, `*Tests.kt` | `kt kts` 추가 |
| Go | 이미 `*_test.go` | `go` 추가. 백틱 raw string과 `'` rune 처리 필요(위와 같은 이유) |
| PHP | `*Test.php`, 디렉터리 `tests`(이미) | `php` 추가. `#` 주석도 있음 |
| Ruby | 디렉터리 `spec`, `*_spec.rb` (`*_test.rb`는 이미) | `#` 주석 판정(Python과 공용) |
| Swift | 디렉터리 `Tests`(대문자), `*Tests.swift` | `swift` 추가 |
| C/C++ | 이미 `*_test.*`, `test/`. `*_unittest.cc` 추가 | `c h cc cpp cxx hpp hh` 추가. 전처리 줄은 이미 따로 다룬다(`BRACED` 주석) |
| Dart | 이미 `test/`, `*_test.dart` | `dart` 추가 |
| Elixir | 이미 `test/`, `*_test.exs` | `#` 주석 판정(공용) |

- 대소문자를 구분해야 한다. `Tests` 디렉터리와 `*Test` 접미사는 그 언어 확장자에만 적용한다. 그렇지 않으면
  `Contest.java`나 `Latest.go`가 테스트로 빠진다. 각각 경계 테스트를 둔다.
- 이 표를 바꾸면 flow의 mutants 단계(같은 필터를 쓴다)에도 영향이 있다. CHANGELOG에 두 경로 모두 적는다.

#### 6.4.3 Stryker 계열 확장: C#, Scala (M9)

- TS(M7)에서 만든 Stryker 어댑터의 공통 부분(설정 생성, 리포트 읽기, 상태 대응)을 `engine/gate/stryker/`
  아래에 두고, 언어마다 "실행 방법"만 다르게 한다.
- **C# (Stryker.NET)**: `dotnet tool`로 설치된 `dotnet stryker`를 쓴다(설치 안 돼 있으면 ERROR).
  - 프로젝트(`*.csproj`)와 테스트 프로젝트 지정 방식, diff 기반 옵션(`--since`), 줄 범위 지정 가능 여부,
    출력 디렉터리 옵션을 작업 전에 확인한다 `[확인 필요: 모두]`.
  - 빌드 실패 뮤턴트는 CompileError → unviable이다.
- **Scala (Stryker4s)**: sbt 플러그인이므로 실행하려면 `project/plugins.sbt`에 플러그인이 있어야 한다.
  - 게이트가 스크래치 체크아웃의 `project/plugins.sbt`에 고정 버전 플러그인 줄을 **추가한 뒤** 실행한다.
    원래 워크트리는 건드리지 않는다.
  - Maven 사용 Scala 프로젝트는 이후로 미룬다.

#### 6.4.4 PIT 어댑터: Java, Kotlin (M11)

- **실행**:
  - Maven: pom을 고치지 않고 전체 좌표로 실행한다.
    `mvn org.pitest:pitest-maven:<고정 버전>:mutationCoverage -DtargetClasses=… -DoutputFormats=XML
    -DreportsDirectory=<out>/pit -DtimestampedReports=false`
    `[확인 필요: 속성 이름. JUnit 5는 pitest-junit5-plugin 의존성이 필요한데, pom 수정 없이 넣는 방법]`
  - Gradle: 스크래치 체크아웃에서 init script(`--init-script <out>/pit.gradle`)로 플러그인을 적용한다
    `[확인 필요: init script로 gradle-pitest-plugin 적용 가능 여부]`.
- **범위**: PIT는 클래스 단위로 대상을 받는다. 그래서 바뀐 파일의 클래스(`package` 선언 + 파일명, 중첩
  클래스는 `Outer$*`)만 `targetClasses`로 넘긴다. 결과 중 바뀐 줄 밖의 뮤턴트는 버린다(§6.4.1-3).
  Git 기반 범위 기능은 상용 확장(arcmutate)에 있으므로 쓰지 않는다 `[확인 필요]`.
- **리포트**: `mutations.xml`을 읽는 새 core 리더 `core/mutants/pit.rs`를 둔다. quick-xml 같은 의존성
  추가가 필요할 수 있으니, 추가 전에 형식이 단순해서 직접 파싱해도 되는지 판단한다. 상태 대응:

  | PIT status | `Tested` |
  |---|---|
  | `KILLED` | Caught |
  | `SURVIVED` | Missed |
  | `NO_COVERAGE` | Missed |
  | `TIMED_OUT` | Timeout |
  | `MEMORY_ERROR` | OutOfMemory |
  | `RUN_ERROR` | Unviable (근거: 테스트가 아니라 실행 환경이 실패) |
  | `NON_VIABLE` | Unviable |
  | `STARTED`, `NOT_STARTED` | ERROR (끝나지 않음) |

  `[확인 필요: 상태 이름 전체 목록]`
- **Kotlin**: PIT가 Kotlin 바이트코드를 변이하긴 하지만, 컴파일러가 만든 코드에서 나오는 쓸모없는 뮤턴트를
  거르는 기능이 상용 플러그인에만 있다면, Kotlin은 자체 엔진(`tree-sitter-kotlin`)으로 돌린다. 이건
  M11 첫 PR에서 확인한 뒤 정한다.

#### 6.4.5 나머지 (M13, 언어마다 PR 하나 이상)

- **PHP (Infection)**:
  - PHPUnit이나 Pest와 커버리지 드라이버(Xdebug 또는 PCOV)가 필요하다. 없으면 ERROR이고 무엇이 없는지 말한다.
  - diff 기반 옵션 `[확인 필요: --git-diff-lines, --git-diff-base]`이 있으면 쓴다. 이때도 게이트가 계산한
    줄 범위와 대조해 바깥 결과는 버린다.
- **Ruby**:
  - mutant의 라이선스가 비공개 저장소에서 유료라면, 게이트 기본 엔진으로는 자체 엔진(`tree-sitter-ruby`)을
    쓴다. mutant는 사용자가 정책에서 고르는 선택지로 둔다(D10).
  - 테스트 명령은 `bundle exec rspec`과 `bundle exec rake test` 중 정책에서 고른다.
- **Swift (Muter)**:
  - macOS runner가 필요하면 CI 비용이 크다. `gate-swift` job은 수동(`workflow_dispatch`)과 릴리스 전에만 돈다.
  - Xcode 프로젝트는 빌드가 무거우므로 SwiftPM 패키지부터 지원한다.
- **C/C++ (Mull)**:
  - Mull은 컴파일할 때 뮤턴트를 심는다(clang 플러그인). 그래서 사용자의 빌드를 게이트가 바꿔야 한다.
  - 정책에 `build`(Mull 플러그인 플래그를 넣어 빌드하는 명령)와 `test`(테스트 바이너리 경로)를 받는다.
  - clang 버전과 Mull 버전이 맞아야 한다. 빌드 시스템이 제각각이라 가장 어렵다. CMake +
    `compile_commands.json` 프로젝트부터 지원한다.
- **Dart, Elixir**: 기존 도구의 관리 상태를 확인하고, 약하면 자체 엔진에 문법을 더한다.
  - 테스트 명령은 `dart test`, `mix test`다.
  - Elixir는 컴파일 실패가 unviable이다.

#### 6.4.6 판정 대상이 아닌 파일

- HTML 템플릿, CSS/SCSS, SQL 스키마/마이그레이션, Terraform 같은 IaC, YAML/JSON 설정, 마크다운은
  변이 테스트가 의미 있게 적용되지 않는다.
- 기본 정책에서는 이들을 `other`(증명이 필요 없는 파일)로 둔다. 웹 PR 대부분에 스타일과 마크업이 섞이는데,
  이것을 UNPROVEN으로 만들면 게이트가 늘 UNPROVEN이 되기 때문이다.
- 엄격한 조직은 정책 `review`에 `**/*.sql`, `**/*.tf` 같은 패턴을 넣어 unproven(사람 검토)으로 바꿀 수 있다.
  예시를 `docs/gate.md`에 둔다.
- 단, **빌드와 테스트 동작을 바꾸는 파일**(언어별 review 목록, §6.1)은 기본으로 review다. 이 원칙은
  지금 Rust의 `build.rs`, `.cargo/**`와 같다.

---

## 7. P4 예측 가능한 시간 (M6)

### 7.1 원칙

머지 조건으로 쓰려면 "정해진 예산 안에 반드시 판정이 나온다"가 필요하다. 지금은 예산을 넘으면
cargo-mutants가 중간에 죽고 ERROR가 된다. flow 단계에서는 시작조차 하지 않는다(PR #79에서 실제로
일어남).

### 7.2 P4a: 예산 안 부분 판정

1. `plan` 뒤 뮤턴트 수 N과 기준선 시간으로 전체 시간을 추정한다. flow 단계의
   `src/engine/runner/execute/mutation/estimate.rs`(테스트 `estimate/tests.rs`)가 이미 하는
   계산("would take about 23m 20s")을 게이트도 쓰도록 공용 위치로 옮긴다.
2. 예산 안에 다 못 하면 테스트할 순서를 **결정적으로** 정한다.
   - 키: `(digest(head_commit || id), id)` 정렬. HEAD가 같으면 같은 순서다. 파일 하나에 몰리지 않고
     고르게 섞인다.
   - 사용자가 "중요한 파일 먼저"를 원하면 정책 `priority = ["src/core/**"]` 같은 키를 추가할 수 있다.
     지금은 하지 않는다.
3. 순서대로 테스트하다가 남은 예산이 "뮤턴트 하나 예상 시간 × jobs"보다 작아지면 멈춘다.
   cargo-mutants는 `--re` 목록으로 배치 단위 실행이 필요하다. 배치 크기는 jobs×4로 하고, 배치
   사이에 시간을 확인한다.
4. 판정:
   - 테스트한 것 중 missed나 허용 안 된 timeout이 있으면 **FAIL**(반례가 실제로 있다).
   - 다 잡았지만 테스트 안 한 것이 있으면 **UNPROVEN**. 이유: `"tested 120 of 199 mutants within the
     budget of 20m; 79 untested"`.
   - 다 테스트하고 다 잡았으면 PASS.
5. 영수증 v2에 `untested: Vec<String>`(`file:line: mutation`)과 `budget_secs`를 기록한다.

**바꿀 파일**:
- `src/core/gate/verdict.rs`(untested 규칙)
- `src/core/gate/order.rs`(새 파일, 순서 정렬 순수 함수)
- `src/service/gate/run.rs`(새 파일, 배치 루프. service/gate.rs를 더 키우지 않는다)
- `engine/runner/execute/mutation/estimate.rs`의 IO 없는 계산은 `core/mutants/estimate.rs`로,
  나머지는 `engine/`의 공용 위치로 옮긴다. 옮기기는 순수 이동 PR로 따로 낸다(동작 불변).

**테스트**:
- `order`: 같은 입력이면 같은 순서이고, head가 다르면 다른 순서다.
- verdict: 부분 테스트에서 missed 1개는 FAIL, 전부 caught이고 untested가 있으면 UNPROVEN이며 이유
  문구가 정확하다.
- 서비스: fixture에서 `budget_secs`를 아주 작게 주고 뮤턴트가 여러 개인 변경을 판정하면 UNPROVEN과
  `untested`가 나온다. 시간 의존 테스트가 흔들리지 않도록 예산 판단을 `Clock` 주입 가능한 함수로
  둔다(실제 시간 대신 "이미 X초 썼다"를 넘긴다).

구현 기록 (PR #97, 2026-12-04): 예산이 다 되면 cargo-mutants를 멈추고, 그때까지 `outcomes.json`에
적힌 결과(기준선이 통과한 경우만)와 스키마타가 잡은 것을 판정한다. 스키마타도 예산이 다 되면 잡은 것을
돌려주고 나머지는 untested로 둔다. 남은 뮤턴트는 영수증 `untested`에, 예산은 `budget_secs`에 적고
영수증은 `flot-gate-receipt-v3`로 올렸다(D5). missed가 하나라도 있으면 FAIL에 예산 이유를 덧붙이고,
아니면 UNPROVEN(`tested 3 of 5 mutants within the budget of 40 s, …; 2 untested`). 아무 뮤턴트도
테스트하기 전에 예산이 다 되면 지금처럼 ERROR다(무엇을 하다 넘었는지가 더 쓸모 있다). 계획과 다른 점:
- 순서는 `digest(head||id)`가 아니라 cargo-mutants `--no-shuffle`(소스 순서)이다. 배치마다
  cargo-mutants를 새로 띄우면 배치마다 트리 복사·빌드·기준선을 다시 하므로, 한 번 띄우고 예산에서
  끊는 쪽이 같은 예산에 훨씬 많이 테스트한다. 같은 HEAD·같은 예산이면 같은 앞부분이 테스트된다.
- 추정(`estimate.rs` 이동)은 하지 않았다. 끊는 방식은 추정이 필요 없다.
- `verify`는 영수증의 `budget_secs`가 정책과 다르면 거부한다.

### 7.3 P4b: shard와 merge (CI 병렬)

```yaml
strategy: { matrix: { shard: [0, 1, 2, 3] } }
steps:
  - run: flot gate --shard ${{ matrix.shard }}/4 --out gate-out
  - uses: actions/upload-artifact@v4
    with: { name: "gate-${{ matrix.shard }}", path: gate-out/receipt.json }
# 다음 job
  - run: flot gate merge --out merged shard-*/receipt.json --key "$KEY"
```

- `--shard k/n`: `plan`의 id 목록을 정렬해 `index % n == k`인 것만 테스트한다. 영수증에
  `shard: {k, n, planned: <전체 수>, planned_digest: <정렬된 id 목록의 digest>}`를 쓴다.
- shard 영수증의 verdict는 그대로 계산하되, 출력 첫 줄에 `SHARD 1/4`를 붙인다. shard 영수증만으로는
  머지 조건이 되지 않는다. `verify`는 shard 영수증을 "a shard; merge the shards with `flot gate merge`"로
  거부한다(종료 4).
- `flot gate merge`는 shard들이 모두 다음을 만족하는지 확인한다. 하나라도 다르면 ERROR다.
  - 같은 `head`, `tree`, `base.merge_base`, `diff_digest`, `policy_digest`, `engines`, `planned_digest`
  - k가 0..n을 정확히 한 번씩 덮음
- 확인을 통과하면 mutants를 합치고 판정을 다시 계산해 shard 없는 영수증을 만든다. 각 shard 영수증의
  digest를 `merged_from`에 기록한다.
- 서명: merge 단계에서만 키를 쓴다. shard는 unsigned여도 된다. 다만 shard 영수증이 서명돼 있고
  `--trust`가 주어지면 서명도 확인한다.
- **바꿀 파일**:
  - `src/adapters/cli/args/gate.rs`(`--shard`, `GateAction::Merge`)
  - `src/service/gate/merge.rs`(새 파일)
  - `src/core/gate/shard.rs`(배정과 합치기 검사, 순수)
- **테스트**:
  - core: 배정이 겹치지 않고 전체를 덮는다.
  - merge가 head 다름, 빠진 shard, 중복 shard를 거부한다.
  - 합친 판정이 단일 실행 판정과 같다. fixture로 n=2 실행과 n=1 실행의 mutants 집합이 같은지 본다.

구현 기록 (PR #98, 2026-12-04): `--shard k/n`은 cargo-mutants가 나열한 순서의 `index % n == k`를
테스트하고, 영수증 `shard`에 `k`, `n`, `planned`, `planned_digest`(이름 목록의 digest)를 적는다.
cargo-mutants에는 그 shard의 이름만 `--re`로 넘긴다(전체일 때만 `--re` 없이). `flot gate merge`는
`core::gate::merge`(순수)로 HEAD·base·diff·policy·flot·scope·planned·n이 같은지, k가 0..n을 한 번씩
덮는지, mutant 수(테스트한 것+untested)가 planned와 같은지 보고, 판정을 정책으로 다시 계산한다.
계획과 다른 점: `engines`는 같을 필요가 없게 합집합으로 합쳤다(스키마타가 아무것도 못 잡은 shard는
`flot schemata`가 빠진다). `jobs`는 합, `duration_ms`는 최댓값이다. shard 실행은 영수증을 쓰면 0으로
끝난다: matrix job이 FAIL shard에서 멈춰 업로드를 놓치지 않게 하고, 판정은 merge가 한다. 게이트
action에 `shard`/`merge` 입력을 더했고 CI `gate-action` job이 2개 shard를 merge해 PASS를 확인한다.

구현 기록 (PR #111, 2026-12-05): shard가 모든 언어를 나눈다. Python은 프로젝트 차례대로 mutmut이 나열한
바뀐 줄의 뮤턴트 이름(meta의 `BTreeMap` 순서) 전체에서 `index % n == k`를 고른다. 나열은 shard마다
다시 하고(첫 mutmut 실행), 둘째 실행에 고른 이름만 넘긴다. StrykerJS는 테스트하기 전에 뮤턴트를
내놓지 않으므로 JavaScript/TypeScript는 바뀐 줄의 연속 구간(`mutate`의 `file:a-b` 하나)을 단위로
나눈다. StrykerJS는 구간 하나 안에 든 뮤턴트만 만들므로 구간으로 나눠도 전체와 같은 집합이다.
구간이 없는 shard는 checkout도 설치도 하지 않는다. `planned`는 Rust와 Python의 뮤턴트 수만 세고,
merge도 JavaScript 파일의 mutant와 untested를 빼고 센다. `planned_digest`는 테스터가 하나면 그
테스터의 것, 여럿이면 (JS 구간, Python 이름, Rust 이름) 순서의 digest들을 다시 digest한 것이다.

### 7.4 속도 레버 (각각 측정 뒤 채택)

같은 대표 diff로 측정한다. 대표 diff는 PR #79의 `2e9c281..d59a947`로, 뮤턴트 199개, 기준값
18분(`-j 3`, 4코어)이다. 레버 하나씩 켜서 벽시계 시간과 결과 집합이 같은지 비교하고, 숫자는
측정값만 `docs/gate.md` "Speed"에 적는다.

| 레버 | 방법 | 건전성 | 비고 |
|---|---|---|---|
| nextest | 정책 `[rust] test_tool = "nextest"` → cargo-mutants `--test-tool nextest` (27.1.0에 있음, 확인함) | 같음 | nextest 설치 필요. 첫 실패에서 멈추는 효과 측정 |
| 기준선 재사용 | cargo-mutants `--baseline skip` (27.1.0에 있음, 확인함)과 게이트가 직접 돈 기준선 결과 | 기준선 실패를 놓치면 안 됨 | 게이트가 기준선을 따로 돌려 성공을 확인한 경우에만 |
| debug info 끄기 | 이미 적용(`CARGO_PROFILE_*_DEBUG=0`) | 같음 | 이전 측정: "about a seventh faster" |
| 테스트별 커버리지 선택 | Stryker `perTest`(내장). Rust와 native 엔진은 보류 | 커버리지가 정확할 때만 건전. Rust const 평가, 매크로는 놓칠 수 있음 | 측정 전에는 채택하지 않음 |
| 이전 결과 재사용 | **채택 안 함** | 테스트가 바뀌면 caught가 missed가 될 수 있어 건전하지 않음 | 같은 HEAD 재실행(CI 재시도)만 예외로 둘 수 있는데, 이득이 작음 |
| shard | §7.3 | 같음 | runner 수만큼 줄어듦(빌드 시간은 shard마다 반복) |
| mutant schemata + 도달 테스트만 + 첫 실패에서 멈춤 | 정책 `schemata`(기본 true). 모든 뮤턴트를 한 빌드에 `match`로 넣고, 기준 실행에서 테스트별로 도달한 함수를 기록해 그 테스트만 돌린다. "잡음"만 확정하고 나머지는 cargo-mutants가 그대로 판정 | 같음(잡음만 확정) | **측정함**: `2e9c281..d59a947`, 4코어, `jobs = 3`: 끔 1089초, 캐시 있음 340초(3.2배), 캐시 없음 756초. 두 영수증의 뮤턴트와 결과 199개 동일. 남은 시간은 cargo-mutants로 넘긴 빌드 안 되는 뮤턴트 27개(기준선 41초 포함 약 2분)와 이름 없는 스레드/하위 프로세스가 도달해 바이너리 전체를 돈 뮤턴트 |

---

**구현 기록 (PR #104, 2026-12-04): 혼자 돌린 테스트로 함수 귀속.** 측정해 보니 스키마타 뮤턴트 시간의
대부분(23개 뮤턴트, 테스트 시간 506초 / 607초)이 "이름 없는 스레드나 하위 프로세스가 도달해 바이너리 전체를
돈" 뮤턴트였다. 그런 바이너리를 전체로 돌릴 뮤턴트가 2개 이상이면, 그 바이너리의 테스트를 하나씩 따로
(변이 없이) 각자의 trace 디렉터리로 돌려, 그 테스트가 시작한 스레드와 프로세스의 도달까지 그 테스트에 귀속한다.
혼자서 실패하는 테스트가 있거나, 혼자 돌린 어떤 테스트도 도달하지 않았거나, 예산이 먼저 끝나면 그 함수는
그대로 바이너리 전체로 남는다. 스키마타는 "잡음"만 확정하므로 귀속이 틀려도 건전성은 그대로다(시간만 든다).
측정(`2e9c281..d59a947`, 4코어, `jobs = 3`): 캐시 없음 340초 → 196초, 캐시 있음 318초 → 177초, 뮤턴트 199개와
결과 동일. 703개 테스트를 혼자 돌리는 데 25초, 스키마타 뮤턴트 171개는 207초 → 38초. 남은 큰 몫은
cargo-mutants의 기준선(38초)과 스키마타로 빌드되지 않은 27개다.

**측정 기록 (2026-12-05): 되돌리기 검사(새 테스트를 옛 코드에)를 싼 1단계로 둘지.** flot 자신의 main
최근 커밋 25개(첫 부모만, `a92d8a5..de001d9`)에 돌렸다: 커밋 C의 테스트를 C에서 돌리고, 부모 P의 코드에
C의 테스트 파일만 얹어 빌드해 다시 돌려, C에서 통과하고 얹은 쪽에서 실패한 테스트가 있으면 "잡음"이다.
결과: 코드 변경 없음 15개, **판정 불가 6개**(얹은 테스트가 새 함수를 불러 옛 코드에서 빌드되지 않음:
`runs_of`, `nextest`, Python 테스터 등), 잡음 2개, 못 잡음 2개. 코드가 바뀐 10개 중 판정이 나온 것은
4개뿐이고, 못 잡음 2개(`52a8613`, `1ff3cd7`)는 이미 있던 테스트를 보강한 커밋이라 "새 테스트가 옛
코드에서 실패"할 이유가 없었다. 즉 기능 PR은 대부분 판정 불가, 보강 PR은 오판(FAIL)이 된다. 비용은
커밋마다 테스트 두 번(81–101초)으로 뮤턴트보다 싸지 않았다(flot의 테스트 자체가 길다). 그래서 이
검사를 1단계 게이트로 **채택하지 않는다.** 언어를 넓히는 일은 언어마다 표준 뮤테이션 도구를 붙이는
쪽으로 한다(Go: PR #114).

## 8. P5 동등 뮤턴트 (M5)

### 8.1 계약

- 허용은 **정책 파일**에 둔다. 정책은 오케스트레이터나 사람 소유이고 워크트리 밖(Action에서는 base
  커밋)에 있다. 그래서 에이전트가 자기 PR에서 허용을 추가할 수 없다.

  ```toml
  [[allow]]
  file = "src/lib.rs"
  mutation = "replace > with >= in larger"
  code = "sha256:…"              # 치환되는 원래 코드의 digest (flot gate allow가 채워 준다)
  reason = "a == b returns the same value either way"
  ```

- 매칭 키는 `(file, mutation, code)`다. 줄 번호는 키가 아니다(코드가 위아래로 움직여도 유지된다).
  flow의 `core/mutants/allow.rs`와 같은 규칙이므로 그 타입과 `judge()`를 재사용한다.
  `Allowed.line`은 사람이 읽기 위한 정보다.
- 판정: 허용된 missed와 timeout은 실패로 치지 않는다. 영수증 `Mutant`에 `allowed: bool`을 더하고,
  허용된 것만 있으면 PASS다. 출력에는 `PASS  3 mutants, 2 caught, 1 allowed`처럼 보인다. 허용된
  뮤턴트와 그 reason은 사람용 출력과 PR 코멘트에 항상 보인다(숨기지 않는다).
- **0개 규칙 유지**: 잡은 것이 0개이고 전부 허용이면 UNPROVEN이다(flow 쪽과 같음,
  "the tests caught no mutant of the change").
- 안 쓰인 허용 항목(이번 변경에 해당 뮤턴트가 없음)은 정상이다. 다른 PR에서 쓰일 수 있다. 출력하지
  않는다.
- `reason`이 비면 정책을 거부한다(allow.rs가 이미 그렇게 한다).

### 8.2 도우미 명령

`flot gate allow RECEIPT "src/lib.rs:7: replace > with >= in larger" --reason "…"`

- 영수증에서 그 뮤턴트를 찾아 `[[allow]]` TOML 조각을 **stdout에 출력만** 한다. 정책 파일을 직접
  고치지 않는다(사람이 붙여 넣는다).
- 영수증에 없거나 caught인 뮤턴트면 ERROR다.

### 8.3 바꿀 파일

- `src/core/gate/policy.rs` 또는 `policy/allow.rs`: `allow: Vec<Allowed>` 키
- `src/core/gate/verdict.rs`: 허용 반영
- `src/core/gate/receipt.rs`: `Mutant.code`, `Mutant.allowed`
- `src/engine/gate/cargo.rs`: `Planned.code` 계산. `CargoMutant.span`과 소스 파일 원문으로 계산한다.
  flow 경로의 `core/mutants/cargo.rs`가 `source` 클로저로 같은 일을 하므로 재사용한다.
- `src/adapters/cli/args/gate.rs`, `src/adapters/cli/gate.rs`: `allow` 하위 명령, 출력

### 8.4 테스트

- core: 허용된 missed만 있으면 PASS, 허용 안 된 것이 하나라도 있으면 FAIL, 잡은 것 0개+허용만이면
  UNPROVEN, `code`가 다르면(코드가 바뀜) 허용이 안 맞는다.
- service fixture: `larger(a, b)`(`>`/`>=` 동등 뮤턴트, 이전 세션에서 실제로 관찰함)로 FAIL을 보고,
  허용 항목을 정책에 넣으면 PASS가 되며 영수증에 `allowed: true`가 기록된다. 함수 본문을 바꾸면 다시
  FAIL이 된다.
- adapters: `flot gate allow`가 붙여 넣을 수 있는 TOML을 출력하고, 그 출력을 정책으로 파싱할 수 있다.

**구현 기록 (PR #90, 2026-12-04)**: 위 설계와 다른 점.

- 영수증의 `Mutant.allowed`는 `bool`이 아니라 `Option<String>`(허용 reason)이다. `flot gate report`가
  정책 없이 영수증만으로 reason을 보여야 하기 때문이다.
- 주석(annotations)에서 허용된 뮤턴트는 `::error` 대신 `::notice`다.
- 동등 뮤턴트 fixture에서 이항 연산자 뮤턴트의 `code`는 연산자 원문(`>`)의 digest다. 그래서 "함수 본문을
  바꾸면 다시 FAIL"은 연산자 자체가 바뀔 때만 맞다(`a > b` → `b < a`는 다른 뮤턴트가 되어 FAIL).
  같은 함수 안 다른 줄을 바꿔도 허용은 유지된다. cargo-mutants가 주는 span이 그 범위라서다.
- `flot gate allow`는 영수증을 검증하지 않고 읽는다(`report`와 같다). 정책 파일은 쓰지 않는다.

---

## 9. P6 실측 보고서 (M14)

### 9.1 질문 (미리 정하고 바꾸지 않는다)

에이전트가 만들어 머지된 공개 PR 중 테스트 파일을 바꾼 PR에서, `flot gate`의 판정 분포는 어떤가?
특히 FAIL 비율, 즉 "테스트를 추가했지만 바뀐 코드의 변이 중 하나 이상을 어떤 테스트도 잡지 못함"의
비율을 본다.

### 9.2 방법

- **표본**:
  - GitHub 검색으로, 에이전트 봇 계정이 만든 PR 중 기간 T 안에 머지되었고, 지원 언어 코드와 테스트
    파일을 모두 바꾼 PR을 고른다.
    `[확인 필요: Copilot coding agent, Devin, Codex, Claude 등 봇 계정 이름과 검색 가능 여부]`
  - 대조군으로 같은 저장소의 사람 PR을 같은 조건으로 뽑는다(비교가 핵심이다).
  - 저장소당 최대 k개로 제한해 큰 저장소 하나가 결과를 지배하지 않게 한다.
- **실행**:
  - PR마다 `--base <PR base의 merge-base>`, HEAD = 머지된 PR의 head 커밋으로 판정한다.
  - 정책은 내장 기본값이다. 예산은 PR당 30분이고, 넘으면 P4a 부분 판정(UNPROVEN)이 된다.
- **기록**(JSONL, 행 = PR): `repo, pr, author_kind(agent|human), agent, merged_at, base, head,
  language, verdict, mutants, caught, missed, timeout, unviable, untested, unproven_reasons,
  duration_ms, flot_version, engines`, 그리고 영수증 전체.
- **보고**:
  - 판정 분포와 신뢰구간(Wilson)을 낸다.
  - 에이전트와 사람을 비교하고, 언어별로 나눈다.
  - UNPROVEN과 ERROR는 따로 센다. 이들을 FAIL이나 PASS에 섞지 않는다.
- **한계를 보고서 첫머리에 적는다**:
  - 게이트는 테스트 효과성만 본다.
  - 동등 뮤턴트가 FAIL을 부풀릴 수 있다. 무작위 표본 m개의 놓친 뮤턴트를 사람이 검토해 동등 비율을
    추정하고 함께 보고한다.
  - 봇 계정만으로는 에이전트가 쓴 PR을 다 찾지 못한다.

### 9.3 운영

- 별도 저장소 `tobilife/flot-study`(D6)에 스크립트, 원자료, 보고서를 둔다. flot 저장소에는 링크만 둔다.
- 계산 자원: 이 PC에서는 §0.2 규칙대로 한 번에 하나씩 돌린다. 규모가 커지면 GitHub Actions 매트릭스를
  쓴다(공개 저장소면 무료 분량 안에서). 실행 비용은 측정값으로 보고한다.
- 윤리: 개별 메인테이너나 저장소를 비난하지 않는다. 보고서는 집계로 쓰고, 원자료에만 PR 링크를 둔다.
  요청이 오면 제외한다.
- 결과가 나오기 전에는 README나 홍보에 숫자를 쓰지 않는다. 결과가 기대와 다르더라도(FAIL 비율이 낮음)
  그대로 공개한다.

### 9.4 순위표 (보고서 뒤, 선택)

에이전트별 "테스트 효과성"(PASS 비율, 판정 가능한 PR만)을 표본 크기, 기간, 한계와 함께 공개한다.
분기마다 다시 돌린다.

---

## 10. 사용자 결정 항목

| ID | 질문 | 추천 | 영향 |
|---|---|---|---|
| D1 | 실행 순서(§3)와 릴리스 묶음(0.3/0.4/0.5) | 추천대로 | 일정 |
| D2 | `flot gate --worktree`(커밋 전 로컬 검사, 영수증 없음)를 둘까 | 둔다 | 에이전트 루프 편의. 기존 결정 "HEAD만 판정"은 유지 |
| D3 | npm/PyPI 패키지 이름 | 확인 뒤 `flot-cli`(가능하면) | 브랜딩. jQuery Flot과 이름 충돌 |
| D4 | npm, PyPI, Homebrew 계정/secret/OIDC 설정 | 사용자가 설정 | P1c 진행 가능 여부 |
| D5 | 영수증 v2에서 P4/P5 필드를 한 번에 정할까, 단계마다 버전을 올릴까 | M4–M6을 한 릴리스로 묶고 v2 한 번 | 스키마 변경 횟수 |
| D6 | 실측 보고서 저장소를 따로 둘까 | `tobilife/flot-study` | 저장소 관리 |
| D7 | Action에서 UNPROVEN의 기본 처리 | job 통과 + 경고(`fail-on: fail,error`) | 엄격성과 채택 마찰 |
| D8 | tree-sitter(C 빌드 의존성) 도입 | 보류: Python은 mutmut 어댑터(PR #106). Go(M12) 때 다시 정함 | 바이너리 크기, 빌드 복잡도 |
| D9 | `tests/`(held) 수정이 필요한 PR(Action 버전 검사, guard 규칙)의 사람 머지 | 사람 머지 | 머지 흐름 |
| D10 | Ruby 기본 엔진: mutant(라이선스 확인 뒤) 또는 자체 엔진 | 비공개 저장소에 유료라면 자체 엔진을 기본으로, mutant는 선택지로 | 라이선스와 판정 품질 |
| D11 | Kotlin: PIT 또는 자체 엔진 | M11 첫 PR에서 확인 뒤 결정 | 판정 품질 |
| D12 | 마크업, 스타일, SQL, IaC의 기본 분류(§6.4.6) | `other`. 엄격 모드는 정책으로 | UNPROVEN 빈도 |
| 결정됨 | 자체 엔진 언어 순서 | Python → Go (2026-11-29) | — |
| 결정됨 | D5 | 영수증은 M4에서 v2로 올리고 M5의 필드(`allowed`)를 v2에 더했다. 0.3.0이 v2를 읽으므로 M6의 필드는 v2에 더하지 않고 `flot-gate-receipt-v3`로 올린다: 필드만 더하면 0.3.0의 `verify`가 새 영수증을 digest 불일치로, 이유를 틀리게 거부한다. 영수증은 PR마다 새로 만드는 산출물이라 다시 돌리면 된다 (2026-12-04 위임, 같은 날 0.3.0 결정으로 수정) | — |
| 결정됨 | D1 | M1–M5와 QA 수정을 0.3.0으로, M6을 0.4.0으로 낸다 (2026-12-04, 사용자 승인) | — |
| 결정됨 | D2 | `--worktree`는 M6 뒤로 미룬다. 커밋 안 된 diff를 판정하려면 인덱스 복사와 intent-to-add가 필요하고 영수증도 없다. M3 skill은 "먼저 커밋, fixup 커밋도 됨"으로 충분하다 (2026-12-04, 위임) | — |
| 결정됨 | Tester trait | 구현이 하나뿐인 M4에서는 만들지 않고 M7(Stryker)에서 두 번째 구현과 함께 만든다. 스키마타 빠른 길은 cargo-mutants의 span/함수 정보에 기대어 엔진 중립 모양에 맞지 않는다. M4는 정책 v2 → 언어 감지(테스터 없는 언어 파일은 이름과 함께 UNPROVEN) → 영수증 v2 순서의 PR 셋 (2026-12-04, 위임) | — |
| 결정됨 | 매니페스트 감지 | 두 번째 언어가 생기는 M7로 미룬다 (2026-12-04, 위임) | — |

---

### 10.1 QA 기록 (PR #91–#93, 2026-12-04)

릴리스 바이너리(main)를 사용자와 관리자 두 관점에서 열두 가지 성질(coyote time, hitstop, impact
frame, 체감 지연, optimistic UI, graceful degradation, progressive disclosure, information scent,
liveness, deadlock freedom, linearizability, vacuous truth)로 검은 상자 시험했다. CLI에 그대로
맞지 않는 것(coyote time, hitstop, impact frame)은 가장 가까운 것(유예 시간, verdict 순간의 출력,
진행 표시)으로 시험했다. 고친 것:

- PR #91: mutant가 없는 변경이 `ERROR`(cargo-mutants가 빈 stdout)였다 → `UNPROVEN`. 워크스페이스
  멤버 `a/`, `b/`를 cargo-mutants가 git 접두사로 잘라 mutate하지 않았다(거짓 PASS 가능) → diff
  접두사를 두 겹으로. `budget_secs`가 스키마타와 캐시 lock 대기에 안 걸렸다. 서명 없는 영수증을
  PASS로 고치고 digest를 다시 만들면 `verify`가 통과시켰다 → verdict와 allowed를 다시 계산해 대조.
  `--out` 경합, trust 동시 편집 유실, 동시 run의 id 충돌과 `latest` 불일치, 동시 `key init`.
- PR #92: claim이 하나도 없는 run의 `PASSED`에 "the run's success proves nothing" 한계.
- PR #93: 여섯 lane을 병렬로 고쳐 합쳤다. lifeline(flot이 SIGKILL로 죽어도 step과 mutant
  테스트를 멈춤, `PR_SET_PDEATHSIG`는 스레드 단위라 쓰지 않음), MCP stdin EOF가 실행 중 호출 취소,
  gate 진행 표시(stderr, 60초 heartbeat), baseline을 `rust.timeout_secs`로 묶고 원인별 ERROR(빌드
  실패, 실패한 테스트 이름, git/cargo 없음, shallow clone), `--json`의 `verdict` 위치 통일과
  `REFUSED`, 묶은 도움말, `flot run`이 verdict를 마지막 줄에, push 재시도, run 겹침과 시계 되감기
  구분, `guard --replay`가 판정한 것이 없으면 2.
- 합친 뒤 CI에서 나온 것: CI의 `CARGO_TERM_COLOR=always`로 빌드 로그의 첫 오류를 못 읽었다. 이미
  sweep된 명령이 남긴 프로세스(cargo-mutants의 테스트 그룹)가 실행 중인 다른 step에 청구됐다.
- 하지 않은 것: 예산이 다 됐을 때 찾은 survivor 남기기(M6), MCP 진행 알림(서버→클라이언트
  스트리밍이 없음), 기록되는 limitation 안의 문서 링크를 전체 URL로(해시되는 영수증에 URL이 박힘).

릴리스 PR #94의 `action` 실패 원인(PR #96에서 고침): 같은 커밋 `c7a1c42`가 PR에서는 UNVERIFIED,
main push에서는 PASSED였다. PR에서는 base(`7cbca55`) 이후 `Cargo.toml`, `Cargo.lock`,
`plugin.json`이 바뀌었고 셋 다 mutants step의 inputs라 cargo-mutants가 돌았지만 뮤턴트가 0개였다
(`none_caught` → 미검증). push에서는 base가 자기 자신이라 `Unchanged`였다. 0.2.15는 PR 없이 push만
했기 때문에 회귀가 아니라 처음 드러난 것이다. 수정: 뮤턴트가 0개이고 step이 읽는 바뀐 파일 중
소스(`core::gate::Language`)가 없으면 claim이 서고, 그 파일들을 이름으로 대는 limitation이 붙는다.
소스가 있는데 뮤턴트가 0개면 여전히 미검증이다. CI self-check가 `n > 3` 경계의 missed mutant를
잡아 테스트를 더했다.

교훈: 병렬 lane이 `CARGO_TARGET_DIR`를 나눠 쓰면 cargo가 다른 worktree의 빌드를 최신으로 보고
그 바이너리로 테스트한다. 바꾼 파일을 `touch`하거나 "Compiling flot" 줄을 확인한다.

---

## 11. 위험

| 위험 | 영향 | 대응 |
|---|---|---|
| 동등 뮤턴트가 많아 FAIL이 시끄러움 | 사람들이 게이트를 끔 | P5 허용 목록. P6에서 동등 비율을 측정하고, 자주 나오는 연산자는 기본 정책에서 제외할지 데이터로 결정 |
| 외부 엔진(Stryker 등)이 저장소 설정, 플러그인, 환경을 읽어 판정을 바꿈 | 게이트 원칙 붕괴 | 스크래치 체크아웃 + 게이트가 만든 설정 파일 + 환경변수 정리. 엔진마다 "심어 둔 설정이 무시된다" 테스트 |
| 스크래치 설치(`npm ci`)가 느림 | G1(30초) 실패 | 측정 뒤 lockfile digest 캐시. 측정 전에는 30초 약속을 JS에 적용하지 않음 |
| tree-sitter C 빌드가 musl, Windows에서 깨짐 | 릴리스 중단 | M10 첫 PR에서 빌드 매트릭스만 먼저 확인 |
| 이름 충돌(jQuery Flot) | 검색성과 설치 혼동 | D3. 패키지 이름을 `flot-cli`로 통일 |
| 어댑터가 10개를 넘으면 외부 도구 버전 변화를 따라가기 어려움 | 유지보수 부담, 조용한 오판정 | 어댑터는 얇게(설정 생성, 리포트 읽기만), 언어별 CI job에서 도구 버전 고정, 모르는 상태는 ERROR(§6.4.1-5) |
| 상용 라이선스 도구(mutant, PIT 확장, Muzak Pro) 의존 | 사용자 비용, 배포 제약 | 기본 엔진은 무료 도구나 자체 엔진. 상용 도구는 정책에서 고르는 선택지로만 |
| C/C++, Swift 빌드 환경이 다양함 | 지원했다고 말하기 어려움 | 지원 범위를 문서에 좁게 명시(CMake+`compile_commands.json`, SwiftPM). 나머지는 ERROR로 분명히 거부 |
| 기본 `code` 확장(§6.1)으로 기존 Rust 사용자의 PASS가 UNPROVEN으로 바뀜 | 놀람 | CHANGELOG, 출력 이유에 파일명 명시. 지원 언어가 생기면 자연히 해소 |
| 부분 판정(UNPROVEN)이 흔해짐 | "결국 판정 못 함"과 같은 체감 | shard와 속도 레버로 예산 안에 다 끝나는 비율을 높이고, 그 비율을 측정해 문서화 |
| 실측 결과가 기대보다 약함 | 홍보 메시지 약화 | 그대로 공개. 과장하지 않는 것이 이 도구의 정체성 |

---

## 12. 용어

- **뮤턴트(mutant)**: 바뀐 코드에 작은 변화를 하나 준 버전. 예: `>=`를 `<`로.
- **caught(잡음)**: 그 뮤턴트에서 테스트가 하나 이상 실패함.
- **missed(놓침)**: 모든 테스트가 통과함. 어떤 테스트도 그 변화를 알아채지 못함.
- **unviable**: 빌드나 로드가 안 되어 테스트하지 못함. 증거로 치지 않음.
- **동등 뮤턴트**: 원래 코드와 관찰 가능한 동작이 같아서 어떤 테스트로도 잡을 수 없는 뮤턴트.
- **PASS / FAIL / UNPROVEN / ERROR**: §1.1 verdict.rs. 종료 코드 0/1/2/3, verify 거부는 4.
- **영수증(receipt)**: 판정을 커밋, 트리, diff, 정책에 묶은 JSON. 선택적으로 ed25519 서명.
- **스크래치 체크아웃**: 워크트리 밖에 HEAD를 따로 체크아웃한 디렉터리. 외부 엔진이 거기서만 돈다.
- **held**: self-check가 main의 버전으로 고정해 검사하는 파일(`tests/**`). 바꾸면 사람 리뷰가 필요하다.
