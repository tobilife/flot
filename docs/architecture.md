# Architecture

Five layers, each depending only on those below it: `core` (the pure model,
no IO, so identity derivation cannot depend on the machine), `store`,
`engine`, `service` (the `Workspace` contract both adapters call) and
`adapters` (`cli`, `mcp`: parse and render only). `src/main.rs` is the
composition root. `tests/architecture.rs` enforces the layering and the
module rules on every test run, and literal goldens pin the bytes of step
keys, receipts, run manifests, bundles and cache entries.

Inside the engine, policy and mechanism are split: `keying` decides a step's
identity, `claims` decides what a proof established (pure: the only path to
`verified` is readable in one function), `scheduler` decides when a step may
start and knows nothing of steps, and `runner` only sequences them around
process execution. One rule, `service::audit::Outcome`, decides what a run
comes to; the CLI's exit codes and the MCP server's `result` both read it.

Not there yet: confining steps on Windows, and confining reads (a step with
a [sandbox](flows.md#sandbox) still reads what you can).
