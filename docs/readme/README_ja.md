<div align="center">

[English](../../README.md) · [한국어](README_ko.md) · [中文](README_zh.md) · **日本語**

# flot

### テストはその変更を捉えるか？

**エージェントは変更をテストしたと言います。`flot gate` がそれを確かめ、レシートを残します。**

[![CI](https://img.shields.io/github/actions/workflow/status/tobilife/flot/ci.yml?branch=main&style=flat-square&logo=github&label=ci)](https://github.com/tobilife/flot/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-f4c430?style=flat-square)](../../LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-dea584?style=flat-square&logo=rust)](../../Cargo.toml)
[![Linux | macOS | Windows](https://img.shields.io/badge/Linux%20%7C%20macOS%20%7C%20Windows-4493F8?style=flat-square)](#対応範囲)
[![MCP](https://img.shields.io/badge/MCP-stdio-8A2BE2?style=flat-square)](../mcp.md)

<code>cargo install flot-cli</code>

最新リリース **0.7.5**：スキーマタは Rust の変更があるモジュールのテストを先に走らせ、それが見逃したミュータントにだけテスト全体を走らせます（自分のテストを持つファイルの一行の変更：33.6 秒 → 3.0 秒）。PIT の二度目の実行は `javap` が静的初期化を示す場合に限ります。[公開プロジェクトのマージ済み変更 100 件](../case-studies.md#100-merged-changes-as-they-came)を選ばずに判定し、0.7.4 でもう一度判定しました · [変更履歴](../../CHANGELOG.md)

</div>

---

## 何をするか

テストはコードが何をしても通ることがあります。`flot gate` はコミットが変えたコードに
小さな変更（ミュータント）を加え、それぞれでテストを実行し、すべてのミュータントで
いずれかのテストが失敗したときだけ通します。普段使うミューテーションテストのツール
（cargo-mutants、StrykerJS、mutmut、gremlins、PIT）を実行するだけで、置き換えは
しません。flot はその上の層で、ツールが見つけたことをマージの根拠にできる一つの判定に
まとめます。

エージェントが `is_adult(age) -> bool` を、`is_adult(30)` だけを確かめるテストと一緒に
コミットしました：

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

終了コードは 1 です。エージェントが 17 と 18 をテストしてコミットすると、ゲートは通ります：

```text
$ flot gate 2>/dev/null
PASS  3 mutants, 3 caught  (HEAD b545277a8683 since it left main at 230a34d0e893)

output  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716
receipt  /home/tobilife/.local/state/flot/gate/19230cfeabd7/b545277a8683-1796369066716/receipt.json  (unsigned)
```

## インストールと実行

```bash
cargo install flot-cli                  # コマンドは flot
cargo install --locked cargo-mutants    # Rust のテストツール
flot gate                               # HEAD が main から分かれて以降
flot gate --base origin/develop         # 別のブランチやコミット以降
```

先にコミットしてください。HEAD にない変更が作業ツリーにあると `ERROR` です。ビルド済みの
バイナリは[リリースページ](https://github.com/tobilife/flot/releases/latest)にあります。
言語ごとに必要なものは[ゲート](../gate.md#what-it-judges)のドキュメントにあります。

pull request では、action がゲートを実行し、ポリシーを base ブランチのものとして読み、
どのテストもミュータントを捉えなかった行ごとにコメントします：

```yaml
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # HEAD が base から分かれた地点
      - uses: tobilife/flot/gate@v0.7.5
        with:
          policy: .github/flot-gate.toml   # 省略可
```

## 結果の読み方

| 終了コード | 判定 | 意味 | 次にすること |
|---|---|---|---|
| `0` | `PASS` | 変更されたコードのビルドできたすべてのミュータントで、いずれかのテストが失敗した | マージする |
| `1` | `FAIL` | どのテストも捉えなかったミュータントがある。それぞれ diff 付きで表示される | そのミュータントで失敗するテストを書く。どんなテストでも元のコードと区別できないなら、人が許可する |
| `2` | `UNPROVEN` | テストが変更を捉える根拠がない：ミュータントがない、削除だけ、ビルドファイルの変更、テストツールのない言語、予算切れ | 理由に書かれたものを人が確認する |
| `3` | `ERROR` | 判定できなかった：変異前のコードでテストが失敗する、コミットしていない変更がある、テストツールが入っていない | メッセージのとおりにする |

判定の下の `left out` は、テスト、移動しただけのコード、コメント、レイアウトと判断した
ファイルを、`other` は判定対象の言語でないファイルを並べます。どちらも判定には入らないので、
diff を読むように読んでください（[見えないもの](../trust.md#what-it-does-not-see)）。

action が既定で job を失敗させるのは `FAIL` と `ERROR` だけです（`fail-on: fail,error`）。
`UNPROVEN` は警告を出して通り、コメントに理由が書かれます。これも止めるには
`fail-on` に `unproven` を加えます。

## なぜ cargo-mutants を直接実行しないのか？

`cargo mutants --in-diff`、`stryker run --incremental`、PIT 用の Arcmutate の git
プラグインも、すでに変更された部分だけをミューテーションします。リポジトリが一つの言語で、
変更を人が書き、リポジトリの設定を信頼できるなら、そのどれかと終了コードで十分です。
flot は、変更を書く側とマージを決める側が別のときのためのものです：

- **五つのツールに一つの判定**。どの言語でも同じ終了コードです。
- **何もテストできなければ合格ではありません。** ミュータントのない変更、削除だけの変更、
  ビルドファイルの変更、`#[mutants::skip]`、テストツールのない言語は、理由付きで
  `UNPROVEN` です。
- **変更は自分の審判を選べません。** action はポリシーを base ブランチのものとして読み、
  cargo-mutants は `--no-config` で動きます。どのテストでも捉えられないミュータントは、
  人が理由を書いてポリシーで許可したときだけ通ります。
- **レシート**は判定をコミット、そのツリー、diff、ポリシーに結びつけ、
  `flot gate verify` がマージ前に確かめます。署名に意味があるのは、ゲートがマージを
  決める場所とは別の場所で動くとき、たとえば多数のエージェントを動かすオーケストレーター
  の場合だけです。action を必須チェックにするなら鍵はいりません。
- **Rust ではより速く動きます。** すべてのミュータントを schemata として一度にビルドします。
  ミュータント 199 個の変更で 197 秒、`cargo mutants --in-diff` では 1175 秒でした
  （[事例](../case-studies.md)）。

## 対応範囲

| 言語 | テストツール | Linux | macOS | Windows |
|---|---|---|---|---|
| Rust | cargo-mutants | flot 自身のすべての pull request、フィクスチャ、3 プロジェクトのマージ済み変更 20 件 | フィクスチャ | フィクスチャ、schemata なしのため遅い |
| JavaScript、TypeScript | StrykerJS | フィクスチャ、unjs/ufo のマージ済み変更 20 件 | 未検証 | 未検証 |
| Python | mutmut 3.10+ | フィクスチャ、2 プロジェクトのマージ済み変更 20 件 | 未検証 | 未検証 |
| Go、実験的 | gremlins、演算子だけをミューテーション | フィクスチャ、2 プロジェクトのマージ済み変更 20 件 | 未検証 | 未検証 |
| Java、実験的 | PIT、Maven プロジェクトのみ | フィクスチャ、apache/commons-cli のマージ済み変更 20 件 | 未検証 | 未検証 |

*フィクスチャ*：CI が、弱いテストと強いテストを持つ小さなプロジェクトに、すべての pull
request でゲートを実行します。マージ済み変更：言語ごとにそのプロジェクトが
最後にマージした 20 件を選ばずに取り、0.7.2 で一度ずつ判定しました。`PASS` 22、`FAIL` 21、
`UNPROVEN` 46、`ERROR` 11 で、`ERROR` はその後直しました
（[事例](../case-studies.md#100-merged-changes-as-they-came)）。

## 限界

- テストがコードの変更を捉えることを示すだけで、コードが正しいことは示しません。誤った
  振る舞いを確かめるテストも、その振る舞いのすべてのミュータントを捉えます。
- テストツールがミュータントを作らない変更行は何にも数えられません。そのファイルの
  ほかのミュータントが判定します。
- どのテストでも元のコードと区別できないミュータントは、人が許可するまでゲートを失敗
  させます。
- flot にはネットワークのコードがありません。プロジェクトのために実行するインストール
  （`npm ci`、`uv sync`、Maven）は、プロジェクトの依存を取得します。

## 導入のしかた

1. action を `fail-on: none` で追加します。コメントするだけで、何も失敗させません。
2. 数週間、`FAIL` がどれくらい出るか、人が許可すべきミュータントがいくつあるか、
   `UNPROVEN` の理由が何かを見ます。
3. `fail-on` を外し、job を必須チェックにし、`.github/` とポリシーファイルを
   `CODEOWNERS` で守ります。

GitHub のランナーでは、ドキュメントやテストだけの変更は約 1 秒、flot の Rust 一行の変更は
自分のテストがあるファイルで 20 秒、ないファイルで 94 秒でした
（[コスト](../ci.md#what-the-gate-costs)）。リリース間で固定されるもの、
ゲートがどちらに倒れて失敗するか、エージェントが越えられないものは
[ゲートを信頼できるか](../trust.md)にあります。

## エージェントから使う

```bash
claude mcp add flot -- flot mcp     # Claude Code
codex mcp add flot -- flot mcp      # Codex CLI
```

`flot_gate` ツールはレシートと次にすることを返します。Claude Code では、プラグイン
（`/plugin install flot --marketplace tobilife/flot`）が、変更をテストしたと言う前に
それを呼ぶスキルと、ポリシー、`.cargo/mutants.toml`、`#[mutants::skip]` の編集を拒む
フックを加えます。flot を実行できないときフックは呼び出しを通すので、実際に守るのは CI の
チェックです。[ゲート](../gate.md#for-agents)のドキュメントに、オーケストレーターの
プロンプトに貼る段落があります。

## フロー

flot はフローも実行します。エージェントの作業をステップに分け、それぞれの主張をコマンドで
証明し、記録して署名します。ゲートとは別のもので、ゲートにフローは要りません：
[フロー](../flows-overview.md)。

## ドキュメント

- [ゲート](../gate.md)：判定、ポリシー、レシート、言語ごとの説明、限界。
- [ゲートを信頼できるか](../trust.md)：固定されるもの、失敗の方向、エージェントが越えられるものと越えられないもの、flot なしでのレシートの確認。
- [CI で](../ci.md)：action、段階的な導入、コスト。
- [事例](../case-studies.md)：flot 自身の変更と、五つの言語の公開プロジェクト。
- [MCP サーバー](../mcp.md)：ツール、応答、エラー。
- [フロー](../flows-overview.md)、[フローの書き方](../flows.md)、[コーディングエージェントの実行](../coding-agents.md)、[証拠、バンドル、信頼](../evidence.md)。
- [CLI リファレンス](../cli.md)：すべてのコマンド、`--json`、終了コード。
- [アーキテクチャ](../architecture.md)：レイヤーと依存のルール。

脆弱性は [SECURITY.md](../../SECURITY.md) に従って報告してください。

## コントリビュート

[issue を開く](https://github.com/tobilife/flot/issues)か、
[pull request を送ってください](https://github.com/tobilife/flot/pulls)。
環境構築とチェックは [CONTRIBUTING.md](../../CONTRIBUTING.md) にあります。

## ライセンス

[MIT](../../LICENSE)
