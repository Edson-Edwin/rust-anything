//! Compiles the parser's AST into a flat program for the backtracking
//! matcher in `vm.rs`.
//!
//! The constructs follow V8's `ToNode` translations (regexp-compiler-tonode.cc):
//! loops clear the captures of their body on every iteration, a body that can
//! match the empty string is checked for an empty iteration once the minimum
//! is reached, a back reference to duplicate names tries every group of that
//! name, and lookbehinds are compiled to read backward. The tree is walked
//! with an explicit work list, so the depth of the pattern is bounded by the
//! heap, not the Rust stack.

use super::parser::{Assertion, Ast, INFINITY, Node, NodeId};
use super::unicode::{case_table, negate_ranges};

/// A register that holds no position.
pub(super) const UNSET: u32 = u32::MAX;

/// "No register" in loop instructions.
pub(super) const NO_REG: u32 = u32::MAX;

/// A set of code units with a bitmap for Latin-1.
#[derive(Clone, Debug)]
pub(super) struct CharSet {
    low: [u64; 4],
    /// Ranges at or above 0x100, sorted and disjoint.
    high: Vec<(u16, u16)>,
    /// All ranges, sorted and disjoint.
    pub(super) ranges: Vec<(u16, u16)>,
}

impl CharSet {
    pub(super) fn new(ranges: Vec<(u16, u16)>) -> CharSet {
        let mut low = [0u64; 4];
        let mut high = Vec::new();
        for &(lo, hi) in &ranges {
            if lo < 0x100 {
                let top = hi.min(0xFF);
                for c in lo..=top {
                    low[usize::from(c >> 6)] |= 1u64 << (c & 63);
                }
            }
            if hi >= 0x100 {
                high.push((lo.max(0x100), hi));
            }
        }
        CharSet { low, high, ranges }
    }

    #[inline]
    pub(super) fn contains(&self, c: u16) -> bool {
        if c < 0x100 {
            return (self.low[usize::from(c >> 6)] >> (c & 63)) & 1 != 0;
        }
        let i = self.high.partition_point(|&(_, hi)| hi < c);
        i < self.high.len() && self.high[i].0 <= c
    }
}

/// Matches one code unit.
#[derive(Clone, Copy, Debug)]
pub(super) enum Unit {
    One(u16),
    Two(u16, u16),
    Set(u32),
    Any,
}

#[derive(Clone, Debug)]
pub(super) enum Inst {
    /// Consumes one unit (backward when `back`).
    Char {
        m: Unit,
        back: bool,
    },
    Assert(Assertion),
    /// `regs[reg] = pos`.
    Save {
        reg: u32,
    },
    /// `regs[from..to] = UNSET`.
    Clear {
        from: u32,
        to: u32,
    },
    /// Continues at `next`; on backtrack resumes at `alt`.
    Fork {
        next: u32,
        alt: u32,
    },
    Jump {
        to: u32,
    },
    /// `regs[reg] = 0`.
    LoopInit {
        reg: u32,
    },
    /// Chooses between the body (at `pc + 1`) and `exit`.
    LoopHead {
        reg: u32,
        min: u32,
        max: u32,
        greedy: bool,
        exit: u32,
    },
    /// Ends an iteration: the empty check, the count, back to `head`.
    LoopTail {
        reg: u32,
        pos_reg: u32,
        min: u32,
        head: u32,
    },
    /// A quantified single-unit matcher.
    Run {
        m: Unit,
        min: u32,
        max: u32,
        greedy: bool,
        back: bool,
    },
    /// A back reference to one group (`back` reads backward).
    BackRef {
        group: u32,
        icase: bool,
        back: bool,
    },
    /// Starts a lookaround; `regs[reg]` and `regs[reg + 1]` hold the stack
    /// height and the position; `end` is the instruction after `LookEnd`.
    LookStart {
        negative: bool,
        reg: u32,
        end: u32,
    },
    /// Ends a lookaround whose body matched; on backtrack past a positive
    /// one, the capture registers `cap_from..cap_to` are cleared.
    LookEnd {
        negative: bool,
        reg: u32,
        cap_from: u32,
        cap_to: u32,
    },
    Match,
}

