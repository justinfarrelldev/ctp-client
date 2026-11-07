//! Shared original text-record scanning, never a local game-rule interpreter.

/// Quoted braces are values, not record delimiters.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    /// Original unquoted value or delimiter spelling.
    word: String,
    /// True only for an unquoted syntactic brace.
    delimiter: bool,
    /// Quoted values cannot masquerade as a root field or child-record name.
    quoted: bool,
}

/// Finds an exact record field, not an incidental token in a comment.
pub(in crate::gameplay) fn field<'data>(words: &'data [String], name: &str) -> Option<&'data str> {
    words
        .windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
}

/// Reads balanced top-level database records while ignoring comments/quoted braces.
pub(in crate::gameplay) fn records(text: &str) -> Vec<(String, Vec<String>)> {
    scoped_records(text)
        .into_iter()
        .map(|(name, fields)| {
            (
                name,
                fields.words.into_iter().map(|token| token.word).collect(),
            )
        })
        .collect()
}
/// Lossless scoped field lookup, retaining syntactic versus quoted brace identity.
#[derive(Debug)]
pub(in crate::gameplay) struct RecordFields {
    /// Balanced record interior, with original quote/delimiter metadata intact.
    words: Vec<Token>,
}
impl RecordFields {
    /// A missing field can fall back; a declared malformed field cannot.
    pub(in crate::gameplay) fn declares(&self, key: &str) -> bool {
        root_keys(&self.words, key).next().is_some()
    }
    /// Unique scalar in this exact scope, never another nested record's value.
    pub(in crate::gameplay) fn field(&self, key: &str) -> Option<&str> {
        scalar(&self.words, key)
    }
    /// Unique direct child and scalar, not a sibling/descendant/quoted label.
    pub(in crate::gameplay) fn child_field(&self, child: &str, key: &str) -> Option<&str> {
        let mut matches = root_keys(&self.words, child);
        let index = matches.next()?;
        if matches.next().is_some()
            || !self
                .words
                .get(index.saturating_add(1_usize))
                .is_some_and(|token| token.delimiter && token.word == "{")
        {
            return None;
        }
        let start = index.saturating_add(2_usize);
        let mut depth = 1_u32;
        for (offset, token) in self.words.get(start..)?.iter().enumerate() {
            if token.delimiter {
                match token.word.as_str() {
                    "{" => depth = depth.saturating_add(1_u32),
                    "}" => depth = depth.saturating_sub(1_u32),
                    _ => {}
                }
            }
            if depth == 0_u32 {
                return scalar(self.words.get(start..start.saturating_add(offset))?, key);
            }
        }
        None
    }
}
/// Exact unquoted root-key positions, sharing delimiter-aware depth traversal.
fn root_keys<'words>(
    words: &'words [Token],
    key: &'words str,
) -> impl Iterator<Item = usize> + 'words {
    let mut depth = 0_u32;
    words.iter().enumerate().filter_map(move |(index, token)| {
        if token.delimiter {
            match token.word.as_str() {
                "{" => depth = depth.saturating_add(1_u32),
                "}" => depth = depth.saturating_sub(1_u32),
                _ => {}
            }
            return None;
        }
        (depth == 0_u32 && !token.quoted && token.word == key).then_some(index)
    })
}
/// Malformed/duplicate scoped values remain unknown instead of choosing the first.
fn scalar<'words>(words: &'words [Token], key: &str) -> Option<&'words str> {
    let mut matches = root_keys(words, key);
    let index = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let value = words.get(index.saturating_add(1_usize))?;
    (!value.delimiter && !value.word.is_empty()).then_some(value.word.as_str())
}
/// Balanced top-level records with lossless scoped lookup for nested source data.
pub(in crate::gameplay) fn scoped_records(text: &str) -> Vec<(String, RecordFields)> {
    let tokens = tokenize(text);
    let mut records = Vec::new();
    let mut index = 0_usize;
    while index.saturating_add(1_usize) < tokens.len() {
        let next = &tokens[index.saturating_add(1_usize)];
        if !next.delimiter || next.word != "{" {
            index = index.saturating_add(1_usize);
            continue;
        }
        let name = tokens[index].word.clone();
        index = index.saturating_add(2_usize);
        let start = index;
        let mut depth = 1_u32;
        while index < tokens.len() && depth > 0_u32 {
            let token = &tokens[index];
            match (token.word.as_str(), token.delimiter) {
                ("{", true) => depth = depth.saturating_add(1_u32),
                ("}", true) => depth = depth.saturating_sub(1_u32),
                _ => {}
            }
            index = index.saturating_add(1_usize);
        }
        if depth == 0_u32 {
            records.push((
                name,
                RecordFields {
                    words: tokens[start..index.saturating_sub(1_usize)].to_vec(),
                },
            ));
        }
    }
    records
}

