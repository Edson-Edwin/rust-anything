use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value;

const TOP_ERRORS: usize = 3;
const MIN_CASES: usize = 5;
const MESSAGE_CHARS: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorCount {
    pub error: String,
    pub cases: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub name: String,
    pub cases: usize,
    pub threw: usize,
    pub top_errors: Vec<ErrorCount>,
}

pub fn read(crate_dir: &Path) -> Result<Vec<Value>> {
    let path = crate_dir.join(crate::harness::CASES);
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "reading {} (run `rust-anything record {}` first)",
            path.display(),
            crate::app::cli_path(crate_dir)
        )
    })?;
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, line)| crate::harness::parse_recorded(&path, i + 1, line))
        .collect()
}

fn owner(case: &Value) -> (&str, bool) {
    match case["class"].as_str() {
        Some(class) => (class, true),
        None => (case["fn"].as_str().unwrap_or("?"), false),
    }
}

fn thrown(case: &Value) -> Option<String> {
    let error = |v: &Value| -> Option<String> {
        let message = match v.get("error").or_else(|| v.get("panic"))? {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        Some(match v["error_type"].as_str() {
            Some(class) if !message.starts_with(class) => format!("{class}: {message}"),
            _ => message,
        })
    };
    error(case).or_else(|| case["results"].as_array()?.iter().find_map(error))
}

fn cut(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() > MESSAGE_CHARS || line.len() < text.len() {
        let kept: String = line.chars().take(MESSAGE_CHARS).collect();
        format!("{kept}...")
    } else {
        line.to_string()
    }
}

pub fn summaries(cases: &[Value]) -> Vec<Summary> {
    let mut by_name: BTreeMap<&str, (usize, BTreeMap<String, usize>)> = BTreeMap::new();
    for case in cases {
        let (name, _) = owner(case);
        let entry = by_name.entry(name).or_default();
        entry.0 += 1;
        if let Some(error) = thrown(case) {
            *entry.1.entry(cut(&error)).or_default() += 1;
        }
    }
    by_name
        .into_iter()
        .map(|(name, (n, errors))| {
            let threw = errors.values().sum();
            let mut top: Vec<ErrorCount> = errors
                .into_iter()
                .map(|(error, cases)| ErrorCount { error, cases })
                .collect();
            top.sort_by(|a, b| b.cases.cmp(&a.cases).then_with(|| a.error.cmp(&b.error)));
            top.truncate(TOP_ERRORS);
            Summary {
                name: name.to_string(),
                cases: n,
                threw,
                top_errors: top,
            }
        })
        .collect()
}

fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        return "0%".into();
    }
    let share = part as f64 * 100.0 / whole as f64;
    format!("{share:.0}%")
}

pub fn summary_lines(summaries: &[Summary]) -> Vec<String> {
    let mut lines = Vec::new();
    for s in summaries {
        let noun = if s.cases == 1 { "case" } else { "cases" };
        if s.threw == 0 {
            lines.push(format!("  {}: {} {noun}, none threw", s.name, s.cases));
            continue;
        }
        lines.push(format!(
            "  {}: {} {noun}, {} threw ({})",
            s.name,
            s.cases,
            s.threw,
            percent(s.threw, s.cases)
        ));
        for e in &s.top_errors {
            lines.push(format!("    {} x {}", e.cases, e.error));
        }
    }
    lines
}

pub fn throw_warnings(summaries: &[Summary]) -> Vec<String> {
    summaries
        .iter()
        .filter(|s| s.cases >= MIN_CASES && s.threw * 3 > s.cases)
        .map(|s| {
            let most = s
                .top_errors
                .first()
                .map(|e| format!(", most often `{}`", e.error))
                .unwrap_or_default();
            format!(
                "`{}` threw on {} of its {} recorded cases ({}){most}: the generated inputs \
                 probably do not fit its parameters, so its cases mostly check error paths. Give \
                 real inputs with --inputs, narrow the parameter types, or record the original's \
                 own tests with --from-tests",
                s.name,
                s.threw,
                s.cases,
                percent(s.threw, s.cases)
            )
        })
        .collect()
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub args: usize,
    pub results: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub name: String,
    pub kind: &'static str,
    pub cases: usize,
    pub threw: usize,
    pub args: Vec<BTreeMap<String, usize>>,
    pub items: Vec<BTreeMap<String, usize>>,
    pub results: BTreeMap<String, usize>,
    pub errors: BTreeMap<String, usize>,
    pub top_errors: Vec<ErrorCount>,
    pub markers: BTreeMap<String, Placed>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub methods: BTreeMap<String, usize>,
}

