/// Classifies a plain text clipboard entry into `color`, `link`, `code`, or `text`.
pub fn classify_text(text: &str) -> &'static str {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return "text";
    }

    if is_color(trimmed) {
        return "color";
    }

    if is_link(trimmed) {
        return "link";
    }

    if is_code(trimmed) {
        return "code";
    }

    "text"
}

pub fn is_color(s: &str) -> bool {
    if s.starts_with('#') {
        let hex = &s[1..];
        let valid_len = matches!(hex.len(), 3 | 4 | 6 | 8);
        return valid_len && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    let lower = s.to_ascii_lowercase();
    if (lower.starts_with("rgb(") || lower.starts_with("rgba(") || lower.starts_with("hsl(") || lower.starts_with("hsla("))
        && lower.ends_with(')')
        && !lower.contains('\n')
        && lower.len() <= 48
    {
        return true;
    }
    false
}

pub fn is_link(s: &str) -> bool {
    if s.contains('\n') || s.contains(' ') {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && s.len() > 10
}

pub fn is_code(s: &str) -> bool {
    // Valid JSON object or array
    if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')) {
        if serde_json::from_str::<serde_json::Value>(s).is_ok() {
            return true;
        }
    }

    let lines: Vec<&str> = s.lines().collect();
    let mut score = 0;

    if lines.len() >= 2 {
        let indented = lines.iter().filter(|l| l.starts_with("  ") || l.starts_with('\t')).count();
        if indented >= 1 {
            score += 2;
        }
    }

    let code_tokens = [
        "fn ", "pub fn ", "function ", "const ", "let ", "var ", "import ", "export ",
        "class ", "struct ", "enum ", "impl ", "interface ", "type ", "return ",
        "SELECT ", " FROM ", " WHERE ", "INSERT INTO ", "UPDATE ", "DELETE FROM ", "CREATE TABLE",
        "#!/", "<?php", "<!DOCTYPE", "<div", "<html", "=>", "::", "&&", "||", "==", "!=",
    ];
    for tok in code_tokens {
        if s.contains(tok) {
            score += 2;
            if score >= 3 {
                return true;
            }
        }
    }

    let sym_count = s.chars().filter(|c| matches!(c, '{' | '}' | ';' | '(' | ')' | '[' | ']')).count();
    if lines.len() >= 2 && sym_count >= 4 {
        score += 2;
    }

    score >= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_color() {
        assert_eq!(classify_text("#3B82F6"), "color");
        assert_eq!(classify_text("#fff"), "color");
        assert_eq!(classify_text("rgba(59, 130, 246, 0.5)"), "color");
        assert_eq!(classify_text("hsl(217, 91%, 60%)"), "color");
        assert_eq!(classify_text("#notacolor"), "text");
    }

    #[test]
    fn test_classify_link() {
        assert_eq!(classify_text("https://sabrogden.github.io/Ditto/"), "link");
        assert_eq!(classify_text("http://localhost:1420"), "link");
        assert_eq!(classify_text("check https://example.com out"), "text");
    }

    #[test]
    fn test_classify_code() {
        assert_eq!(classify_text("{\"name\": \"winclip\", \"version\": 1}"), "code");
        assert_eq!(classify_text("function hello() {\n  return 42;\n}"), "code");
        assert_eq!(classify_text("SELECT id, name FROM clips WHERE is_pinned = 1;"), "code");
    }

    #[test]
    fn test_classify_plain_text() {
        assert_eq!(classify_text("Just a normal sentence copied from an email."), "text");
    }
}
