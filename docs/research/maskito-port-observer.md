# Observer log: porting maskito to Rust with rust-anything

An independent observer reads the transcript of the porting session ("Maskito port to Rust") and
records where rust-anything helped and where it got in the way. Target: maskito
(`taiga-family/maskito`, commit `5bb93e4`, v5.6.1): `@maskito/core`, `@maskito/kit`,
`@maskito/phone`. The task given to the porting agent: port with rust-anything, make performance
significantly better, and keep behaviour 100% identical.

Times are UTC on 2026-12-06. Event ids are the first 8 characters of the transcript event uuid.
"Observation" is what the transcript shows; "Interpretation" and "Proposal" are the observer's.

Coverage so far: events from the first (22:48:27) up to `b1d60689` (23:36:41).

## 1. Timeline

| Time | Event | Step |
|---|---|---|
| 22:48:27 | `d6ab6945` | Task given: port maskito with rust-anything, faster and 100% identical, plus an observer. |
| 22:48:31 | `723c4293`, `5b6eec56` | Orientation: README, `docs/STATUS.md` (46 KB, persisted to a file because too large for one tool result). |
| 22:48:36 | `0f80fec4` | Toolchain check: Node v22.23.5 on PATH, cargo/rustc 1.97.0, 4 cores, 15 GB RAM. |
| 22:48:41 | `f3a3b39a`, `1d564f58` | Reads `skills/rust-anything/SKILL.md` and `skills/rust-anything/languages/typescript.md`. |
| 22:49:21 | `b6d47df6` | Clones maskito (depth 50) into `/home/user/work/maskito`. |
| 22:49:27 | `218e7042` | Sizes the code: ~7.5k lines of TS in core + kit + phone, 66 Jest spec files. |
| 22:50:08 | `db65f0bb` | Builds the rust-anything CLI itself (`cargo build --release`, background). |
| 22:50:08 | `f2a6ab3b`, `47c88c0c` | Reads `docs/real-world.md` (vercel/ms, Fuse.js write-ups) as a model for a library port. |
| 22:50:45 | `8a64db56` | `npm ci` fails: `EBADENGINE` (see F1). |
| 22:51:05 | `9f02cc35` | `npm ci` again with `/opt/node24/bin` first on PATH; succeeds at 22:52:02 (3211 packages, 51 s). |
| 22:50:48–22:50:55 | `2876c8f4`…`04a16de8` | Plans six tasks: observer, analyze, adapter+bridge+record, port, gate+bench+batch, docs. |
| 22:51:42 | `16c2c625` | Starts this observer session. |
| 22:51:50–22:52:02 | `14192948`, `d0f68ea0` | Reads maskito core (`MaskModel`, processors, utils) and kit number mask source by hand. |
| 22:52:06 | `90e9ad71` | Runs maskito core Jest: 7 suites pass (~4 s). |
| 22:52:12 | `be7c218d` | Runs kit and phone Jest: all green (core 60, kit 1,275, phone 36 tests). |
| 22:53:33 | `ed188657` | CLI built (~3.5 min); symlinks it into `/root/.local/bin`; `rust-anything analyze .` in 0.09 s. |
| 22:53:35 | `0dfe2e1a`, `1a68a98e` | Reads the plan: 10 packages, 298 files, 106 units; 78 ready, 25 caution, 0 blocked, 3 keep. |
| 22:54:28 | `735fc8be` | Hand-written JS baseline bench of maskito via an esbuild bundle (e.g. number transform 107,763 ns/call, date transform 9,593 ns/call). |
| 22:55:27–22:56:35 | `b6e0aa35`…`1ba938ac` | Reads kit date/time/date-time/date-range masks, plugins and phone (libphonenumber-js) source by hand. |
| 22:58:12–23:01:11 | `b3dbc66e`…`3206f581` | Reads rust-anything internals: Fuse.js demo adapter, `src/ts/shape.rs`, `src/fuzz.rs` (held-out), `src/harness.rs` value generator, generated `js.rs`. |
| 23:02:27–23:02:46 | `99ca1bad`, `0df76c8b` | Own probes of V8 behaviour (`Intl.DateTimeFormat` years, number printing, Annex B regex syntax). |
| 23:04:20 | `02f5754a` | Writes a plain-data adapter `projects/rust-adapter/src/maskito.ts` (a `MaskSpec` instead of options full of closures and RegExps). |
| 23:04:31 | `74e62de3` | `rust-anything bridge . projects/rust-adapter/src/maskito.ts --kind napi --name maskito-rs --end-state bindings --batch transform:value`: 12 exports, none kept in TS. |
| 23:04:48 | `a24111a2` | Bundles the adapter with esbuild (did not try `record` on the `.ts` first, see F4). |
| 23:04:52 | `fec208fe` | `record --module ... --messages` fails in 0.7 s: `error: unexpected end of hex escape at line 1 column 482` (F3). |
| 23:07:14 | `6f7e951d` | Porting agent's context compacted (about 19 minutes in; see F5). |
| 23:07:16–23:12:14 | `ff4c8b72`…`235b6210` | Diagnoses and fixes rust-anything's TS recorder and shadow for lone surrogates in error messages; adds a regression test in `tests/loop.rs`, and checks it fails without the fix. |
| 23:12:20 | `b4cad3b1` | Rebuilds the CLI; the recording holds 2,630 cases over 12 functions, 6 with `$utf16`. |
| 23:13:04–23:13:56 | `0d1bf287`…`f18728ab` | Evaluates the `regress` crate (ECMAScript regex) against V8 with a hand-written differential script: 82/86 agree (F6). |
| 23:15:41 | `4ff32b02` | Starts a background sub-agent to build "a self-contained Rust implementation of JavaScript's `RegExp` ... matching Node 24's V8 exactly" in `/home/user/work/jsre` (F6). |
| 23:16:03 | `8b532d5c` | Re-records with the fixed CLI: `Recorded 2630 cases (946 threw)`. |
| 23:16:07–23:21:38 | `b914d623`…`f38023c7` | Downloads V8 sources (regexp parser, compiler, builtins, `string.cc`) from the Node v24.22.3 tree and reads them in chunks (mostly the sub-agent's events, interleaved in the transcript). |
| 23:20:59–23:26:24 | `3d57661f`…`52688f77` | Probes V8 limits: number printing, locale/TZ (`en-US UTC`), capture limits, stack overflow sizes. |
| 23:21:45–23:26:44 | `fc2d6e2a`…`1f7c5981` | Writes a JS-semantics substrate by hand in the port: `jstr.rs` (UTF-16 strings, 422 lines), `err.rs`, `jnum.rs` (Number/BigInt, adds `num-bigint`), `jdate.rs`, `core.rs`, `kutil.rs`: 1,983 lines by 23:31 (F7). |
| 23:30:46 | `4ee94d39` | Second context compaction (23 minutes after the first). |
| 23:34:58–23:36:25 | `77acd650`…`21a6e4a9` | Reads `src/fuzz.rs` and `src/harness.rs` again to learn what held-out inputs look like (F8). |
| 23:36:33 | `6d68be7d` | Concludes: "Fresh held-out inputs include NaN/±Infinity numbers, random separator strings and random regex sources, so the port must match V8 on all of those." |

## 2. Friction log

### F1. maskito's `npm ci` refused Node 22 (`EBADENGINE`)
- **When**: 22:50:45–22:52:02, events `8a64db56`, `c84dd531`, `dc68d6b3`, `adb5b0e1`, `4b298db2`, `9f02cc35`.
- **Trying to**: install maskito's dependencies before `analyze`/`record --from-tests`.
- **What happened**: `npm error code EBADENGINE` / `npm error notsup Required: {"node":">= 24.16.0","npm":">= 11",...}`.
  maskito's `.npmrc` has `engine-strict=true`; the default `node` on PATH is v22.23.5. The agent
  searched `/opt` and found `/opt/node24/bin/node` (v24.22.3), then reinstalled with it first on PATH.
- **Resolved**: yes, about 1.5 minutes and 5 tool calls.
- **Category**: environment (with a missing-feature angle).
- **Interpretation**: every later rust-anything step that starts Node (`record`, `record --from-tests`,
  `diff`, `bench`, `gate`) must also see Node 24, or Jest/the driver may behave differently from the
  install. rust-anything runs whatever `node` is on PATH and does not read `engines.node`
  (`grep engines src` finds nothing relevant).
- **Proposal**: have `doctor` and `analyze` read `package.json` `engines.node` (and `.nvmrc` /
  `.node-version` / `mise.toml`) of the analysed project, compare with `node --version`, and print
  the mismatch with a hint (e.g. "maskito wants node >= 24.16.0, PATH has 22.23.5"). Record the
  Node version used in `recorded-from.json` so a `diff` under a different Node is flagged.
  Files: `src/doctor.rs` (or wherever `doctor` lives), `src/ts/discover.rs`, `src/recording.rs`.

### F2. The rust-anything CLI had to be built by the agent (observation, not yet friction)
- **When**: 22:50:08, `db65f0bb`.
- **What happened**: the agent ran `cargo build --release` of the checkout in the background. In this
  cloud environment the `rust-anything` MCP server is configured but cannot start
  (`Executable not found in $PATH: rust-anything`, seen from the observer's own session), so neither
  session has the MCP tools; the CLI from a fresh build is the only route.
- **Cost**: a full release build (time to be measured once the build log shows completion).
- **Category**: environment.
- **Proposal**: document in `docs/install.md` / `skills/rust-anything/SKILL.md` a one-line setup for
  cloud sessions (`cargo install --path .` or a prebuilt binary in the environment's setup script) so
  the MCP server starts; consider `rust-anything doctor` saying when the MCP server binary is missing
  from PATH.

### F3. `record` failed on an error message that holds a lone surrogate (tool bug, fixed by the agent in rust-anything)
- **When**: 23:04:52–23:12:14 (about 7.5 minutes, ~30 tool calls), events `fec208fe`, `545f81e9`, `9ceb78c8`, `8dacf074`, `0d9002c9`, `807e2825`, `ff4c8b72`…`235b6210`.
- **Trying to**: record the adapter on generated inputs.
- **What happened**: `rust-anything record rust/maskito-rs --module .../maskito.mjs --messages` printed only
  `error: unexpected end of hex escape at line 1 column 482` and stopped after 0.7 s. The message names
  no file and no case. The agent checked every JSON file the run left (`cases.jsonl`,
  `.rust-anything/record-part.jsonl`, `coverage/*.json`, `record-inputs.json`) with a Python script, and then
  grepped for `\ud83d`-style escapes. The cause: the generated string pool holds emoji, the adapter
  builds a `RegExp` from a string cut inside a surrogate pair, and V8's `SyntaxError` message quotes
  the pattern, e.g. `"error":"Invalid regular expression: /^([\\key_name-1])?(\ud83d?\ude00?)/: Range out of order ..."`.
  `JSON.stringify` writes the lone surrogate as `\ud83d`, which serde_json refuses.
- **Resolved**: yes, by changing rust-anything itself on the porting branch: a `thrownMessage` helper in the
  TS driver (`src/harness.rs`, `ERROR_JS`) turns lone surrogates into U+FFFD with `toWellFormed()`, as the Java
  driver's `message` already does (`src/codegen_java.rs`); same in `src/shadow.rs`; new test
  `an_error_message_with_a_lone_surrogate_is_recorded_as_a_port_can_give_it` in `tests/loop.rs`. The
  agent checked the test fails with the fix removed (`235b6210`). The test first failed for an
  unrelated reason (`no built library in .../pkg (run rust-anything build ... first)`, `fbab5803`), and the
  agent had to switch to a different fixture helper.
- **Category**: tool bug + unclear error message.
- **Proposals**:
  1. Merge the fix (on branch `claude/eloquent-brown-o2ljuc`) upstream; the inputs `record` generates
     itself (emoji in `STRINGS`, `src/harness.rs`) are what triggered it, so any TS unit that echoes an
     argument in an error message can hit it.
  2. Every place that reads a recording file with serde_json should wrap the error with the file name
     and the line, and quote the start of the line (`src/recording.rs`, the case readers in
     `src/harness.rs`): "cases.jsonl line 568 (fn transform): unexpected end of hex escape at column 482".
     That turns a ~7-minute hunt into one read.
  3. A test that bridges a fixture whose function throws `new RegExp(s)` on the generated string pool,
     for every language whose driver encodes JSON itself (the Java driver had this; TS did not).

### F4. Bundled the adapter with esbuild instead of letting `record` resolve tsconfig paths (possible discoverability gap)
- **When**: 23:04:37 (`6dc767f3`), 23:04:48 (`a24111a2`).
- **Observation**: the agent wrote "Node can't run the TS directly (path aliases), so I'll bundle the
  adapter with esbuild and record from the bundle", and recorded with `--module .../dist/maskito.mjs`.
  It did not try `record` on the `.ts` first.
- **Interpretation**: rust-anything's TS driver already has a resolve hook for tsconfig `paths`
  (`src/harness.rs` around line 3863, `src/ts/tsconfig.rs`), and `languages/typescript.md` line 58 offers
  `--module dist/x.mjs` or `--node-arg=--import=tsx` without saying that path aliases are handled. Not yet
  known whether the hook would have worked for maskito (its tsconfig extends `@taiga-ui/tsconfig`).
  A bundle also means a later edit to maskito's source is not seen by the recording's fingerprint
  unless the bundle is rebuilt.
- **Category**: unclear docs (tentative).
- **Proposal**: in `skills/rust-anything/languages/typescript.md`, say in the `record` section that
  tsconfig `paths` aliases are resolved by the driver and when a bundle is still needed; if `--module`
  points at a bundle, have `record` say that the fingerprint covers the unit's `.ts`, not the bundle, and
  that the bundle must be rebuilt after edits.

### F5. The porting agent's context filled within ~19 minutes
- **When**: compaction at 23:07:14 (`6f7e951d`).
- **Observation**: before it, the agent read `docs/STATUS.md` (46 KB, persisted), `docs/types.md`, much of
  maskito's source (one output was 34.7 KB, persisted at 22:56:20) and several large spans of
  `src/harness.rs`, `src/fuzz.rs`, `src/codegen.rs` to learn how inputs are generated and how values cross.
- **Category**: slow step / docs (context cost).
- **Interpretation**: some of the rust-anything reading answered questions a short doc could:
  "which generator makes inputs for a TS object type, and what strings are in its pool"
  (`src/harness.rs` `STRINGS`, `value`), "how do Date/BigInt cross" (`$date`, `$bigint` markers).
- **Proposal**: a compact "how values are generated and encoded" page (or a `rust-anything explain inputs
  <crate>` that prints the generator's choices per parameter for a bridged crate), linked from
  `languages/typescript.md`; and a short STATUS summary at the top of `docs/STATUS.md` so agents need
  not load 46 KB.

### F6. No help for regex-heavy code: the agent is evaluating a JS regex engine by hand
- **When**: 23:13:04–23:13:56 (ongoing), events `0d1bf287`, `a3fe2f1b`, `c28f3112`, `49780aad`, `ce589713`, `f18728ab`.
- **Observation**: maskito masks are built from `RegExp`s (the adapter passes regex sources as strings).
  `docs/types.md` lists `RegExp` as refused, so the adapter was needed. To port, the agent picked the
  `regress` crate and wrote its own differential script against V8 (`cmp.mjs`, 86 Annex-B and
  case-folding patterns): `82/86 agree`. Disagreements: `\u{2}` without `u` flag, and `i`-flag folding
  of `ſ`, `ı`, `\w` vs `ſ` (regress matches, V8 does not).
- **Category**: missing feature / maskito-inherent.
- **Proposal**: rust-anything already knows regex traps (`src/risks.rs` `REGEX_TRAPS`, and pitfalls on
  .NET casing). Ship a recommended JS-compatible regex path for TS ports: name `regress` in
  `languages/typescript.md` with its known divergences from V8, and add a `$regexp` marker (source +
  flags) so a `RegExp` parameter can cross the bridge as data instead of forcing an adapter
  (`src/codegen.rs` `MARKERS`, `docs/types.md`). The 86-pattern table the agent wrote is a ready
  regression suite for such a helper.

### F6 (update, 23:15–23:36): the regex gap became a V8 regex engine project
- `4ff32b02` (23:15:41): the agent delegated "a self-contained Rust implementation of JavaScript's
  `RegExp` and the regex-taking `String.prototype` methods, matching Node 24's V8 exactly" to a
  sub-agent, after `regress` disagreed with V8 on 4/86 patterns. From 23:16 the transcript is full of
  V8 source reading (`regexp-parser.cc`, 3,288 lines; `regexp-compiler.cc`; `regexp-replace.tq`;
  `string.cc` `GetSubstitution`), downloaded from `raw.githubusercontent.com/nodejs/node/v24.22.3/deps/v8`.
- Interpretation: this is the single largest cost of the port so far, and it comes from two things
  rust-anything could change: no `RegExp` crossing (adapter needed) and inputs that exercise the regex
  parser on arbitrary strings (F8). Every TS library that builds regexes from user data will hit it.

### F7. The agent hand-wrote a JS runtime layer (strings, numbers, dates, errors) inside the port
- **When**: 23:21:45–23:31:12, events `fc2d6e2a` (`jstr.rs`), `92f8b324` (`err.rs`), `49110177`
  (`cargo add num-bigint`), `8ce2923e` (`jnum.rs`), `9137bbac` (`jdate.rs`), `1f7c5981` (`kutil.rs`).
- **Observation**: before porting a single maskito function, the agent wrote ~1,500 lines of
  JS-semantics helpers: UTF-16 strings as `Vec<u16>` with `slice`/`indexOf`/`replace`/`padStart` and
  `GetSubstitution` (`$&`, `$1`), JS error classes, `String(n)` / `Number(s)` / `BigInt(s)` and mixed
  BigInt-Number comparison, `Date` time-value math with V8's `MakeDay` limits. It probed V8 for each
  (`p2.js`…`p9.js`). The generated `src/js.rs` it inspected (`051d7c3b`) offers JSON codec helpers,
  `sort`, `utf16_string`, number output, but not these operations.
- **Category**: missing feature.
- **Interpretation**: rust-anything's earlier ports (Prettier, Fuse.js, vercel/ms, x18n) each needed
  parts of the same layer; `docs/pitfalls.md` already records lessons for number formatting (zmij) and
  `.NET` casing that such a layer would encode once.
- **Proposal**: a published runtime crate (e.g. `rust-anything-js`) that `bridge` adds for TS units
  and that the TS guide points to: UTF-16 `JsString` with the `String.prototype` methods and exact
  `GetSubstitution`, `Number::toString`/`parseFloat`/`Number()` coercion, BigInt parse/compare, `Date`
  math (UTC and local with a fixed TZ), `Intl` subsets that are fixed under `en-US`, and error kinds that
  map to the `error_type` the recorder keeps. Seed it from `src/codegen.rs`'s `js.rs` template and
  the demo ports. Files: new crate under `crates/`, `src/codegen.rs` (dependency + re-export),
  `skills/rust-anything/languages/typescript.md`.

### F8. Generated and held-out inputs made the port's scope "all of V8" (input shaping)
- **When**: 23:18:51–23:19:00 (`03401ee6`, `9f16ef67`), 23:34:58–23:36:33 (`77acd650`…`6d68be7d`).
- **Observation**: the adapter types mask patterns and separators as `string`; the generator fills
  them from its pool (emoji, Greek, paths) and the held-out step perturbs them, so recorded cases are
  dominated by odd inputs: 946 of 2,630 cases threw (`8b532d5c`), many with V8 `SyntaxError: Invalid
  regular expression` messages. With `--messages` (the agent's choice) the port must reproduce V8's
  regex parse errors on random strings. The agent read `src/fuzz.rs` (`change_char`, `perturb_value`,
  `from_generator`) and `src/harness.rs` (`generate_cases_salted`, `args_for`, `shaped`, `STRINGS`) twice
  to learn this, across a compaction.
- **Category**: missing feature + unclear docs.
- **Interpretation**: the check is doing its job (a port must match on what the signature allows), but
  the only lever offered is the signature. `fuzz --generator COMMAND` exists (`src/main.rs` ~316); the
  agent did not find whether `record` and `gate`'s held-out step can use the same generator.
- **Proposals**:
  1. Print, after `record`, a per-function summary of what the generator drew (share of throws, top
     error messages): "transform: 41% threw, 312 x SyntaxError Invalid regular expression". That
     surfaces "your inputs mostly test the error path" immediately (`src/harness.rs`, record outcome).
  2. Let one input generator serve `record`, `fuzz` and `gate`'s held-out step, configured once in
     `rust-anything.json` (e.g. `"generator": "node gen.mjs"`), and document it in the TS guide.
  3. A short doc section "what the generator draws for each TS type" (strings pool, numbers incl.
     NaN/±Infinity, unions, objects) so agents do not read `src/harness.rs`/`src/fuzz.rs` (see F5).
  4. In the TS guide, state the trade-off of `--messages`: exact error messages make every throwing
     input a parity target.

### F5 (update)
- Second compaction at 23:30:46 (`4ee94d39`), ~42 minutes into the session; after it the agent
  re-read rust-anything's generator source (F8). Context is going to V8 source and maskito source as
  well as rust-anything's, so not all of it is rust-anything's to fix.

## 3. What worked well
- `SKILL.md` and `languages/typescript.md` gave the agent a plan in two reads (22:48:41–22:49:16); its
  task list (analyze → adapter/bridge/record → port → gate/bench → docs) follows the skill's order.
- `docs/real-world.md` served as a worked example (vercel/ms, Fuse.js) for a library port with an
  adapter.
- `analyze` ran in 0.09 s on 298 files and grouped them into 106 units with a status each (22:53:33).
- `bridge` on the adapter produced a clean scaffold in about a second: 12 exports, none kept in TS,
  `--batch transform:value` accepted (23:04:31). The agent's note: "The scaffold came out clean".
- `record` generated 2,630 cases over 12 functions once the surrogate bug was fixed, with
  `dropped.json` showing nothing dropped and `timed-out.json` empty: the files the agent needed to
  rule things out were there.
- Re-recording after the fix was one command and 1 s: `Recorded 2630 cases (946 threw)` with a per-function count.
- The repository's pitfall discipline transferred: the agent mirrored the Java driver's existing fix
  and proved its regression test fails without the fix, as `docs/pitfalls.md` asks.

## 4. Top improvements (running ranking)
1. A JS runtime crate for TS ports (UTF-16 strings, `String.prototype`, Number/BigInt, Date, errors)
   (F7). ~1,500 hand-written lines before the first maskito function; every TS port needs a subset.
2. Regex support: let a `RegExp` cross as data and ship or name a V8-compatible engine with its known
   divergences (F6). The largest single cost of this port: a sub-agent re-implementing V8's regex.
3. Input shaping: one generator shared by `record`/`fuzz`/held-out, a post-record summary of what was
   drawn and what threw, and a doc of the generator's choices (F8).
4. Merge the TS recorder's lone-surrogate fix and name file/line/function in recording parse errors (F3).
5. Context cost: compact docs instead of `src/harness.rs` reading; a short STATUS summary (F5).
6. Node version mismatch detection against `engines.node`, and Node version in the recording (F1).
7. Say in `languages/typescript.md` that tsconfig path aliases are resolved by `record` (F4).
8. MCP server availability in cloud sessions / `doctor` (F2).
