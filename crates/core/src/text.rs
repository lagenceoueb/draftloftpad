//! Traitements du texte : empreinte, en-tête YAML, ressemblance, recherche.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;

use sha2::{Digest, Sha256};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Retire la marque BOM et ramène les fins de ligne Windows à `\n`.
pub(crate) fn normalize(text: &str) -> String {
    text.strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n")
}

/// Empreinte SHA-256 du texte.
pub(crate) fn fingerprint(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Sépare l'en-tête YAML, ligne vide suivante comprise, du corps du texte.
pub(crate) fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    if !text.starts_with("---\n") {
        return (None, text);
    }
    let mut offset = 4;
    for line in text[4..].split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == "---" {
            let end = offset + usize::from(text[offset..].starts_with('\n'));
            return (Some(&text[..end]), &text[end..]);
        }
    }
    (None, text)
}

/// Met à jour les tags d'un en-tête YAML sans toucher aux autres clés.
///
/// Les tags ajoutés dans Obsidian sont gardés. Seuls ceux que l'application
/// avait écrits (`written`) disparaissent s'ils ne sont plus dans `tags`.
pub(crate) fn merge_tags(
    header: Option<&str>,
    written: &[String],
    tags: &[String],
) -> Option<String> {
    let inner: Vec<&str> = header
        .map(|raw| {
            raw.trim_end()
                .trim_start_matches("---\n")
                .trim_end_matches("---")
                .lines()
                .collect()
        })
        .unwrap_or_default();

    let mut others = Vec::new();
    let mut existing = Vec::new();
    let mut in_tags = false;
    for line in inner {
        if let Some(inline) = line.strip_prefix("tags:") {
            in_tags = true;
            let inline = inline.trim().trim_start_matches('[').trim_end_matches(']');
            existing.extend(inline.split(',').map(unquote).filter(|tag| !tag.is_empty()));
        } else if in_tags && line.trim_start().starts_with('-') {
            existing.push(unquote(line.trim_start().trim_start_matches('-')));
        } else {
            in_tags = false;
            others.push(line);
        }
    }

    let written: Vec<String> = written.iter().map(|tag| obsidian_tag(tag)).collect();
    let mut merged: Vec<String> = existing
        .into_iter()
        .filter(|tag| !written.contains(tag))
        .collect();
    for tag in tags.iter().map(|tag| obsidian_tag(tag)) {
        if !merged.contains(&tag) {
            merged.push(tag);
        }
    }

    if merged.is_empty() && others.iter().all(|line| line.trim().is_empty()) {
        return None;
    }
    let mut result = String::from("---\n");
    for line in others {
        let _ = writeln!(result, "{line}");
    }
    if !merged.is_empty() {
        result.push_str("tags:\n");
        for tag in merged {
            let escaped = tag.replace('\\', "\\\\").replace('"', "\\\"");
            let _ = writeln!(result, "  - \"{escaped}\"");
        }
    }
    result.push_str("---\n\n");
    Some(result)
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches(['"', '\''])
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

/// Obsidian refuse les espaces dans un tag.
fn obsidian_tag(tag: &str) -> String {
    tag.split_whitespace().collect::<Vec<_>>().join("-")
}

/// Le tag suit-il la règle ? Comme dans Obsidian, la règle `roman` accepte
/// aussi `roman/chapitre-1`.
pub(crate) fn follows(rule: &str, tag: &str) -> bool {
    fold(tag)
        .strip_prefix(&fold(rule))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Part des lignes communes à deux textes, de 0 à 100.
pub(crate) fn similarity(a: &str, b: &str) -> usize {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    };
    let (a, b) = (lines(a), lines(b));
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 0;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for line in &a {
        *counts.entry(line).or_default() += 1;
    }
    let common = b
        .iter()
        .filter(|line| {
            counts.get_mut(line.as_str()).is_some_and(|count| {
                let found = *count > 0;
                *count = count.saturating_sub(1);
                found
            })
        })
        .count();
    common * 100 / longest
}

/// Texte sans accents ni majuscules, pour la recherche.
pub(crate) fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == '’' { '\'' } else { c })
        .collect()
}

