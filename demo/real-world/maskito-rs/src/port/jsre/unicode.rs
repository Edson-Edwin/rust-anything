//! Character data for non-Unicode-mode regular expressions: the
//! case-insensitive `Canonicalize` of ECMA-262 (22.2.2.7.3, the non-Unicode
//! branch), the `\s`, `\w` and line terminator sets, and the identifier
//! tables used by capture group names.

use std::sync::OnceLock;

use super::unicode_tables::{ID_CONTINUE, ID_START};

/// `Canonicalize(rer, ch)` for `rer.[[IgnoreCase]] = true` and
/// `rer.[[Unicode]] = false`: the single-code-unit `toUpperCase` of `ch`,
/// unless that is not exactly one code unit, or it would map a non-ASCII
/// unit to an ASCII one.
#[inline]
pub(super) fn canonicalize(ch: u16) -> u16 {
    if ch < 0x80 {
        return if (0x61..=0x7A).contains(&ch) {
            ch - 0x20
        } else {
            ch
        };
    }
    let Some(c) = char::from_u32(u32::from(ch)) else {
        // Surrogates have no case mapping.
        return ch;
    };
    let mut upper = c.to_uppercase();
    let (Some(u), None) = (upper.next(), upper.next()) else {
        return ch;
    };
    let u = u32::from(u);
    if !(0x80..=0xFFFF).contains(&u) {
        return ch;
    }
    u as u16
}

/// Every code unit whose canonical value differs from itself, with that
/// value, sorted by code unit (`by_unit`) and by canonical value
/// (`by_canon`).
pub(super) struct CaseTable {
    by_unit: Vec<(u16, u16)>,
    by_canon: Vec<(u16, u16)>,
}

pub(super) fn case_table() -> &'static CaseTable {
    static TABLE: OnceLock<CaseTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut by_unit = Vec::new();
        for ch in 0..=0xFFFFu16 {
            let c = canonicalize(ch);
            if c != ch {
                by_unit.push((ch, c));
            }
        }
        let mut by_canon: Vec<(u16, u16)> = by_unit.iter().map(|&(u, c)| (c, u)).collect();
        by_canon.sort_unstable();
        CaseTable { by_unit, by_canon }
    })
}

