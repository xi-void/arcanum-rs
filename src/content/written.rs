//! CE written_ui_start_type selects a module MES and at most ten consecutive entries.
use super::{Source, load_mes};
use crate::vfs::Vfs;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Book,
    Note,
    Newspaper,
    Telegram,
    Image,
    Plaque,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Request {
    pub kind: Kind,
    pub start: i32,
    pub vendigroth: bool,
}

impl Request {
    pub(crate) fn item(subtype: i32, start: i32, prototype: u32) -> Result<Self, String> {
        let kind = match subtype {
            0 => Kind::Book,
            1 => Kind::Note,
            2 => Kind::Newspaper,
            3 => Kind::Telegram,
            4 => Kind::Image,
            6 => Kind::Plaque,
            _ => return Err(format!("Unknown written subtype {subtype}")),
        };
        Ok(Self {
            kind,
            start,
            // CE compares the basic prototype number, before the serialized +20.
            vendigroth: kind == Kind::Newspaper && prototype == 14072 + 20,
        })
    }
}

#[derive(Debug)]
pub struct Paragraph {
    pub text: String,
    pub font: Option<i32>,
    pub centered: bool,
}

impl Paragraph {
    fn styled(entry: &str) -> Result<Self, String> {
        let digits = entry.bytes().take_while(u8::is_ascii_digit).count();
        let font = entry[..digits].parse().map_err(|_| "missing font number")?;
        let mut rest = entry[digits..].chars();
        let alignment = rest.next().ok_or("missing text alignment")?;
        let text = rest.as_str().replace("\r\n", "\n");
        Ok(Self {
            text: text
                .strip_prefix(char::is_whitespace)
                .unwrap_or(&text)
                .to_owned(),
            font: Some(font),
            centered: alignment.eq_ignore_ascii_case(&'c'),
        })
    }
}

pub struct Document {
    pub request: Request,
    pub source: Source,
    pub body: Vec<Paragraph>,
    pub furniture: BTreeMap<i32, String>,
    pub filler: Vec<Paragraph>,
}

impl Document {
    pub fn load(vfs: &mut Vfs, request: Request) -> Result<Self, String> {
        use Kind::*;
        let path = match request.kind {
            Book => "mes/gamebook.mes",
            Note => "mes/gamenote.mes",
            Newspaper => "mes/gamenewspaper.mes",
            Telegram => "mes/gametelegram.mes",
            Plaque => "mes/gameplaque.mes",
            Image => "art/interface/interface.mes",
        };
        let table = load_mes(vfs, path).map_err(|e| e.to_string())?;
        let entry = |id| {
            table
                .mes
                .get(id)
                .ok_or_else(|| format!("{path} from {} lacks entry {id}", table.source))
        };
        let mut doc = Self {
            request,
            source: table.source.clone(),
            body: Vec::new(),
            furniture: BTreeMap::new(),
            filler: Vec::new(),
        };
        entry(request.start)?;
        if request.kind == Image {
            let path = format!("art/interface/{}", entry(request.start)?.trim());
            doc.source = Source::resolve(vfs, &path).map_err(|e| e.to_string())?.0;
            return Ok(doc);
        }
        let entries = (0..10).map_while(|i| {
            let id = request.start.checked_add(i)?;
            Some((id, table.mes.get(id)?))
        });
        let styled =
            |(id, text)| Paragraph::styled(text).map_err(|e| format!("{path} entry {id}: {e}"));
        match request.kind {
            Note | Telegram => {
                let separator = if request.kind == Note {
                    "\n"
                } else {
                    entry(1012)?
                };
                let mut text = String::new();
                for (_, line) in entries {
                    text.push_str(line);
                    text.push_str(separator);
                }
                doc.body.push(Paragraph {
                    text,
                    font: None,
                    centered: false,
                });
            }
            _ => doc.body = entries.map(styled).collect::<Result<_, _>>()?,
        }
        let headers = match request.kind {
            Newspaper => 0..6,
            Telegram => 1000..1012,
            _ => 0..0,
        };
        doc.furniture
            .extend(headers.filter_map(|id| Some((id, table.mes.get(id)?.to_owned()))));
        if request.kind == Newspaper && doc.body.len() > 1 {
            let count = table
                .mes
                .entries()
                .filter(|(id, _)| (10..1000).contains(id))
                .count() as i32;
            let first = request.start / 10;
            let first = if (0..count).contains(&first) {
                first
            } else {
                0
            };
            for offset in 0..count {
                let id = 10 + (first + offset) % count;
                let Some(text) = table.mes.get(id) else { break };
                doc.filler.push(styled((id, text))?);
            }
        }
        Ok(doc)
    }
}