pub(super) struct Program {
    pub(super) insts: Vec<Inst>,
    pub(super) sets: Vec<CharSet>,
    /// Number of registers; the first `2 * (capture_count + 1)` hold captures.
    pub(super) reg_count: usize,
    pub(super) capture_count: usize,
    /// Units that can start a match (`None` when unknown or every unit).
    pub(super) first: Option<CharSet>,
    /// A match can only start at position 0.
    pub(super) anchored: bool,
}

enum Task {
    Node(NodeId, bool),
    Emit(Inst),
    /// Emits a `Fork` whose `alt` is patched later.
    ForkPending,
    /// Patches the last pending `Fork` to continue here on backtrack.
    PatchFork,
    /// Emits a `Jump` recorded in the alternation's jump list.
    JumpPending(usize),
    /// Patches the jumps of an alternation to here.
    PatchJumps(usize),
    /// Emits `LoopHead` and remembers where it is.
    LoopHead {
        reg: u32,
        min: u32,
        max: u32,
        greedy: bool,
    },
    /// Emits `LoopTail` and patches the matching `LoopHead`'s exit.
    LoopTail {
        reg: u32,
        pos_reg: u32,
        min: u32,
    },
    /// Emits `Fork` around an optional body (`?`), patched by `PatchOptional`.
    OptionalStart {
        greedy: bool,
    },
    PatchOptional,
    LookStart {
        negative: bool,
        reg: u32,
    },
    LookEnd {
        negative: bool,
        reg: u32,
        cap_from: u32,
        cap_to: u32,
    },
}

struct Compiler<'a> {
    ast: &'a Ast,
    insts: Vec<Inst>,
    sets: Vec<CharSet>,
    reg_count: u32,
    pending_forks: Vec<usize>,
    jump_lists: Vec<Vec<usize>>,
    loop_heads: Vec<usize>,
    optionals: Vec<(usize, bool)>,
    looks: Vec<usize>,
}

/// Fails only when the program would not fit the 32-bit indices it uses.
pub(super) fn compile(ast: &Ast) -> Option<Program> {
    let capture_count = ast.capture_count as usize;
    let mut c = Compiler {
        ast,
        insts: Vec::new(),
        sets: Vec::new(),
        reg_count: u32::try_from(2 * (capture_count + 1)).ok()?,
        pending_forks: Vec::new(),
        jump_lists: Vec::new(),
        loop_heads: Vec::new(),
        optionals: Vec::new(),
        looks: Vec::new(),
    };
    let mut tasks = vec![Task::Emit(Inst::Match), Task::Node(ast.root, false)];
    while let Some(task) = tasks.pop() {
        c.run(task, &mut tasks)?;
    }
    u32::try_from(c.insts.len()).ok()?;
    let first = first_units(&c.insts, &c.sets).map(CharSet::new);
    let anchored = is_anchored(&c.insts);
    Some(Program {
        insts: c.insts,
        sets: c.sets,
        reg_count: c.reg_count as usize,
        capture_count,
        first,
        anchored,
    })
}

