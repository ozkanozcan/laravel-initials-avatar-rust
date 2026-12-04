//! Initials from names and email addresses.

use std::fmt::Debug;

/// Turns a name into the initials drawn on the avatar. Implement it to replace the default rules
/// (the `generator` option of `laravolt/avatar`).
pub trait InitialsGenerator: Debug + Send + Sync {
    /// Build at most `length` initials from `name`.
    fn make(&self, name: &str, length: usize, uppercase: bool, ascii: bool, rtl: bool) -> String;
}

/// The default rules of `laravolt/avatar`:
///
/// - an email address turns into its local part with dots read as spaces (`adi.budi@x.com` is `adi budi`),
/// - one word gives its first `length` characters, several words give the first character of each,
/// - `ascii` transliterates to ASCII first, `uppercase` and `rtl` apply last.
///
/// Whitespace is trimmed and runs of whitespace count as one separator.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultGenerator;

impl InitialsGenerator for DefaultGenerator {
    fn make(&self, name: &str, length: usize, uppercase: bool, ascii: bool, rtl: bool) -> String {
        let mut text = if is_email(name.trim()) {
            let local = name.trim().split('@').next().unwrap_or_default();

            local.replace('.', " ")
        } else {
            name.to_owned()
        };

        if ascii {
            text = deunicode::deunicode(&text);
        }

        let words: Vec<&str> = text.split_whitespace().collect();

        let mut initials: String = match words.as_slice() {
            [] => String::new(),
            [word] => word.chars().take(length).collect(),
            _ => words
                .iter()
                .filter_map(|word| word.chars().next())
                .take(length)
                .collect(),
        };

        if uppercase {
            initials = initials.to_uppercase();
        }

        if rtl {
            initials = initials.chars().rev().collect();
        }

        initials
    }
}

/// A pragmatic check for `local@domain.tld`, close to what PHP's `FILTER_VALIDATE_EMAIL` accepts.
fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };

    let local_ok = !local.is_empty()
        && local.len() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+/=?^_`{|}~.-".contains(c));

    let labels: Vec<&str> = domain.split('.').collect();
    let domain_ok = labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });

    local_ok && domain_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(name: &str, length: usize, uppercase: bool, ascii: bool, rtl: bool) -> String {
        DefaultGenerator.make(name, length, uppercase, ascii, rtl)
    }

    #[test]
    fn php_vectors() {
        assert_eq!(make("Bayu Hendra", 2, false, false, false), "BH");
        assert_eq!(make("Fulan", 2, false, false, false), "Fu");
        assert_eq!(make("Fulan Doe", 2, false, false, false), "FD");
        assert_eq!(make("Joe", 4, false, false, false), "Joe");
        assert_eq!(make("Fulan John Doe", 2, false, false, false), "FJ");
        assert_eq!(make("", 2, false, false, false), "");
        assert_eq!(make("Bāyu", 2, false, false, false), "Bā");
        assert_eq!(make("Bāyu", 2, false, true, false), "Ba");
        assert_eq!(make("sabil", 2, true, false, false), "SA");
        assert_eq!(make("Bayu Hendra Winata", 1, false, false, false), "B");
        assert_eq!(make("Bayu Hendra Winata", 3, false, false, false), "BHW");
    }

    #[test]
    fn rtl_reverses() {
        assert_eq!(make("sabil", 2, false, false, true), "as");
        assert_eq!(make("sabil karim", 2, false, false, true), "ks");
        assert_eq!(make("عبدالله عبدالعزيز", 2, false, false, true), "عع");
    }

    #[test]
    fn emails_use_the_local_part() {
        assert_eq!(make("adi.budi@laravolt.com", 2, false, false, false), "ab");
        assert_eq!(make("citra@laravolt.com", 2, false, false, false), "ci");
        assert_eq!(make("DANI@laravolt.com", 2, false, false, false), "DA");
    }

    #[test]
    fn not_an_email_stays_a_name() {
        assert_eq!(make("@laravolt", 2, false, false, false), "@l");
        assert_eq!(make("a@b", 2, false, false, false), "a@");
    }

    #[test]
    fn extra_whitespace_is_ignored() {
        assert_eq!(make("  Joko   Widodo ", 2, false, false, false), "JW");
        assert_eq!(make("   ", 2, false, false, false), "");
    }

    #[test]
    fn unicode_is_counted_in_characters() {
        assert_eq!(make("Özkan Özcan", 2, true, false, false), "ÖÖ");
        assert_eq!(make("çağrı", 3, false, false, false), "çağ");
        assert_eq!(make("İstanbul", 2, false, true, false), "Is");
    }
}
