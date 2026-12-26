//! Fast, zero-dependency syntax highlighting (`egui::text::LayoutJob`) for SQL, JSON, and JS.

use egui::{text::LayoutJob, Color32, FontId, TextFormat};

#[derive(Clone, Copy)]
pub enum SyntaxLang {
    Sql,
    Json,
    Js,
}

struct SyntaxPalette {
    plain: Color32,
    keyword: Color32,
    string: Color32,
    number: Color32,
    comment: Color32,
    param_or_key: Color32,
    punct: Color32,
}

impl SyntaxPalette {
    fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                plain: Color32::from_rgb(226, 232, 240),
                keyword: Color32::from_rgb(96, 165, 250),      // blue
                string: Color32::from_rgb(52, 211, 153),       // emerald
                number: Color32::from_rgb(251, 191, 36),       // amber
                comment: Color32::from_rgb(100, 116, 139),     // muted slate
                param_or_key: Color32::from_rgb(192, 132, 252),// violet
                punct: Color32::from_rgb(148, 163, 184),
            }
        } else {
            Self {
                plain: Color32::from_rgb(15, 23, 42),
                keyword: Color32::from_rgb(37, 99, 235),
                string: Color32::from_rgb(5, 150, 105),
                number: Color32::from_rgb(217, 119, 6),
                comment: Color32::from_rgb(100, 116, 139),
                param_or_key: Color32::from_rgb(124, 58, 237),
                punct: Color32::from_rgb(71, 85, 105),
            }
        }
    }
}

const SQL_KWS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE",
    "TABLE", "VIEW", "INDEX", "ALTER", "DROP", "TRUNCATE", "JOIN", "INNER", "LEFT", "RIGHT",
    "FULL", "OUTER", "CROSS", "ON", "AS", "AND", "OR", "NOT", "IN", "IS", "NULL", "TRUE", "FALSE",
    "ORDER", "BY", "GROUP", "HAVING", "LIMIT", "OFFSET", "DISTINCT", "UNION", "ALL", "CASE",
    "WHEN", "THEN", "ELSE", "END", "EXISTS", "BETWEEN", "LIKE", "ILIKE", "PRIMARY", "KEY",
    "FOREIGN", "REFERENCES", "CONSTRAINT", "DEFAULT", "UNIQUE", "BEGIN", "COMMIT", "ROLLBACK",
    "EXPLAIN", "ANALYZE", "WITH", "RETURNING", "DESC", "ASC", "COUNT", "SUM", "AVG", "MIN", "MAX",
    "COALESCE", "CAST", "SHOW", "PRAGMA", "MATCH", "RETURN",
];

const JS_KWS: &[&str] = &[
    "const", "let", "var", "function", "return", "if", "else", "for", "while", "try", "catch",
    "throw", "new", "typeof", "true", "false", "null", "undefined", "pm", "bapu", "postman",
    "expect", "test", "console", "response", "JSON", "Object", "Array", "String", "Number",
];

