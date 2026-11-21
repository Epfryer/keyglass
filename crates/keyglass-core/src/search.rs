use crate::pack::Binding;
use fuzzy_matcher::{skim::SkimMatcherV2, FuzzyMatcher};

const EXACT_TRIGGER_BONUS: i64 = 10_000;

/// Fuzzy search over trigger, command and description. Exact trigger match always wins.
pub fn search(bindings: &[Binding], query: &str, limit: usize) -> Vec<Binding> {
    let q = query.trim();
    if q.is_empty() {
        return bindings.iter().take(limit).cloned().collect();
    }
    let m = SkimMatcherV2::default().ignore_case();
    let mut scored: Vec<(i64, &Binding)> = bindings
        .iter()
        .filter_map(|b| {
            let fuzzy = [Some(b.trigger.as_str()), Some(b.command.as_str()), b.description.as_deref()]
                .into_iter()
                .flatten()
                .filter_map(|field| m.fuzzy_match(field, q))
                .max();
            let exact = b.trigger.eq_ignore_ascii_case(q);
            match (fuzzy, exact) {
                (Some(s), true) => Some((s + EXACT_TRIGGER_BONUS, b)),
                (None, true) => Some((EXACT_TRIGGER_BONUS, b)),
                (Some(s), false) => Some((s, b)),
                (None, false) => None,
            }
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.trigger.cmp(&b.1.trigger)));
    scored.into_iter().take(limit).map(|(_, b)| b.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{BindingKind, Source};

    fn alias(t: &str, c: &str) -> Binding {
        Binding {
            kind: BindingKind::Alias,
            trigger: t.into(),
            command: c.into(),
            description: None,
            category: None,
            source: Source::User,
        }
    }

    fn data() -> Vec<Binding> {
        vec![
            alias("C", "CIRCLE"),
            alias("CO", "COPY"),
            alias("L", "LINE"),
            alias("PL", "PLINE"),
            alias("LA", "LAYER"),
        ]
    }

    #[test]
    fn exact_trigger_ranks_first() {
        let r = search(&data(), "L", 10);
        assert_eq!(r[0].command, "LINE");
    }

    #[test]
    fn matches_command_names() {
        let r = search(&data(), "circle", 10);
        assert_eq!(r[0].trigger, "C");
    }

    #[test]
    fn empty_query_returns_first_n() {
        assert_eq!(search(&data(), "  ", 2).len(), 2);
    }

    #[test]
    fn no_match_returns_empty() {
        assert!(search(&data(), "zzqx", 10).is_empty());
    }
}
