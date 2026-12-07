//! The backtracking matcher. All state lives on the heap: a register file
//! and a stack of frames that hold both choice points and the old values of
//! registers written since (an undo log), so that backtracking restores
//! captures, loop counters and positions exactly.

use super::compiler::{CharSet, Inst, NO_REG, Program, UNSET, Unit};
use super::parser::{Assertion, INFINITY};
use super::unicode::{canonicalize, is_line_terminator, is_word_char};

/// The most frames the backtracking stack may hold. V8 throws
/// "RangeError: Maximum call stack size exceeded" when its backtracking
/// stack (64 MB) runs out; this limit is reached at a comparable depth.
pub(super) const STACK_LIMIT: usize = 1 << 22;

/// The longest input the matcher accepts (positions are 32-bit).
pub(super) const MAX_INPUT: usize = (u32::MAX - 1) as usize;

#[derive(Clone, Copy)]
struct Frame {
    kind: u32,
    a: u32,
    b: u32,
    c: u32,
}

/// Resume at `a` with position `b`.
const F_BRANCH: u32 = 0;
/// `regs[a] = b`.
const F_RESTORE: u32 = 1;
/// A greedy forward run at `c` that can give back units down to `b`;
/// continues at `a`.
const F_GREEDY: u32 = 2;
/// A greedy backward run at `c` that can give back units up to `b`.
const F_GREEDY_BACK: u32 = 3;
/// A lazy run (instruction `a`) at position `b` after `c` units.
const F_LAZY: u32 = 4;
/// The body of a negative lookaround failed: resume at `a` with position `b`.
const F_NEG_LOOK: u32 = 5;
/// `regs[a..b] = UNSET`.
const F_CLEAR: u32 = 6;

/// The stack overflowed (V8: RangeError).
pub(super) struct Overflow;

/// Buffers reused between matches.
#[derive(Default)]
pub(super) struct Scratch {
    regs: Vec<u32>,
    stack: Vec<Frame>,
}

/// Capture positions of a successful match: index 0 is the whole match.
pub(super) type Captures = Vec<Option<(usize, usize)>>;

#[inline]
fn unit_matches(sets: &[CharSet], m: Unit, c: u16) -> bool {
    match m {
        Unit::One(a) => c == a,
        Unit::Two(a, b) => c == a || c == b,
        Unit::Set(id) => sets.get(id as usize).is_some_and(|s| s.contains(c)),
        Unit::Any => true,
    }
}

#[inline]
fn word_at(input: &[u16], i: Option<usize>) -> bool {
    i.and_then(|i| input.get(i))
        .is_some_and(|&c| is_word_char(c))
}

fn assertion_holds(a: Assertion, input: &[u16], pos: usize) -> bool {
    match a {
        Assertion::StartOfInput => pos == 0,
        Assertion::EndOfInput => pos == input.len(),
        Assertion::StartOfLine => {
            pos == 0 || input.get(pos - 1).is_some_and(|&c| is_line_terminator(c))
        }
        Assertion::EndOfLine => input.get(pos).is_none_or(|&c| is_line_terminator(c)),
        Assertion::Boundary | Assertion::NonBoundary => {
            let before = word_at(input, pos.checked_sub(1));
            let after = word_at(input, Some(pos));
            (before != after) == (a == Assertion::Boundary)
        }
    }
}

