//! `@maskito/core`: `maskitoTransform`, the processor pipes and the mask model's calibration.

use std::rc::Rc;

use super::err::JsResult;
use super::jstr::{self, S};
use super::rx::{self, Rx};

/// An element's value and selection (`ElementState`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub value: S,
    pub selection: (i64, i64),
}

impl State {
    pub fn new(value: S, from: i64, to: i64) -> Self {
        Self {
            value,
            selection: (from, to),
        }
    }
}

/// What a preprocessor receives and returns: `{elementState, data}`. `maskitoTransform` passes
/// `data: ''` and reads only the element state back, so the port keeps only that.
#[derive(Clone, Debug)]
pub struct PreState {
    pub element_state: State,
}

/// The action a preprocessor runs for; `maskitoTransform` always passes `validation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Validation,
}

pub type Pre = Box<dyn Fn(PreState, Action) -> JsResult<PreState>>;
pub type Post = Box<dyn Fn(State, &State) -> JsResult<State>>;

/// One element of an array mask: a fixed string or a `RegExp`.
#[derive(Clone)]
pub enum Item {
    Fixed(S),
    Re(Rx),
}

/// `MaskitoMaskExpression`.
#[derive(Clone)]
pub enum Expr {
    Re(Rx),
    Pattern(Rc<Vec<Item>>),
}

/// A mask given as a function of the element state.
pub type MaskFn = Box<dyn Fn(&State) -> JsResult<Expr>>;

/// `MaskitoMask`: an expression, or a function of the element state.
pub enum Mask {
    Expr(Expr),
    Fn(MaskFn),
}

/// `Required<MaskitoOptions>` without plugins and overwrite mode, which `maskitoTransform`
/// does not use.
pub struct Options {
    pub mask: Mask,
    pub preprocessors: Vec<Pre>,
    pub postprocessors: Vec<Post>,
}

impl Options {
    pub fn with_mask(mask: Mask) -> Self {
        Self {
            mask,
            preprocessors: Vec::new(),
            postprocessors: Vec::new(),
        }
    }
}

/// The identity processor maskito returns when a processor has nothing to do.
pub fn identity_post() -> Post {
    Box::new(|state, _| Ok(state))
}

pub fn identity_pre() -> Pre {
    Box::new(|state, _| Ok(state))
}

/// `maskitoTransform(state, options)`.
pub fn transform(initial: &State, options: &Options) -> JsResult<State> {
    let mut pre = PreState {
        element_state: initial.clone(),
    };
    for p in &options.preprocessors {
        pre = p(pre, Action::Validation)?;
    }
    let mut state = mask_model(&pre.element_state, &options.mask)?;
    for p in &options.postprocessors {
        state = p(state, initial)?;
    }
    Ok(state)
}

/// `maskitoTransform(value, options)`.
pub fn transform_value(value: &[u16], options: &Options) -> JsResult<S> {
    Ok(transform(&State::new(value.to_vec(), 0, 0), options)?.value)
}

/// `new MaskModel(state, options)`: the calibrated value and selection.
fn mask_model(state: &State, mask: &Mask) -> JsResult<State> {
    let expression = match mask {
        Mask::Expr(e) => e.clone(),
        Mask::Fn(f) => f(state)?,
    };
    calibrate_value_by_mask(state, &expression)
}

/// `calibrateValueByMask(state, mask)` (no initial state).
pub fn calibrate_value_by_mask(state: &State, mask: &Expr) -> JsResult<State> {
    if validate_value_with_mask(&state.value, mask)? {
        return Ok(state.clone());
    }
    Ok(match mask {
        Expr::Pattern(items) => {
            let guessed = guess_valid_value_by_pattern(state, items)?;
            State {
                selection: guessed.selection,
                value: jstr::slice(&guessed.value, 0, items.len() as i64),
            }
        }
        Expr::Re(re) => guess_valid_value_by_reg_exp(state, re)?,
    })
}

