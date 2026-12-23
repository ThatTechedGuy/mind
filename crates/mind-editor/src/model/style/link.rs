//! What: This file is responsible for the rules of a link address. It gives the address that typed
//! text gives, the addresses that Mind opens in the browser, and the address of a page of Mind.
//! Why: the Mac app and the iPhone app must save the same address for the same typed text, and
//! must open the same addresses. A link must not open a file or run a script.
//! How: typed text with no scheme, such as "example.com", gets "https://". A scheme is the
//! letters before the first ":", when a digit does not come after the ":", thus
//! "localhost:3000" is a host with a port. Mind opens only `http`, `https`, and `mailto` in the
//! browser. A link to a page has the address `mind://page/<uuid>`, which the app opens itself.

use uuid::Uuid;

/// The start of the address of a page. The id of the page comes after it.
const PAGE: &str = "mind://page/";

/// The schemes of the addresses that Mind opens.
const OPENS: [&str; 3] = ["http", "https", "mailto"];

/// The scheme of `address`, such as "https", or `None` when it has no scheme.
fn scheme(address: &str) -> Option<&str> {
    let (scheme, rest) = address.split_once(':')?;
    let mut letters = scheme.chars();
    let valid = letters.next()?.is_ascii_alphabetic()
        && letters.all(|letter| letter.is_ascii_alphanumeric() || "+-.".contains(letter))
        && !rest.starts_with(|next: char| next.is_ascii_digit());
    valid.then_some(scheme)
}

/// The address of the link that the user typed as `typed`, or `None` when `typed` is only
/// space. Text with no scheme gets "https://".
pub fn address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    match (typed.is_empty(), scheme(typed)) {
        (true, _) => None,
        (false, Some(_)) => Some(typed.to_owned()),
        (false, None) => Some(format!("https://{typed}")),
    }
}

/// True when Mind opens `address` in the browser on a click: its scheme is `http`, `https`, or
/// `mailto`.
pub fn opens(address: &str) -> bool {
    scheme(address).is_some_and(|scheme| OPENS.iter().any(|open| open.eq_ignore_ascii_case(scheme)))
}

/// The address of a link to the page `id`.
pub fn page_address(id: Uuid) -> String {
    format!("{PAGE}{id}")
}

/// The id of the page that `address` points to, or `None` when it is not the address of a page.
pub fn page_of(address: &str) -> Option<Uuid> {
    Uuid::try_parse(address.strip_prefix(PAGE)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_adds_https_only_when_no_scheme_and_opens_only_web_and_mail() {
        let cases = [
            ("  example.com ", Some("https://example.com"), true),
            ("localhost:3000/a", Some("https://localhost:3000/a"), true),
            ("HTTP://a.b", Some("HTTP://a.b"), true),
            ("mailto:me@a.b", Some("mailto:me@a.b"), true),
            ("file:///etc/hosts", Some("file:///etc/hosts"), false),
            ("javascript:alert(1)", Some("javascript:alert(1)"), false),
            ("   ", None, false),
        ];
        for (typed, expected, open) in cases {
            let got = address(typed);
            assert_eq!(got.as_deref(), expected, "{typed:?}");
            assert_eq!(got.is_some_and(|got| opens(&got)), open, "{typed:?}");
        }
    }
}