/// Searches for a match starting at `from` or later (only at `from` when
/// `sticky`).
pub(super) fn search(
    prog: &Program,
    input: &[u16],
    from: usize,
    sticky: bool,
    scratch: &mut Scratch,
) -> Result<Option<Captures>, Overflow> {
    let len = input.len();
    if from > len {
        return Ok(None);
    }
    if len > MAX_INPUT {
        return Err(Overflow);
    }
    scratch.regs.clear();
    scratch.regs.resize(prog.reg_count, UNSET);
    let cap_regs = (2 * (prog.capture_count + 1)).min(prog.reg_count);
    let mut start = from;
    loop {
        if prog.anchored && start > 0 {
            return Ok(None);
        }
        if let Some(first) = &prog.first {
            if sticky {
                if input.get(start).is_none_or(|&c| !first.contains(c)) {
                    return Ok(None);
                }
            } else {
                match input
                    .get(start..)
                    .and_then(|rest| rest.iter().position(|&c| first.contains(c)))
                {
                    Some(skip) => start += skip,
                    None => return Ok(None),
                }
            }
        }
        for r in scratch.regs.iter_mut().take(cap_regs) {
            *r = UNSET;
        }
        if let Some(end) = attempt(prog, input, start, scratch)? {
            let regs = &scratch.regs;
            let mut caps: Captures = Vec::with_capacity(prog.capture_count + 1);
            caps.push(Some((start, end)));
            for i in 1..=prog.capture_count {
                let s = regs.get(2 * i).copied().unwrap_or(UNSET);
                let e = regs.get(2 * i + 1).copied().unwrap_or(UNSET);
                caps.push(if s == UNSET || e == UNSET || s > e {
                    None
                } else {
                    Some((s as usize, e as usize))
                });
            }
            return Ok(Some(caps));
        }
        if sticky || start >= len {
            return Ok(None);
        }
        start += 1;
    }
}

struct Machine<'a> {
    insts: &'a [Inst],
    sets: &'a [CharSet],
    input: &'a [u16],
    regs: &'a mut Vec<u32>,
    stack: &'a mut Vec<Frame>,
}

