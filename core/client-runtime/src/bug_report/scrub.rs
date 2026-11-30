//! Private values taken out of text before a report shows or sends it.
//!
//! Known values first: account names (`<account>`), a private world's address and name
//! (`<server>`, `<private world>`), the home folder (`~`). Then patterns: the user name in a
//! `/Users/x/`, `C:\Users\x\` or `/home/x/` path (`<user>`); a value after `password`, `passwd`,
//! `ticket`, `token`, `secret` or `key` and `=` or `:` (`<hidden>`); IPv4 and IPv6 addresses other
//! than loopback (`<ip>`); email addresses (`<email>`); a URL's query (`?<hidden>`); and runs that
//! look like base64 keys, or hex longer than 40 digits (`<hidden>`). Hex up to 40 digits stays:
//! build and art pack hashes are that. A character's name stays, as the developer decided.

/// What a report replaces each kind of value with.
pub mod mark {
    pub const ACCOUNT: &str = "<account>";
    pub const SERVER: &str = "<server>";
    pub const PRIVATE_WORLD: &str = "<private world>";
    pub const HOME: &str = "~";
    pub const USER: &str = "<user>";
    pub const HIDDEN: &str = "<hidden>";
    pub const IP: &str = "<ip>";
    pub const EMAIL: &str = "<email>";
}

/// The words a secret follows.
const SECRET_WORDS: [&str; 6] = ["password", "passwd", "ticket", "token", "secret", "key"];

/// The shortest run taken for a base64 key.
const BASE64_MIN: usize = 32;

/// The longest hex run kept.
const HEX_KEPT: usize = 40;