impl Compiler<'_> {
    fn pc(&self) -> u32 {
        self.insts.len() as u32
    }

    fn new_reg(&mut self, n: u32) -> Option<u32> {
        let r = self.reg_count;
        self.reg_count = self.reg_count.checked_add(n)?;
        Some(r)
    }

    fn unit_for(&mut self, mut ranges: Vec<(u16, u16)>, negated: bool, icase: bool) -> Unit {
        if icase {
            ranges = case_table().close_over(&ranges);
        }
        if negated {
            ranges = negate_ranges(&ranges);
        }
        match ranges.as_slice() {
            [(0, 0xFFFF)] => Unit::Any,
            [(a, b)] if a == b => Unit::One(*a),
            [(a, b), (c, d)] if a == b && c == d => Unit::Two(*a, *c),
            [(a, b)] if u32::from(*b) == u32::from(*a) + 1 => Unit::Two(*a, *b),
            _ => {
                let id = self.sets.len() as u32;
                self.sets.push(CharSet::new(ranges));
                Unit::Set(id)
            }
        }
    }

    fn char_unit(&mut self, c: u16, icase: bool) -> Unit {
        if !icase {
            return Unit::One(c);
        }
        let eq = case_table().equivalents(c);
        match eq.as_slice() {
            [a] => Unit::One(*a),
            [a, b] => Unit::Two(*a, *b),
            _ => self.unit_for(eq.iter().map(|&u| (u, u)).collect(), false, false),
        }
    }

    /// The matcher of a node that consumes exactly one unit.
    fn single_unit(&mut self, id: NodeId) -> Option<Unit> {
        match &self.ast.nodes[id] {
            Node::Char { c, icase } => Some(self.char_unit(*c, *icase)),
            Node::Class {
                ranges,
                negated,
                icase,
            } => {
                let (ranges, negated, icase) = (ranges.clone(), *negated, *icase);
                Some(self.unit_for(ranges, negated, icase))
            }
            _ => None,
        }
    }

    fn run(&mut self, task: Task, tasks: &mut Vec<Task>) -> Option<()> {
        match task {
            Task::Node(id, back) => self.node(id, back, tasks)?,
            Task::Emit(inst) => self.insts.push(inst),
            Task::ForkPending => {
                self.pending_forks.push(self.insts.len());
                let next = self.pc() + 1;
                self.insts.push(Inst::Fork { next, alt: 0 });
            }
            Task::PatchFork => {
                let at = self.pending_forks.pop()?;
                let here = self.pc();
                if let Some(Inst::Fork { alt, .. }) = self.insts.get_mut(at) {
                    *alt = here;
                }
            }
            Task::JumpPending(list) => {
                let at = self.insts.len();
                self.jump_lists.get_mut(list)?.push(at);
                self.insts.push(Inst::Jump { to: 0 });
            }
            Task::PatchJumps(list) => {
                let here = self.pc();
                let jumps = std::mem::take(self.jump_lists.get_mut(list)?);
                for at in jumps {
                    if let Some(Inst::Jump { to }) = self.insts.get_mut(at) {
                        *to = here;
                    }
                }
            }
            Task::LoopHead {
                reg,
                min,
                max,
                greedy,
            } => {
                self.loop_heads.push(self.insts.len());
                self.insts.push(Inst::LoopHead {
                    reg,
                    min,
                    max,
                    greedy,
                    exit: 0,
                });
            }
            Task::LoopTail { reg, pos_reg, min } => {
                let head = self.loop_heads.pop()?;
                self.insts.push(Inst::LoopTail {
                    reg,
                    pos_reg,
                    min,
                    head: head as u32,
                });
                let here = self.pc();
                if let Some(Inst::LoopHead { exit, .. }) = self.insts.get_mut(head) {
                    *exit = here;
                }
            }
            Task::OptionalStart { greedy } => {
                self.optionals.push((self.insts.len(), greedy));
                self.insts.push(Inst::Fork { next: 0, alt: 0 });
            }
            Task::PatchOptional => {
                let (at, greedy) = self.optionals.pop()?;
                let here = self.pc();
                let body = at as u32 + 1;
                if let Some(inst) = self.insts.get_mut(at) {
                    *inst = if greedy {
                        Inst::Fork {
                            next: body,
                            alt: here,
                        }
                    } else {
                        Inst::Fork {
                            next: here,
                            alt: body,
                        }
                    };
                }
            }
            Task::LookStart { negative, reg } => {
                self.looks.push(self.insts.len());
                self.insts.push(Inst::LookStart {
                    negative,
                    reg,
                    end: 0,
                });
            }
            Task::LookEnd {
                negative,
                reg,
                cap_from,
                cap_to,
            } => {
                let start = self.looks.pop()?;
                self.insts.push(Inst::LookEnd {
                    negative,
                    reg,
                    cap_from,
                    cap_to,
                });
                let here = self.pc();
                if let Some(Inst::LookStart { end, .. }) = self.insts.get_mut(start) {
                    *end = here;
                }
            }
        }
        Some(())
    }

    fn node(&mut self, id: NodeId, back: bool, tasks: &mut Vec<Task>) -> Option<()> {
        let ast = self.ast;
        match &ast.nodes[id] {
            Node::Empty => {}
            Node::Char { .. } | Node::Class { .. } => {
                let m = self.single_unit(id)?;
                self.insts.push(Inst::Char { m, back });
            }
            Node::Assert(a) => self.insts.push(Inst::Assert(*a)),
            Node::Seq(items) => {
                // Pushed in reverse so they run in order; a backward sequence
                // matches its last term first.
                if back {
                    for &item in items {
                        tasks.push(Task::Node(item, back));
                    }
                } else {
                    for &item in items.iter().rev() {
                        tasks.push(Task::Node(item, back));
                    }
                }
            }
            Node::Alt(items) => {
                let list = self.jump_lists.len();
                self.jump_lists.push(Vec::new());
                let n = items.len();
                let mut seq: Vec<Task> = Vec::with_capacity(4 * n + 1);
                for (i, &item) in items.iter().enumerate() {
                    if i + 1 < n {
                        seq.push(Task::ForkPending);
                        seq.push(Task::Node(item, back));
                        seq.push(Task::JumpPending(list));
                        seq.push(Task::PatchFork);
                    } else {
                        seq.push(Task::Node(item, back));
                    }
                }
                seq.push(Task::PatchJumps(list));
                tasks.extend(seq.into_iter().rev());
            }
            Node::Capture { index, body } => {
                let start = 2 * *index;
                let end = start + 1;
                let (first, last) = if back { (end, start) } else { (start, end) };
                tasks.push(Task::Emit(Inst::Save { reg: last }));
                tasks.push(Task::Node(*body, back));
                tasks.push(Task::Emit(Inst::Save { reg: first }));
            }
            Node::Group { body } => tasks.push(Task::Node(*body, back)),
            Node::Look {
                body,
                behind,
                negative,
                cap_from,
                cap_count,
            } => {
                let reg = self.new_reg(2)?;
                let cap_from_reg = 2 * (*cap_from + 1);
                let cap_to_reg = cap_from_reg + 2 * *cap_count;
                tasks.push(Task::LookEnd {
                    negative: *negative,
                    reg,
                    cap_from: cap_from_reg,
                    cap_to: cap_to_reg,
                });
                tasks.push(Task::Node(*body, *behind));
                tasks.push(Task::LookStart {
                    negative: *negative,
                    reg,
                });
            }
            Node::BackRef { indices, icase } => {
                for &group in indices.iter().rev() {
                    self.insts.push(Inst::BackRef {
                        group,
                        icase: *icase,
                        back,
                    });
                }
            }
            Node::Quant {
                min,
                max,
                greedy,
                body,
            } => {
                self.quantifier(*min, *max, *greedy, *body, back, tasks)?;
            }
        }
        Some(())
    }

    fn quantifier(
        &mut self,
        min: u32,
        max: u32,
        greedy: bool,
        body: NodeId,
        back: bool,
        tasks: &mut Vec<Task>,
    ) -> Option<()> {
        if max == 0 {
            return Some(());
        }
        let ast = self.ast;
        if let Some(m) = self.single_unit(body) {
            self.insts.push(Inst::Run {
                m,
                min,
                max,
                greedy,
                back,
            });
            return Some(());
        }
        let can_be_empty = ast.min_match[body] == 0;
        let (cap_lo, cap_hi) = ast.caps[body];
        let has_captures = cap_lo <= cap_hi;
        if min == 0 && max == 1 && !can_be_empty {
            tasks.push(Task::PatchOptional);
            tasks.push(Task::Node(body, back));
            tasks.push(Task::OptionalStart { greedy });
            return Some(());
        }
        let needs_counter = min > 0 || max < INFINITY;
        let reg = if needs_counter {
            self.new_reg(1)?
        } else {
            NO_REG
        };
        let pos_reg = if can_be_empty {
            self.new_reg(1)?
        } else {
            NO_REG
        };
        tasks.push(Task::LoopTail { reg, pos_reg, min });
        tasks.push(Task::Node(body, back));
        if can_be_empty {
            tasks.push(Task::Emit(Inst::Save { reg: pos_reg }));
        }
        if has_captures {
            tasks.push(Task::Emit(Inst::Clear {
                from: 2 * cap_lo,
                to: 2 * cap_hi + 2,
            }));
        }
        tasks.push(Task::LoopHead {
            reg,
            min,
            max,
            greedy,
        });
        if needs_counter {
            tasks.push(Task::Emit(Inst::LoopInit { reg }));
        }
        Some(())
    }
}

