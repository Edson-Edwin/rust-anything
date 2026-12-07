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

Coverage so far: from the first event (22:48:27, `d6ab6945`) to `990c46db` (00:10:27 on 2026-12-07).
The agent has run `analyze`, `bridge`, `record` and `refresh`, fixed a recorder bug in
rust-anything, written the port (≈13 Rust modules) and, through a subagent, a V8-exact regex crate
(`jsre`). The first `build` + `diff` started at 00:03:18, 75 minutes after the task began; its
result had not arrived by the last event read. `bench` and `gate` have not run. Note: from 23:15:43
the transcript also carries events of a background subagent the porting agent started (building a
V8-exact regex engine); rows below say "session" where the two cannot be told apart.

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

| 22:59:18–23:01:11 | `0370fd09`…`3206f581` | Read rust-anything internals: `$date`/`$bigint` markers, `harness.rs` string pool and value generator, Fuse's `js.rs`, `js::sort` | 7 | 1:53 | discoverability (I7) |
| 23:02:27–23:02:46 | `99ca1bad`, `0df76c8b` | Probe V8 by hand: `Intl.DateTimeFormat.formatToParts` for years 0–275760, number printing, regex Annex B edge cases | 2 | 0:19 | manual (I12) |
| 23:02:49–23:04:20 | `36999016`, `02f5754a` | Write the adapter `projects/rust-adapter/src/maskito.ts` by hand: `MaskSpec` union over 6 mask kinds, 12 exports, validation of the domain | 2 | 1:31 | manual, but well done (I3) |
| 23:04:29–23:04:32 | `1ed226a6`, `74e62de3` | `bridge --help`, then `bridge . projects/rust-adapter/src/maskito.ts --kind napi --name maskito-rs --end-state bindings --batch transform:value`: "12 exports, all bridged, none kept in TS" | 2 | 0:03 | **yes** |
| 23:04:37–23:04:49 | `3b1ada10`, `a24111a2` | `record --help`; esbuild-bundle the adapter because Node cannot resolve the tsconfig path aliases | 2 | 0:12 | workaround (I20) |
| 23:04:52 | `fec208fe` | `record --module ...maskito.mjs --messages` → `error: unexpected end of hex escape at line 1 column 482` (0.72 s) | 1 | 0:01 | no |
| 23:04:56–23:12:14 | `545f81e9`…`235b6210` | Locate the cause (lone surrogate in a V8 error message quoting a regex built from split emoji), fix `src/harness.rs` and `src/shadow.rs`, write a regression test in `tests/loop.rs`, check it fails without the fix | ≈30 | 7:18 | recovered well; cost in I17 |
| 23:07:14 | `6f7e951d` | **Context compaction**: "This session is being continued from a previous conversation that ran out of context" — 19 minutes after the task started | – | – | no (I18) |
| 23:12:20–23:15:49 | `b4cad3b1`, `3ab12506` | Rebuild rust-anything (1:47) | 2 | 3:29 (background) | overhead (I9) |
| 23:13:04–23:13:56 | `0d1bf287`…`ce589713` | Evaluate the `regress` crate vs V8 with a hand-made probe: "82/86 agree" | 5 | 0:52 | manual (I12) |
| 23:15:41 | `4ff32b02` | Start a background subagent: "Build V8-exact JS regex engine" | 1 | – | I12 |
| 23:16:03 | `8b532d5c`, `5c9ef4e4` | Re-record: "Recorded 2630 cases (946 threw)" in about 1 s | 1 | 0:01 | **yes (fast)**; case quality in I15 |
| 23:16:07–23:21:38 | `b914d623`, `511050da`, `1f92dee8`…`f38023c7` | Download V8 sources from Node v24.22.3 (`regexp-compiler.cc` 163 KB, `regexp-parser.cc` 112 KB, ...) and read them in 300–400-line slices | ≈25 | ≈5:30 | manual (I12) |
| 23:16:08–23:18:38 | `bc01cff6`…`ecf6f9ed` | Re-read maskito core/kit and the adapter, with a home-made `strip()` shell function to drop imports and comments | ≈12 | ≈2:30 | manual, second pass after compaction (I6, I18) |
| 23:18:52–23:20:09 | `9f16ef67`…`ff387deb` | Read rust-anything internals again: held-out string pool, `change_char`, napi `Utf16String`, batch codegen, generated `js.rs` | ≈9 | 1:17 | discoverability (I7, I20) |
| 23:20:59 | `3d57661f` | Pin environment facts by hand: "en-US UTC", number printing above 1e21 | 1 | – | manual (I14) |
| 23:21:45–23:23:53 | `fc2d6e2a`, `92f8b324`, `8ce2923e`, `9137bbac` | Write the port's JS layer: `port/jstr.rs` (UTF-16 strings), `port/err.rs`, `port/jnum.rs` (Number/BigInt, adds `num-bigint`), `port/jdate.rs` (ECMAScript Date in UTC) | 5 | 2:08 | manual (I12) |
| 23:24:49–23:26:44 | `54fbd258`, `1f7c5981` | Write `port/core.rs` (`maskitoTransform`, pipes, mask model) and `port/kutil.rs` | 2 | 2:00 | porting |
| 23:25:30–23:31:31 | `e396dbe2`, `5ed90baf`, `52688f77`, `2a64497a`, `2bada3c9`, `c31eec4a` | Probe V8's limits by hand: "65535 captures => THROW SyntaxError ... Too many captures", "cap 20000 exec => THROW SyntaxError ... Stack overflow", "a?{4000000} => THROW RangeError Maximum call stack size exceeded"; one probe ran past its 2-minute limit and was killed | 6 | ≈6 | scope (I21) |
| 23:30:06–23:30:33 | `8cc7c3c0`, `7d0cea47` | Check Rust's Unicode tables against V8 (Unicode 17, 0 diffs) and generate identifier tables from V8 (9.6 s) | 2 | 0:27 | manual (I12) |
| 23:30:46 | `4ee94d39` | **Second compaction**, 23 minutes after the first | – | – | I18 |
| 23:30:50–23:34:11 | `80024023`…`0cf4ef44` | Re-read plugins, the scratch notes (`masks-dt.txt` in 3 slices), the adapter (4 slices), `MaskModel` | ≈15 | ≈3:20 | re-reading (I18) |
| 23:32:43–23:32:58 | `c67c315e`…`68d263f3` | Read the generated `index.cjs` and `js.rs` to decode `$date`/`$bigint`/`$num`/`$utf16` markers by hand in the port (`port/jsv.rs`, 23:40) | 4 | 0:15 | codegen gap (I23) |
| 23:34:58–23:36:25 | `77acd650`…`21c595d8` | Read `src/fuzz.rs` and `src/harness.rs` (third time) to learn how held-out inputs are drawn; conclusion (`6d68be7d`): "Fresh held-out inputs include NaN/±Infinity numbers, random separator strings and random regex sources, so the port must match V8 on all of those" | 7 | 1:30 | I21, I7 |
| 23:38:38–23:39:35 | `0d7cd8dd`…`3456615e` | Read `regress`'s API; write `port/rx.rs` ("the JS `RegExp` facade with `lastIndex` semantics and a compile cache, temporarily backed by `regress`") | 4 | 0:57 | I12 |
| 23:39:23–23:43:17 | `59b4e801`…`59cac78f` | (subagent) create `/home/user/work/jsre`, generate tables from V8, write a "faithful port of V8's `RegExpParserImpl`" (`src/parser.rs`) | ≈6 | 4:00 | I12 |
| 23:44:41–23:47:31 | `65679f08`, `2749fb97`, `4541214b` | Write `port/kproc.rs`, `port/ktime.rs`, `port/kdate.rs` | 3 | 2:50 | porting |
| 23:45:07 | `dd5586d4` | **Third compaction** (the transcript does not say whether it is the main agent or the regex subagent) | – | – | I18 |
| 23:45:15–23:49:17 | `96bffaeb`…`ccdc1554` | Read V8's parser again in 70–340-line slices (`ParseDisjunction`, captures, `GetSubstitution`, `ParseIntervalQuantifier`, ...) | ≈20 | 4:00 | I12 |
| 23:51:03 | `bf781be1` | Write `port/knum.rs` (`maskitoNumber`, parse/stringify) | 1 | – | porting |
| 23:52:49 | `681a4c8b` | **Fourth compaction** | – | – | I18 |
| 23:52:54–23:54:38 | `8c90e953`…`780bb560` | Re-read own port modules, the adapter, the number-mask dump (3 slices) | ≈10 | 1:45 | re-reading (I18) |
| 23:57:33–23:58:29 | `060262e9`…`97134915` | Read `codegen.rs`/`wire.rs`/`fuzz.rs` again and scan `cases.jsonl` with ad-hoc Python for `$utf16`, `$undefined`, per-type counts, to choose string parameter types | ≈9 | 1:00 | I19, I15 |
| 00:01:21–00:01:52 | `8e61738f`, `5eca9dc7` | Write `port/adapter.rs` ("the checks at the top of each function, with the adapter's messages and in its order") and the new `port.rs` | 2 | 0:31 | I23 |
| 00:02:11–00:03:13 | `813a45ab`…`151a5b58` | First `cargo build`: 14 errors in the generated bindings after the signatures changed → `refresh` → "error: batch results must be numbers, booleans or strings; `transform` returns `Vec<u16>`" → read `codegen_batch.rs` (829 + 1,510 lines) → remove the batch by editing `rust-anything.json` with Python → `refresh` again: compiles | 7 | 1:02 | no (I19) |
| 00:03:18 | `b1919f78` | `rust-anything build . && rust-anything diff .` (result pending at 00:10) | 1 | >7 min | – |
| 00:03:19–00:10:20 | `420e25bc`…`b33ae96e` | (subagent) `jsre` builds and passes its unit tests; writes its own differential harness (`oracle/gen.js`, `oracle/node_eval.js`, `oracle/diff.js`, `examples/oracle.rs`); extracts maskito's regex corpus ("254 files, 129 regex occurrences, 482 distinct patterns (with 39 dynamic constructors filled in)"); 9,640 maskito cases: "0 differ"; 20,000 random cases: "45 differ" | ≈20 | 7:00 | I24, I25 |

