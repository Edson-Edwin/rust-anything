// The memory Maskito (the adapter bundled with esbuild) and the port take: the peak resident set
// size of a fresh Node process that loads one of them and runs one workload, three processes per
// cell, Node's own memory included. The inputs are bench.mjs's; both sides are first checked to give
// the same results on them.
//
//   node rust/maskito-rs/bench/memory.mjs <maskito checkout>   (after scripts/prepare.sh, TZ=UTC)
//
// Each process runs `node --expose-gc memory.mjs <checkout> --child <side> <workload>`.
import { createRequire } from 'node:module'
import { isDeepStrictEqual } from 'node:util'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { spawnSync } from 'node:child_process'
import os from 'node:os'
import path from 'node:path'
import v8 from 'node:v8'

const [dir, mode, childSide, childWorkload] = process.argv.slice(2)
if (!dir) throw new Error('usage: node rust/maskito-rs/bench/memory.mjs <maskito checkout>')
const root = path.resolve(dir)
const require = createRequire(import.meta.url)
const loadPort = () => require(path.join(root, 'rust/maskito-rs/index.cjs'))
const loadOrig = () => import(pathToFileURL(path.join(root, 'projects/rust-adapter/dist/maskito.mjs')).href)
const MiB = 1024 * 1024

const masks = {
  number: { kind: 'number', params: { thousandSeparator: ' ', decimalSeparator: ',', maximumFractionDigits: 2, prefix: '$ ' } },
  date: { kind: 'date', params: { mode: 'dd/mm/yyyy', separator: '/' } },
  phone: { kind: 'pattern', params: { mask: ['+', '7', ' ', '(', ...Array(3).fill({ source: '\\d' }), ')', ' ', ...Array(3).fill({ source: '\\d' }), '-', { source: '\\d' }, { source: '\\d' }, '-', { source: '\\d' }, { source: '\\d' }] } },
}
const typed = ['1234567,89', '12', '-5000', '$ 123 456', '0,5', '999999999']
const numbers = Array.from({ length: 10000 }, (_, i) => String((i * 7919.13) % 1e7).replace('.', ','))
const pad = n => String(n).padStart(2, '0')
const dates = Array.from({ length: 1000 }, (_, i) => `${pad(1 + i % 28)}${pad(1 + i % 12)}${1950 + i % 80}`)
const phones = Array.from({ length: 1000 }, (_, i) => String(79990000000 + i * 7919))

// A workload runs in full in its own process, and once (`full` false) for the check; it returns
// the results of its last pass. Batches are Maskito in a loop against the port's `TransformBatch`.
const batches = (passes, mask, values) => (lib, rust, full) => {
  const batch = rust ? new lib.TransformBatch(values) : null
  let out
  for (let p = 0; p < (full ? passes : 1); p++) out = rust ? batch.run(mask) : values.map(v => lib.transform(mask, v))
  return out
}
const workloads = [
  ['load', 'Library loaded, no calls', () => []],
  ['single', '100,000 `transform` calls, number mask, one at a time', (lib, rust, full) => {
    const out = []
    for (let i = 0; i < (full ? 100000 : typed.length); i++) out[i % typed.length] = lib.transform(masks.number, typed[i % typed.length])
    return out
  }],
  ['numbers', '10 × 10,000 numbers: loop, `TransformBatch`', batches(10, masks.number, numbers)],
  ['each', '10 × 10,000 numbers: `transformEach`', (lib, rust, full) => {
    let out
    for (let p = 0; p < (full ? 10 : 1); p++) out = lib.transformEach(masks.number, numbers)
    return out
  }],
  ['dates', '200 × 1,000 dates: loop, `TransformBatch`', batches(200, masks.date, dates)],
  ['phones', '200 × 1,000 phone numbers: loop, `TransformBatch`', batches(200, masks.phone, phones)],
]

