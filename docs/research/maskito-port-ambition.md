# Ambition log: how rust-anything could make the maskito port 10x–1000x better

An independent observer reads the transcript of the porting session ("Maskito port to Rust") and
asks, for every step, including the ones that went smoothly, what would make it one call instead
of many, automatic instead of manual, more trustworthy, or faster at run time. The struggle log is
kept separately (`docs/research/maskito-port-observer.md` on `claude/maskito-observer-log`); its
entries are cited as F1, F2, ... and not repeated here.

Target: maskito (`taiga-family/maskito`, commit `5bb93e4`, v5.6.1): `@maskito/core`,
`@maskito/kit`, `@maskito/phone`. Task given to the porting agent: port with rust-anything, make
performance significantly better, keep behaviour 100% identical.

Times are UTC on 2026-12-06. Event ids are the first 8 characters of the transcript event uuid.
**Observed** = what the transcript shows. **Proposal**/**Expected** = this observer's speculation.

Coverage so far: from the first event (22:48:27, `d6ab6945`) to `2f0873c3` (22:58:43). The agent
has run `analyze` but not yet `bridge`, `record`, `diff`, `bench` or `gate`.

## 1. Step ledger

| Time | Event(s) | Step | Calls | Wall time | Smooth? |
|---|---|---|---:|---:|---|
| 22:48:27 | `d6ab6945` | Task given | – | – | – |
| 22:48:31–22:49:16 | `723c4293`…`1d564f58` | Orientation: README, `docs/STATUS.md` (46.1 KB, only a 2 KB preview reached the agent), repo listing, `SKILL.md`, `languages/typescript.md` | 7 | 0:45 | yes, but STATUS was never read past its preview |
| 22:49:21–22:50:22 | `b6d47df6`…`1e1e7985` | Clone maskito, size it (≈7.5k lines, 66 spec files), read core entry and `mask.ts` | 5 | 1:00 | yes |
| 22:50:08–22:53:30 | `db65f0bb`, `3d247a91`, `f1d9a92f`, `830c39bd` | `cargo build --release` of rust-anything itself, in background, polled 3 times | 4 | 3:22 | yes, but pure overhead (F2) |
| 22:50:45–22:52:04 | `8a64db56`…`c84dd531` | `npm ci` refused Node 22, redone with `/opt/node24` | 6 | 1:19 | no (F1) |
| 22:50:48–22:50:55 | `2876c8f4`…`04a16de8` | Plan: 6 tasks (observer, analyze, adapter+bridge+record, port, gate+bench, docs) | 6 | 0:07 | yes |
| 22:51:07–22:51:47 | `e779132b`, `16c2c625` | Start the struggle observer session | 3 | 0:40 | yes |
| 22:51:50–22:52:02 | `14192948`, `d0f68ea0` | Read core `MaskModel` utils and kit number mask by hand | 2 | 0:12 | manual |
| 22:52:06–22:52:28 | `90e9ad71`, `be7c218d` | Run maskito's Jest: core 60, kit 1,275, phone 36 tests green | 2 | 0:22 | yes |
| 22:53:33 | `ed188657` | `rust-anything analyze .` | 1 | **0.093 s** | yes (fast) |
| 22:53:35–22:53:40 | `0dfe2e1a`, `1a68a98e` | Read the 286-line plan in two pieces | 2 | 0:05 | partly: see I1–I3 |
| 22:54:16–22:54:18 | `1afd7796`, `0421c893` | Find TS tooling (esbuild, ts-node, jsdom), tsconfig path aliases | 2 | 0:02 | manual |
| 22:54:28–22:55:18 | `735fc8be` | Hand-written baseline: esbuild bundle of core+kit + a JS micro-bench | 1 (large) | 0:50 | manual (I5) |
| 22:52:37–22:58:43 | `748d970c`, `b6e0aa35`, `77a22abe`, `94243bec`, `bb47f42c`, `61029d1d`, `62e0bf0d`, `c276f977`, `09086f4f`, `2d010a2b`, `5049a6f7`, `1ba938ac`, `f778f1e5` | Read kit number/date/time/date-time/date-range processors, plugins, phone, core spec by hand (one output 34.7 KB, persisted) | 13 | ≈5:30 (with gaps) | manual (I6) |
| 22:58:12–22:58:21 | `b3dbc66e`, `0d72c3a2`, `81821894`, `1f26686b` | Read rust-anything's own source: Fuse adapter layout, `src/ts/shape.rs`, `src/fuzz.rs` 700–1000 (how held-out inputs are made from TS types) | 4 | 0:09 | discoverability gap (I7) |

Ten minutes in: 0 of the 10 minutes went to porting, ≈1 s to rust-anything commands, ≈3.5 min to
building rust-anything, ≈7 min to reading maskito and rust-anything source by hand.

## 2. Ideas

### I1. `analyze` should plan the published library, not the whole workspace
- **Observed** (22:53:35, `0dfe2e1a`): "10 packages, 298 source files (9476 lines), 198 test files,
  4 UI files, grouped into 106 units." The "Start here" top 10 includes
  `projects/demo/src/app/` (#5), `projects/demo/src/app/utils/add-default-tabs-processor/` (#7),
  `projects/demo-integrations/src/support/assertions/` (#8, Cypress support code) and
  `projects/demo/src/app/modules/example-primary-tabs-icons/` (#9); the package table starts with
  `jest.preset.js` as a "ready" unit. The demo packages are `"private": true` (the agent found that
  itself at 22:54:16, `1afd7796`: `projects/demo-integrations/package.json:3: "private": true`).
- **Cost**: 4 of the 10 recommendations are noise; the agent read the full plan (2 calls) and then
  ignored its ranking, choosing scope by reading source.
- **Proposal**: in a monorepo, default the plan to published packages (`private` false, listed in
  tsconfig `paths` / an `exports` map), drop config files (`jest.preset.js`, `*.config.ts`) from
  units, and show private ones in one folded line. Add `analyze --package @maskito/kit` (and
  `--include/--exclude` globs; `src/main.rs` `Analyze` has only `--json`, `--out`, `--lang`,
  `--whole-app` today).
- **Where**: `src/analyze.rs`, `src/ts/discover.rs` (already reads `package.json`), `src/main.rs`.
- **Effort**: S. **Expected**: plan from 286 lines to ≈80 for this repo; top 10 all relevant.
  Multiplier ≈3x on the planning step, and it applies to every monorepo (most JS libraries).

### I2. `analyze` should find the seam (public API), not rank folders
- **Observed**: units are folders (106 of them). The top unit `masks/time/utils/` comes with
  "Import cycle with ... 11 folders ...: port them together" (`34fc2763`), i.e. the real unit is
  the whole kit. Meanwhile the functions users call, `maskitoTransform(value, options)` and the
  option factories `maskitoNumber(params)` / `maskitoDateOptionsGenerator(params)`, appear
  nowhere in "Start here". The agent's own plan (`0fcb5549`) already says "TS adapter exposing
  serializable maskito operations (transform/insert/delete per mask kind ...)".
- **Cost**: the agent has to discover the seam by reading ≈30 files (I6) and hand-write the
  adapter, as for Fuse.js (54-line `adapter/relevance.ts`, `docs/real-world.md:87`) and json-server
  ("two small adapters", `docs/real-world.md:143`). Every real-world TS library port so far has
  needed one.
- **Proposal**: (a) merge each import cycle (SCC) into one unit instead of reporting the cycle on
  every member; (b) a "Seams" section: exported functions reachable from the package entry
  (`index.ts`), with their parameter types judged by `bridge::ts_functions`, and for each refused
  one (`RegExp`, closures: `docs/types.md:39`, `:391`) the nearest *composition* that is
  serialisable: here `factory(params: plain data) -> options` followed by
  `consumer(value: string, options)` gives `transform(value: string, params: MaskitoNumberParams)`.
- **Where**: `src/analyze.rs`, `src/bridge.rs` (`ts_functions`, `class_reason`), `src/ts/exports.rs`.
- **Effort**: M. **Expected**: removes the "read source to find the seam" step (≈10–15 calls,
  ≈5 min, ≈100 KB of context here). Multiplier ≈5–10x on planning for options-object libraries.

### I3. Generate the adapter (`bridge --compose factory,consumer`)
- **Observed**: the plan line `0fcb5549` (adapter for transform per mask kind), and the agent
  reading `demo/real-world/fuse-rs/adapter` (`b3dbc66e`) to copy its layout.
- **Proposal**: `rust-anything bridge <repo> --compose maskitoNumber+maskitoTransform` writes
  `adapter/<name>.ts` exporting `fn(value, params)`, with the parameter types copied from the
  factory's declared type (`MaskitoNumberParams`), so `record`, held-out generation (`conforms`)
  and `diff` work on it unchanged. A check like Fuse's ("the adapter's ranking equals
  `new Fuse(list).search(q)` on 81 queries", `docs/real-world.md:95`) is generated too: the adapter
  must equal the composition on the recorded inputs.
- **Where**: new `src/adapter.rs`, called from `src/bridge.rs`; doc in
  `skills/rust-anything/languages/typescript.md` (which does not mention adapters at all today:
  `grep -n adapter` finds nothing in SKILL.md or typescript.md).
- **Effort**: M. **Expected**: adapter writing from tens of minutes and several calls to 1 call;
  frequency high (Fuse, json-server, maskito: 3 of the TS libraries ported so far).

### I4. `record --from-tests` through the seam (capture calls to what the tests call)
- **Observed**: maskito has 1,371 Jest tests (`a39cdc56`). `record --from-tests` wraps "each
  exported function declaration" of the unit's files (`src/from_tests.rs` header). Through an
  adapter (I3), Jest never calls the adapter, so *(prediction, to verify when the agent records)*
  `--from-tests` would capture nothing from those 1,371 tests unless the agent also instruments
  `maskitoTransform`.
- **Proposal**: `record --from-tests --through maskitoTransform` wraps the seam function in the
  library and maps each call (value + options object) back to adapter inputs, when the options were
  built by a known factory (tag the factory's return value with its params via a WeakMap during
  the run). Calls whose options cannot be traced back are counted and printed, not dropped
  silently.
- **Where**: `src/from_tests.rs`, `src/codegen_tswire.rs`.
- **Effort**: M–L. **Expected**: cases from the project's own tests for every seam, the strongest
  "100% identical" evidence available; turns 1,371 hand-written expectations into recorded cases
  without the agent writing an input list. Multiplier on correctness evidence: large (from ≈0
  test-derived cases to hundreds).

### I5. A baseline bench of the original before any port
- **Observed** (22:54:28, `735fc8be`): the agent bundled core+kit with esbuild and wrote a JS
  micro-bench by hand. Result: "number transform 107763 ns/call, date transform 9593, time transform
  7388, datetime transform 18681, parseNumber 4658, stringifyNumber 75769".
- **Cost**: 1 large call, ≈50 s, a 30-line script; it is not reusable by `bench` later.
- **Proposal**: `rust-anything bench --original-only <repo> --call 'maskitoTransform(...)'`, or have
  `analyze` emit a bench skeleton for each seam (I2) that `bench` reuses after the port so the
  before/after numbers come from the same harness. `profile` exists but needs a workload; the
  Jest suite *is* a workload (`profile -- npx jest`) — the skill could say so.
- **Where**: `src/main.rs` (`Bench`), bench code, `skills/rust-anything/SKILL.md` §0.
- **Effort**: S–M. **Expected**: 1 call instead of a hand script; same harness before and after
  removes a class of unfair comparisons.
- **Performance note (observed numbers)**: 107 µs per keystroke for the number mask is far above
  what the string work needs; a Rust port could plausibly run it in ≈1–3 µs, but only if the
  options are not re-serialised on each call (I8).

### I6. A compact unit brief instead of `cat`-ing the source
- **Observed**: 13+ calls between 22:52:37 and 22:58:43 cat whole folders, filtering imports with
  ad-hoc `grep -v "^import\|^export \* from\|^} from\|^    [A-Za-z_]*,$"` (`94243bec`,
  `bb47f42c`) to save context; one output was still 34.7 KB and persisted (`286e162a`).
- **Proposal**: `rust-anything brief <repo> <unit|seam>`: the call graph from the seam, each
  function's signature and body with imports stripped, type definitions inlined once, constants
  resolved, risk lines (from `risks.rs`) next to the code they flag, in reading order (leaves
  first). oxc already parses all of it (`src/ts/`).
- **Effort**: M. **Expected**: same understanding in 1–3 calls and roughly half the bytes.
  Multiplier ≈5x on the reading phase, which is the longest phase so far.

### I7. Document how inputs are generated from types (held-out, fuzz)
- **Observed** (22:58:16–22:58:21): the agent grepped `fn conforms`, then read
  `src/ts/shape.rs` and 300 lines of `src/fuzz.rs` to learn how held-out inputs follow TS types —
  needed to design the adapter's parameter types.
- **Proposal**: a section in `languages/typescript.md`: which TS types become which generators
  (`Shape`), how string-literal unions, optional fields and `readonly` arrays are drawn, and how to
  narrow a generator (e.g. use a literal union for `mode: 'dd/mm/yyyy' | ...`). Then, as a feature,
  JSDoc hints (`@pattern`, `@example`) that steer generation.
- **Where**: `skills/rust-anything/languages/typescript.md`, `src/fuzz.rs`, `src/ts/shape.rs`.
- **Effort**: S (doc), M (hints). **Expected**: 4 calls of source reading to 0; better held-out
  inputs (fewer "nothing new to try").

### I8. Compile-once handles for options-heavy APIs (performance)
- **Observed**: every maskito seam takes a large options object (mask, processors, params). The
  bench above calls `maskitoTransform(value, options)` with the same options 200,000 times.
- **Speculation**: a napi function taking `params` as `serde_json::Value` pays JSON conversion of
  the params on every keystroke, which can cost more than the transform itself. The port wants
  `compile(params) -> Handle` once and `transform(handle, value)` per call.
- **Proposal**: `bridge --compile-once <param>`: the generated JS wrapper caches the converted
  parameter per object identity (WeakMap) and passes a handle to Rust; the port gets
  `&Compiled` built by a `fn compile(params) -> Result<Compiled, String>` it writes. `diff` stays
  unchanged (cases still carry params).
- **Where**: `src/codegen.rs`, `src/codegen_tswire.rs`, `src/js.rs` helpers.
- **Effort**: M. **Expected**: per-call overhead from "parse params every call" to one map lookup;
  likely the difference between "slower than JS" and "10x faster" for maskito-like libraries.
  To confirm with `bench` once the port exists.

### I9. Make the rust-anything binary instant (no 3.4-minute self-build)
- **Observed**: build 22:50:08 → 22:53:30 (3:22), polled 3 times (`3d247a91`, `f1d9a92f`,
  `830c39bd` with `sleep 5`). See F2 for the MCP side.
- **Proposal**: a prebuilt binary in the environment setup script or `npm i -g` of the published
  package; `doctor` says which binary/MCP is in use. Already in F2; listed here for ranking only.
- **Expected**: 3.4 min → 0 per fresh session; compared to `analyze` at 0.093 s, the build is
  2,000x the cost of the first command it enables.

### I10. Agent-sized status: `STATUS.md` by language
- **Observed** (22:48:32, `75037016`): "Output too large (46.1KB) ... Preview (first 2KB)"; the
  agent never opened the persisted file, so it planned without the TS rows (e.g. that `enable` is
  untested on wasm units, `docs/STATUS.md:65`, while `analyze` recommends wasm-bindgen for every
  maskito unit).
- **Proposal**: `rust-anything status --lang ts` (or `doctor --status`) printing the rows for one
  language/kind in ≤3 KB, or split STATUS by language with an index.
- **Effort**: S. **Expected**: the facts that change a plan reach the agent at 1/15 of the bytes.

### I11. Bridge kind advice should follow the goal
- **Observed**: `analyze` recommends **wasm-bindgen** for every core/kit unit ("Portable code:
  wasm-bindgen keeps it running in browsers and Node"), while the agent's plan says
  "batch/native" for speed (`5bc3d922`). maskito runs in browsers, so wasm is the shipping target,
  but napi is what can be benchmarked in Node quickly.
- **Proposal**: say both in one line: "ship: wasm (browser package); measure: napi; the same
  `port.rs` serves both" and make `bridge --kind napi,wasm` scaffold both bindings from one crate.
- **Where**: `src/analyze.rs`, `src/bridge.rs`. **Effort**: M. **Expected**: avoids a second
  bridge/record cycle later; matters for every browser library.

## 3. Moonshots

1. **Processor-level differential porting.** maskito is a pipeline of small pure processors
   (`({elementState, data}) => {elementState, data}`), ≈50 of them across kit. If rust-anything
   recorded *each processor's* inputs and outputs while the project's Jest suite runs (instrumenting
   the pipeline, not just the public seam), every processor would become a separately diffable unit
   with hundreds of real cases. Then N agents could port N processors in parallel, each with its own
   `diff`, and the composition is checked by the seam recording. What must be true: a way to wrap
   functions returned by factories (closures) during `--from-tests`; a serialisable `elementState`
   (it is: `{value, selection}`). First step: `record --from-tests --wrap-returned createXPreprocessor`
   on one kit processor.
2. **Library port from its test suite, end to end.** `rust-anything port-library <repo> --package
   @maskito/kit`: published-package scoping (I1) → seam discovery (I2) → generated adapters (I3) →
   recording through the seam from Jest (I4) → briefs per SCC (I6) → agents per unit in parallel →
   compile-once bindings (I8) → one gate. What must be true: I1–I4 exist. First step: I1 + I2 as an
   `analyze --seams` section, checked on maskito, Fuse.js and json-server, whose adapters are known.
3. **Rust core, JS shell for DOM libraries.** Many UI libraries are a DOM event shell around a pure
   state machine. A mode that keeps the event wiring in JS and ports the state machine with a
   compile-once handle, built to wasm for browsers and napi for benchmarking, would make the whole
   category portable. First step: classify exports that touch `HTMLElement`/`document` as "shell"
   in `analyze` and draw the line between shell and core.

## 4. Top ranked (refreshed each turn)

Score ≈ (multiplier × how often real ports hit it) / effort.

| Rank | Idea | Why |
|---:|---|---|
| 1 | I1 plan only published packages | S effort, every monorepo, 4 of 10 recommendations were noise here |
| 2 | I2 seam discovery + SCC units | removes the longest phase (manual reading) for options-object libraries |
| 3 | I3 generated adapter | 3 of 3 TS libraries ported so far needed a hand-written one |
| 4 | I9 prebuilt binary / MCP | 3.4 min per fresh session, every session |
| 5 | I4 `--from-tests --through` | test-derived cases are the best evidence for "100% identical" |
| 6 | I8 compile-once handles | likely decides whether the port is faster at all for maskito |
| 7 | I10 status by language | S effort, every session reads it |
| 8 | I6 unit brief | big context saving, M effort |
| 9 | I7 document input generation | S doc, removes rust-anything source reading |
| 10 | I5 baseline bench | S–M, fair before/after |
