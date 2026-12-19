//! Transient information-window messages. Diagnostics keep their text contract.
use super::script::awards::AwardKind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plain,
    PrintLine(i32),
    Examine(i32),
    Award(AwardKind),
    Poison,
    TargetSpell(usize),
    Operation,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct Feedback {
    #[serde(skip)]
    pub kind: Kind,
    // Keep a single buffer for diagnostics and text-only packages. Award
    // fields have an explicit boundary even if a translated title wraps.
    #[serde(skip)]
    title_end: Option<usize>,
    text: String,
}

impl Feedback {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn operation(text: String) -> Self {
        Self {
            kind: Kind::Operation,
            title_end: None,
            text,
        }
    }

    pub fn printed(category: i32, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            kind: Kind::PrintLine(category),
            title_end: text.find('\n'),
            text,
        }
    }

    pub fn fields(&self) -> Option<(&str, &str)> {
        let end = self.title_end?;
        Some((
            self.text[..end].trim_end_matches('\r'),
            &self.text[end + 1..],
        ))
    }

    pub(crate) fn for_event(mut self, event: super::script::Event) -> Self {
        if event == super::script::Event::Examine
            && let Kind::PrintLine(category) = self.kind
        {
            self.kind = Kind::Examine(category);
        }
        self
    }

    pub fn award(kind: AwardKind, title: &str, description: &str) -> Self {
        Self::titled(Kind::Award(kind), title, description)
    }

    pub(crate) fn poison(title: &str, description: &str) -> Self {
        Self::titled(Kind::Poison, title, description)
    }

    fn titled(kind: Kind, title: &str, description: &str) -> Self {
        Self {
            kind,
            title_end: Some(title.len()),
            text: format!("{title}\n{description}"),
        }
    }
}

impl From<String> for Feedback {
    fn from(text: String) -> Self {
        Self {
            kind: Kind::Plain,
            title_end: None,
            text,
        }
    }
}

impl From<&str> for Feedback {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl std::ops::Deref for Feedback {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Feedback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_fields_and_diagnostic_text_are_independent() {
        let script = Feedback::printed(6, "Heading\r\nBody");
        assert_eq!(script.fields(), Some(("Heading", "Body")));
        assert_eq!(Feedback::from("Heading\nBody").fields(), None);
        let award = Feedback::award(AwardKind::Curse, "One\nTwo", "Description");
        assert_eq!(award.fields(), Some(("One\nTwo", "Description")));
        assert_eq!(
            serde_json::to_value(award).unwrap(),
            "One\nTwo\nDescription"
        );
    }
}