In the first ten minutes (to 22:58): 0 of the 10 minutes went to porting, ≈1 s to rust-anything commands, ≈3.5 min to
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

### I12. A JS-semantics runtime crate shipped with rust-anything (`js-compat`)
- **Observed**: in 9 minutes (23:13:04–23:23:53) the session evaluated `regress` (an ECMAScript
  regex crate: "82/86 agree", differences `["\\w","i","ſ"] V8: {"m":null} regress: {"m":[[0,1]]}`
  and `["ı","i","I"]`, `f18728ab`), started a subagent to "Build V8-exact JS regex engine"
  (`4ff32b02`), downloaded V8's regexp sources (`0de382af`: `regexp-compiler.cc 163208`,
  `regexp-parser.cc 111985`, `regexp.cc 62401` bytes) and read ≈3,000 lines of them, then wrote
  four substrate modules: `jstr.rs` ("JS strings as UTF-16 code units, with the `String.prototype`
  methods maskito calls"), `err.rs`, `jnum.rs` ("`String(n)`, `Number(s)`, `BigInt(s)`, mixed
  comparisons and the one `toLocaleString` maskito calls") and `jdate.rs` ("JS `Date` as its time
  value ... local time = UTC"). The compaction summary lists what it must emulate: "non-unicode JS,
  Annex B quirks ... GetSubstitution (`$1`, `$10`→`$1`+"0", `$&`); i-flag Canonicalize; g/y
  lastIndex; ... ECMAScript Date (... years 0–99 → 1900+ ...), en-US formatToParts era year".
- **What exists**: the generated `src/js.rs` already has `number_to_string`, `math_round`,
  `js::sort` (V8 TimSort), `utf16_string`/`string_units`; prettier-rs has its own `utf16.rs`.
  `src/crates.toml` has no row pointing JS `RegExp` at an ECMAScript engine (`regress` is not
  mentioned anywhere in `src/` or the skill), and `risks.rs` suggests `fancy-regex`, which is not
  ECMAScript.
- **Proposal**: one versioned crate in this repository (`crates/js-compat`): `JsString` (UTF-16,
  every `String.prototype` method incl. `replace` with `GetSubstitution`, `split`, `padStart`,
  `localeCompare` for the root locale), `JsRegExp` (non-unicode and `u`/`v` modes, Annex B, V8's
  `SyntaxError` texts, `lastIndex`; built on `regress` with the case-folding fixes, or its own),
  `JsNumber` (`ToString`, `Number()`, `toFixed`, `toLocaleString('en-US')`), `JsBigInt`, `JsDate`
  (UTC and a fixed TZ), and a minimal `Intl` for `en-US`. Each type is differential-tested against
  Node in CI (the probes the agent wrote at 23:02, 23:13 and 23:20 are exactly those tests).
  `bridge` adds it to `Cargo.toml` when the risks scan finds regexes/Date/Intl; the TypeScript
  guide maps each JS construct to its call.
- **Where**: new crate; `src/codegen.rs` (dependency), `src/risks.rs`, `src/crates.toml`,
  `skills/rust-anything/languages/typescript.md`.
- **Effort**: L (once). **Expected**: this port: hours of agent work and ≈40 tool calls → 0, and
  the riskiest code (a hand-written regex engine) replaced by a tested one. Every TS port that
  touches strings, numbers, dates or regexes (Prettier, ESLint, vercel/ms, Fuse.js, maskito: all of
  them) re-derives part of this today. Multiplier ≥10x on the "port the semantics" phase.

### I13. Pin and record the environment the original ran in
- **Observed** (23:20:59, `3d57661f`): the agent probed by hand `Intl.NumberFormat().resolvedOptions().locale`
  and the time zone → "en-US UTC", and `jdate.rs` is written for "local time = UTC" because "the
  recordings were made" that way. `grep -n 'TZ\|timezone\|node_version\|LANG' src/recording.rs
  src/harness.rs` finds nothing: the recording does not say under which TZ, locale or Node/V8
  version it was made (F1 covers the Node version for `npm ci`).
- **Proposal**: `record` runs the driver with `TZ` and `LANG` pinned (default `UTC`, `en-US`,
  overridable), writes them and `process.versions.{node,v8,icu}` into `recorded-from.json`, and
  `diff`/`gate` refuse a run under a different setting.
- **Where**: `src/harness.rs`, `src/recording.rs`. **Effort**: S. **Expected**: removes a class of
  "passes here, fails on CI" for every Date/Intl port, and a probe step per port.

### I14. A port-time oracle: `rust-anything probe 'expr' --over inputs`
- **Observed**: four hand-written probe scripts against Node in 20 minutes (`99ca1bad` Intl years,
  `0df76c8b` regex edge cases, `ce589713` regress vs V8 on 86 patterns, `3d57661f` locale/number
  facts), each a heredoc plus `node`.
- **Proposal**: `rust-anything probe <crate> --js 'new RegExp(p, f).exec(s)' --inputs probes.jsonl`
  runs an expression in the same Node the recording used and prints a table; with `--rust` it runs
  the same inputs through a Rust closure in the crate and prints only disagreements. It is the
  differential loop the agent built three times, as a command.
- **Where**: `src/harness.rs` (driver), new `src/probe.rs`. **Effort**: M. **Expected**: each probe
  from a hand-written script to one call; the probe inputs become regression cases for free.

### I15. `record` should report how good its cases are, and mine the tests for values
- **Observed** (23:16:04, `5c9ef4e4`): "Recorded 2630 cases (946 threw)" (36% errors). A sample
  `transform` case (`412bbfac`): `"params":{"min":{"$num":"NaN"},"max":{"$bigint":"-9007199254740993"},
  "decimalSeparator":"abc", ... "thousandSeparator":"ΣΊΣΥΦΟΣ", "prefix":"a😀b😀c", ...}` with
  value `"HELLO"` → `"ok":""`. Many generated params are values no caller would pass, so the
  error paths (regex construction from separators) dominate and the main paths are thin. `record`
  already collects V8 coverage (`.rust-anything/coverage/coverage-*.json`, 220–350 KB, `3b9ebc49`).
- **Proposal**: (a) after recording, print per function: % threw, % empty/identical outputs,
  distinct outputs, and line coverage of the original reached (from the coverage files it already
  writes), with the least-covered files named; (b) seed the generator's string/number pools with
  the literals found in the project's spec files (maskito's specs are full of `'1 234,56'`,
  `'dd/mm/yyyy'`, `'+7 (912)'`); (c) for a string-literal union like `DateMode` the generator already
  uses the literals (`string_literals` in `harness.rs`) — say so in the output.
- **Where**: `src/harness.rs`, `src/recording.rs`, `src/from_tests.rs` (spec parsing).
- **Effort**: S for (a), M for (b). **Expected**: the agent sees in one line that the recording is
  36% errors and where coverage is missing, instead of discovering it at `diff` time; mined literals
  turn "random" cases into realistic ones at no agent cost. Applies to every port.

### I16. Smooth steps worth keeping (and advertising)
- `bridge` took 1 s and produced 12 bindings with nothing kept in TS (`efc9ced0`), including a
  batch class from `--batch transform:value`.
- `record` ran 2,630 cases in ≈0.7–1 s (`86fd39cb` timing, `5c9ef4e4`).
- The agent fixed a rust-anything bug with a regression test it saw fail without the fix
  (`7a0b547b` → "FAILED" with the fix reverted). The repository's pitfall discipline transferred.
- **Idea**: put a "time per step on a real library" line in the skill (bridge ≈1 s, record ≈1 s per
  thousands of cases, analyze 0.1 s) so agents stop polling and parallelise around the slow steps
  (building rust-anything, `cargo build` of the crate).

### I17. Errors that name what failed
- **Observed**: `record` printed only `error: unexpected end of hex escape at line 1 column 482`
  (`86fd39cb`); finding which file and which value cost ≈6 calls and 4 minutes (`545f81e9`,
  `9ceb78c8`, `8dacf074`, `0d9002c9`) before the fix itself.
- **Proposal**: every JSON read in the recorder wraps its error with the file, line and function
  (`anyhow::Context`), and for a driver line the case's function and argument preview. A cheap
  general rule: no serde error reaches the user without a path. Also a regression for this case is
  now in the agent's branch (struggle side: see the struggle log).
- **Where**: `src/harness.rs`, `src/recording.rs`. **Effort**: S. **Expected**: 4 minutes → seconds
  for the next encoding bug, in any language.

### I18. Context is the scarcest resource: the session compacted after 19 minutes
- **Observed**: compactions at 23:07:14 (`6f7e951d`), 23:30:46 (`4ee94d39`), 23:45:07
  (`dd5586d4`, possibly the subagent) and 23:52:49 (`681a4c8b`): four in 65 minutes. After the first one, afterwards
  the agent re-read maskito's core, kit and its own adapter (`bc01cff6`…`ecf6f9ed`, ≈12 calls) and
  again rust-anything internals (`9f16ef67`…`ff387deb`). Before it, the context was filled by
  `cat` of source folders (I6), rust-anything source (I7) and, after it, V8 sources (I12).
- **Proposal**: treat agent context as a budget in the product: `brief` (I6) for the original,
  `js-compat` (I12) so nobody reads V8, a `rust-anything explain <topic>` (wire types, generators,
  markers) answering from the docs in ≤2 KB instead of the agent reading `src/codegen.rs`, and a
  per-crate `NOTES.md` the agent writes once (domain decisions, pinned facts) that survives a
  compaction — the compaction summary at 23:07 carried exactly that kind of list.
- **Effort**: M overall. **Expected**: fewer compactions per port (one per ≈20 min today), each of
  which costs a re-reading pass of ≈10–20 calls.

### I19. UTF-16 strings across the bridge as a mode
- **Observed**: the agent checked whether napi's `Utf16String` can carry parameters (`60c8afc1`,
  `647f44f5`), how `Wire::Units` is used (`fda65969`: only a `Vec<u16>` *return* maps to it) and
  whether batches handle UTF-16 (`85f954c0`). maskito indexes everything in UTF-16 units and
  `jstr.rs` keeps every string as `Vec<u16>`.
- **Proposal**: `bridge --strings utf16` (or automatic when the risks scan finds offset/slice use,
  as here: "String offsets and slicing" was flagged in `analyze`): every `string` param and result
  crosses as `Utf16String` with no UTF-8 round trip and no `$utf16` marker, and `port.rs` signatures
  use `&[u16]`/`Vec<u16>` (or `JsString` from I12).
- **Also observed** (00:02:16, `730e5bac`): with `transform` returning `Vec<u16>`, `refresh` failed:
  "error: batch results must be numbers, booleans or strings; `transform` returns `Vec<u16>`"
  (`src/codegen_batch.rs:168`, `RESULTS = ["f64", "i64", "bool", "String"]`). The agent read the
  batch codegen and then removed the batch by editing `rust-anything.json` with a Python snippet
  (`a2fef5b3`), keeping a copy "with-batch" to restore later. A UTF-16 port therefore loses the
  batch class, the one feature built for speed.
- **Proposal (addition)**: batch results of `Vec<u16>` (as one `Uint16Array` plus offsets, the way
  `JOINED_*` handles strings) and of JSON values; and `refresh --drop-batch <fn>` / `--batch` so
  nobody edits the manifest by hand.
- **Where**: `src/codegen.rs`, `src/codegen_batch.rs`. **Effort**: M. **Expected**: removes a
  transcoding per call and per string (relevant at µs-per-keystroke budgets) and a design decision
  from every UTF-16-sensitive port.

### I20. Record a TS unit that uses tsconfig path aliases without bundling by hand
- **Observed** (23:04:37, `6dc767f3`): "Node can't run the TS directly (path aliases), so I'll bundle
  the adapter with esbuild and record from the bundle" → `record --module .../dist/maskito.mjs`.
  `src/ts/tsconfig.rs` exists; the recorder's loader (`harness.rs`, `sourceCandidates`) resolves
  relative files.
- **Proposal**: the record/diff driver resolves `compilerOptions.paths` through `ts/tsconfig.rs`
  (or bundles with esbuild itself when it is in `node_modules`), and the bundle is rebuilt when
  the sources change so the recording's fingerprint follows the TS, not a stale `.mjs`.
- **Where**: `src/harness.rs` (loader), `src/ts/tsconfig.rs`. **Effort**: S–M. **Expected**: one
  manual step and one staleness risk fewer in every monorepo port (all Nx/Angular-style repos use
  path aliases).

### I21. Let the port's domain be declared, and show what each choice costs
- **Observed**: the adapter accepts `RegexSpec {source, flags}` from callers ("a pattern of fixed
  characters and regex sources"), and `gate`'s held-out step draws fresh values for every declared
  type. After reading the generator a third time (23:34:58–23:36:25) the agent concluded (`6d68be7d`):
  "Fresh held-out inputs include NaN/±Infinity numbers, random separator strings and random regex
  sources, so the port must match V8 on all of those." From then on the session probes V8's limits
  ("65535 captures", "Stack overflow" at 20,000 nested groups, `a?{4000000}` → "Maximum call stack
  size exceeded") and ports V8's regex parser line by line. maskito's own kit builds its regexes
  from a handful of templates plus the user's separators; what its users write in a `mask` regex is
  a different, much larger domain.
- **What exists**: `fuzz --generator <command>` replaces the built-in generator
  (`src/main.rs:312`, `src/fuzz.rs:650`) — but `gate`'s held-out step has no such option
  (`grep generator src/gate.rs` finds nothing), and neither the skill nor `typescript.md` mentions
  `--generator`. The pitfall entry on held-out inputs says they are drawn by `conforms` against the
  declared TypeScript types, so the only lever today is the TS types of the adapter.
- **Proposal**: (a) a domain file next to the crate (`domain.ts` exporting `inDomain(...args)` or
  JSDoc constraints on the adapter's types: `@pattern`, `@maxLength`, `@enum`), honoured by
  `record`, `fuzz` and `gate`'s held-out step alike, with every rejected draw counted and printed so
  narrowing is never silent; (b) `bridge` prints a "domain cost" line per parameter from the risks
  scan: "`mask.source: string` reaches `new RegExp(...)`: the port must reproduce V8's RegExp parser
  and its errors for every string; narrow it or accept that". The choice stays the user's; the tool
  makes it visible before an hour is spent.
- **Where**: `src/fuzz.rs` (`conforms`), `src/gate.rs`, `src/harness.rs` (generation), `src/bridge.rs`,
  `src/risks.rs`. **Effort**: M.
- **Expected**: the single largest scope multiplier seen so far. With a domain of "regexes maskito
  itself builds plus a listed set of user masks" the regex work is `regress` plus a few traps; with
  "any string" it is a V8 parser port. Orders of magnitude in effort, decided in one line.

### I22. Diff one function at a time, from the first minute
- **Observed**: one hour in, ≈2,000+ lines of port written across `core.rs`, `kutil.rs`, `kproc.rs`,
  `ktime.rs`, `kdate.rs`, `jstr.rs`, `jnum.rs`, `jdate.rs`, `rx.rs`, `jsv.rs`, and not one `diff`
  run (`06de07b8`: "1983 total" at 23:31, before kproc/ktime/kdate). The CLI's `diff` has no option to
  pick functions (`src/main.rs` `Diff`: `--module`, `--ignore-key-order`, `--float-tolerance`,
  `--shapes`, `--json`, `--node-arg`), and a crate with `unimplemented!` in other functions still has
  to build.
- **Proposal**: `diff --fn parseNumber` (and `--fn 'transform:kind=number'` to filter cases by an
  argument path), printing "parseNumber 229/229, others not ported" — so the agent ports
  `parseNumber`/`stringifyNumber` first (small, no regex) and gets a green signal in minutes, then
  grows. The skill would say: port leaves first, diff each.
- **Where**: `src/main.rs`, `src/harness.rs` (diff driver filters `cases.jsonl`). **Effort**: S.
- **Expected**: the first correctness signal moves from "after the whole port" to minutes after
  starting; bugs are found while the code is fresh, not after two compactions.

### I23. Decode the bridge's markers in generated code, not by hand
- **Observed** (23:32:43–23:40:03): the agent read `index.cjs` and `js.rs` to learn the markers and
  wrote `port/jsv.rs`: "decodes the bridge's JSON markers into JS values with key order kept, which
  the adapter's checks need" — because the adapter's parameters (`MaskSpec`, a union of six param
  objects with `bigint | number`, `Date`, optional fields) arrive as JSON with `$bigint`, `$date`,
  `$num`, `$undefined` markers.
- **Proposal**: `bridge` generates Rust types for the adapter's declared TS types (a `MaskSpec`
  enum tagged by `kind`, `NumberParams` with `Option<JsNumeric>`, `Option<JsDate>`) with serde
  impls that read the markers, and the validation the adapter does (`required`, `oneOf`) becomes
  serde errors with V8-identical messages where the adapter throws them. `port.rs` signatures then
  take `MaskSpec`, not `serde_json::Value`.
- **Where**: `src/codegen.rs`, `src/ts/shape.rs` (it already parses the shapes). **Effort**: M.
- **Expected**: removes a hand-written decoding layer in every port with structured parameters; one
  less place where port and recorder can disagree.

### I24. Census what the original really builds at run time (regexes, dates, number formats)
- **Observed** (00:09:11, `2385a532`, by the regex subagent): a hand-written extractor over maskito's
  sources: "maskito: 254 files, 129 regex occurrences, 482 distinct patterns (with 39 dynamic
  constructors filled in)", the dynamic ones listed with their template
  (`String.raw\`^(\\D+)?${escapeRegExp(decimalSeparator)}\``, ...). On that corpus the new engine
  gave "9640 cases, 0 differ"; on 20,000 random patterns "45 differ", e.g. a pattern with the `u`
  flag that maskito never builds. This is the measurement I21 asks the tool to make.
