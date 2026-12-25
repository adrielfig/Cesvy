//! Colors code and Markdown in the preview. It does not know each language: it finds what nearly
//! all of them share, which is enough to read a file at a glance.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Token {
    Comment,
    Keyword,
    String,
    Number,
    Bold,
    /// From 1, the largest, to 6.
    Heading(u8),
    /// Code inside Markdown.
    Code,
}

/// A piece of the text, counted in UTF-16 like Windows does.
#[derive(Debug, PartialEq)]
pub struct Span {
    pub start: u32,
    pub length: u32,
    pub token: Token,
}

const KEYWORDS: &str = " abstract and as async await begin bool boolean break byte case catch char \
class const continue def default defer del delete do double echo elif else elseif end enum except \
export extends extern false final finally float fn for foreach from func function global go goto \
if impl implements import in include instanceof int interface is lambda let local long loop match \
mod module mut namespace new nil none not null or override package param pass private process \
protected pub public raise readonly ref return select self set short signed static string struct \
super switch template then this throw trait true try type typedef typeof undefined union unless \
unsafe unsigned until use using var virtual void volatile where while with yield ";

/// Files that use "#" for other things than comments.
const HASH_IS_NOT_COMMENT: [&str; 12] =
    ["rs", "c", "h", "cpp", "hpp", "cs", "css", "scss", "html", "js", "ts", "json"];

pub fn is_markdown(extension: &str) -> bool {
    matches!(extension, "md" | "markdown" | "mdx")
}

/// Files that are prose, or tables, and would only get confusing with colors.
pub fn is_plain(extension: &str) -> bool {
    matches!(extension, "txt" | "log" | "csv" | "tsv" | "srt" | "")
}

/// The text to show and its colors. Markdown loses its marks.
pub fn highlight(text: String, extension: &str) -> (String, Vec<Span>) {
    let (text, found) = match extension {
        _ if is_markdown(extension) => markdown(&text),
        _ if is_plain(extension) => (text, Vec::new()),
        _ => {
            let found = code(&text, extension);
            (text, found)
        }
    };
    // From bytes to UTF-16.
    let (mut byte, mut unit) = (0, 0);
    let mut advance = |to: usize| {
        unit += text[byte..to].encode_utf16().count() as u32;
        byte = to;
        unit
    };
    let spans = found.into_iter().map(|(start, end, token)| {
        let start = advance(start);
        Span { start, length: advance(end) - start, token }
    });
    let spans = spans.collect();
    (text, spans)
}

/// Pieces by byte, in order and not over each other.
type Pieces = Vec<(usize, usize, Token)>;

fn code(text: &str, extension: &str) -> Pieces {
    let hash_is_comment = !HASH_IS_NOT_COMMENT.contains(&extension);
    let dashes_are_comment = matches!(extension, "sql" | "lua" | "hs" | "ada");
    let mut pieces = Vec::new();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let line = rest.find('\n').unwrap_or(rest.len());
        let word = || rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
        let (length, token) = if rest.starts_with("/*") || rest.starts_with("<!--") {
            let close = if c == '/' { "*/" } else { "-->" };
            (rest.find(close).map_or(rest.len(), |end| end + close.len()), Some(Token::Comment))
        } else if rest.starts_with("//")
            || (c == '#' && hash_is_comment)
            || (rest.starts_with("--") && dashes_are_comment)
        {
            (line, Some(Token::Comment))
        } else if matches!(c, '"' | '`') || (c == '\'' && closes_soon(rest)) {
            (string_length(rest, c), Some(Token::String))
        } else if c.is_ascii_digit() {
            (word(), Some(Token::Number))
        } else if c.is_alphabetic() || c == '_' {
            let length = word();
            let is_keyword = KEYWORDS.contains(&format!(" {} ", &rest[..length]));
            (length, is_keyword.then_some(Token::Keyword))
        } else {
            (c.len_utf8(), None)
        };
        if let Some(token) = token {
            pieces.push((at, at + length, token));
        }
        at += length;
    }
    pieces
}