/// Adds the units a one-unit matcher accepts.
fn add_unit(m: Unit, sets: &[CharSet], out: &mut Vec<(u16, u16)>) -> bool {
    match m {
        Unit::One(c) => out.push((c, c)),
        Unit::Two(a, b) => {
            out.push((a, a));
            out.push((b, b));
        }
        Unit::Set(id) => match sets.get(id as usize) {
            Some(set) => out.extend_from_slice(&set.ranges),
            None => return false,
        },
        Unit::Any => return false,
    }
    true
}

/// The units a match can start with, when every way to a match consumes a
/// unit first (assertions are passed over, which only widens the set).
fn first_units(insts: &[Inst], sets: &[CharSet]) -> Option<Vec<(u16, u16)>> {
    let mut seen = vec![false; insts.len()];
    let mut work = vec![0usize];
    let mut out: Vec<(u16, u16)> = Vec::new();
    while let Some(pc) = work.pop() {
        if pc >= insts.len() || seen[pc] {
            continue;
        }
        seen[pc] = true;
        match &insts[pc] {
            Inst::Char { m, back: false } => {
                if !add_unit(*m, sets, &mut out) {
                    return None;
                }
            }
            Inst::Run {
                m,
                min,
                back: false,
                ..
            } => {
                if !add_unit(*m, sets, &mut out) {
                    return None;
                }
                if *min == 0 {
                    work.push(pc + 1);
                }
            }
            Inst::Assert(_) | Inst::Save { .. } | Inst::Clear { .. } | Inst::LoopInit { .. } => {
                work.push(pc + 1)
            }
            Inst::Fork { next, alt } => {
                work.push(*next as usize);
                work.push(*alt as usize);
            }
            Inst::Jump { to } => work.push(*to as usize),
            Inst::LoopHead { exit, .. } => {
                work.push(pc + 1);
                work.push(*exit as usize);
            }
            Inst::LoopTail { head, .. } => work.push(*head as usize),
            _ => return None,
        }
    }
    let mut ranges = out;
    super::unicode::normalize_ranges(&mut ranges);
    if ranges == [(0, 0xFFFF)] {
        return None;
    }
    Some(ranges)
}

/// Whether every way to a match passes `^` (without `m`) before it consumes
/// anything, so that a match can only start at position 0.
fn is_anchored(insts: &[Inst]) -> bool {
    let mut seen = vec![false; insts.len()];
    let mut work = vec![0usize];
    while let Some(pc) = work.pop() {
        if pc >= insts.len() {
            return false;
        }
        if seen[pc] {
            continue;
        }
        seen[pc] = true;
        match &insts[pc] {
            Inst::Assert(Assertion::StartOfInput) => {}
            Inst::Assert(_) | Inst::Save { .. } | Inst::Clear { .. } | Inst::LoopInit { .. } => {
                work.push(pc + 1)
            }
            Inst::Fork { next, alt } => {
                work.push(*next as usize);
                work.push(*alt as usize);
            }
            Inst::Jump { to } => work.push(*to as usize),
            Inst::LoopHead { exit, .. } => {
                work.push(pc + 1);
                work.push(*exit as usize);
            }
            Inst::LoopTail { head, .. } => work.push(*head as usize),
            _ => return false,
        }
    }
    true
}