- **Proposal**: while `record` (and `record --from-tests`) runs the original, wrap `RegExp`,
  `Intl.*`, `Date` and `Number.prototype.toLocaleString` and write a census next to the cases:
  every distinct regex source+flags constructed, every `Intl` locale/options, every Date
  constructor form, with counts and the call site. `analyze`'s risk lines ("Regex features the
  `regex` crate lacks x8") then become facts ("482 patterns built; 0 use lookbehind; 2 use `i`").
  The census is also the test corpus for I12's crate.
- **Where**: `src/harness.rs` (driver prelude), `src/recording.rs`, `src/risks.rs`. **Effort**: M.
- **Expected**: the scope question "which regex features must the port support" answered by one
  `record` instead of an extractor script and an hour of V8 reading; the risk scan moves from
  "may" to "does".

### I25. rust-anything's loop, for the port's own helpers
- **Observed** (00:06:06–00:10:20): the subagent rebuilt rust-anything's core loop for a helper
  crate: a case generator with `random`, `fixed` and `maskito` modes (`oracle/gen.js`), a Node
  evaluator with UTF-16-safe strings (`oracle/node_eval.js`), a Rust runner (`examples/oracle.rs`)
  and a parallel chunked comparator that bisects timeouts (`oracle/diff.js`). It works well (30,000
  cases in ≈5 s), and it is a second, private copy of `record`/`diff`/`fuzz` without the
  recording, the gate, or the pitfalls this repository has collected.