fn marker(v: &Value) -> Option<&str> {
    let object = v.as_object()?;
    let (key, _) = object.iter().next()?;
    (object.len() == 1 && key.starts_with('$')).then_some(key.as_str())
}

fn kind(v: &Value) -> String {
    if let Some(m) = marker(v) {
        return m.to_string();
    }
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
    .to_string()
}

fn count_markers(v: &Value, found: &mut BTreeMap<String, usize>) {
    if let Some(m) = marker(v) {
        *found.entry(m.to_string()).or_default() += 1;
    }
    match v {
        Value::Array(items) => items.iter().for_each(|x| count_markers(x, found)),
        Value::Object(fields) => fields.values().for_each(|x| count_markers(x, found)),
        _ => {}
    }
}

fn error_class(v: &Value) -> Option<String> {
    v.get("error").or_else(|| v.get("panic"))?;
    Some(
        v["error_type"]
            .as_str()
            .map_or_else(|| "error".to_string(), str::to_string),
    )
}

pub fn stats(cases: &[Value]) -> Vec<Stats> {
    let summaries: BTreeMap<String, Summary> = summaries(cases)
        .into_iter()
        .map(|s| (s.name.clone(), s))
        .collect();
    let mut by_name: BTreeMap<String, Stats> = BTreeMap::new();
    for case in cases {
        let (name, class) = owner(case);
        let s = by_name.entry(name.to_string()).or_insert_with(|| Stats {
            name: name.to_string(),
            kind: if class { "class" } else { "function" },
            cases: summaries.get(name).map_or(0, |s| s.cases),
            threw: summaries.get(name).map_or(0, |s| s.threw),
            args: Vec::new(),
            items: Vec::new(),
            results: BTreeMap::new(),
            errors: BTreeMap::new(),
            top_errors: summaries
                .get(name)
                .map(|s| s.top_errors.clone())
                .unwrap_or_default(),
            markers: BTreeMap::new(),
            methods: BTreeMap::new(),
        });
        let args = if class { &case["ctor"] } else { &case["args"] };
        let mut in_args = BTreeMap::new();
        let mut in_results = BTreeMap::new();
        for (i, arg) in args.as_array().into_iter().flatten().enumerate() {
            if s.args.len() <= i {
                s.args.resize_with(i + 1, BTreeMap::new);
                s.items.resize_with(i + 1, BTreeMap::new);
            }
            *s.args[i].entry(kind(arg)).or_default() += 1;
            if let Value::Array(items) = arg {
                for item in items {
                    *s.items[i].entry(kind(item)).or_default() += 1;
                }
            }
            count_markers(arg, &mut in_args);
        }
        if let Some(kwargs) = case.get("kwargs") {
            count_markers(kwargs, &mut in_args);
        }
        let results: Vec<&Value> = if class {
            for call in case["calls"].as_array().into_iter().flatten() {
                if let Some(method) = call["method"].as_str() {
                    *s.methods.entry(method.to_string()).or_default() += 1;
                }
                for arg in call["args"].as_array().into_iter().flatten() {
                    count_markers(arg, &mut in_args);
                }
            }
            case["results"].as_array().into_iter().flatten().collect()
        } else {
            vec![case]
        };
        for r in results {
            if let Some(class) = error_class(r) {
                *s.errors.entry(class).or_default() += 1;
            } else if let Some(ok) = r.get("ok") {
                *s.results.entry(kind(ok)).or_default() += 1;
                count_markers(ok, &mut in_results);
            }
        }
        for (m, n) in in_args {
            s.markers.entry(m).or_default().args += n;
        }
        for (m, n) in in_results {
            s.markers.entry(m).or_default().results += n;
        }
    }
    by_name.into_values().collect()
}

