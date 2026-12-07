use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub source: String,
    pub range: String,
}

pub fn wanted(root: &Path) -> Vec<Wanted> {
    let mut out = Vec::new();
    let mut add = |source: &str, range: &str| {
        let range = range.trim();
        if !range.is_empty() && !is_alias(range) {
            out.push(Wanted {
                source: source.to_string(),
                range: range.to_string(),
            });
        }
    };
    if let Ok(text) = std::fs::read_to_string(root.join("package.json"))
        && let Ok(json) =
            serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))
        && let Some(range) = json["engines"]["node"].as_str()
    {
        add("package.json `engines.node`", range);
    }
    for file in [".nvmrc", ".node-version"] {
        if let Ok(text) = std::fs::read_to_string(root.join(file))
            && let Some(line) = text
                .lines()
                .map(|l| l.split('#').next().unwrap_or("").trim())
                .find(|l| !l.is_empty())
        {
            add(&format!("`{file}`"), line);
        }
    }
    for file in ["mise.toml", ".mise.toml"] {
        if let Ok(text) = std::fs::read_to_string(root.join(file))
            && let Ok(doc) = text.parse::<toml_edit::DocumentMut>()
            && let Some(node) = doc.get("tools").and_then(|t| t.get("node"))
        {
            let version = node
                .as_str()
                .map(str::to_string)
                .or_else(|| {
                    node.as_array()
                        .and_then(|a| a.get(0))
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                })
                .or_else(|| {
                    node.as_inline_table()
                        .and_then(|t| t.get("version"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                });
            if let Some(version) = version {
                add(&format!("`{file}` `tools.node`"), &version);
            }
        }
    }
    if let Ok(text) = std::fs::read_to_string(root.join(".tool-versions")) {
        for line in text.lines() {
            let mut words = line.split_whitespace();
            if matches!(words.next(), Some("nodejs" | "node"))
                && let Some(version) = words.next()
            {
                add("`.tool-versions`", version);
                break;
            }
        }
    }
    out
}

fn is_alias(range: &str) -> bool {
    let lower = range.to_ascii_lowercase();
    lower.starts_with("lts")
        || matches!(
            lower.as_str(),
            "node" | "stable" | "latest" | "current" | "system" | "iojs"
        )
}

pub fn parse_version(text: &str) -> Option<[u64; 3]> {
    let parts = partial(text.trim())?;
    (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
}

pub fn satisfies(version: [u64; 3], range: &str) -> Option<bool> {
    let mut any = false;
    for alternative in range.split("||") {
        any |= alternative_holds(version, alternative.trim())?;
    }
    Some(any)
}

fn alternative_holds(v: [u64; 3], text: &str) -> Option<bool> {
    if let Some((low, high)) = text.split_once(" - ") {
        let low = partial(low.trim())?;
        let high = partial(high.trim())?;
        return Some(
            v >= pad(&low)
                && match high.len() {
                    3 => v <= pad(&high),
                    0 => true,
                    _ => v < bump(&high),
                },
        );
    }
    let mut tokens: Vec<String> = Vec::new();
    let mut pending = String::new();
    for word in text.split_whitespace() {
        if word
            .chars()
            .all(|c| matches!(c, '<' | '>' | '=' | '^' | '~'))
        {
            pending.push_str(word);
        } else {
            tokens.push(format!("{pending}{word}"));
            pending.clear();
        }
    }
    if !pending.is_empty() {
        return None;
    }
    let mut holds = true;
    for token in &tokens {
        holds &= comparator_holds(v, token)?;
    }
    Some(holds)
}

fn comparator_holds(v: [u64; 3], token: &str) -> Option<bool> {
    let split = token
        .find(|c: char| !matches!(c, '<' | '>' | '=' | '^' | '~'))
        .unwrap_or(token.len());
    let (op, rest) = token.split_at(split);
    let p = partial(rest)?;
    let low = pad(&p);
    Some(match op {
        ">=" => v >= low,
        ">" if p.len() == 3 => v > low,
        ">" => !p.is_empty() && v >= bump(&p),
        "<" => !p.is_empty() && v < low,
        "<=" if p.len() == 3 => v <= low,
        "<=" => p.is_empty() || v < bump(&p),
        "" | "=" if p.len() == 3 => v == low,
        "" | "=" => p.is_empty() || (v >= low && v < bump(&p)),
        "~" | "~>" => p.is_empty() || (v >= low && v < bump(&p[..p.len().min(2)])),
        "^" => {
            if p.is_empty() {
                true
            } else {
                let keep = p
                    .iter()
                    .position(|&n| n != 0)
                    .map_or(p.len(), |i| i + 1)
                    .min(p.len());
                v >= low && v < bump(&p[..keep])
            }
        }
        _ => return None,
    })
}

fn partial(text: &str) -> Option<Vec<u64>> {
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    let text = text.split(['-', '+']).next().unwrap_or(text);
    let mut parts = Vec::new();
    if text.is_empty() {
        return Some(parts);
    }
    for part in text.split('.') {
        if matches!(part, "x" | "X" | "*") {
            break;
        }
        parts.push(part.parse().ok()?);
        if parts.len() == 3 {
            break;
        }
    }
    Some(parts)
}

fn pad(p: &[u64]) -> [u64; 3] {
    [
        p.first().copied().unwrap_or(0),
        p.get(1).copied().unwrap_or(0),
        p.get(2).copied().unwrap_or(0),
    ]
}

fn bump(p: &[u64]) -> [u64; 3] {
    let mut out = pad(p);
    match p.len() {
        0 => out = [u64::MAX; 3],
        n => {
            out[n - 1] += 1;
            for slot in out.iter_mut().skip(n) {
                *slot = 0;
            }
        }
    }
    out
}

pub fn mismatches(root: &Path, running: &str) -> Vec<String> {
    let Some(version) = parse_version(running) else {
        return Vec::new();
    };
    wanted(root)
        .into_iter()
        .filter_map(|w| match satisfies(version, &w.range) {
            Some(true) => None,
            Some(false) => Some(format!(
                "this machine runs Node {} and {} asks for `{}`: `npm ci` may refuse it, and \
                 `record`, `diff`, `gate` and `bench` would run the original under another Node \
                 than the project's. Switch Node (`nvm use`, `mise use`) before recording",
                running.trim(),
                w.source,
                w.range
            )),
            None => Some(format!(
                "{} asks for Node `{}`, which this check cannot read: compare it with this \
                 machine's Node {} by hand",
                w.source,
                w.range,
                running.trim()
            )),
        })
        .collect()
}

pub fn check(root: &Path) -> Vec<String> {
    if wanted(root).is_empty() {
        return Vec::new();
    }
    match crate::doctor::probe("node", &["--version"]) {
        Some(running) => mismatches(root, &running),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds(v: &str, range: &str) -> Option<bool> {
        satisfies(parse_version(v).unwrap(), range)
    }

    #[test]
    fn reads_npm_ranges() {
        assert_eq!(holds("v22.23.5", ">= 24.16.0"), Some(false));
        assert_eq!(holds("v24.16.0", ">= 24.16.0"), Some(true));
        assert_eq!(holds("v24.15.0", ">=24.16"), Some(false));
        assert_eq!(holds("v20.1.0", "^18 || >=20"), Some(true));
        assert_eq!(holds("v19.9.0", "^18 || >=20"), Some(false));
        assert_eq!(holds("v18.20.4", "18.x"), Some(true));
        assert_eq!(holds("v19.0.0", "18.x"), Some(false));
        assert_eq!(holds("v18.20.4", "~18.19"), Some(false));
        assert_eq!(holds("v18.19.9", "~18.19"), Some(true));
        assert_eq!(holds("v21.0.0", "20.1 - 22"), Some(true));
        assert_eq!(holds("v23.0.0", "20.1 - 22"), Some(false));
        assert_eq!(holds("v0.2.9", "^0.2.3"), Some(true));
        assert_eq!(holds("v0.3.0", "^0.2.3"), Some(false));
        assert_eq!(holds("v20.0.0", ">=18 <20"), Some(false));
        assert_eq!(holds("v18.5.0", ">18"), Some(false));
        assert_eq!(holds("v19.1.0", ">18"), Some(true));
        assert_eq!(holds("v19.1.0", ">18.0.0"), Some(true));
        assert_eq!(holds("v24.1.0", "*"), Some(true));
        assert_eq!(holds("v24.1.0", "24"), Some(true));
        assert_eq!(holds("v24.1.0", "v24.1.0"), Some(true));
        assert_eq!(holds("v24.1.1", "24.1.0"), Some(false));
        assert_eq!(holds("v24.1.0", "banana"), None);
    }

    #[test]
    fn reads_every_place_a_version_is_pinned_and_skips_aliases() {
        let root = std::env::temp_dir().join(format!("ra-engines-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("package.json"),
            r#"{"name":"x","engines":{"node":">= 24.16.0"}}"#,
        )
        .unwrap();
        std::fs::write(root.join(".nvmrc"), "# pinned\nv24.16.0\n").unwrap();
        std::fs::write(root.join(".node-version"), "lts/*\n").unwrap();
        std::fs::write(root.join("mise.toml"), "[tools]\nnode = \"24\"\n").unwrap();
        std::fs::write(root.join(".tool-versions"), "python 3.12\nnodejs 22.1.0\n").unwrap();
        let found: Vec<(String, String)> = wanted(&root)
            .into_iter()
            .map(|w| (w.source, w.range))
            .collect();
        let warnings = mismatches(&root, "v22.23.5\n");
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            found,
            [
                ("package.json `engines.node`".into(), ">= 24.16.0".into()),
                ("`.nvmrc`".into(), "v24.16.0".into()),
                ("`mise.toml` `tools.node`".into(), "24".into()),
                ("`.tool-versions`".into(), "22.1.0".into()),
            ]
        );
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert!(
            warnings[0].starts_with(
                "this machine runs Node v22.23.5 and package.json `engines.node` asks for \
                 `>= 24.16.0`"
            ),
            "{}",
            warnings[0]
        );
        assert!(
            warnings[3].contains("`.tool-versions` asks for `22.1.0`"),
            "{}",
            warnings[3]
        );
    }
}