- **Proposal**: `rust-anything bridge --expr 'new RegExp(p, f).exec(s)' --name jsre-exec` (or a
  `helpers` section in `rust-anything.json`): a JS *expression* with typed parameters becomes a
  recordable unit whose port is a Rust function in a library crate, so `record`, `fuzz`, `diff` and
  `gate` apply to a helper that is not an export of the original. Together with I14's `probe`
  this covers every differential test this session wrote by hand.
- **Where**: `src/bridge.rs`, `src/harness.rs`, `src/fuzz.rs`. **Effort**: M.
- **Expected**: the substrate (regex, numbers, dates) gets the same held-out and cheat-guard
  checks as the port; one harness instead of one per helper. Frequency: every port that writes a
  substrate (Prettier's printer, ESLint rules, maskito).
- **Performance note (observed)**: `jsre` measured "47.3 ns per exec" for `/^\d{2}\/\d{2}$/` and
  "790.7 ns per call" for the thousands-separator `replace` (`0a9c00a1`), against 7–108 µs per
  `maskitoTransform` call in JS (I5): the regex layer will not be the bottleneck; the binding
  crossing and option construction (I8) will.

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
3. **A JS-exact standard library for ports (`js-compat`, I12), differential-tested against V8 in
   CI.** The single largest block of work in this port so far is not maskito: it is re-creating
   V8's RegExp, Number printing, Date and UTF-16 strings. If rust-anything owned that once, every TS
   port's "semantics" phase shrinks to calls into a tested crate, and the recorder's own
   traps (`REGEX_TRAPS`, number ties, lone surrogates) become that crate's test suite. What must be
   true: a crate API that reads like JS (`s.replace(&re, "$1")`), and CI with Node. First step:
   extract the generated `js.rs` helpers into the crate, add `regress` with V8's case folding for
   non-unicode `i`, and run the agent's 86-pattern probe as its first test.
4. **Rust core, JS shell for DOM libraries.** Many UI libraries are a DOM event shell around a pure
   state machine. A mode that keeps the event wiring in JS and ports the state machine with a
   compile-once handle, built to wasm for browsers and napi for benchmarking, would make the whole
   category portable. First step: classify exports that touch `HTMLElement`/`document` as "shell"
   in `analyze` and draw the line between shell and core.

## 4. Top ranked (refreshed each turn)

Score ≈ (multiplier × how often real ports hit it) / effort. Refreshed at 00:10.

| Rank | Idea | Why |
|---:|---|---|
| 1 | I21 declared domain + domain cost | one decision turned "use `regress`" into "port V8's regex parser"; gate's held-out step cannot be narrowed today |
| 2 | I12 `js-compat` runtime crate | the biggest block of work in this port; every TS port needs part of it |
| 3 | I24 run-time census (regexes, Intl, Date) | answers I21's scope question from one `record`; the subagent built it by hand |
| 4 | I22 `diff --fn` | S effort; first diff 75 minutes in |
| 5 | I18 context budget | four compactions in 65 minutes, each followed by re-reading |
| 6 | I25 the loop for helpers | the session wrote a second record/diff/fuzz for its regex crate |
| 7 | I1 plan only published packages | S effort, every monorepo |
| 8 | I15 record quality report + literals mined from specs | S–M, every port; 36% of these cases threw |
| 9 | I19 UTF-16 mode incl. batches | the speed feature was dropped by hand because batches cannot return `Vec<u16>` |
| 10 | I3 generated adapter (+ I23 typed params) | every TS library port so far needed one; its checks were then ported by hand too |

Also strong: I2 (seams), I13 (pin TZ/locale/runtime), I9 (prebuilt binary), I14 (`probe`), I8
(compile-once handles), I4 (`--from-tests --through`), I17 (errors with paths), I20 (path
aliases), I6 (brief), I10 (status by language), I7 (docs on generators, incl. the undocumented
`fuzz --generator`), I5, I11.