impl Machine<'_> {
    #[inline]
    fn push(&mut self, kind: u32, a: u32, b: u32, c: u32) -> Result<(), Overflow> {
        if self.stack.len() >= STACK_LIMIT {
            return Err(Overflow);
        }
        self.stack.push(Frame { kind, a, b, c });
        Ok(())
    }

    #[inline]
    fn reg(&self, r: u32) -> u32 {
        self.regs.get(r as usize).copied().unwrap_or(UNSET)
    }

    /// Writes a register, remembering its old value.
    #[inline]
    fn set_reg(&mut self, r: u32, v: u32) -> Result<(), Overflow> {
        let old = self.reg(r);
        if old != v {
            self.push(F_RESTORE, r, old, 0)?;
            if let Some(slot) = self.regs.get_mut(r as usize) {
                *slot = v;
            }
        }
        Ok(())
    }

    fn clear_regs(&mut self, from: u32, to: u32) {
        for r in from..to {
            if let Some(slot) = self.regs.get_mut(r as usize) {
                *slot = UNSET;
            }
        }
    }

    /// Pops frames until one says where to resume.
    fn backtrack(&mut self) -> Option<(usize, u32)> {
        while let Some(f) = self.stack.pop() {
            match f.kind {
                F_BRANCH | F_NEG_LOOK => return Some((f.a as usize, f.b)),
                F_RESTORE => {
                    if let Some(slot) = self.regs.get_mut(f.a as usize) {
                        *slot = f.b;
                    }
                }
                F_CLEAR => self.clear_regs(f.a, f.b),
                F_GREEDY => {
                    let Some(np) = f.c.checked_sub(1) else {
                        continue;
                    };
                    if np > f.b {
                        self.stack.push(Frame { c: np, ..f });
                    }
                    return Some((f.a as usize, np));
                }
                F_GREEDY_BACK => {
                    let np = f.c + 1;
                    if np < f.b {
                        self.stack.push(Frame { c: np, ..f });
                    }
                    return Some((f.a as usize, np));
                }
                F_LAZY => {
                    let Some(&Inst::Run { m, max, back, .. }) = self.insts.get(f.a as usize) else {
                        continue;
                    };
                    let (cur, count) = (f.b as usize, f.c);
                    let next = if back {
                        cur.checked_sub(1).filter(|&i| {
                            self.input
                                .get(i)
                                .is_some_and(|&c| unit_matches(self.sets, m, c))
                        })
                    } else {
                        self.input
                            .get(cur)
                            .filter(|&&c| unit_matches(self.sets, m, c))
                            .map(|_| cur + 1)
                    };
                    if let Some(np) = next {
                        let count = count + 1;
                        if count < max {
                            self.stack.push(Frame {
                                kind: F_LAZY,
                                a: f.a,
                                b: np as u32,
                                c: count,
                            });
                        }
                        return Some((f.a as usize + 1, np as u32));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Undoes frames down to `height` (a negative lookaround whose body
    /// matched).
    fn unwind_to(&mut self, height: usize) {
        while self.stack.len() > height {
            let Some(f) = self.stack.pop() else { break };
            match f.kind {
                F_RESTORE => {
                    if let Some(slot) = self.regs.get_mut(f.a as usize) {
                        *slot = f.b;
                    }
                }
                F_CLEAR => self.clear_regs(f.a, f.b),
                _ => {}
            }
        }
    }

    fn back_ref_matches(&self, group: u32, icase: bool, back: bool, pos: usize) -> Option<usize> {
        let s = self.reg(2 * group);
        let e = self.reg(2 * group + 1);
        if s == UNSET || e == UNSET || s > e {
            return Some(pos);
        }
        let captured = self.input.get(s as usize..e as usize)?;
        let n = captured.len();
        let (from, end) = if back {
            (pos.checked_sub(n)?, pos.checked_sub(n)?)
        } else {
            (pos, pos.checked_add(n)?)
        };
        let here = self.input.get(from..from + n)?;
        let same = if icase {
            captured
                .iter()
                .zip(here)
                .all(|(&a, &b)| a == b || canonicalize(a) == canonicalize(b))
        } else {
            captured == here
        };
        same.then_some(end)
    }
}

/// Runs the program from `start`; returns the end of the match.
fn attempt(
    prog: &Program,
    input: &[u16],
    start: usize,
    scratch: &mut Scratch,
) -> Result<Option<usize>, Overflow> {
    scratch.stack.clear();
    let mut m = Machine {
        insts: &prog.insts,
        sets: &prog.sets,
        input,
        regs: &mut scratch.regs,
        stack: &mut scratch.stack,
    };
    let len = input.len();
    let mut pc: usize = 0;
    let mut pos: usize = start;
    loop {
        let Some(inst) = m.insts.get(pc) else {
            return Ok(None);
        };
        let ok = match *inst {
            Inst::Char { m: unit, back } => {
                if back {
                    match pos.checked_sub(1).and_then(|i| input.get(i)) {
                        Some(&c) if unit_matches(m.sets, unit, c) => {
                            pos -= 1;
                            pc += 1;
                            true
                        }
                        _ => false,
                    }
                } else {
                    match input.get(pos) {
                        Some(&c) if unit_matches(m.sets, unit, c) => {
                            pos += 1;
                            pc += 1;
                            true
                        }
                        _ => false,
                    }
                }
            }
            Inst::Assert(a) => {
                pc += 1;
                assertion_holds(a, input, pos)
            }
            Inst::Save { reg } => {
                m.set_reg(reg, pos as u32)?;
                pc += 1;
                true
            }
            Inst::Clear { from, to } => {
                for r in from..to {
                    if m.reg(r) != UNSET {
                        m.set_reg(r, UNSET)?;
                    }
                }
                pc += 1;
                true
            }
            Inst::Fork { next, alt } => {
                m.push(F_BRANCH, alt, pos as u32, 0)?;
                pc = next as usize;
                true
            }
            Inst::Jump { to } => {
                pc = to as usize;
                true
            }
            Inst::LoopInit { reg } => {
                m.set_reg(reg, 0)?;
                pc += 1;
                true
            }
            Inst::LoopHead {
                reg,
                min,
                max,
                greedy,
                exit,
            } => {
                let count = if reg == NO_REG { 0 } else { m.reg(reg) };
                let body_ok = max >= INFINITY || count < max;
                let exit_ok = count >= min;
                if greedy {
                    if body_ok {
                        if exit_ok {
                            m.push(F_BRANCH, exit, pos as u32, 0)?;
                        }
                        pc += 1;
                        true
                    } else if exit_ok {
                        pc = exit as usize;
                        true
                    } else {
                        false
                    }
                } else if exit_ok {
                    if body_ok {
                        m.push(F_BRANCH, pc as u32 + 1, pos as u32, 0)?;
                    }
                    pc = exit as usize;
                    true
                } else if body_ok {
                    pc += 1;
                    true
                } else {
                    false
                }
            }
            Inst::LoopTail {
                reg,
                pos_reg,
                min,
                head,
            } => {
                let count = if reg == NO_REG { u32::MAX } else { m.reg(reg) };
                if pos_reg != NO_REG && count >= min && m.reg(pos_reg) == pos as u32 {
                    false
                } else {
                    if reg != NO_REG {
                        m.set_reg(reg, count.saturating_add(1))?;
                    }
                    pc = head as usize;
                    true
                }
            }
            Inst::Run {
                m: unit,
                min,
                max,
                greedy,
                back,
            } => {
                let min_n = min as usize;
                let avail = if back { pos } else { len.saturating_sub(pos) };
                if greedy {
                    let limit = if max >= INFINITY {
                        avail
                    } else {
                        avail.min(max as usize)
                    };
                    let mut n = 0;
                    if back {
                        while n < limit
                            && input
                                .get(pos.wrapping_sub(1 + n))
                                .is_some_and(|&c| unit_matches(m.sets, unit, c))
                        {
                            n += 1;
                        }
                    } else {
                        while n < limit
                            && input
                                .get(pos + n)
                                .is_some_and(|&c| unit_matches(m.sets, unit, c))
                        {
                            n += 1;
                        }
                    }
                    if n < min_n {
                        false
                    } else {
                        if n > min_n {
                            if back {
                                m.push(
                                    F_GREEDY_BACK,
                                    pc as u32 + 1,
                                    (pos - min_n) as u32,
                                    (pos - n) as u32,
                                )?;
                            } else {
                                m.push(
                                    F_GREEDY,
                                    pc as u32 + 1,
                                    (pos + min_n) as u32,
                                    (pos + n) as u32,
                                )?;
                            }
                        }
                        pos = if back { pos - n } else { pos + n };
                        pc += 1;
                        true
                    }
                } else if avail < min_n {
                    false
                } else {
                    let ok = if back {
                        (0..min_n).all(|k| {
                            input
                                .get(pos.wrapping_sub(1 + k))
                                .is_some_and(|&c| unit_matches(m.sets, unit, c))
                        })
                    } else {
                        (0..min_n).all(|k| {
                            input
                                .get(pos + k)
                                .is_some_and(|&c| unit_matches(m.sets, unit, c))
                        })
                    };
                    if ok {
                        pos = if back { pos - min_n } else { pos + min_n };
                        if min < max {
                            m.push(F_LAZY, pc as u32, pos as u32, min)?;
                        }
                        pc += 1;
                    }
                    ok
                }
            }
            Inst::BackRef { group, icase, back } => {
                match m.back_ref_matches(group, icase, back, pos) {
                    Some(end) => {
                        pos = end;
                        pc += 1;
                        true
                    }
                    None => false,
                }
            }
            Inst::LookStart { negative, reg, end } => {
                let height = m.stack.len() as u32;
                if let Some(slot) = m.regs.get_mut(reg as usize) {
                    *slot = height;
                }
                if let Some(slot) = m.regs.get_mut(reg as usize + 1) {
                    *slot = pos as u32;
                }
                if negative {
                    m.push(F_NEG_LOOK, end, pos as u32, 0)?;
                }
                pc += 1;
                true
            }
            Inst::LookEnd {
                negative,
                reg,
                cap_from,
                cap_to,
            } => {
                let height = m.reg(reg) as usize;
                if negative {
                    m.unwind_to(height);
                    false
                } else {
                    m.stack.truncate(height);
                    pos = m.reg(reg + 1) as usize;
                    if cap_from < cap_to {
                        m.push(F_CLEAR, cap_from, cap_to, 0)?;
                    }
                    pc += 1;
                    true
                }
            }
            Inst::Match => return Ok(Some(pos)),
        };
        if !ok {
            match m.backtrack() {
                Some((npc, npos)) => {
                    pc = npc;
                    pos = npos as usize;
                }
                None => return Ok(None),
            }
        }
    }
}

impl Scratch {
    /// Whether the buffers are small enough to keep for the next match.
    pub(super) fn is_small(&self) -> bool {
        self.stack.capacity() <= 1 << 16 && self.regs.capacity() <= 1 << 16
    }
}