/// Deux tags ou carnets sont-ils les mêmes, aux accents et majuscules près ?
pub(crate) fn same_label(a: &str, b: &str) -> bool {
    fold(a) == fold(b)
}

/// Tags écrits dans le texte, sans répétition.
pub(crate) fn hashtags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for (_, tag) in tag_spans(text) {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// Place et nom des tags du texte, selon les règles d'Obsidian : `#` après un
/// blanc, puis des lettres, chiffres, `_`, `-` ou `/`, dont un non-chiffre.
/// « # Titre » est un titre. Le code et l'en-tête YAML sont ignorés.
fn tag_spans(text: &str) -> Vec<(Range<usize>, String)> {
    let mut spans = Vec::new();
    let mut fence: Option<&str> = None;
    for line in split_frontmatter(text).1.lines() {
        let start = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| start.starts_with(m));
        match (fence, marker) {
            (Some(open), Some(close)) if open == close => fence = None,
            (None, Some(open)) => fence = Some(open),
            _ => {}
        }
        if fence.is_some() || marker.is_some() {
            continue;
        }
        // Une fois sur deux, le morceau entre accents graves est du code.
        for outside in line.split('`').step_by(2) {
            for word in outside.split_whitespace() {
                let Some(rest) = word.strip_prefix('#') else {
                    continue;
                };
                let end = rest
                    .find(|c: char| {
                        !(c.is_alphanumeric() || is_combining_mark(c) || "_-/".contains(c))
                    })
                    .unwrap_or(rest.len());
                let tag: String = rest[..end].trim_end_matches('/').nfc().collect();
                let named = tag.chars().any(|c| !c.is_numeric());
                // `#a#b` n'est pas un tag dans Obsidian.
                if named && !rest[end..].starts_with('#') {
                    // `word` est un morceau de `text`.
                    let at = word.as_ptr().addr() - text.as_ptr().addr();
                    spans.push((at..at + 1 + end, tag));
                }
            }
        }
    }
    spans
}

/// Nom de tag accepté par Obsidian, sans `#` ni espace, ou `None`.
pub(crate) fn valid_tag(input: &str) -> Option<String> {
    let tag: String = obsidian_tag(input.trim().trim_start_matches('#'))
        .nfc()
        .collect();
    (hashtags(&format!("#{tag}")) == [tag.clone()]).then_some(tag)
}

/// Le texte porte-t-il ce tag, ou l'un de ses sous-tags ?
pub(crate) fn has_tag(text: &str, tag: &str) -> bool {
    tag_spans(text).iter().any(|(_, found)| follows(tag, found))
}

/// Écrit le tag à la fin du texte. Dans une liste de tâches, il suit la
/// dernière tâche : une ligne de plus n'en serait plus une.
pub(crate) fn with_tag(text: &str, tag: &str) -> String {
    if has_tag(text, tag) {
        return text.to_owned();
    }
    let body = text.trim_end();
    let last = body.lines().next_back().unwrap_or_default();
    let only_tags = !last.is_empty()
        && last
            .split_whitespace()
            .all(|word| word.starts_with('#') && !hashtags(word).is_empty());
    let separator = if body.is_empty() {
        ""
    } else if only_tags || task_progress(body).is_some() {
        " "
    } else {
        "\n\n"
    };
    let tagged = format!("{body}{separator}#{tag}");
    if has_tag(&tagged, tag) {
        tagged
    } else {
        // Un bloc de code resté ouvert avalerait un tag posé à la fin.
        format!("#{tag}\n\n{text}")
    }
}