fn counted(map: &BTreeMap<String, usize>) -> String {
    let mut pairs: Vec<(&String, &usize)> = map.iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    pairs
        .iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn stats_lines(stats: &[Stats]) -> Vec<String> {
    let mut lines = Vec::new();
    for s in stats {
        let threw = if s.threw == 0 {
            "none threw".to_string()
        } else {
            format!("{} threw ({})", s.threw, percent(s.threw, s.cases))
        };
        lines.push(format!(
            "{} ({}): {} cases, {threw}",
            s.name, s.kind, s.cases
        ));
        let what = if s.kind == "class" {
            "constructor args"
        } else {
            "args"
        };
        for (i, kinds) in s.args.iter().enumerate() {
            lines.push(format!("  {what}[{i}]: {}", counted(kinds)));
            if let Some(items) = s.items.get(i).filter(|m| !m.is_empty()) {
                lines.push(format!("  {what}[{i}] items: {}", counted(items)));
            }
        }
        if !s.methods.is_empty() {
            lines.push(format!("  calls: {}", counted(&s.methods)));
        }
        if !s.results.is_empty() {
            lines.push(format!("  results: {}", counted(&s.results)));
        }
        if !s.errors.is_empty() {
            lines.push(format!("  errors: {}", counted(&s.errors)));
        }
        for e in &s.top_errors {
            lines.push(format!("    {} x {}", e.cases, e.error));
        }
        if !s.markers.is_empty() {
            let markers: Vec<String> = s
                .markers
                .iter()
                .map(|(m, p)| format!("{m} {} in args, {} in results", p.args, p.results))
                .collect();
            lines.push(format!("  markers: {}", markers.join("; ")));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cases() -> Vec<Value> {
        let mut cases = vec![
            json!({"fn": "parse", "args": ["1"], "ok": 1}),
            json!({"fn": "parse", "args": [{"$utf16": [55357]}], "ok": {"$num": "NaN"}}),
            json!({"fn": "parse", "args": [null], "error": "bad input", "error_type": "TypeError"}),
            json!({"fn": "parse", "args": [["a", 2]], "error": "bad input", "error_type": "TypeError"}),
            json!({"fn": "parse", "args": ["x"], "error": "Invalid regular expression: /x(/", "error_type": "SyntaxError"}),
            json!({"fn": "chunk", "args": [[1, 2.5, "a"], 2], "ok": [[1, 2.5], ["a"]]}),
            json!({"class": "Cache", "ctor": [3], "calls": [{"method": "get", "args": ["k"]}, {"method": "set", "args": ["k", {"$bigint": "1"}]}], "results": [{"ok": null}, {"error": "full"}]}),
        ];
        for _ in 0..3 {
            cases.push(json!({"fn": "chunk", "args": [[], 0], "error": "ValueError: size must be positive"}));
        }
        cases
    }

    #[test]
    fn summaries_count_cases_throws_and_the_most_frequent_errors() {
        let s = summaries(&cases());
        let names: Vec<&str> = s.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Cache", "chunk", "parse"]);
        assert_eq!((s[0].cases, s[0].threw), (1, 1));
        assert_eq!(s[0].top_errors[0].error, "full");
        assert_eq!((s[1].cases, s[1].threw), (4, 3));
        assert_eq!(
            s[1].top_errors[0].error,
            "ValueError: size must be positive"
        );
        assert_eq!((s[2].cases, s[2].threw), (5, 3));
        assert_eq!(
            s[2].top_errors,
            [
                ErrorCount {
                    error: "TypeError: bad input".into(),
                    cases: 2
                },
                ErrorCount {
                    error: "SyntaxError: Invalid regular expression: /x(/".into(),
                    cases: 1
                },
            ]
        );
        let lines = summary_lines(&s);
        assert!(
            lines.contains(&"  parse: 5 cases, 3 threw (60%)".to_string()),
            "{lines:?}"
        );
        assert!(
            lines.contains(&"    2 x TypeError: bad input".to_string()),
            "{lines:?}"
        );
    }

    #[test]
    fn a_function_that_throws_on_more_than_a_third_of_its_cases_is_warned_about() {
        let mut s = summaries(&cases());
        let warnings = throw_warnings(&s);
        assert_eq!(
            warnings.len(),
            1,
            "chunk has 4 cases, too few: {warnings:?}"
        );
        assert!(
            warnings[0].starts_with(
                "`parse` threw on 3 of its 5 recorded cases (60%), most often `TypeError: bad input`"
            ),
            "{warnings:?}"
        );
        s[2].threw = 1;
        s[2].cases = 3;
        assert!(throw_warnings(&s).is_empty());
        let third = Summary {
            name: "f".into(),
            cases: 6,
            threw: 2,
            top_errors: Vec::new(),
        };
        assert!(throw_warnings(std::slice::from_ref(&third)).is_empty());
        let over = Summary { threw: 3, ..third };
        assert_eq!(throw_warnings(&[over]).len(), 1);
    }

    #[test]
    fn a_long_or_multiline_error_is_cut() {
        let long = "x".repeat(300);
        let s = summaries(&[json!({"fn": "f", "args": [], "error": long})]);
        assert_eq!(s[0].top_errors[0].error.chars().count(), MESSAGE_CHARS + 3);
        let s = summaries(&[json!({"fn": "f", "args": [], "error": "first\nsecond"})]);
        assert_eq!(s[0].top_errors[0].error, "first...");
    }

    #[test]
    fn stats_count_argument_kinds_items_results_errors_and_markers() {
        let stats = stats(&cases());
        let parse = stats.iter().find(|s| s.name == "parse").unwrap();
        assert_eq!(
            parse.args[0],
            BTreeMap::from([
                ("string".into(), 2),
                ("$utf16".into(), 1),
                ("null".into(), 1),
                ("array".into(), 1),
            ])
        );
        assert_eq!(
            parse.items[0],
            BTreeMap::from([("string".into(), 1), ("integer".into(), 1)])
        );
        assert_eq!(
            parse.results,
            BTreeMap::from([("integer".into(), 1), ("$num".into(), 1)])
        );
        assert_eq!(
            parse.errors,
            BTreeMap::from([("TypeError".into(), 2), ("SyntaxError".into(), 1)])
        );
        assert_eq!(
            parse.markers,
            BTreeMap::from([
                (
                    "$utf16".into(),
                    Placed {
                        args: 1,
                        results: 0
                    }
                ),
                (
                    "$num".into(),
                    Placed {
                        args: 0,
                        results: 1
                    }
                ),
            ])
        );
        let chunk = stats.iter().find(|s| s.name == "chunk").unwrap();
        assert_eq!(
            chunk.items[0],
            BTreeMap::from([
                ("integer".into(), 1),
                ("float".into(), 1),
                ("string".into(), 1)
            ])
        );
        assert_eq!(chunk.errors, BTreeMap::from([("error".into(), 3)]));
        let cache = stats.iter().find(|s| s.name == "Cache").unwrap();
        assert_eq!(cache.kind, "class");
        assert_eq!(
            cache.methods,
            BTreeMap::from([("get".into(), 1), ("set".into(), 1)])
        );
        assert_eq!(
            cache.markers["$bigint"],
            Placed {
                args: 1,
                results: 0
            }
        );
        assert_eq!(cache.results, BTreeMap::from([("null".into(), 1)]));
        let lines = stats_lines(&stats);
        assert!(
            lines.contains(&"  args[0]: string 2, $utf16 1, array 1, null 1".to_string()),
            "{lines:?}"
        );
        assert!(
            lines.contains(
                &"  markers: $num 0 in args, 1 in results; $utf16 1 in args, 0 in results"
                    .to_string()
            ),
            "{lines:?}"
        );
    }
}