/// An apostrophe can also be part of a word, or a lifetime in Rust.
fn closes_soon(rest: &str) -> bool {
    let line = rest.lines().next().unwrap_or_default();
    line[1..].contains('\'')
}

fn string_length(rest: &str, quote: char) -> usize {
    let mut escaped = false;
    for (i, c) in rest.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' if quote != '`' => return i,
            _ if c == quote => return i + 1,
            _ => {}
        }
    }
    rest.len()
}

fn markdown(text: &str) -> (String, Pieces) {
    let mut clean = String::with_capacity(text.len());
    let mut pieces = Vec::new();
    let mut in_code = false;
    for line in text.split_inclusive('\n') {
        let start = clean.len();
        let level = line.bytes().take_while(|byte| *byte == b'#').count();
        let bullet = line.trim_start();
        if bullet.starts_with("```") {
            in_code = !in_code;
        } else if in_code {
            clean += line;
            pieces.push((start, clean.len(), Token::Code));
        } else if (1..=6).contains(&level) && line[level..].starts_with(' ') {
            clean += &line[level + 1..];
            pieces.push((start, clean.len(), Token::Heading(level as u8)));
        } else if let Some(quote) = line.strip_prefix('>') {
            clean += quote;
            pieces.push((start, clean.len(), Token::Comment));
        } else if let Some(item) = ["- ", "* ", "+ "].iter().find_map(|m| bullet.strip_prefix(m)) {
            clean += &line[..line.len() - bullet.len()];
            clean += "•  ";
            markdown_line(item, &mut clean, &mut pieces);
        } else {
            markdown_line(line, &mut clean, &mut pieces);
        }
    }
    (clean, pieces)
}

/// Code and bold text inside a line.
fn markdown_line(mut line: &str, clean: &mut String, pieces: &mut Pieces) {
    while let Some((before, mark, token)) = [("`", Token::Code), ("**", Token::Bold)]
        .into_iter()
        .filter_map(|(mark, token)| Some((line.find(mark)?, mark, token)))
        .min_by_key(|(at, ..)| *at)
    {
        let rest = &line[before + mark.len()..];
        let Some(length) = rest.find(mark) else {
            break;
        };
        *clean += &line[..before];
        pieces.push((clean.len(), clean.len() + length, token));
        *clean += &rest[..length];
        line = &rest[length + mark.len()..];
    }
    *clean += line;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(text: &str, extension: &str) -> Vec<(String, Token)> {
        let (text, spans) = highlight(text.into(), extension);
        let units: Vec<u16> = text.encode_utf16().collect();
        spans
            .into_iter()
            .map(|span| {
                let (start, end) = (span.start as usize, (span.start + span.length) as usize);
                (String::from_utf16(&units[start..end]).unwrap(), span.token)
            })
            .collect()
    }

    #[test]
    fn colors_code() {
        let found = pieces("let é😀 = \"a\\\"b\"; // done\nfn x<'a>() { 42 }", "rs");
        let expected = [
            ("let", Token::Keyword),
            ("\"a\\\"b\"", Token::String),
            ("// done", Token::Comment),
            ("fn", Token::Keyword),
            ("42", Token::Number),
        ];
        assert_eq!(found, expected.map(|(text, token)| (text.to_string(), token)));
        assert_eq!(pieces("# note", "py"), [("# note".to_string(), Token::Comment)]);
    }

    #[test]
    fn colors_markdown() {
        let source = "## Title\na **bold** `x`\n- é\n```\nlet\n```\n2 * 3";
        assert_eq!(highlight(source.into(), "md").0, "Title\na bold x\n•  é\nlet\n2 * 3");
        let found = pieces(source, "md");
        let expected = [
            ("Title\n", Token::Heading(2)),
            ("bold", Token::Bold),
            ("x", Token::Code),
            ("let\n", Token::Code),
        ];
        assert_eq!(found, expected.map(|(text, token)| (text.to_string(), token)));
    }

    #[test]
    fn unfinished_code_does_not_break() {
        for text in ["\"", "'", "`é", "/*", "<!--", "\"\\", "**", "`", "é'"] {
            highlight(text.into(), "js");
            highlight(text.into(), "md");
        }
    }
}