/// Retire le tag et ses sous-tags. Au milieu d'une phrase, seul le `#` part :
/// le mot en fait partie.
pub(crate) fn without_tag(text: &str, tag: &str) -> String {
    let mut result = text.to_owned();
    for (span, _) in tag_spans(text)
        .into_iter()
        .rev()
        .filter(|(_, found)| follows(tag, found))
    {
        let line_start = result[..span.start].rfind('\n').map_or(0, |at| at + 1);
        let line_end = result[span.end..]
            .find('\n')
            .map_or(result.len(), |at| span.end + at);
        let before = result[line_start..span.start].trim();
        let after = result[span.end..line_end].trim();
        let is_tag = |word: &str| word.starts_with('#') && !hashtags(word).is_empty();
        if !after.split_whitespace().all(is_tag) {
            result.replace_range(span.start..=span.start, "");
        } else if before.is_empty() && after.is_empty() {
            // La ligne ne portait que ce tag : elle part, blancs compris.
            let head = result[..line_start].trim_end().len();
            let tail = result[line_end..].trim_start_matches('\n').to_owned();
            result.truncate(head);
            if !tail.is_empty() {
                if head > 0 {
                    result.push_str("\n\n");
                }
                result.push_str(&tail);
            }
        } else {
            let from = result[line_start..span.start].trim_end().len() + line_start;
            // Une tâche vide garde l'espace après sa case.
            let gap = if before.is_empty() || !before.ends_with(']') {
                ""
            } else {
                " "
            };
            result.replace_range(from..span.end, gap);
        }
    }
    result
}

