//! `document.cookie` (RFC 6265 with the rules of its successor draft that browsers follow).
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{DOCUMENT, Dom, dom, host, missing};

/// What browsers allow for a name with its value, and for the value of one attribute.
const LIMITS: [usize; 2] = [4096, 1024];

#[derive(Clone, Debug, PartialEq)]
pub struct Cookie {
    name: String,
    value: String,
    path: String,
    secure: bool,
    /// In milliseconds since 1970. A cookie without it lasts as long as the page.
    expires: Option<f64>,
}

/// Where a page is, as far as its cookies depend on it.
struct Place<'a> {
    host: &'a str,
    path: &'a str,
    secure: bool,
}

/// The cookie of a text that a page writes at `place`. None if a browser ignores the text.
fn read(text: &str, place: &Place, now: f64) -> Answer<Option<Cookie>> {
    let blank: &[char] = &[' ', '\t'];
    if text.chars().any(|c| c.is_ascii_control() && c != '\t') {
        return Ok(None);
    }
    let mut parts = text.split(';');
    let pair = parts.next().unwrap_or_default();
    let (name, value) = pair.split_once('=').unwrap_or(("", pair));
    let (name, value) = (name.trim_matches(blank), value.trim_matches(blank));
    if name.len() + value.len() == 0 || name.len() + value.len() > LIMITS[0] {
        return Ok(None);
    }
    let mut cookie = Cookie {
        name: name.into(),
        value: value.into(),
        path: default_path(place.path).into(),
        secure: false,
        expires: None,
    };
    let (mut lasts, mut whole_host, mut has_root, mut open) = (None, true, false, false);
    for part in parts {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let value = value.trim_matches(blank);
        if value.len() > LIMITS[1] {
            continue;
        }
        match key.trim_matches(blank).to_ascii_lowercase().as_str() {
            "expires" => cookie.expires = date(value).or(cookie.expires),
            "max-age" => lasts = seconds(value).or(lasts),
            "domain" => {
                let domain = value
                    .strip_prefix('.')
                    .unwrap_or(value)
                    .to_ascii_lowercase();
                if domain.is_empty() {
                    continue;
                }
                whole_host = false;
                if domain != place.host {
                    // Only the public suffix list says which parents may have cookies.
                    return if place.host.ends_with(&format!(".{domain}")) {
                        missing("Document.cookie for a parent domain")
                    } else {
                        Ok(None)
                    };
                }
            }
            "path" => {
                has_root = value == "/";
                cookie.path = if value.starts_with('/') {
                    value
                } else {
                    default_path(place.path)
                }
                .into();
            }
            "secure" => cookie.secure = true,
            // Only a server can set one that scripts do not see.
            "httponly" => return Ok(None),
            "samesite" => open = value.eq_ignore_ascii_case("none"),
            _ => {}
        }
    }
    if let Some(lasts) = lasts {
        cookie.expires = Some(if lasts > 0.0 {
            now + lasts * 1000.0
        } else {
            f64::MIN
        });
    }
    let prefixed = |prefix: &str| {
        let text = if name.is_empty() { value } else { name };
        let start = text.get(..prefix.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    let kept = match cookie.secure {
        true => place.secure,
        false => !open && !prefixed("__Secure-") && !prefixed("__Host-"),
    };
    // A name in the value would look like a real prefix to a server.
    let kept = kept && !(name.is_empty() && (prefixed("__Secure-") || prefixed("__Host-")));
    let kept = kept && (!prefixed("__Host-") || (whole_host && has_root));
    Ok(kept.then_some(cookie))
}

/// RFC 6265, section 5.1.4.
fn default_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(end) if end > 0 && path.starts_with('/') => &path[..end],
        _ => "/",
    }
}
fn covers(path: &str, at: &str) -> bool {
    let rest = at.strip_prefix(path);
    rest.is_some_and(|rest| rest.is_empty() || path.ends_with('/') || rest.starts_with('/'))
}
fn seconds(text: &str) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// A date in milliseconds since 1970 (RFC 6265, section 5.1.1).
fn date(text: &str) -> Option<f64> {
    const MONTHS: &str = "janfebmaraprmayjunjulaugsepoctnovdec";
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    let is_delimiter = |c: char| c.is_ascii() && !c.is_ascii_alphanumeric() && c != ':';
    for token in text.split(is_delimiter).filter(|token| !token.is_empty()) {
        if time.is_none()
            && let Some(found) = clock(token)
        {
            time = Some(found);
        } else if day.is_none()
            && let Some(found) = number(token, 1, 2)
        {
            day = Some(found);
        } else if month.is_none()
            && let Some(at) = token.get(..3).and_then(|start| {
                let start = start.to_ascii_lowercase();
                (0..12).find(|at| MONTHS[at * 3..at * 3 + 3] == start)
            })
        {
            month = Some(at as i64 + 1);
        } else if year.is_none()
            && let Some(found) = number(token, 2, 4)
        {
            year = Some(match found {
                70..=99 => found + 1900,
                0..=69 => found + 2000,
                _ => found,
            });
        }
    }
    let (time, day, month, year) = (time?, day?, month?, year?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=last).contains(&day) || year < 1601 {
        return None;
    }
    // Days since 1970 with years that start in March.
    let (years, months) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = years * 365 + years / 4 - years / 100 + years / 400;
    let days = days + (months * 153 + 2) / 5 + day - 1 - 719_468;
    Some(((days * 86_400 + time) * 1000) as f64)
}
/// The number at the start of a token, if it has as many digits as asked.
fn number(token: &str, least: usize, most: usize) -> Option<i64> {
    let end = token.bytes().take_while(u8::is_ascii_digit).count();
    let digits = (least..=most).contains(&end).then(|| &token[..end]);
    digits.and_then(|digits| digits.parse().ok())
}
/// The seconds of `hh:mm:ss`.
fn clock(token: &str) -> Option<i64> {
    let mut parts = token.splitn(3, ':');
    let (hours, minutes, last) = (parts.next()?, parts.next()?, parts.next()?);
    let whole = |text: &str| number(text, 1, 2).filter(|_| text.len() <= 2);
    let (hours, minutes, seconds) = (whole(hours)?, whole(minutes)?, number(last, 1, 2)?);
    (hours < 24 && minutes < 60 && seconds < 60).then_some(hours * 3600 + minutes * 60 + seconds)
}

