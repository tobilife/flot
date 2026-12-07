<div align="center">

[English](../../README.md) · [한국어](README_ko.md) · **中文** · [日本語](README_ja.md)

# flot

### 测试能发现这次改动吗？

**智能体说它的改动已经测试过了。`flot gate` 来核实，并留下收据。**

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](../../LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](../../Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](#支持范围)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](../mcp.md)

<code>cargo install flot-cli</code>

最新版本 **0.7.5**：schemata 先运行 Rust 改动所在模块的测试，只对它们漏掉的变异体运行全部测试（有自身测试的文件的一行改动：33.6 秒 → 3.0 秒）；PIT 只在 `javap` 显示静态初始化时才运行第二次；[公开项目合并的 100 个改动](../case-studies.md#100-merged-changes-as-they-came)，不加挑选地判定，并用 0.7.4 再判定一次 · [更新日志](../../CHANGELOG.md)

</div>

---

## 它做什么

无论代码做什么，测试都可能通过。`flot gate` 对提交改动的代码做小的修改（变异体），
逐个运行测试，只有每个变异体都让某个测试失败时才通过。它运行你本来就会用的变异测试
工具（cargo-mutants、StrykerJS、mutmut、gremlins、PIT），并不取代它们：flot 是它们
之上的一层，把它们的发现变成一个可以作为合并依据的结论。

智能体提交了 `is_adult(age) -> bool`，附带的测试只检查 `is_adult(30)`：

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

退出码为 1。智能体测试了 17 和 18 并提交后，门禁通过：

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

## 安装与运行

```bash
cargo install flot-cli                  # 命令是 flot
cargo install --locked cargo-mutants    # Rust 的测试工具
flot gate                               # HEAD 离开 main 之后的改动
flot gate --base origin/develop         # 相对另一个分支或提交
```

先提交：工作树里有 HEAD 没有的改动时结论是 `ERROR`。预构建的二进制文件在
[发布页面](https://github.com/tobilife/flot/releases/latest)。各语言需要安装什么，见
[门禁](../gate.md#what-it-judges)文档。

在 pull request 上，action 运行门禁，按 base 分支上的版本读取策略，并在每一行没有测试
发现其变异体的代码上留下评论：

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # HEAD 离开 base 的位置
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml   # 可选
```

## 读懂结果

| 退出码 | 结论 | 含义 | 接下来 |
|---|---|---|---|
| `0` | `PASS` | 改动代码的每个构建成功的变异体都让某个测试失败了 | 合并 |
| `1` | `FAIL` | 有测试发现不了的变异体，每个都附 diff 打印出来 | 写一个在它上面失败的测试；如果没有测试能把它和原代码区分开，由人来允许它 |
| `2` | `UNPROVEN` | 没有证据表明测试能发现这次改动：没有变异体、只有删除、改了构建文件、语言没有变异测试工具，或预算用完 | 原因里写明是哪一种，由人手动审查 |
| `3` | `ERROR` | 无法判断：未变异的代码上测试就失败、有未提交的改动、没有安装测试工具 | 按消息说的做 |

结论下方，`left out` 列出它认定为测试、移动的代码、注释或排版的文件，`other` 列出不属于
它判断的语言的文件。两者都不计入结论，所以要像读 diff 一样读它们
（[它看不到的东西](../trust.md#what-it-does-not-see)）。

在 action 里，默认只有 `FAIL` 和 `ERROR` 会让 job 失败（`fail-on: fail,error`）：
`UNPROVEN` 带着警告通过，评论里写明原因。要连它也拦下，就在 `fail-on` 里加上 `unproven`。

## 为什么不直接运行 cargo-mutants？

`cargo mutants --in-diff`、`stryker run --incremental` 和 PIT 的 Arcmutate git 插件
已经只变异改动的部分。如果你的仓库只有一种语言、改动由人来写、并且你信任仓库的配置，
用其中一个加上它的退出码就够了。flot 用于改动的作者不是决定是否合并的人的场合：

- **五种工具，一个结论**，每种语言都是同样的退出码。
- **什么都没测到就不算通过。** 没有变异体的改动、只有删除、改了构建文件、
  `#[mutants::skip]`、没有测试工具的语言，都会附原因判为 `UNPROVEN`。
- **改动不能挑选自己的裁判。** action 按 base 分支上的版本读取策略，cargo-mutants 以
  `--no-config` 运行。没有测试能发现的变异体，只有人在策略里写明理由允许后才能放行。
- **收据**把结论绑定到提交、它的树、diff 和策略，`flot gate verify` 在合并前核对它。
  只有当门禁运行的地方不是决定合并的地方时，签名才有意义，比如运行多个智能体的编排者；
  把 action 设为必需检查时不需要密钥。
- **Rust 上更快。** 它把所有变异体作为 schemata 一次构建：一次有 199 个变异体的改动
  用了 197 秒，`cargo mutants --in-diff` 用了 1175 秒（[案例](../case-studies.md)）。

## 支持范围

| 语言 | 测试工具 | Linux | macOS | Windows |
|---|---|---|---|---|
| Rust | cargo-mutants | flot 自身的每个 pull request；测试夹具；3 个项目合并的 20 个改动 | 测试夹具 | 测试夹具，无 schemata，所以更慢 |
| JavaScript、TypeScript | StrykerJS | 测试夹具；unjs/ufo 合并的 20 个改动 | 未验证 | 未验证 |
| Python | mutmut 3.10+ | 测试夹具；2 个项目合并的 20 个改动 | 未验证 | 未验证 |
| Go，实验性 | gremlins，只变异运算符 | 测试夹具；2 个项目合并的 20 个改动 | 未验证 | 未验证 |
| Java，实验性 | PIT，只限 Maven 项目 | 测试夹具；apache/commons-cli 合并的 20 个改动 | 未验证 | 未验证 |

*测试夹具*：CI 在每个 pull request 上对一个带弱测试和强测试的小项目运行门禁。合并的改动：
每种语言取其项目最近合并的 20 个，不加挑选，用 0.7.2 各判定一次：`PASS` 22、`FAIL` 21、
`UNPROVEN` 46、`ERROR` 11，其中的 `ERROR` 之后已修复（[案例](../case-studies.md#100-merged-changes-as-they-came)）。

## 局限

- 它表明测试能发现代码的改动，而不是代码是对的：断言错误行为的测试也会发现该行为的
  每个变异体。
- 测试工具不为其生成变异体的改动行不计入任何东西，由该文件的其他变异体决定。
- 没有测试能和原代码区分开的变异体，在人允许之前会让门禁失败。
- flot 没有网络代码。它为项目运行的安装（`npm ci`、`uv sync`、Maven）会下载项目的依赖。

## 采用它

1. 以 `fail-on: none` 加入 action：它只评论，不让任何东西失败。
2. 观察几周：`FAIL` 出现得多频繁，需要人允许的变异体有多少，`UNPROVEN` 的原因是什么。
3. 去掉 `fail-on`，把这个 job 设为必需检查，并用 `CODEOWNERS` 保护 `.github/` 和策略
   文件。

在 GitHub 的运行器上，只改文档或测试的改动约 1 秒，flot 的一行 Rust 改动在有自身测试的文件中用了
15 秒，在没有的文件中用了 32 秒
（[成本](../ci.md#what-the-gate-costs)）。版本之间固定的内容、门禁朝哪个方向失败、智能体
绕不过的东西，见[信任门禁](../trust.md)。

## 给智能体用

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

`flot_gate` 工具回复收据和下一步要做的事。在 Claude Code 中，插件
（`/plugin install flot --marketplace tobilife/flot`）加入一个技能，让 Claude 在说改动
已测试之前调用它，以及一个钩子，拒绝对策略、`.cargo/mutants.toml` 和
`#[mutants::skip]` 的编辑。flot 无法运行时钩子会放行调用，所以真正把关的是 CI 里的检查。
[门禁](../gate.md#for-agents)文档里有可以粘贴到编排者提示词中的段落。

## 流程

flot 还能运行流程：把智能体的工作分成步骤，每个声明由命令证明，并记录、签名。它与门禁
相互独立，门禁不需要流程：[流程](../flows-overview.md)。

## 文档

- [门禁](../gate.md)：结论、策略、收据、各语言说明及局限。
- [信任门禁](../trust.md)：固定不变的内容、失败的方向、智能体能绕过和不能绕过的东西，以及不用 flot 检查收据。
- [在 CI 中](../ci.md)：action、分步采用以及成本。
- [案例](../case-studies.md)：flot 自身的改动，以及五种语言的公开项目。
- [MCP 服务器](../mcp.md)：工具、回复和错误。
- [流程](../flows-overview.md)、[编写流程](../flows.md)、[运行编码智能体](../coding-agents.md)、[证据、包与信任](../evidence.md)。
- [CLI 参考](../cli.md)：所有命令、`--json` 和退出码。
- [架构](../architecture.md)：分层和依赖规则。

漏洞请按 [SECURITY.md](../../SECURITY.md) 报告。

## 参与贡献

[提交 issue](https://github.com/tobilife/flot/issues) 或
[发送 pull request](https://github.com/tobilife/flot/pulls)。
开发环境和检查见 [CONTRIBUTING.md](../../CONTRIBUTING.md)。

## 许可证

[MIT](../../LICENSE)