/// The values and patterns one report is scrubbed of.
#[derive(Debug, Clone, Default)]
pub struct Scrubber {
    /// Whole-word values, matched without regard to ASCII case, and their marks.
    words: Vec<(String, &'static str)>,
    /// Exact values, such as the home folder, and their marks.
    exact: Vec<(String, &'static str)>,
}

impl Scrubber {
    /// A scrubber with no known values yet; the patterns always apply.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An account name (each spelling the player used).
    pub fn account(&mut self, name: &str) -> &mut Self {
        self.word(name, mark::ACCOUNT)
    }

    /// A private world's host (and its `host:port`).
    pub fn server(&mut self, host: &str) -> &mut Self {
        self.word(host, mark::SERVER)
    }

    /// A private world's name.
    pub fn private_world(&mut self, name: &str) -> &mut Self {
        self.word(name, mark::PRIVATE_WORLD)
    }

    /// The home folder, as the OS spells it.
    pub fn home(&mut self, path: &str) -> &mut Self {
        let path = path.trim_end_matches(['/', '\\']);
        // A bare root or drive is no one's.
        if path.len() > 3 {
            for spelling in [path.to_owned(), path.replace('\\', "\\\\")] {
                if !self.exact.iter().any(|(v, _)| *v == spelling) {
                    self.exact.push((spelling, mark::HOME));
                }
            }
            self.exact.sort_by_key(|(v, _)| std::cmp::Reverse(v.len()));
        }
        self
    }

    fn word(&mut self, value: &str, mark: &'static str) -> &mut Self {
        let value = value.trim();
        // A value of one or two letters would eat ordinary words.
        if value.chars().count() >= 3
            && !self
                .words
                .iter()
                .any(|(v, _)| v.eq_ignore_ascii_case(value))
        {
            self.words.push((value.to_owned(), mark));
            self.words.sort_by_key(|(v, _)| std::cmp::Reverse(v.len()));
        }
        self
    }

    /// `text` with every known value and pattern replaced.
    #[must_use]
    pub fn scrub(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (value, mark) in &self.exact {
            out = out.replace(value.as_str(), mark);
        }
        for (value, mark) in &self.words {
            out = replace_words(&out, value, mark);
        }
        let out = user_in_paths(&out);
        let out = url_queries(&out);
        let out = secrets(&out);
        let out = emails(&out);
        let out = addresses(&out);
        key_like_runs(&out)
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// `text` with each whole-word, ASCII-case-blind `value` replaced by `mark`.
fn replace_words(text: &str, value: &str, mark: &str) -> String {
    let hay = text.as_bytes();
    let needle = value.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        let here = hay[i..i + needle.len()].eq_ignore_ascii_case(needle);
        let before = i == 0 || !is_word_byte(hay[i - 1]);
        let after = i + needle.len() == hay.len() || !is_word_byte(hay[i + needle.len()]);
        if here
            && before
            && after
            && text.is_char_boundary(i)
            && text.is_char_boundary(i + needle.len())
        {
            out.push_str(&text[last..i]);
            out.push_str(mark);
            i += needle.len();
            last = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// The segment after `/Users/`, `\Users\` or `/home/` replaced by [`mark::USER`].
fn user_in_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        let sep = bytes[i];
        let lead = if sep == b'/' || sep == b'\\' {
            ["users", "home"].into_iter().find(|w| {
                let end = i + 1 + w.len();
                end < bytes.len()
                    && bytes[i + 1..end].eq_ignore_ascii_case(w.as_bytes())
                    && bytes[end] == sep
            })
        } else {
            None
        };
        if let Some(w) = lead {
            let mut start = i + 2 + w.len();
            // Debug output and JSON double each backslash: `C:\\Users\\bob`.
            if sep == b'\\' && bytes.get(start) == Some(&b'\\') {
                start += 1;
            }
            let mut end = start;
            // A Windows profile folder may hold spaces; a Mac or Linux user name doesn't.
            while end < bytes.len()
                && !matches!(
                    bytes[end],
                    b'/' | b'\\' | b'"' | b'\'' | b'\n' | b'\t' | b')' | b',' | b';'
                )
                && !(sep == b'/' && bytes[end] == b' ')
            {
                end += 1;
            }
            let name = &text[start..end];
            if !name.is_empty() && name != mark::USER && name != "Shared" && name != "Public" {
                out.push_str(&text[last..start]);
                out.push_str(mark::USER);
                last = end;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Each `http://` or `https://` address's query replaced by `?<hidden>`.
fn url_queries(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let end = rest[at..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>'))
            .map_or(rest.len(), |n| at + n);
        // Punctuation that ends a sentence or a log field isn't the address's.
        let end = at
            + rest[at..end]
                .trim_end_matches(['.', ',', ';', ':', ')', ']'])
                .len();
        let url = &rest[..end];
        match url[at..].find('?') {
            Some(q) => {
                out.push_str(&url[..at + q + 1]);
                out.push_str(mark::HIDDEN);
            }
            None => out.push_str(url),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The value after a secret's word and `=` or `:` replaced by [`mark::HIDDEN`].
fn secrets(text: &str) -> String {
    // Bytes, so a step into a character of several bytes doesn't split it.
    let lower = text.as_bytes().to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        let word = SECRET_WORDS
            .iter()
            .find(|w| lower[i..].starts_with(w.as_bytes()));
        let Some(word) = word else {
            i += 1;
            continue;
        };
        // The word ends an identifier: `session_ticket=` counts, `tokens=` does not.
        let mut j = i + word.len();
        if j < bytes.len() && is_word_byte(bytes[j]) {
            i += 1;
            continue;
        }
        while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'"' || bytes[j] == b'\'') {
            j += 1;
        }
        if j >= bytes.len() || !(bytes[j] == b'=' || bytes[j] == b':') {
            i += 1;
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j] == b' ' {
            j += 1;
        }
        let (start, end) = if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
            let q = bytes[j];
            let close = bytes[j + 1..]
                .iter()
                .position(|&b| b == q)
                .map_or(bytes.len(), |n| j + 1 + n);
            (j + 1, close)
        } else {
            let end = bytes[j..]
                .iter()
                .position(|&b| {
                    matches!(
                        b,
                        b' ' | b'\t' | b'\n' | b',' | b';' | b'&' | b')' | b'}' | b']'
                    )
                })
                .map_or(bytes.len(), |n| j + n);
            (j, end)
        };
        if end > start && &text[start..end] != mark::HIDDEN {
            out.push_str(&text[last..start]);
            out.push_str(mark::HIDDEN);
            last = end;
        }
        i = end.max(i + 1);
    }
    out.push_str(&text[last..]);
    out
}

/// Each email address replaced by [`mark::EMAIL`]. A Dereth Network address, `Name@world`, has no
/// dot after the `@` and stays.
fn emails(text: &str) -> String {
    let bytes = text.as_bytes();
    let local = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-');
    let domain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'@' || i < last {
            i += 1;
            continue;
        }
        let mut s = i;
        while s > last && local(bytes[s - 1]) {
            s -= 1;
        }
        let mut e = i + 1;
        while e < bytes.len() && domain(bytes[e]) {
            e += 1;
        }
        let host = text[i + 1..e].trim_end_matches(['.', '-']);
        let e = i + 1 + host.len();
        let tld = host.rsplit('.').next().unwrap_or("");
        if s < i
            && host.contains('.')
            && tld.len() >= 2
            && tld.bytes().all(|b| b.is_ascii_alphabetic())
        {
            out.push_str(&text[last..s]);
            out.push_str(mark::EMAIL);
            last = e;
            i = e;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// IPv4 and IPv6 addresses replaced by [`mark::IP`], loopback and the unspecified address kept.
fn addresses(text: &str) -> String {
    let bytes = text.as_bytes();
    let addr_byte = |b: u8| b.is_ascii_hexdigit() || b == b':' || b == b'.';
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        // After a colon only an IPv4 address starts, as in `host:203.0.113.9`.
        let after_colon = i > 0 && bytes[i - 1] == b':';
        if !addr_byte(bytes[i]) || (i > 0 && (is_word_byte(bytes[i - 1]) || bytes[i - 1] == b'.')) {
            i += 1;
            continue;
        }
        let mut e = i;
        while e < bytes.len() && addr_byte(bytes[e]) {
            e += 1;
        }
        if e < bytes.len() && is_word_byte(bytes[e]) {
            i = e;
            continue;
        }
        let run = &text[i..e];
        let found = if after_colon {
            ipv4_at(run)
        } else {
            ipv4_at(run).or_else(|| ipv6_at(run))
        };
        if after_colon && found.is_none() {
            i += 1;
            continue;
        }
        let (found, len) = found.unwrap_or((false, 0));
        if found {
            out.push_str(&text[last..i]);
            out.push_str(mark::IP);
            last = i + len;
        }
        i = if len > 0 { i + len } else { e };
    }
    out.push_str(&text[last..]);
    out
}

/// An IPv4 address at the start of `run` (with what follows only `:port` or punctuation):
/// whether to hide it, and its length.
fn ipv4_at(run: &str) -> Option<(bool, usize)> {
    let end = run.find(':').unwrap_or(run.len());
    let addr = run[..end].trim_end_matches('.');
    let parts: Vec<&str> = addr.split('.').collect();
    if parts.len() != 4
        || !parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u16>().is_ok_and(|n| n <= 255)
        })
    {
        return None;
    }
    // `:port` digits after it stay.
    let rest = &run[addr.len()..];
    if !(rest.is_empty()
        || rest.starts_with('.')
        || (rest.starts_with(':')
            && rest[1..]
                .trim_end_matches(['.', ':'])
                .bytes()
                .all(|b| b.is_ascii_digit())))
    {
        return None;
    }
    let keep = addr.starts_with("127.") || addr == "0.0.0.0";
    Some((!keep, addr.len()))
}

/// An IPv6 address filling `run`: whether to hide it, and its length. A time such as
/// `12:00:01` and a path such as `a::b` are not addresses.
fn ipv6_at(run: &str) -> Option<(bool, usize)> {
    let run = run.trim_end_matches('.');
    let colons = run.bytes().filter(|&b| b == b':').count();
    if colons < 2 || run.len() > 45 || run.contains(":::") {
        return None;
    }
    let groups: Vec<&str> = run.split(':').collect();
    let hexish = groups
        .iter()
        .all(|g| g.len() <= 4 && g.bytes().all(|b| b.is_ascii_hexdigit()))
        || groups.last().is_some_and(|g| ipv4_at(g).is_some());
    if !hexish {
        return None;
    }
    let filled: Vec<&&str> = groups.iter().filter(|g| !g.is_empty()).collect();
    let compressed = run.contains("::");
    // A short compressed run of letters only, `dead::beef`, is more likely a path.
    let digit = run.bytes().any(|b| b.is_ascii_digit());
    if !(filled.len() == 8 || (compressed && filled.len() >= 2 && (digit || filled.len() >= 3))) {
        return None;
    }
    // Times are short decimal groups.
    if filled
        .iter()
        .all(|g| g.len() <= 2 && g.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let keep = run == "::1" || run == "::";
    Some((!keep, run.len()))
}

/// Runs that look like base64 keys, and hex longer than [`HEX_KEPT`] digits, replaced by
/// [`mark::HIDDEN`].
fn key_like_runs(text: &str) -> String {
    let bytes = text.as_bytes();
    let run_byte = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'=' | b'_' | b'-');
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        if !run_byte(bytes[i]) {
            i += 1;
            continue;
        }
        let mut e = i;
        while e < bytes.len() && run_byte(bytes[e]) {
            e += 1;
        }
        let run = &bytes[i..e];
        let hex = run.iter().all(u8::is_ascii_hexdigit);
        let lower = run.iter().filter(|b| b.is_ascii_lowercase()).count();
        let upper = run.iter().filter(|b| b.is_ascii_uppercase()).count();
        let digits = run.iter().filter(|b| b.is_ascii_digit()).count();
        // Keys change between lower case, upper case and digits often; names and words rarely.
        let class = |b: &u8| {
            u8::from(b.is_ascii_lowercase())
                + 2 * u8::from(b.is_ascii_uppercase())
                + 3 * u8::from(b.is_ascii_digit())
        };
        let changes = run
            .windows(2)
            .filter(|w| {
                w[0].is_ascii_alphanumeric()
                    && w[1].is_ascii_alphanumeric()
                    && class(&w[0]) != class(&w[1])
            })
            .count();
        let base64 = run.len() >= BASE64_MIN
            && lower >= 4
            && upper >= 4
            && digits >= 2
            && changes * 3 >= run.len();
        if (hex && run.len() > HEX_KEPT) || (!hex && base64) {
            out.push_str(&text[last..i]);
            out.push_str(mark::HIDDEN);
            last = e;
        }
        i = e;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::Scrubber;

    fn scrubber() -> Scrubber {
        let mut s = Scrubber::new();
        s.account("Tester")
            .account("tester2")
            .server("play.myhome.example")
            .server("myhome.example")
            .private_world("Bob's Basement")
            .home("/Users/alice/");
        s
    }

    #[test]
    fn known_account_names_are_replaced_as_whole_words_in_any_case() {
        let s = scrubber();
        assert_eq!(
            s.scrub("INFO login as tester ok"),
            "INFO login as <account> ok"
        );
        assert_eq!(
            s.scrub("account TESTER2, character Testerson"),
            "account <account>, character Testerson"
        );
    }

    #[test]
    fn a_private_worlds_address_and_name_are_replaced() {
        let s = scrubber();
        assert_eq!(
            s.scrub("INFO connecting to play.myhome.example:9000 (Bob's Basement)"),
            "INFO connecting to <server>:9000 (<private world>)"
        );
    }

    #[test]
    fn the_home_folder_and_user_names_in_paths_are_replaced() {
        let s = scrubber();
        assert_eq!(
            s.scrub(
                "log file /Users/alice/Library/Application Support/Pyreal/pyreal.log, process 41"
            ),
            "log file ~/Library/Application Support/Pyreal/pyreal.log, process 41"
        );
        let plain = Scrubber::new();
        assert_eq!(
            plain.scrub(r"dats at C:\Users\Bob Smith\AC\client_portal.dat"),
            r"dats at C:\Users\<user>\AC\client_portal.dat"
        );
        assert_eq!(
            plain.scrub(r#"open "C:\\Users\\bob\\AC\\x.dat""#),
            r#"open "C:\\Users\\<user>\\AC\\x.dat""#
        );
        let mut home = Scrubber::new();
        home.home(r"C:\Users\Bob Smith");
        assert_eq!(
            home.scrub(r#"path: "C:\\Users\\Bob Smith\\AC""#),
            r#"path: "~\\AC""#
        );
        assert_eq!(
            plain.scrub("plugins in /home/carol/.config/pyreal/plugins"),
            "plugins in /home/<user>/.config/pyreal/plugins"
        );
        assert_eq!(plain.scrub("C:/USERS/dan/x"), "C:/USERS/<user>/x");
    }

    #[test]
    fn values_after_secret_words_are_hidden() {
        let s = Scrubber::new();
        assert_eq!(
            s.scrub("login password=hunter2 next"),
            "login password=<hidden> next"
        );
        assert_eq!(
            s.scrub(r#"{"session_ticket": "abc def", "x": 1}"#),
            r#"{"session_ticket": "<hidden>", "x": 1}"#
        );
        assert_eq!(s.scrub("Api-Key: sk_live_123;"), "Api-Key: <hidden>;");
        assert_eq!(
            s.scrub("tokens: 5 keys pressed"),
            "tokens: 5 keys pressed",
            "a word that only starts with one"
        );
    }

    #[test]
    fn text_beyond_ascii_is_scrubbed_without_a_panic() {
        let s = Scrubber::new();
        assert_eq!(s.scrub("café password=x"), "café password=<hidden>");
        assert_eq!(s.scrub("Äpfel 🍎 token: abc"), "Äpfel 🍎 token: <hidden>");
        assert_eq!(s.scrub("\u{FFFD}\u{FFFD} done"), "\u{FFFD}\u{FFFD} done");
    }

    #[test]
    fn addresses_are_hidden_but_loopback_and_times_stay() {
        let s = Scrubber::new();
        assert_eq!(
            s.scrub("connecting to 203.0.113.9:9000"),
            "connecting to <ip>:9000"
        );
        assert_eq!(
            s.scrub("local 127.0.0.1:9000 and 0.0.0.0"),
            "local 127.0.0.1:9000 and 0.0.0.0"
        );
        assert_eq!(s.scrub("peer 2001:db8::1 port 9"), "peer <ip> port 9");
        assert_eq!(s.scrub("peer fe80:0:0:0:200:f8ff:fe21:67cf."), "peer <ip>.");
        assert_eq!(
            s.scrub("2026-11-24T12:00:01.123Z INFO ::1 up"),
            "2026-11-24T12:00:01.123Z INFO ::1 up"
        );
        assert_eq!(
            s.scrub("pyreal::trace::net: dead::beef"),
            "pyreal::trace::net: dead::beef"
        );
        assert_eq!(
            s.scrub("version 0.4.0 and 1.2.3"),
            "version 0.4.0 and 1.2.3"
        );
        assert_eq!(
            s.scrub("connecting to 203.0.113.9:9000."),
            "connecting to <ip>:9000."
        );
        assert_eq!(
            s.scrub("203.0.113.9:9000: connection refused"),
            "<ip>:9000: connection refused"
        );
        assert_eq!(s.scrub("host:203.0.113.9 up"), "host:<ip> up");
        assert_eq!(s.scrub("at 12:00:01 and a::b"), "at 12:00:01 and a::b");
    }

    #[test]
    fn email_addresses_are_hidden_but_network_addresses_stay() {
        let s = Scrubber::new();
        assert_eq!(s.scrub("mail jo.smith+ac@example.co.uk."), "mail <email>.");
        assert_eq!(
            s.scrub("You tell Bob@coldeve, \"hi\""),
            "You tell Bob@coldeve, \"hi\""
        );
    }

    #[test]
    fn url_queries_are_hidden() {
        let s = Scrubber::new();
        assert_eq!(
            s.scrub("GET https://hub.example/v1/servers?game=dereth&key=1 failed"),
            "GET https://hub.example/v1/servers?<hidden> failed"
        );
        assert_eq!(
            s.scrub("see https://pyrealclient.app/#download"),
            "see https://pyrealclient.app/#download"
        );
    }

    #[test]
    fn key_like_runs_are_hidden_but_hashes_stay() {
        let s = Scrubber::new();
        assert_eq!(
            s.scrub("sig kS0b1Qx9ZpLmN3vR7tYwE2aB5cD8fG1hJ4kL"),
            "sig <hidden>"
        );
        assert_eq!(
            s.scrub("build pyreal 0.4.0 becdcd87a1b2"),
            "build pyreal 0.4.0 becdcd87a1b2"
        );
        assert_eq!(
            s.scrub("art pack e4183ec4b2a40dec Enhanced Environment Models"),
            "art pack e4183ec4b2a40dec Enhanced Environment Models"
        );
        let blake = "a".repeat(64);
        assert_eq!(s.scrub(&format!("file {blake}")), "file <hidden>");
        assert_eq!(
            s.scrub("Pyreal_Enhanced_Environment_Models_Pack_2026"),
            "Pyreal_Enhanced_Environment_Models_Pack_2026"
        );
    }

    /// Lines as the client writes them, each with what the report shows instead.
    #[test]
    fn real_log_lines_come_out_clean() {
        let mut s = Scrubber::new();
        s.account("jdoe").home("/Users/jdoe");
        let cases = [
            (
                "2026-11-24T14:00:01.512Z  INFO pyreal::logging: log file /Users/jdoe/Library/Application Support/Pyreal/pyreal.log, process 4120",
                "2026-11-24T14:00:01.512Z  INFO pyreal::logging: log file ~/Library/Application Support/Pyreal/pyreal.log, process 4120",
            ),
            (
                "2026-11-24T14:00:02.001Z  INFO pyreal: connecting to 198.51.100.20",
                "2026-11-24T14:00:02.001Z  INFO pyreal: connecting to <ip>",
            ),
            (
                "2026-11-24T14:00:03.250Z  WARN pyreal_launch::serverlist: https://hub.dereth.network/v1/servers?game=dereth&limit=100&offset=0: timed out",
                "2026-11-24T14:00:03.250Z  WARN pyreal_launch::serverlist: https://hub.dereth.network/v1/servers?<hidden>: timed out",
            ),
            (
                "2026-11-24T14:00:04.000Z  INFO pyreal_client_net: account jdoe logged in, 3 characters",
                "2026-11-24T14:00:04.000Z  INFO pyreal_client_net: account <account> logged in, 3 characters",
            ),
        ];
        for (line, want) in cases {
            assert_eq!(s.scrub(line), want);
        }
    }

    #[test]
    fn values_of_one_or_two_letters_are_not_known_values() {
        let mut s = Scrubber::new();
        s.account("ab");
        assert_eq!(s.scrub("ab cd"), "ab cd");
    }
}