impl CaseTable {
    /// All code units `x` with `canonicalize(x) == canonicalize(ch)`, `ch`
    /// included, sorted.
    pub(super) fn equivalents(&self, ch: u16) -> Vec<u16> {
        let canon = canonicalize(ch);
        let mut out = vec![canon];
        let start = self.by_canon.partition_point(|&(c, _)| c < canon);
        for &(c, u) in &self.by_canon[start..] {
            if c != canon {
                break;
            }
            out.push(u);
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Closes a set of code units (sorted, disjoint, inclusive ranges) over
    /// case-insensitive equivalence: the result holds every `x` such that
    /// `canonicalize(x) == canonicalize(c)` for some `c` in the set.
    pub(super) fn close_over(&self, ranges: &[(u16, u16)]) -> Vec<(u16, u16)> {
        let contains = |set: &[(u16, u16)], x: u16| -> bool {
            let i = set.partition_point(|&(_, hi)| hi < x);
            i < set.len() && set[i].0 <= x
        };
        // Canonical values of the members that are not their own canonical
        // value. (Canonical values are fixed points, so a member that is its
        // own canonical value is already in the set.)
        let mut images: Vec<u16> = Vec::new();
        for &(u, c) in &self.by_unit {
            if contains(ranges, u) {
                images.push(c);
            }
        }
        images.sort_unstable();
        images.dedup();
        let in_canon = |y: u16| contains(ranges, y) || images.binary_search(&y).is_ok();
        let mut extra: Vec<u16> = images.clone();
        for &(u, c) in &self.by_unit {
            if in_canon(c) {
                extra.push(u);
            }
        }
        let mut all: Vec<(u16, u16)> = ranges.to_vec();
        all.extend(extra.into_iter().map(|x| (x, x)));
        normalize_ranges(&mut all);
        all
    }
}

/// Sorts and merges inclusive ranges in place.
pub(super) fn normalize_ranges(ranges: &mut Vec<(u16, u16)>) {
    ranges.sort_unstable();
    let mut out: Vec<(u16, u16)> = Vec::with_capacity(ranges.len());
    for &(lo, hi) in ranges.iter() {
        if let Some(last) = out.last_mut()
            && u32::from(lo) <= u32::from(last.1) + 1
        {
            if hi > last.1 {
                last.1 = hi;
            }
            continue;
        }
        out.push((lo, hi));
    }
    *ranges = out;
}

/// The complement of sorted, merged ranges within `0..=0xFFFF`.
pub(super) fn negate_ranges(ranges: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let mut out = Vec::with_capacity(ranges.len() + 1);
    let mut next: u32 = 0;
    for &(lo, hi) in ranges {
        if u32::from(lo) > next {
            out.push((next as u16, lo - 1));
        }
        next = u32::from(hi) + 1;
    }
    if next <= 0xFFFF {
        out.push((next as u16, 0xFFFF));
    }
    out
}

/// `\s`: WhiteSpace and LineTerminator code points (all in the BMP).
pub(super) const SPACE_RANGES: &[(u16, u16)] = &[
    (0x0009, 0x000D),
    (0x0020, 0x0020),
    (0x00A0, 0x00A0),
    (0x1680, 0x1680),
    (0x2000, 0x200A),
    (0x2028, 0x2029),
    (0x202F, 0x202F),
    (0x205F, 0x205F),
    (0x3000, 0x3000),
    (0xFEFF, 0xFEFF),
];

/// `\w` without the Unicode flag.
pub(super) const WORD_RANGES: &[(u16, u16)] =
    &[(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)];

/// `\d`.
pub(super) const DIGIT_RANGES: &[(u16, u16)] = &[(0x30, 0x39)];

/// LineTerminator: what `.` excludes and where `^`/`$` match with `m`.
pub(super) const LINE_TERMINATOR_RANGES: &[(u16, u16)] =
    &[(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)];

#[inline]
pub(super) fn is_line_terminator(c: u16) -> bool {
    c == 0x0A || c == 0x0D || c == 0x2028 || c == 0x2029
}

#[inline]
pub(super) fn is_word_char(c: u16) -> bool {
    c < 0x80 && (c as u8 == b'_' || (c as u8).is_ascii_alphanumeric())
}

fn in_table(table: &[(u32, u32)], c: u32) -> bool {
    let i = table.partition_point(|&(_, hi)| hi < c);
    i < table.len() && table[i].0 <= c
}

/// V8's `IsIdentifierStart` (ID_Start, `$`, `_`), for capture group names.
pub(super) fn is_identifier_start(c: u32) -> bool {
    in_table(ID_START, c)
}

/// V8's `IsIdentifierPart` (ID_Continue, `$`, `_`, ZWNJ, ZWJ).
pub(super) fn is_identifier_part(c: u32) -> bool {
    in_table(ID_CONTINUE, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalize_is_idempotent() {
        for ch in 0..=0xFFFFu16 {
            let c = canonicalize(ch);
            assert_eq!(canonicalize(c), c, "{ch:#x}");
        }
    }

    #[test]
    fn canonicalize_rules() {
        assert_eq!(canonicalize(u16::from(b'a')), u16::from(b'A'));
        // LATIN SMALL LETTER LONG S uppercases to ASCII 'S': kept.
        assert_eq!(canonicalize(0x017F), 0x017F);
        // SHARP S uppercases to "SS": kept.
        assert_eq!(canonicalize(0x00DF), 0x00DF);
        // KELVIN SIGN is its own uppercase.
        assert_eq!(canonicalize(0x212A), 0x212A);
        assert_eq!(canonicalize(0x00B5), 0x039C);
    }

    #[test]
    fn close_over_basics() {
        let t = case_table();
        assert_eq!(
            t.close_over(&[(0x61, 0x61)]),
            vec![(0x41, 0x41), (0x61, 0x61)]
        );
        assert_eq!(t.equivalents(0x00B5), vec![0x00B5, 0x039C, 0x03BC]);
        assert_eq!(t.equivalents(0x212A), vec![0x212A]);
    }
}