pub fn highlight_code(text: &str, lang: SyntaxLang, dark: bool, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let pal = SyntaxPalette::for_mode(dark);
    let font = FontId::monospace(12.5);

    let push = |job: &mut LayoutJob, slice: &str, color: Color32| {
        if !slice.is_empty() {
            job.append(
                slice,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
    };

    match lang {
        SyntaxLang::Sql => tokenize_sql(text, &pal, &mut job, &push),
        SyntaxLang::Json => tokenize_json(text, &pal, &mut job, &push),
        SyntaxLang::Js => tokenize_js(text, &pal, &mut job, &push),
    }

    job
}

fn tokenize_sql(
    text: &str,
    pal: &SyntaxPalette,
    job: &mut LayoutJob,
    push: &impl Fn(&mut LayoutJob, &str, Color32),
) {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0;

    while i < n {
        // Line comment `-- ...`
        if bytes[i] == b'-' && i + 1 < n && bytes[i + 1] == b'-' {
            let start = i;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            push(job, &text[start..i], pal.comment);
            continue;
        }
        // Block comment `/* ... */`
        if bytes[i] == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            push(job, &text[start..i], pal.comment);
            continue;
        }
        // Single-quoted string
        if bytes[i] == b'\'' {
            let start = i;
            i += 1;
            while i < n {
                if bytes[i] == b'\'' {
                    i += 1;
                    if i < n && bytes[i] == b'\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            push(job, &text[start..i], pal.string);
            continue;
        }
        // Named parameter `:param` (not `::cast`) or `${param}`
        if bytes[i] == b':' && i + 1 < n && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_') {
            let is_cast = i > 0 && bytes[i - 1] == b':';
            if !is_cast {
                let start = i;
                i += 1;
                while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                push(job, &text[start..i], pal.param_or_key);
                continue;
            }
        }
        if bytes[i] == b'$' && i + 1 < n && bytes[i + 1] == b'{' {
            let start = i;
            i += 2;
            while i < n && bytes[i] != b'}' {
                i += 1;
            }
            if i < n {
                i += 1;
            }
            push(job, &text[start..i], pal.param_or_key);
            continue;
        }
        // Number
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < n && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            push(job, &text[start..i], pal.number);
            continue;
        }
        // Identifier / keyword
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let upper = word.to_ascii_uppercase();
            if SQL_KWS.contains(&upper.as_str()) {
                push(job, word, pal.keyword);
            } else {
                push(job, word, pal.plain);
            }
            continue;
        }
        // Single UTF-8 char
        let ch = text[i..].chars().next().unwrap_or(' ');
        let len = ch.len_utf8();
        let color = if matches!(ch, '(' | ')' | ',' | ';' | '=' | '<' | '>' | '.' | '*') {
            pal.punct
        } else {
            pal.plain
        };
        push(job, &text[i..i + len], color);
        i += len;
    }
}

fn tokenize_json(
    text: &str,
    pal: &SyntaxPalette,
    job: &mut LayoutJob,
    push: &impl Fn(&mut LayoutJob, &str, Color32),
) {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0;

    while i < n {
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            // Peek ahead for `:` to distinguish JSON property key from string value
            let mut look = i;
            while look < n && bytes[look].is_ascii_whitespace() {
                look += 1;
            }
            let color = if look < n && bytes[look] == b':' {
                pal.param_or_key
            } else {
                pal.string
            };
            push(job, &text[start..i], color);
            continue;
        }
        if bytes[i].is_ascii_digit() || (bytes[i] == b'-' && i + 1 < n && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_digit() || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-')) {
                i += 1;
            }
            push(job, &text[start..i], pal.number);
            continue;
        }
        if bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < n && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let word = &text[start..i];
            let color = if matches!(word, "true" | "false" | "null") {
                pal.keyword
            } else {
                pal.plain
            };
            push(job, word, color);
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        let len = ch.len_utf8();
        let color = if matches!(ch, '{' | '}' | '[' | ']' | ':' | ',') {
            pal.punct
        } else {
            pal.plain
        };
        push(job, &text[i..i + len], color);
        i += len;
    }
}

fn tokenize_js(
    text: &str,
    pal: &SyntaxPalette,
    job: &mut LayoutJob,
    push: &impl Fn(&mut LayoutJob, &str, Color32),
) {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0;

    while i < n {
        if bytes[i] == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            let start = i;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            push(job, &text[start..i], pal.comment);
            continue;
        }
        if bytes[i] == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(n);
            push(job, &text[start..i], pal.comment);
            continue;
        }
        if matches!(bytes[i], b'"' | b'\'' | b'`') {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            push(job, &text[start..i], pal.string);
            continue;
        }
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < n && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            push(job, &text[start..i], pal.number);
            continue;
        }
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' || bytes[i] == b'$' {
            let start = i;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$') {
                i += 1;
            }
            let word = &text[start..i];
            let color = if JS_KWS.contains(&word) {
                pal.keyword
            } else {
                pal.plain
            };
            push(job, word, color);
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        let len = ch.len_utf8();
        push(job, &text[i..i + len], pal.plain);
        i += len;
    }
}