/// `mask[i] || ''`.
fn item_at(items: &[Item], i: usize) -> Item {
    match items.get(i) {
        Some(Item::Fixed(s)) if s.is_empty() => Item::Fixed(Vec::new()),
        Some(item) => item.clone(),
        None => Item::Fixed(Vec::new()),
    }
}

/// `char.match(regExp)` as a truth value.
fn char_matches(c: &[u16], re: &Rx) -> JsResult<bool> {
    Ok(rx::str_match(c, re)?.is_some())
}

/// `validateValueWithMask(value, mask)`.
pub fn validate_value_with_mask(value: &[u16], mask: &Expr) -> JsResult<bool> {
    match mask {
        Expr::Pattern(items) => {
            if value.len() != items.len() {
                return Ok(false);
            }
            for (i, c) in jstr::code_points(value).into_iter().enumerate() {
                let ok = match item_at(items, i) {
                    Item::Fixed(f) => c == f.as_slice(),
                    Item::Re(re) => char_matches(c, &re)?,
                };
                if !ok {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Expr::Re(re) => rx::test(re, value),
    }
}

/// `getLeadingFixedCharacters(mask, validated, newCharacter, null)`.
fn leading_fixed_characters(items: &[Item], validated_len: usize, new_char: &[u16]) -> S {
    let mut leading = Vec::new();
    for i in validated_len..items.len() {
        match item_at(items, i) {
            Item::Fixed(c) if c.as_slice() != new_char => leading.extend_from_slice(&c),
            _ => return leading,
        }
    }
    leading
}

/// `guessValidValueByPattern(state, mask, null)`.
fn guess_valid_value_by_pattern(state: &State, items: &[Item]) -> JsResult<State> {
    let mut masked_from: Option<i64> = None;
    let mut masked_to: Option<i64> = None;
    let mut validated: S = Vec::new();
    for (char_index, c) in jstr::code_points(&state.value).into_iter().enumerate() {
        let char_index = char_index as i64;
        let leading = leading_fixed_characters(items, validated.len(), c);
        let new_validated = jstr::cat(&[&validated, &leading]);
        let constraint = item_at(items, new_validated.len());
        if masked_from.is_none() && char_index >= state.selection.0 {
            masked_from = Some(new_validated.len() as i64);
        }
        if masked_to.is_none() && char_index >= state.selection.1 {
            masked_to = Some(new_validated.len() as i64);
        }
        validated = match constraint {
            Item::Fixed(f) => jstr::cat(&[&new_validated, &f]),
            Item::Re(re) => {
                if char_matches(c, &re)? {
                    jstr::cat(&[&new_validated, c])
                } else if leading.starts_with(c) {
                    new_validated
                } else {
                    validated
                }
            }
        };
    }
    let trailing = leading_fixed_characters(items, validated.len(), &[]);
    let with_trailing = jstr::cat(&[&validated, &trailing]);
    let len = validated.len() as i64;
    let value =
        if validate_value_with_mask(&with_trailing, &Expr::Pattern(Rc::new(items.to_vec())))? {
            with_trailing
        } else {
            validated
        };
    Ok(State {
        value,
        selection: (masked_from.unwrap_or(len), masked_to.unwrap_or(len)),
    })
}

/// `guessValidValueByRegExp(state, regExp)`.
fn guess_valid_value_by_reg_exp(state: &State, re: &Rx) -> JsResult<State> {
    let (from, to) = state.selection;
    let mut new_from = from;
    let mut new_to = to;
    let mut validated: S = Vec::new();
    for (i, c) in jstr::code_points(&state.value).into_iter().enumerate() {
        let i = i as i64;
        let possible = jstr::cat(&[&validated, c]);
        if from == i {
            new_from = validated.len() as i64;
        }
        if to == i {
            new_to = validated.len() as i64;
        }
        if rx::str_match(&possible, re)?.is_some() {
            validated = possible;
        }
    }
    let len = validated.len() as i64;
    Ok(State {
        selection: (new_from.min(len), new_to.min(len)),
        value: validated,
    })
}