/// Nombre de tâches faites et total, si le texte est une liste de tâches.
///
/// Reprend la règle de Quillpad : chaque ligne non vide est une case à cocher.
pub(crate) fn task_progress(text: &str) -> Option<(usize, usize)> {
    let mut done = 0;
    let mut total = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let rest = line
            .trim_start()
            .strip_prefix(['-', '+', '*'])?
            .trim_start()
            .strip_prefix('[')?;
        let mut chars = rest.chars();
        let mark = chars.next()?;
        if !matches!(mark, ' ' | 'x' | 'X') || chars.next() != Some(']') {
            return None;
        }
        total += 1;
        done += usize::from(mark != ' ');
    }
    (total > 0).then_some((done, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(values: &[&str]) -> Vec<String> {
        values.iter().map(|&v| v.to_owned()).collect()
    }

    #[test]
    fn normalizes_windows_files() {
        assert_eq!(normalize("\u{feff}a\r\nb"), "a\nb");
    }

    #[test]
    fn splits_the_header_from_the_body() {
        let (header, body) = split_frontmatter("---\nstatut: brouillon\n---\n\nCorps");
        assert_eq!(header, Some("---\nstatut: brouillon\n---\n\n"));
        assert_eq!(body, "Corps");
        assert_eq!(split_frontmatter("---\nsans fin"), (None, "---\nsans fin"));
        assert_eq!(split_frontmatter("Corps"), (None, "Corps"));
    }

    #[test]
    fn keeps_other_keys_and_tags_added_in_obsidian() {
        let header = "---\nstatut: brouillon\ntags: [ajout, ancien]\ndate: 2026\n---\n\n";
        let merged = merge_tags(Some(header), &tags(&["ancien"]), &tags(&["nouveau roman"]));
        assert_eq!(
            merged.as_deref(),
            Some(
                "---\nstatut: brouillon\ndate: 2026\ntags:\n  - \"ajout\"\n  - \"nouveau-roman\"\n---\n\n"
            )
        );
    }

    #[test]
    fn merged_header_is_stable() {
        let once = merge_tags(None, &[], &tags(&["a", "b"]));
        let twice = merge_tags(once.as_deref(), &tags(&["a", "b"]), &tags(&["a", "b"]));
        assert_eq!(once, twice);
        assert_eq!(merge_tags(once.as_deref(), &tags(&["a", "b"]), &[]), None);
    }

    #[test]
    fn measures_shared_lines() {
        assert_eq!(similarity("a\nb\nc\nd", "a\nb\nc\ne"), 75);
        assert_eq!(similarity("a", "b"), 0);
        assert_eq!(similarity("", ""), 0);
    }

    #[test]
    fn search_ignores_accents_and_case() {
        assert_eq!(fold("L’ÉTÉ"), "l'ete");
    }

    #[test]
    fn finds_tags_in_the_text() {
        let text = "#Étincelle au début\n# Titre\n- [ ] tâche #à-faire, puis #projet/roman.\n\u{23}e\u{301}te\u{301}";
        assert_eq!(
            hashtags(text),
            ["Étincelle", "à-faire", "projet/roman", "été"]
        );
    }

    #[test]
    fn ignores_what_only_looks_like_a_tag() {
        let text = "## Titre\nn#1 #12 a#b https://exemple.fr/#ancre\n`#code` \\#échappé #\n```\n#bloc\n```\n#vrai";
        assert_eq!(hashtags(text), ["vrai"]);
        assert!(hashtags("---\ntitre: #non\n---\ntexte").is_empty());
    }

    #[test]
    fn a_tag_is_written_where_obsidian_reads_it() {
        assert_eq!(with_tag("", "ecriture"), "#ecriture");
        assert_eq!(with_tag("Une idée\n", "ecriture"), "Une idée\n\n#ecriture");
        assert_eq!(
            with_tag("Une idée\n\n#mer", "ecriture"),
            "Une idée\n\n#mer #ecriture"
        );
        assert_eq!(
            with_tag("- [ ] un\n- [x] deux", "ecriture"),
            "- [ ] un\n- [x] deux #ecriture"
        );
        assert_eq!(with_tag("- [ ] ", "ecriture"), "- [ ] #ecriture");
        assert_eq!(with_tag("Déjà #Écriture", "ecriture"), "Déjà #Écriture");
        assert_eq!(with_tag("```\ncode", "ecriture"), "#ecriture\n\n```\ncode");
    }

    #[test]
    fn a_tag_leaves_without_taking_words_away() {
        for text in [
            "",
            "Une idée",
            "Une idée\n\n#mer",
            "- [ ] un\n- [x] deux",
            "- [ ] ",
        ] {
            assert_eq!(without_tag(&with_tag(text, "ecriture"), "ecriture"), text);
        }
        assert_eq!(without_tag("#ecriture\n\nUne idée", "ecriture"), "Une idée");
        assert_eq!(
            without_tag("Avant\n#ecriture\nAprès", "ecriture"),
            "Avant\n\nAprès"
        );
        assert_eq!(
            without_tag("Une idée #ecriture #mer", "ecriture"),
            "Une idée #mer"
        );
        assert_eq!(
            without_tag("L'atelier d' #ecriture commence.", "ecriture"),
            "L'atelier d' ecriture commence."
        );
        assert_eq!(
            without_tag("#ecriture/roman et `#ecriture`", "ecriture"),
            "ecriture/roman et `#ecriture`"
        );
        assert_eq!(without_tag("#ecritures", "ecriture"), "#ecritures");
    }

    #[test]
    fn only_a_name_obsidian_accepts_makes_a_tag() {
        assert_eq!(valid_tag(" #ecriture ").as_deref(), Some("ecriture"));
        assert_eq!(valid_tag("mon roman").as_deref(), Some("mon-roman"));
        assert_eq!(valid_tag("12"), None);
        assert_eq!(valid_tag("a,b"), None);
        assert_eq!(valid_tag(""), None);
    }

    #[test]
    fn recognizes_task_lists() {
        assert_eq!(task_progress("- [x] un\n- [ ] deux\n"), Some((1, 2)));
        assert_eq!(task_progress("- [ ] un\ntexte"), None);
        assert_eq!(task_progress(""), None);
    }
}