/// Minimal game-database lexer preserving strings and dropping line comments.
fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut comment = false;
    for character in text.chars() {
        if comment {
            if character == '\n' {
                comment = false;
            } else {
                continue;
            }
        }
        if character == '"' {
            quoted = !quoted;
            if !quoted {
                tokens.push(Token {
                    word: core::mem::take(&mut word),
                    delimiter: false,
                    quoted: true,
                });
            }
            continue;
        }
        if !quoted && character == '#' {
            comment = true;
            continue;
        }
        if !quoted && (character.is_whitespace() || matches!(character, '{' | '}')) {
            if !word.is_empty() {
                tokens.push(Token {
                    word: core::mem::take(&mut word),
                    delimiter: false,
                    quoted: false,
                });
            }
            if matches!(character, '{' | '}') {
                tokens.push(Token {
                    word: character.to_string(),
                    delimiter: true,
                    quoted: false,
                });
            }
        } else {
            word.push(character);
        }
    }
    if !word.is_empty() {
        tokens.push(Token {
            word,
            delimiter: false,
            quoted: false,
        });
    }
    tokens
}

/// Pure lexer regressions, with no installed or temporary files.
#[cfg(test)]
mod tests {
    use super::{field, records, scoped_records};

    /// Fields retain quoted braces/labels and never search another child's scope.
    #[test]
    fn scoped_database_fields_preserve_quotes_direct_children_and_duplicate_unknowns() {
        let records = scoped_records(
            r#"UNIT { Description "CargoData" Tip "{" Other { Load BAD } CargoData { Load GOOD Unload QUIET Nested { Load BAD } } SoundMove ROOT } NEXT { CargoData { Load ONE Load TWO } SoundLoad "" } DUP { CargoData { Load ONE } CargoData { Load TWO } }"#,
        );
        assert_eq!(
            records.len(),
            3_usize,
            "quoted brace never eats the next source record"
        );
        let fields = &records[0_usize].1;
        assert_eq!(
            fields.field("Tip"),
            Some("{"),
            "quoted brace is a scalar value"
        );
        assert_eq!(fields.field("SoundMove"), Some("ROOT"), "root scalar");
        assert!(
            !fields.declares("Load"),
            "child fields are not root declarations"
        );
        assert_eq!(
            fields.child_field("CargoData", "Load"),
            Some("GOOD"),
            "not quoted label, sibling or descendant"
        );
        assert_eq!(
            fields.child_field("Other", "Load"),
            Some("BAD"),
            "explicit requested sibling remains separate"
        );
        assert_eq!(
            records[1_usize].1.child_field("CargoData", "Load"),
            None,
            "duplicate scalar is ambiguous"
        );
        assert!(
            records[1_usize].1.declares("SoundLoad"),
            "an explicitly empty field must not fall back"
        );
        assert_eq!(
            records[1_usize].1.field("SoundLoad"),
            None,
            "empty source value is unavailable"
        );
        assert_eq!(
            records[2_usize].1.child_field("CargoData", "Load"),
            None,
            "duplicate child is ambiguous"
        );
    }

    #[test]
    fn quoted_braces_do_not_change_record_depth_or_hide_following_records() {
        let data = records(r#"A { Payload "{" Icon "one" } B { Payload "}" Icon "two" }"#);
        assert_eq!(
            data.len(),
            2_usize,
            "literal braces never consume adjacent records"
        );
        assert_eq!(
            field(&data[0_usize].1, "Payload"),
            Some("{"),
            "literal value preserved"
        );
        assert_eq!(
            field(&data[1_usize].1, "Icon"),
            Some("two"),
            "next record independently parsed"
        );
    }
}
