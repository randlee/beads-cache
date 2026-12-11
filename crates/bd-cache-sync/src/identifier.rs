//! ASCII identifier checks that used to live in sc-cron 0.2.0.

/// A Python identifier: an ASCII letter or `_`, then letters, digits, or `_`.
#[must_use]
pub fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|character| character.is_ascii_alphanumeric() || character == '_')
}
