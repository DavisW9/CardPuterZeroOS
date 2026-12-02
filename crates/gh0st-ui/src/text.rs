//! Word wrap, one copy for every program.

use crate::font::Font;

/// Greedy word wrap of `s` in `f` to `w` pixels. Each `\n` starts a
/// paragraph, and an empty one stays as an empty line. A word wider than
/// the line is left to elide.
pub fn wrap(f: Font, s: &str, w: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if f.measure(&candidate) <= w || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
        }
        lines.push(line);
    }
    lines
}

/// One paragraph wrapped to at most `max` lines: the rest joins the last,
/// which the caller then elides.
pub fn wrap_max(f: Font, s: &str, w: i32, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let next = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if f.measure(&next) > w && !line.is_empty() && lines.len() + 1 < max {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    #[test]
    fn wraps_on_spaces_and_keeps_paragraphs() {
        let t = Theme::default();
        let lines = wrap(t.f.body, "one two three four five six seven", 80);
        assert!(lines.len() > 1);
        assert!(
            lines
                .iter()
                .all(|l| t.f.body.measure(l) <= 80 || !l.contains(' '))
        );
        assert_eq!(wrap(t.f.body, "a\nb", 300), ["a", "b"]);
    }

    #[test]
    fn past_the_most_lines_the_rest_joins_the_last() {
        let t = Theme::default();
        let long = "word ".repeat(40);
        let lines = wrap_max(t.f.small, long.trim(), 100, 3);
        assert_eq!(lines.len(), 3);
        assert!(t.f.small.measure(&lines[2]) > 100);
    }
}
