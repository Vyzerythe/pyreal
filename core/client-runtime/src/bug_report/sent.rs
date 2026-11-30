//! `<settings>/bug-reports/sent.json`: each sent report's number, when it was sent, its title and
//! the token that deletes it, newest last. The client reads and writes the file; this is its text.

use serde_json::{json, Value};

/// One sent report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// `R-` and ten letters.
    pub id: String,
    /// Unix seconds.
    pub sent_at: u64,
    pub title: String,
    pub delete_token: String,
}

/// The sent reports, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SentList(pub Vec<Sent>);

/// The file's name inside `bug-reports/`.
pub const FILE: &str = "sent.json";

impl SentList {
    /// The list in `text`; a row that isn't one is skipped, and text that isn't a list is none.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        Self(
            rows.iter()
                .filter_map(|r| {
                    Some(Sent {
                        id: r.get("id")?.as_str()?.to_owned(),
                        sent_at: r.get("sent_at")?.as_u64()?,
                        title: r.get("title")?.as_str()?.to_owned(),
                        delete_token: r.get("delete_token")?.as_str()?.to_owned(),
                    })
                })
                .collect(),
        )
    }

    /// The file's text.
    #[must_use]
    pub fn to_text(&self) -> String {
        let rows: Vec<Value> = self
            .0
            .iter()
            .map(|s| json!({ "id": s.id, "sent_at": s.sent_at, "title": s.title, "delete_token": s.delete_token }))
            .collect();
        let mut text =
            serde_json::to_string_pretty(&Value::Array(rows)).unwrap_or_else(|_| "[]".into());
        text.push('\n');
        text
    }

    /// Add a report just sent.
    pub fn push(&mut self, sent: Sent) {
        self.0.retain(|s| s.id != sent.id);
        self.0.push(sent);
    }

    /// Forget a deleted report.
    pub fn remove(&mut self, id: &str) {
        self.0.retain(|s| s.id != id);
    }

    /// When the last report was sent, for choosing a crash log newer than it.
    #[must_use]
    pub fn last_sent_at(&self) -> Option<u64> {
        self.0.iter().map(|s| s.sent_at).max()
    }

    /// Forget reports the service has already deleted, `retention_days` after sending.
    pub fn drop_expired(&mut self, now: u64, retention_days: u64) {
        let kept = retention_days.saturating_mul(86_400);
        self.0.retain(|s| s.sent_at.saturating_add(kept) > now);
    }
}

#[cfg(test)]
mod tests {
    use super::{Sent, SentList};

    fn sent(id: &str, at: u64) -> Sent {
        Sent {
            id: id.into(),
            sent_at: at,
            title: format!("title {id}"),
            delete_token: "tok".into(),
        }
    }

    #[test]
    fn the_list_reads_back_what_it_wrote() {
        let mut list = SentList::default();
        list.push(sent("R-AAAAAAAAAA", 10));
        list.push(sent("R-BBBBBBBBBB", 20));
        assert_eq!(SentList::parse(&list.to_text()), list);
        assert_eq!(list.last_sent_at(), Some(20));
        list.remove("R-AAAAAAAAAA");
        assert_eq!(list.0.len(), 1);
    }

    #[test]
    fn a_damaged_file_reads_as_what_it_still_holds() {
        assert_eq!(SentList::parse("not json"), SentList::default());
        let list = SentList::parse(
            r#"[{"id":"R-AAAAAAAAAA","sent_at":1,"title":"t","delete_token":"x"},{"id":5}]"#,
        );
        assert_eq!(list.0.len(), 1);
    }

    #[test]
    fn reports_past_the_services_retention_are_forgotten() {
        let mut list = SentList(vec![
            sent("R-AAAAAAAAAA", 0),
            sent("R-BBBBBBBBBB", 80 * 86_400),
        ]);
        list.drop_expired(91 * 86_400, 90);
        assert_eq!(list.0.len(), 1);
        assert_eq!(list.0[0].id, "R-BBBBBBBBBB");
        // A damaged file's time far ahead is kept, not wrapped round.
        let mut list = SentList(vec![sent("R-AAAAAAAAAA", u64::MAX)]);
        list.drop_expired(10, 90);
        assert_eq!(list.0.len(), 1);
    }
}
