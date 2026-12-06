# Observer log: porting maskito to Rust with rust-anything

An independent observer reads the transcript of the porting session ("Maskito port to Rust") and
records where rust-anything helped and where it got in the way. Target: maskito
(`taiga-family/maskito`, commit `5bb93e4`, v5.6.1): `@maskito/core`, `@maskito/kit`,
`@maskito/phone`. The task given to the porting agent: port with rust-anything, make performance
significantly better, and keep behaviour 100% identical.

Times are UTC on 2026-12-06. Event ids are the first 8 characters of the transcript event uuid.
"Observation" is what the transcript shows; "Interpretation" and "Proposal" are the observer's.

Coverage so far: events from the first (22:48:27) up to `d41412be` (22:52:12).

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
| 22:52:12 | `be7c218d` | Runs kit and phone Jest (result pending at time of writing). |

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

## 3. What worked well
- `SKILL.md` and `languages/typescript.md` gave the agent a plan in two reads (22:48:41–22:49:16); its
  task list (analyze → adapter/bridge/record → port → gate/bench → docs) follows the skill's order.
- `docs/real-world.md` served as a worked example (vercel/ms, Fuse.js) for a library port with an
  adapter.

## 4. Top improvements (running ranking)
1. Detect a Node version mismatch with the project's `engines.node` in `doctor`/`analyze`, and record
   the Node version with the recording (F1). Impact: medium (silent behaviour differences between
   Node versions); frequency: every project with `engine-strict`.
2. Make the MCP server available in cloud sessions, or say clearly in `doctor` that it is not (F2).
