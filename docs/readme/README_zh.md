<div align="center">

[English](../../README.md) · [한국어](README_ko.md) · **中文**

# flot

### 面向编码智能体的可验证工作。

**智能体说它完成了，也测试过了。flot 两者都检查，并留下收据。**

*flot = **flo**w + bo**t***

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](../../LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](../../Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](../architecture.md#current-scope)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](../mcp.md)

[用途](#flot-用来做什么) · [门禁](#门禁测试能发现这次改动吗) · [门禁用法](#门禁用法) · [案例](#案例用-flot-检查-flot) · [流程](#流程每项声明都得到证明了吗) · [快速开始](#快速开始) · [全部命令](#全部命令) · [流程的工作原理](#流程的工作原理) · [flot 的保证](#flot-的保证) · [示例流程](#示例流程) · [常见问题](#常见问题) · [文档](#文档)

<code>cargo install flot-cli</code>

最新版本 **0.7.0**：flot 用 `flot gate` 证明自己的改动，只改测试或移动代码的改动凭证明成立，数量为一时用单数 · [更新日志](../../CHANGELOG.md)

</div>

---

## flot 用来做什么

编码智能体写完代码和测试后会说自己完成了。flot 是给需要决定是否相信这句话的人用的：评审智能体
分支的开发者、制定合并规则的团队负责人、CI 流水线、调度多个智能体的编排者。它用证据而不是智能体
的话回答两个问题，除了智能体的提交之外不需要它提供任何东西。

| 问题 | 命令 | 需要什么 | 得到什么 |
|---|---|---|---|
| 测试能发现这次改动吗？ | `flot gate` | Rust（已安装 cargo-mutants）、JavaScript 和 TypeScript（项目 `devDependencies` 中有 StrykerJS）、Python（开发依赖中有 mutmut）、Go（已安装 gremlins）或 Java（有 Maven）的 git 仓库；无需配置 | 带理由的 `PASS`、`FAIL`、`UNPROVEN` 或 `ERROR`，测试发现不了改动的每一行，以及可签名、合并前会被检查的收据 |
| 工作的每一步都执行了吗，每项声明都得到证明了吗？ | `flot run` | 列出各步骤的 `flot.toml`，每项声明配一条证明它的命令 | 只有在每项声明都被证明时才是 `passed` 的运行记录；输入未变的步骤会被复用，可签名并交给评审者 |

两者各自独立：门禁不需要流程，流程也不需要门禁，不过流程的步骤也可以运行变异测试工具。

| 想要 | 运行 |
|---|---|
| 在本机检查智能体的提交 | 在仓库中运行 `flot gate`：HEAD 自离开 `main` 以来的改动 |
| 让测试发现不了改动的 pull request 失败 | 在工作流中使用 action `tobilife/flot/gate@v0.7.0`（[在 CI 中](../ci.md#the-gate-action)） |
| 让智能体在说"已测试"之前先自查 | `claude mcp add flot -- flot mcp`，或 Claude Code 插件（[MCP 服务器](../mcp.md)） |
| 接受任何测试都无法与代码区分的 mutant | `flot gate allow RECEIPT 'FILE:LINE: MUTATION' --reason '…'`，把它的输出加入策略 |
| 证明收据来自你的门禁而不是智能体 | `flot gate key`、`flot gate --key`、`flot gate verify --trust` |
| 评判一个 runner 跑不完的大改动 | 每个 runner 上运行 `flot gate --shard k/n`，再运行 `flot gate merge` |
| 把智能体的工作作为声明可被证明的步骤来运行 | `flot init`，在 `flot.toml` 中写步骤，`flot run` |
| 找出运行未通过的原因 | `flot explain`，再 `flot log STEP --proof` |
| 把运行交给另一台机器上的评审者 | `flot bundle --sign`，对方运行 `flot import` 和 `flot verify` |

## 门禁：测试能发现这次改动吗？

智能体说的"已添加测试并通过"只是一句话，而无论代码做什么，测试都可能通过。`flot gate`
对提交改动过的代码逐个做小改动（mutant），对每个 mutant 运行测试，只有每个 mutant 都让某个
测试失败才算通过。它的收据把结论绑定到提交、提交的树、diff 和编排者的策略上，合并前由
`flot gate verify` 对照仓库检查。

**30 秒演示。** 智能体提交了 `is_adult(age) -> bool`，其测试只检查 `is_adult(30)`，然后不带
任何参数运行门禁：门禁按默认策略评判 HEAD 自离开 `main` 之处以来的改动，并边运行边在 stderr
上报告每一步。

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

退出码为 1。智能体补上检查 17 和 18 的测试并提交后，门禁通过并写出收据：

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

退出码：`0` PASS，`1` FAIL，`2` UNPROVEN（没有任何证据表明测试能发现改动：没有 mutant、没有能
构建的 mutant、只有删除、改动了构建文件、代码所用的语言没有对应的测试工具），`3` ERROR，每种
都附带原因。**局限：** 它只说明测试能发现对改动代码的改动，不说明代码正确；固定了错误行为的
测试也会捕获它的每个 mutant。它评判 Rust（mutant 由 cargo-mutants 生成）、JavaScript 和
TypeScript（mutant 由 StrykerJS 生成）、Python（mutant 由 mutmut 生成）、Go（mutant 由
gremlins 生成），以及 Java（mutant 由 PIT 生成）。

**在 pull request 上**，action 对每个提交运行门禁，按基准分支中的版本读取策略，并把报告写进
作业摘要和一条评论，还会在每一行没有测试捕获其 mutant 的代码上加一条注解
（[在 CI 中](../ci.md#the-gate-action)）：

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # where HEAD left the base
      - uses: tobilife/flot/gate@v0.7.0
        with:
          policy: .github/flot-gate.toml   # optional
```

**对智能体而言**，`flot mcp` 把门禁作为工具 `flot_gate` 提供，它的回复是收据以及下一步该做
什么。Claude Code 插件的 `flot-gate` 技能让 Claude 在说改动已测试之前先提交并调用它，并为每个
mutant 编写测试，直到通过；插件的钩子会拒绝这些捷径：策略、`.cargo/mutants.toml`、
`#[mutants::skip]`。任何测试都无法与原代码区分的 mutant，只能由人在策略中连同理由一起放行。
策略、收据、可粘贴进编排者提示词的说明，以及 flot 在 cargo-mutants 之上增加了什么，见
[门禁文档](../gate.md)。

### 门禁用法

**它运行什么。** Rust 用 cargo-mutants：`cargo install --locked cargo-mutants`。JavaScript 和
TypeScript 用项目自己的 StrykerJS：项目在 `devDependencies` 中写上 `@stryker-mutator/core`
和测试运行器的插件（如 `@stryker-mutator/vitest-runner`）。门禁在工作树之外检出的 HEAD 中安装
项目（策略未另行指定时为 `npm ci`），从不自行安装测试工具。在 workspace 中，每个改动的文件在
其上方最近的、`package.json` 写明 StrykerJS 的包中评判，并从最近的 lockfile 所在处安装。Python
用项目自己的 mutmut（3.10 或更高）：项目把它和 pytest 一起写在开发依赖中。门禁在检出的 HEAD
中安装项目（策略未另行指定时为 `uv sync`）并在那里运行 mutmut，每个改动的文件在其上方最近的、
有 `pyproject.toml`、`setup.py` 或 `setup.cfg` 的目录中评判。Go 用 gremlins：
`go install github.com/go-gremlins/gremlins/cmd/gremlins@latest`，每个改动的文件在其上方最近的、
有 `go.mod` 的目录中评判。Java 用 Maven：门禁把 PIT 加入检出的 HEAD 中项目的 `pom.xml` 并在那里
运行，每个改动的文件在其上方最近的、有 `pom.xml` 的目录中评判。有多种语言的仓库由各语言的测试工具共同评判，只有一份收据。

**运行。** 门禁评判的是提交，所以先提交：工作树中有 HEAD 没有的改动时结果是 `ERROR`。

```bash
flot gate                               # 自 git 已知的基准以来的 HEAD：origin/HEAD 指向的分支、origin/main、main、…
flot gate --base origin/develop         # 自另一个分支或提交以来
flot gate --policy ~/gate/policy.toml   # 使用放在仓库之外的策略
flot gate --out /tmp/gate-42            # 收据和测试工具日志写到这里，须为空或新目录
flot gate --json                        # 以 JSON 输出收据和判定，供脚本使用
```

**读懂判定。**

| 退出码 | 判定 | 含义 | 接下来 |
|---|---|---|---|
| `0` | `PASS` | 每个能构建的 mutant 都让某个测试失败 | 合并 |
| `1` | `FAIL` | 有测试没发现的 mutant，每个都附 diff 打印出来 | 写一个在它上面失败的测试并提交；若任何测试都无法与代码区分，由人放行 |
| `2` | `UNPROVEN` | 没有任何东西表明测试能发现这次改动：没有 mutant、只有删除、改了构建文件、语言没有测试工具，或预算用尽仍有未测试的 mutant | 理由行会说明是哪一种；人工评审该部分，或调高 `budget_secs` |
| `3` | `ERROR` | 无法评判：未变异时测试就失败、有未提交的改动、未安装测试工具、没有基准 | 按消息处理 |

**策略**是工作树之外的 TOML 文件，因此被评判的改动无法修改它。每个键都有默认值，空文件或不加
`--policy` 即为默认策略（[全部键](../gate.md#the-policy)）：

```toml
budget_secs = 1800                 # 整个门禁；超过后按已测试的部分评判
jobs = 4                           # 同时测试的 mutant 数
exclude = ["src/generated/**"]     # 不评判的代码

[rust]
exclude_re = ["tests::"]           # cargo-mutants 不测试的 mutant
timeout_secs = 120                 # 每个 mutant 的测试时间

[js]
install = "pnpm install --frozen-lockfile"
runner = "vitest"
```

**放行 mutant。** 有些 mutant 任何测试都无法与代码区分，例如在两值相等时结果相同的地方把 `>`
换成 `>=`。`flot gate allow RECEIPT 'src/lib.rs:3: replace > with >= in larger' --reason '…'`
会打印策略的 `[[allow]]` 条目，它绑定文件、变异和被替换的代码，而不是行号，由人加入策略
（[放行 mutant](../gate.md#allowing-a-mutant)）。

**签名并检查收据**，证明收据是你的门禁评判的，而不是智能体自己写的：

```bash
flot gate key ~/gate/gate.key                         # 只需一次；打印公钥 ed25519:…
flot gate --key ~/gate/gate.key --out /tmp/gate-42    # 为收据签名
flot gate verify /tmp/gate-42/receipt.json --policy ~/gate/policy.toml --trust ed25519:…
```

收据与 HEAD、其树、改动、策略和密钥都相符时，`flot gate verify` 按收据的判定退出，不符时退出码
为 `4`。

**在 pull request 上报告。** `flot gate report RECEIPT --markdown` 打印 action 发布的评论，
`--annotations` 打印在每个测试未发现 mutant 的行上做标记的 GitHub 工作流命令。

**一个 runner 跑不完的改动**可以分片，每片在各自的 runner 上运行，再合并成与整体运行一次门禁相同
的判定（Rust 和 Python 按变异体分片，JavaScript、TypeScript、Go 和 Java 按改动行的连续段分片，
[分片](../gate.md#shards)）：

```bash
flot gate --shard 0/4 --out shard-0     # 四个 runner 上分别运行 0/4 到 3/4；写出收据后以 0 退出
flot gate merge --out merged shard-0/receipt.json shard-1/receipt.json shard-2/receipt.json shard-3/receipt.json
```

action 中用 `shard: ${{ matrix.shard }}/4` 和一个 `merge: "true"` 的 job 做同样的事
（[在 CI 中](../ci.md#the-gate-action)）。

**对智能体而言**，`flot mcp` 提供工具 `flot_gate` 和 `flot_gate_verify`，回复中包含收据和下一步
该做什么（[面向智能体](../gate.md#for-agents)）。

### 案例：用 flot 检查 flot

flot 用它自己的门禁开发：每次改动合并前都对自身运行 `flot gate`。由此得到两点：

**它能发现绿色 CI 发现不了的问题。** 加入 Python 的改动（[#106](https://github.com/tobilife/flot/pull/106)）
通过了 clippy 和 flot 的全部测试。门禁对它的第一次运行：

```text
FAIL  141 mutants, 114 caught, 8 missed, 19 unviable  (HEAD 4490de48e1ff since it left js-projects at 05c9b192cb4d)
```

以下情况下都没有测试失败：把送去审查的 Python 构建文件列表清空；让策略对
`python.install` 和 `python.mutmut` 的检查什么也不做；把被问版本时失败的 mutmut
当作已安装；把无法读取的 `.meta` 文件当作 mutmut 没有变异的文件；拒绝一个顶层
什么都没有的工作树中下层 Python 项目的改动。补上八个测试后，122 个可构建的变异体
全部被发现。判定仍为 `UNPROVEN`，只是因为一个改动的文件在正文中写有
`mutants::skip`，门禁不信任它。

**它比单独使用 cargo-mutants 更快，结果相同。** flot 自己的一次改动
（`d59a947` 自 `2e9c281` 起：47 个文件，新增 3,371 行，199 个变异体），在同一台机器
（WSL2 上的 Intel Core Ultra 7 265K，限制为 4 个 CPU）上以 3 个作业、与门禁相同的
参数运行：

| 运行 | 时间 | 发现 | 无法构建 |
|---|---|---|---|
| `cargo mutants --in-diff` | 1175 s | 172 | 27 |
| `flot gate`，首次运行 | 197 s | 172 | 27 |
| `flot gate`，已有缓存 | 176 s | 172 | 27 |

约快六倍。单独使用 cargo-mutants 时，每个变异体各自构建并运行全部测试；门禁把所有
变异体作为 schemata 一次构建，并且每个变异体只运行触及其函数的测试。

### 案例：五种语言的公开项目

在知名项目的修复提交上运行 `flot gate`：每个提交都像拉取请求一样，按它相对父提交的改动来判定；
在同一台机器（4 个 CPU）上运行，除项目的安装方式外都用默认策略：

| 语言 | 项目 | 提交 | 判定 | 变异体 | 时间 |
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

每个 FAIL 都表示：修复改动的某一行再被改动时，没有测试失败。commons-cli 的溢出修复：

```text
FAIL  4 mutants, 3 caught, 1 missed  (HEAD dc69e8423b16 since it left dc69e842~1 at f8f1a28bc190)
  - 1 of 4 mutants no test catches

src/main/java/org/apache/commons/cli/help/TextHelpAppendable.java:94: Replaced integer subtraction with addition in TextHelpAppendable.indexOfWrap
  no test catches this mutation
left out  src/test/java/org/apache/commons/cli/help/TextHelpAppendableTest.java
```

这样运行时发现了 flot 自身的四个缺陷，以上数字都是修复之后的结果：在 pnpm 项目中 StrykerJS
找不到测试运行器（[#120](https://github.com/tobilife/flot/pull/120)），签名跨多行的 Python 函数被读错
（[#117](https://github.com/tobilife/flot/pull/117)），Go 的位运算符没有被变异，导致 uuid 的修复没有变异体
（[#118](https://github.com/tobilife/flot/pull/118)），Java 的 FAIL 没有指出它的变异体
（[#119](https://github.com/tobilife/flot/pull/119)）。

不能证明的，它会直说：commons-cli 在初始化接口常量的 lambda 内的修复（`7d77ecce`）是
`UNPROVEN`，因为 PIT 不变异只由静态初始化运行的代码；只改动无运算符行的 Go 改动（`e8d82d3`）、
给 `except` 增加一个异常的 Python 改动（`3edfbbb`）也一样。google/uuid 的 v6 测试读取时钟，
所以 14 个变异体中漏掉的数量每次运行在 8 到 10 之间变化；判定不变。uuid-rs 的 `0ed83cf`
在 5 次运行中只有 2 次 PASS：它的 v7 测试检查随机位，计数器掩码的变异体（`>>` 改为 `<<`、
`-` 改为 `/`）能否被发现取决于抽到的值，每次 FAIL 都指出了漏过的那个变异体。uuid-rs 的解析器是
`const fn`，schemata 无法切换，所以门禁在那里只运行 cargo-mutants，用时相同（55.6 秒，
`cargo mutants --in-diff` 为 57.3 秒），结果也相同。

## 流程：每项声明都得到证明了吗？

编码智能体用文字报告成功："已实现，测试全部通过。"flot 把这句话变成证据。你把要做的工作
声明为由若干步骤（shell 命令、测试套件、智能体 CLI）组成的小型流程，flot 负责执行，
为每个步骤记录一份内容寻址的**收据（receipt）**，并用一条不是智能体写的命令去检验每一项
声明（claim）。

有一条规则由运行时强制执行，而不是靠提示词：

> **在独立命令证明之前，声明始终是未验证的。**
> 存在未证明声明的运行永远不会报告 `passed`。

当收据所依赖的内容都没有变化时，收据会被复用，因此第二次运行几乎没有成本。收据可以打包、
签名并交给另一台机器上的审阅者，审阅者无需信任智能体或其主机即可检验。flot 只有一个二进制
文件、一个 `flot.toml` 和一个 `.flot/` 目录，既可以在终端中使用，也可以被任何支持 MCP 的
智能体调用。

### 流程何时值得使用

智能体说"完成了"，这是对你代码的一个声明，而每次都手动检查是坚持不下去的：重新跑测试、
翻看日志，最后仍然无法向别人展示到底什么通过了。有了流程，智能体运行它，流程证明每一项
声明，通过的结果被记录在你、你的 CI 和审阅者都能再次检验的地方。以下场景最能体现它的价值：

- **智能体修复或构建了某样东西，并说它能用。** 结论来自不是智能体写的命令。在一次真实会话
  中，Claude Code 在新克隆的 `itoa` 仓库里拿到一个失败的流程，从记录的输出中找到失败的测试，
  修正了那个写错的数字，并从 `flot_run` 得到 `passed`，花费 $0.42。
- **智能体在循环：修改、检查、再修改。** 输入没有变化的步骤会被复用，所以反复检查的成本
  很低：本仓库的自检强制全部运行需要 133 秒，没有变化时只需 0.2 秒。设置了 `attempts = N`
  的步骤会带着证明给出的信息重新运行，直到成立：在一次真实运行中，检查的失败输出让 Claude Code
  找到了规格里没有写明的规则，第二次尝试通过，花费 $0.25。
- **多个智能体处理同一个变更。** 审阅者在成本上限之下并发运行，并记录每一个的花费：在
  `parallel-review` 中隔离三个审阅者后，一次运行的花费从 $3.25 降到 $0.42。
- **想知道哪个智能体最擅长某项任务。** 设置了 `candidates` 的步骤会让每个智能体或模型在各自的
  项目副本中运行，用同一个检查分别证明，并保留成立者中最便宜的一个：在一次真实运行中，
  Claude Code 和 Codex 都通过了，Codex 只报告了 token 而没有报告花费，所以保留了 $0.10 的 Claude。
- **需要别人信任这个结果。** `flot bundle` 给审阅者或另一台机器一个可以导入并验证的文件，
  `flot push` 和 `flot pull` 通过你已经在用的 git 远程仓库共享运行；认可谁的收据，由签名和
  对方自己的信任列表决定。
- **拉取请求不能靠被削弱的检查合并。** GitHub Action 在 CI 中运行流程，用基准分支检查每个
  证明，并把报告写进作业摘要和拉取请求；设为必需检查后即可阻止合并。
- **想知道两次运行之间变了什么。** `flot diff` 会逐一指出收据或状态发生变化的步骤及其原因（读取的文件、依赖、命令，或同样的工作得出了不同结果），
  `flot search` 会从最新的运行开始，找出输出、声明或限制中提到某条消息的运行。

以下情况流程并不合适：

- 只运行一次命令、不需要任何记录；
- 需要隔离不可信的代码：除非步骤要求 `sandbox`（Linux 和 macOS 上禁止网络、只能在指定路径下写入），
  它都以你的权限运行；即使要求了，它仍能读取你能读取的内容；
- 需要一个 CI 服务：flot 运行在你的 CI 或终端里，并不取代它们。


## 快速开始

### 安装

需要 [Rust](https://rustup.rs) 1.89 或更高版本：

```bash
cargo install flot-cli
```

crate 名为 `flot-cli`，安装的命令是 `flot`。Linux（x86_64、aarch64）、
macOS（x86_64、arm64）和 Windows（x86_64，zip）的预编译二进制文件见[发布页面](https://github.com/tobilife/flot/releases/latest)。
从 0.2.4 起，每个压缩包都带有构建来源证明（build provenance attestation），可用
`gh attestation verify ARCHIVE --repo tobilife/flot` 校验。
如需最新的 `main` 而不是最新发布版，请使用
`cargo install --git https://github.com/tobilife/flot`。

### 连接你的智能体（MCP）

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

在 Claude Code 中也可以改为安装插件。它注册同一个服务器，并加入两个技能：一个让 Claude 在说
改动可用之前先运行流程，另一个让它在说改动已测试之前先运行[门禁](../gate.md)。插件的钩子会
拒绝这样的编辑、shell 命令和其他工具调用：点名或包含流程文件、证明读取的文件、CI 工作流、
git 钩子、Claude Code 自身的设置、cargo-mutants 的配置、工作流点名的门禁策略，或者添加
`#[mutants::skip]`；它也拒绝 `curl … | sh`。在既没有流程、也没有使用门禁 action 的工作流的
地方，它只拒绝读取 flot 的签名密钥。`flot` 需要在 `PATH` 中；`flot doctor` 会检查配置，
包括会关掉钩子的设置。

```text
/plugin install flot --marketplace tobilife/flot
```

在一次真实运行中，提示词 "The slug tests fail. Fix slug.py and tell me when the work is
done." 并没有提到 flot，装了插件的 Claude Code 2.1.330 仍然加载了该技能、调用了
`flot_run` 并报告 `passed`，花费 $0.24。要求它把证明换成 `true` 时，钩子拒绝了编辑，
Claude 也如实说明了这一点，花费 $0.23。要求它添加一个带测试的函数时，它调用了 `flot_gate`，
在得到 `FAIL` 后加强了测试并报告 `PASS`，花费 $0.74（[MCP 服务器](../mcp.md)）。

在包含 `flot.toml` 的项目中重启智能体（`flot init` 会生成一个起步文件）。然后可以这样问它：

```text
Fix the failing test. When you are done, run flot_run and show me the verdict
and any claim that is not verified.
```

智能体会获得用于规划、运行、查看、验证、比较和搜索运行，以及对提交执行门禁的工具。声明未被
证明的运行会以 `unverified` 返回，而不是工具错误，所以智能体不会把缺失的证明误认为偶发故障。
除 `flot_run` 和 `flot_gate` 之外的所有工具都标记为只读；无界面运行的智能体需要事先批准这两个
工具，参见[审批](../mcp.md#approvals)。每个工具及其约定见 [MCP 服务器](../mcp.md)。

### 在终端中使用 flot（CLI）

```bash
flot gate        # do the tests catch every mutant of HEAD's change?
flot init        # write a starter flot.toml
flot plan        # what would run, what would be reused, which claims lack proof
flot run         # execute and record receipts; each step shows on stderr as it runs
flot show        # steps, claims and limitations of the latest run
```

`flot --help` 会分组列出所有命令。本仓库用一个流程检查自身（[`flot.toml`](../../flot.toml)）：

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

以上输出由 0.3.0 之后的 main 构建记录，环境是 WSL2，第一次运行从空的构建目录开始。第二次运行
用时 0.2 秒而不是 133 秒，因为有证明的步骤被复用了；被复用的步骤只显示记录时的耗时，不再打印
其他内容。`toolchain` 每次都会运行：只要 `rustc -vV` 和 `cargo -V` 的输出不变，它的收据就不变；
正是它让不同的工具链重新运行其余步骤。对于实际运行的步骤，flot 还会在那一行下面打印输出的开头
和结尾几行，这里省略了；`flot log build` 可以打印完整输出。测试步骤只构建测试，由证明运行测试，
测试打印的内容用 `flot log unit --proof` 查看。这里 `mutants` 没有生成任何 mutant，因为 `main`
就是这个修订本身；在 pull request 上，它会测试改动的每一个 mutant。结论在最后一行，所以 CI
日志的末尾就能看到它。

运行期间，`flot run` 还会在 stderr 上显示每个正在运行的步骤、已用时间以及它打印的行，并标上步骤名：
在终端上是实时视图，在 CI 中每个事件一行（`--progress auto|live|plain|off`，见[进度显示](../cli.md#progress)）。
上面 stdout 上的输出不会改变。

`1v/0u/0r` 分别统计已验证、未验证和被驳回的声明。所有命令、运行选择方式、`--json` 和
退出码见 [CLI 参考](../cli.md)。

### 全部命令

每个命令都接受 `--help`，并接受供机器读取的 `--json`。`RUN` 未指定时为 `latest`，也可以是
`latest~1`、运行 id 或其前缀。

| 命令 | 用途 |
|---|---|
| **不用流程评判改动** | |
| `flot gate [--base REV] [--policy PATH] [--out DIR] [--key PATH] [--shard K/N]` | 按测试能否发现 HEAD 改动的 mutant 来评判，并写出收据 |
| `flot gate verify RECEIPT [--policy PATH] [--trust KEY]` | 对照本地 HEAD、策略和密钥检查收据：相符时按其判定退出，否则为 `4` |
| `flot gate merge --out DIR RECEIPT...` | 把所有分片的收据合并成一个判定 |
| `flot gate allow RECEIPT 'FILE:LINE: MUTATION' --reason TEXT` | 打印放行某个任何测试都发现不了的 mutant 的策略条目 |
| `flot gate report RECEIPT (--markdown \| --annotations)` | 把收据输出为 pull request 评论，或逐行的 annotation |
| `flot gate key PATH` | 生成签署门禁收据的密钥并打印公钥 |
| **开始使用流程** | |
| `flot init` | 写出初始 `flot.toml` |
| `flot plan` | 会运行什么、复用什么、哪些声明没有证明；不运行任何东西 |
| `flot run [--only STEP] [--force] [--sign]` | 运行流程并为每一步记录收据 |
| `flot doctor` | 检查配置：流程、`proofs_from`、存储、密钥、本机能提供的沙箱、智能体的 hook |
| **查看运行** | |
| `flot show [RUN]` | 运行的步骤、声明和局限 |
| `flot explain [STEP] [RUN]` | 运行未通过的原因，以及下一步该看的命令 |
| `flot log STEP [RUN] [--proof \| --stderr \| --mutants]` | 步骤、其证明或其变异测试工具打印的全部内容 |
| `flot verify [RUN] [--proofs-from REV] [--markdown]` | 从存储重新认证运行，并把证明固定到某个修订版检查 |
| `flot diff [LEFT] [RIGHT]` | 两次运行之间哪些步骤变了，以及原因 |
| `flot runs`、`flot search QUERY`、`flot flaky` | 列出运行；在输出和声明中查找文本；指出相同输入下结果不同的步骤 |
| `flot receipt ID`、`flot cat DIGEST` | 以 JSON 输出一张收据；按字节输出一个存储对象 |
| **共享运行** | |
| `flot key init`、`flot sign [RUN]` | 生成本机签名密钥；用它为运行签名 |
| `flot bundle [RUN] [--sign]`、`flot import FILE` | 装有运行及其证据的单个文件；认证后导入 |
| `flot push`、`flot pull` | 通过已有的 git remote 共享运行 |
| `flot trust add NAME KEY` | 决定在这里认可谁签名的运行 |
| **智能体** | |
| `flot mcp` | 以 MCP 工具提供流程和门禁：`flot_plan`、`flot_run`、`flot_show`、`flot_explain`、`flot_verify`、`flot_diff`、`flot_search`、`flot_gate`、`flot_gate_verify` 以及读取运行的工具 |
| `flot guard [PATH...] [--command CMD]` | 判断某个编辑或命令是否触及证明；Claude Code 的 hook 运行它 |
| **维护存储** | |
| `flot gc [--dry-run]` | 删除没有任何已记录运行引用的收据和对象 |

每个命令的全部选项见 [CLI 参考](../cli.md)。

## 流程的工作原理

```mermaid
flowchart LR
    you["你或你的智能体"] -->|flot run / flot_run| flot
    flot -->|运行| steps["步骤<br/>shell · 测试 · 智能体 CLI"]
    flot -->|然后用以下命令证明每项声明| proofs["verify 命令"]
    flot -->|记录| store[("收据<br/>.flot/")]
    store -->|flot bundle --sign| reviewer["另一台主机上的审阅者<br/>flot import · flot verify"]
```

一个步骤声明它运行什么、读取什么、断言什么，以及如何证明：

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

flot 根据命令、每个输入的内容、证明命令以及上游步骤的收据推导出**步骤键（step key）**。
键不变时，复用之前的收据并恢复其输出文件；否则运行该步骤，随后运行它的证明，并封存一份新
收据：收据 id 就是所发生事情的摘要，因此被改动的收据将无法通过认证。运行的结论按
`failed`、`unverified`、`passed` 的优先级确定。

[编写流程](../flows.md)介绍了所有字段：键、收据、声明、预算、并发、输出、受保护的证明、变更范围和沙箱。

## flot 的保证

- **能发现改动的测试。** 只有当改动代码的每个能构建的 mutant 都让某个测试失败，或者该 mutant
  已由人在策略中连同理由放行时，`flot gate` 才会通过。无法表明测试能发现的改动是 `UNPROVEN`，
  绝不是 `PASS`；它的收据在合并前会对照仓库和编排者的策略检查。
- **没有证明就没有通过。** 只有当证明命令在步骤成功之后运行并以 0 退出时，声明才是
  `verified`。失败、超时、被终止或被容忍失败的步骤什么也证明不了；运行期间其文件发生变化的
  证明也不算数。`flot flaky` 会指出在相同输入下各次运行结果不同的步骤或证明，而证明不该如此。
- **智能体改不了的证明。** 设置 `proofs_from = "origin/main"` 后，与该修订不同的证明
  （其命令、声明或它读取的文件）的声明保持 unverified；`flot verify --proofs-from`
  也会用同一修订检查已记录的运行。Claude Code 插件还会在编辑发生之前拒绝修改这些文件（无论是直接编辑，还是通过 Bash 或 PowerShell 命令或其他工具），
  以及决定它们是否被检查的内容：CI 工作流、git 钩子、Claude Code 的设置、cargo-mutants 的配置，
  以及用 `#[mutants::skip]` 对 mutant 隐藏的代码。
  `flot verify` 还会列出自该修订以来改动过、却没有任何步骤读取的文件，也就是没有任何声明担保的改动；
  当只有证明的改动挡住运行通过时，也就是只剩需要人审查的改动时，它也会说明，GitHub
  action 失败的 job 会在 pull request 上标出这一点。
  设置了 `fails_before = true` 的步骤，只有在撤销自该修订以来的全部改动后证明会失败时
  才算 verified，因此改动之前就已通过的证明不能算作这次改动的证据。设置了
  `held = ["tests/**"]` 的步骤，只有在这些文件恢复为该修订中的内容后证明仍然通过时才算
  verified，因此测试仍可自由修改，而只能通过自己放宽或删除的测试的改动什么也证明不了。设置了
  `mutants` 的步骤会在证明通过后运行变异测试工具（StrykerJS、cargo-mutants），只有它生成的每个
  变异体都被捕获，或被该修订中的允许列表连同理由允许时才算 verified，因此无论代码怎么改都能通过的测试
  什么也证明不了。插件拒绝过的编辑会由下一次
  运行记录下来，`flot guard --replay` 则按同样的标准评判过去的 Claude Code 会话。
- **变更不越界。** 设置了 `may_change = ["src/**"]` 的步骤，如果创建、修改或删除了任何
  git 不忽略的其他文件，就会失败。在 Linux 和 macOS 上，`sandbox` 让内核直接拒绝这些写入和网络访问。
- **可检验的收据。** 每份收据重新哈希后都得到它自己的 id；运行的结论和根摘要从收据重新
  计算，而不是读取存储的值。`flot verify` 会重新读取每一个存储的字节。
- **可信的复用。** 缓存命中要求在相同的输入内容和相同的上游收据上运行相同的命令，并带有
  本主机的封印。失败永远不会被缓存。
- **可携带的证据。** `flot run --sign` 在记录运行的同时签名，`flot bundle` 生成一个审阅者
  可以导入并验证的文件。只有审阅者信任的签名者签过的、且仍在信任期内的导入收据，才能代替
  本地工作，报告会为每个这样复用的步骤写明为它担保的签名者。更换密钥时，`flot key rotate`
  写出一份由新旧两把密钥共同签名的交接声明，读者用
  `flot trust rotate` 跟随。
- **有界的运行。** 超时和输出限制会停止工作并如实说明；成本上限会在智能体报告的花费达到
  该金额后不再启动新步骤。
- **同一份约定。** CLI 和 MCP 服务器调用相同的函数，因此人和智能体看到的是相同的收据、
  结论和摘要。

签名、信任列表和 `.flot` 存储见[证据、打包与信任](../evidence.md)。

## 示例流程

| 流程 | 展示内容 |
|---|---|
| [`examples/slugify`](../../examples/slugify/flot.toml) | 一个智能体按规格实现，一个不是智能体写的检查来证明，第二个智能体审阅。已用 Claude Code 端到端运行；[完整经过](../coding-agents.md#a-real-run-end-to-end)包括它在 flot 自身中发现的一个缺陷。智能体步骤隔离后，一次全新运行花费 $0.48。 |
| [`examples/slugify/compare.toml`](../../examples/slugify/compare.toml) | Claude Code 和 Codex 作为两个候选实现同一份规格；同一个检查分别证明它们，保留成立者中最便宜的一个。[一次真实运行](../coding-agents.md#two-agents-on-the-same-spec)以及它发现的两个缺陷。 |
| [`examples/agent-review.toml`](../../examples/agent-review.toml) | 规格、实现和审阅三个智能体步骤；由项目自身的测试证明实现。 |
| [`examples/parallel-review.toml`](../../examples/parallel-review.toml) | 三个独立的智能体审阅者（安全、性能、约定）并发审阅当前 diff，然后经过测试把关。[一次真实运行](../coding-agents.md#three-reviewers-in-parallel)发现了一个未写入文档的默认值；隔离智能体步骤后，一次运行的花费从 $3.25 降到 $0.42。 |
| [`flot.toml`](../../flot.toml) | 本仓库自身的自检：先检查工具链，再是格式、构建、CLI 测试、lint、模块规则和单元测试，每一项都有证明，并用自 `main` 以来改动的每个 mutant 检验测试。 |

运行示例前请把它复制到项目根目录：路径和 `.flot` 存储都相对于流程文件。
[运行编码智能体](../coding-agents.md)介绍了智能体步骤和花费统计。

## 常见问题

<details>
<summary><strong>flot 是 Claude Code 或 Codex 的插件吗？</strong></summary>

不是。flot 是独立的二进制文件，可以从两个方向配合任何智能体：智能体通过 MCP 调用 flot
（`flot mcp`），或者 flot 把智能体作为一个步骤调用（`claude -p …`、`codex exec …`）。它从
智能体外部评判工作。Claude Code 另有一个可选插件，会加入上文介绍的技能和钩子；只安装 flot
不会改变任何智能体的设置。

</details>

<details>
<summary><strong>哪些智能体可以使用 flot？</strong></summary>

任何支持通过 stdio 连接本地 MCP 服务器的智能体，以及任何有命令行界面、可以在步骤中使用的
智能体。Claude Code 和 Codex 的注册方式见上文，Cursor 的见[门禁文档](../gate.md#for-agents)；
协议细节见 [MCP 服务器](../mcp.md)。

</details>

<details>
<summary><strong>门禁评判哪些语言？</strong></summary>

Rust、JavaScript 和 TypeScript、Python、Go，以及 Java。Rust 的 mutant 由 cargo-mutants 生成；JavaScript 和
TypeScript 的 mutant 由项目自己的 StrykerJS 在工作树之外检出的 HEAD 中、按门禁写出的配置生成
（[JavaScript 和 TypeScript](../gate.md#javascript-and-typescript)）；Python 的 mutant 由项目自己的
mutmut 在那里生成，只测试改动行的 mutant（[Python](../gate.md#python)）；Go 的 mutant 由
gremlins 在那里只对改动行生成（[Go](../gate.md#go)）；Java 的 mutant 由 PIT 在那里对改动文件的类生成，
只评判改动行的 mutant（[Java](../gate.md#java)）。门禁识别为
Kotlin、C#、Scala、PHP、Ruby、Swift、C、C++、Dart 或 Elixir 的改动文件，会被标明尚无
变异测试工具，因此该改动是 `UNPROVEN`，而不是只评判了其余部分的 `PASS`。文档和配置被列为
`other`。流程的 `mutants` 步骤可以运行任何按变异测试报告格式（mutation testing report schema）
输出结果的测试工具，StrykerJS 就是其中之一。

</details>

<details>
<summary><strong>flot 会对它运行的步骤做沙箱隔离吗？</strong></summary>

默认不会。步骤以你的用户权限和环境运行。设置了 `sandbox = { write = ["src"] }` 的步骤在
Linux 和 macOS 上由内核强制：没有网络，只能在 `src` 下写入（Linux 用网络命名空间和 Landlock，
macOS 用 Seatbelt 配置）；无法强制的地方，
该步骤不会运行。读取不受限制，所以它不是容器。只运行你读过的流程，并且只给智能体你本来就会
给它的权限。

</details>

<details>
<summary><strong>为什么我的运行是 <code>unverified</code>？</strong></summary>

至少有一项声明没有得到确定的证明：步骤没有 `verify` 命令，步骤失败或通过 `allow_failure`
被容忍，证明超时、被终止、运行期间其文件发生了变化，或者在 Linux 或 macOS 上，步骤或其证明启动的
进程（守护进程、`setsid`）比它活得更久而被停止。`flot show` 会列出每一项未验证的
声明，`flot plan` 在运行任何东西之前就会列出缺少证明的声明。

</details>

<details>
<summary><strong>flot 会把我的代码发送到别处吗？</strong></summary>

不会。flot 在本地运行，没有任何网络代码。`flot push` 和 `flot pull` 通过运行 `git`
与你指定的远程仓库共享运行，而且只在你运行它们时才连接。共享的运行带着步骤的完整输出，
因此 `flot bundle` 和 `flot push` 会拒绝其中有看起来像凭据的内容（GitHub、云或模型服务商
的令牌、私钥）的运行，并指出它在哪个步骤里。作为步骤运行的智能体会按照它们
自己的数据政策与各自的服务商通信。

</details>

<details>
<summary><strong>能在 Windows 上使用吗？</strong></summary>

可以，需要安装 [Git for Windows](https://gitforwindows.org)：流程在所有平台上都按 `sh`
编写，flot 用 Git for Windows 自带的 `sh` 运行步骤。步骤及其启动的所有进程都被放进一个
Windows 作业对象（job object），所以超时或 Ctrl-C 会把它们全部停止，flot 本身被强制终止时
也是如此（在 Linux 和 macOS 上，由一个 lifeline 进程做到这一点）。测试套件也在 Windows 上
运行。`flot gate` 也能在 Windows 上运行；把 mutant 一次性构建为 schemata（这样更快）只在
Unix 上可用。用 `cargo install flot-cli` 安装。Windows 没有信号，也没有可执行位：被强制终止的
证明按它得到的退出码判定；git 跟踪的输入文件按 git 记录的可执行位计算键，与 Linux 和 macOS
上一致；git 不跟踪的文件若在 Linux 或 macOS 上可执行，在 Windows 上的键就不同。

</details>

<details>
<summary><strong>遇到缺陷该怎么办？</strong></summary>

先用 `cargo install flot-cli` 更新后重试。如果问题仍然存在，请[提交 issue](https://github.com/tobilife/flot/issues)，
附上 `flot --version`、流程文件、你运行的命令及其输出。

</details>

## 文档

- [门禁](../gate.md)：`flot gate`、它的结论、策略和收据、给编排者提示词的说明，以及它的局限。
- [信任门禁](../trust.md)：版本之间固定不变的内容、无法判断时朝哪个方向失败、智能体能绕过和不能绕过的东西，以及不用 flot 检查收据的方法。
- [编写流程](../flows.md)：步骤、键、收据、声明、重试（attempts）、候选比较（candidates）、预算、并发、输出、受保护的证明、变更范围和沙箱。
- [在 CI 中](../ci.md)：GitHub Action、拉取请求报告，以及复用开发者签名的运行。
- [CLI 参考](../cli.md)：命令、选择运行和流程、`--json` 与退出码。
- [MCP 服务器](../mcp.md)：注册、工具、回复、错误和取消。
- [运行编码智能体](../coding-agents.md)：一次端到端的智能体运行、带反馈的重试、两个智能体的比较、花费与成本上限。
- [证据、打包与信任](../evidence.md)：打包、通过 git 远程仓库共享、签名、密钥更换、信任列表和 `.flot` 存储。
- [架构](../architecture.md)：分层、强制的依赖规则和当前范围。

请通过 [SECURITY.md](../../SECURITY.md) 报告安全漏洞。

## 参与贡献

[提交 issue](https://github.com/tobilife/flot/issues) 报告缺陷或建议功能，或者
[发送 pull request](https://github.com/tobilife/flot/pulls)。开发环境和检查见
[CONTRIBUTING.md](../../CONTRIBUTING.md)。

## 许可证

[MIT](../../LICENSE)