// One cell's process: loads one side (or nothing) and runs one workload in full. It ends on its
// own rather than through `process.exit`, which can cut off output to a pipe.
const measure = async () => {
  const gc = () => { for (let i = 0; i < 4; i++) globalThis.gc() }
  gc()
  const lib = childSide === 'js' ? await loadOrig() : childSide === 'rust' ? loadPort() : null
  gc()
  if (lib) workloads.find(([name]) => name === childWorkload)[2](lib, childSide === 'rust', true)
  // `maxRSS` is in KiB; the heap is V8's physical size as the workload ends, before any GC.
  console.log(JSON.stringify({
    peak: process.resourceUsage().maxRSS / 1024,
    heap: v8.getHeapStatistics().total_physical_size / MiB,
  }))
}

const sides = [
  ['Maskito', 'js', {}],
  ['Rust', 'rust', {}],
  ['Rust, `MIMALLOC_PURGE_DELAY=0`', 'rust', { MIMALLOC_PURGE_DELAY: '0' }],
]
const spawn = (side, name, env) => {
  const run = spawnSync(process.execPath, ['--expose-gc', fileURLToPath(import.meta.url), root, '--child', side, name], {
    env: { ...process.env, ...env },
    encoding: 'utf8',
  })
  if (run.status !== 0) throw new Error(`${side} ${name}: exit ${run.status}\n${run.stderr}`)
  return JSON.parse(run.stdout.trim().split('\n').pop())
}

const report = async () => {
  const orig = await loadOrig()
  const port = loadPort()
  for (const [, label, run] of workloads) {
    if (!isDeepStrictEqual(run(orig, false, false), run(port, true, false))) throw new Error(`${label}: results differ`)
  }
  // Three rounds, each through every cell, so that a slow drift of the machine reaches every cell.
  const cells = new Map()
  const nothing = []
  for (let round = 0; round < 3; round++) {
    nothing.push(spawn('none', 'load', {}).peak)
    for (const [name] of workloads) {
      sides.forEach(([, side, env], i) => {
        const key = `${name} ${i}`
        if (!cells.has(key)) cells.set(key, [])
        cells.get(key).push(spawn(side, name, env))
      })
    }
  }

  const median = xs => [...xs].sort((a, b) => a - b)[xs.length >> 1]
  const mib = x => x.toFixed(1)
  const cpu = os.cpus()
  const flags = process.env.NODE_OPTIONS ? `"${process.env.NODE_OPTIONS}"` : 'unset'
  console.log(`${cpu[0].model.trim()}, ${cpu.length} logical cores, ${Math.round(os.totalmem() / 2 ** 30)} GiB, Node ${process.version}, NODE_OPTIONS ${flags}, TZ ${process.env.TZ ?? 'unset'}, load ${os.loadavg().map(x => x.toFixed(2)).join(' ')}`)
  console.log(`Node with nothing loaded: ${mib(median(nothing))} MiB at its peak`)
  let spread = 0
  const tables = [
    ['Peak resident set size of the process, MiB (the median of 3 processes)', 'peak'],
    ["V8's heap as the workload ends, MiB (physical size)", 'heap'],
  ]
  for (const [title, field] of tables) {
    console.log(`\n${title}\n`)
    console.log(`| Workload | ${sides.map(([label]) => label).join(' | ')} |`)
    console.log(`| --- |${sides.map(() => ' ---: |').join('')}`)
    for (const [name, label] of workloads) {
      const values = sides.map((_, i) => cells.get(`${name} ${i}`).map(run => run[field]))
      if (field === 'peak') for (const xs of values) spread = Math.max(spread, Math.max(...xs) - Math.min(...xs))
      console.log(`| ${label} | ${values.map(xs => mib(median(xs))).join(' | ')} |`)
    }
  }
  console.log(`\nLargest difference between the 3 processes of a cell: ${mib(spread)} MiB`)
}

await (mode === '--child' ? measure() : report())