impl Dom {
    /// None for a document that has no cookies: one without a window or from no server.
    fn cookie_place(&self, document: u32) -> Option<Place<'_>> {
        let part = |name| self.address.part(name);
        let scheme = part("protocol");
        if document != DOCUMENT || !["http:", "https:"].contains(&scheme) {
            return None;
        }
        let host = part("hostname");
        let is_local = host == "localhost"
            || host.ends_with(".localhost")
            || host.starts_with("127.")
            || host == "[::1]";
        Some(Place {
            host,
            path: part("pathname"),
            secure: scheme == "https:" || is_local,
        })
    }
    fn write_cookie(&mut self, document: u32, text: &str, now: f64) -> Answer<()> {
        let Some(place) = self.cookie_place(document) else {
            return Ok(());
        };
        let secure = place.secure;
        let Some(cookie) = read(text, &place, now)? else {
            return Ok(());
        };
        let is_same = |own: &Cookie| own.name == cookie.name && own.path == cookie.path;
        // A page that is not secure cannot replace a secure cookie.
        let shadows =
            |own: &Cookie| own.secure && own.name == cookie.name && covers(&own.path, &cookie.path);
        if !secure && self.cookies.iter().any(shadows) {
            return Ok(());
        }
        let at = self.cookies.iter().position(is_same);
        let is_over = cookie.expires.is_some_and(|end| end <= now);
        match (at, is_over) {
            (Some(at), true) => drop(self.cookies.remove(at)),
            (Some(at), false) => self.cookies[at] = cookie,
            (None, true) => {}
            (None, false) => self.cookies.push(cookie),
        }
        Ok(())
    }
    fn cookies_at(&self, document: u32, now: f64) -> String {
        let Some(place) = self.cookie_place(document) else {
            return String::new();
        };
        let seen = |own: &&Cookie| {
            covers(&own.path, place.path)
                && (place.secure || !own.secure)
                && own.expires.is_none_or(|end| end > now)
        };
        let mut own: Vec<_> = self.cookies.iter().filter(seen).collect();
        // The longest path goes first, then the oldest cookie.
        own.sort_by_key(|cookie| std::cmp::Reverse(cookie.path.len()));
        let texts = own.iter().map(|cookie| match cookie.name.as_str() {
            "" => cookie.value.clone(),
            name => format!("{name}={}", cookie.value),
        });
        texts.collect::<Vec<_>>().join("; ")
    }
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Document", "cookie", "", Get, |this, _| { let now = host()?.date(); dom(|dom| Ok(dom.cookies_at(this, now).into())) }),
    Member("Document", "cookie", "s", Set, |this, a| { let now = host()?.date(); dom(|dom| dom.write_cookie(this, a[0].text(), now).map(|()| Value::Undefined)) }),
];

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: f64 = 1_000_000.0;
    fn at<'a>(host: &'a str, path: &'a str) -> Place<'a> {
        Place {
            host,
            path,
            secure: true,
        }
    }
    fn kept(text: &str) -> Option<(String, String, String)> {
        let cookie = read(text, &at("a.test", "/docs/web/x"), NOW).expect("an answer");
        cookie.map(|cookie| (cookie.name, cookie.value, cookie.path))
    }

    #[test]
    fn a_text_becomes_a_cookie() {
        let own =
            |name: &str, value: &str, path: &str| Some((name.into(), value.into(), path.into()));
        assert_eq!(kept(" a = b=c ; x"), own("a", "b=c", "/docs/web"));
        assert_eq!(kept("a=\"1\"; Path=/"), own("a", "\"1\"", "/"));
        assert_eq!(kept("a; path=no"), own("", "a", "/docs/web"));
        assert_eq!(kept("a=1; domain=.A.test"), own("a", "1", "/docs/web"));
        for text in [
            "",
            "=",
            "a=1; HttpOnly",
            "a=\n",
            "a=1; domain=b.test",
            "a=1; samesite=none",
        ] {
            assert_eq!(kept(text), None, "{text}");
        }
        for text in [
            "__Secure-a=1",
            "__Host-a=1; secure",
            "=__Host-a=1; secure; path=/",
        ] {
            assert_eq!(kept(text), None, "{text}");
        }
        assert!(kept("__Host-a=1; secure; path=/").is_some());
        assert_eq!(kept(&format!("a={}", "x".repeat(4096))), None);
        assert!(read("a=1; domain=test", &at("a.test", "/"), NOW).is_err());
    }

    #[test]
    fn a_date_is_read_in_every_form() {
        let expected = Some(784_111_777_000.0);
        for text in [
            "Sun, 06 Nov 1994 08:49:37 GMT",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun Nov  6 08:49:37 1994",
        ] {
            assert_eq!(date(text), expected, "{text}");
        }
        assert_eq!(date("29 Feb 2000 0:0:0"), Some(951_782_400_000.0));
        assert_eq!(date("1 Jan 1970 0:0:0"), Some(0.0));
        for text in [
            "31 Feb 2000 0:0:0",
            "1 Jan 2000",
            "1 Jan 2000 24:0:0",
            "1 Jan 1600 0:0:0",
        ] {
            assert_eq!(date(text), None, "{text}");
        }
    }

    #[test]
    fn a_path_covers_what_is_below_it() {
        assert!(covers("/a", "/a") && covers("/a", "/a/b") && covers("/", "/a"));
        assert!(!covers("/a", "/ab") && !covers("/a/", "/a"));
        assert_eq!(
            [default_path("/a/b"), default_path("/a"), default_path("")],
            ["/a", "/", "/"]
        );
    }
}
