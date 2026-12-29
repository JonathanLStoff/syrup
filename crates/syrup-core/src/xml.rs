use quick_xml::escape::{escape, resolve_predefined_entity};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

pub use crate::json::Limits;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    #[error("the text is {0} bytes, over the limit")]
    TooLarge(usize),
    #[error("the elements are nested more than {0} levels deep")]
    TooDeep(usize),
    #[error("the entity \"{0}\" is not one of XML's built-in ones")]
    UnknownEntity(String),
    #[error("\"{0}\" is not a valid XML name")]
    InvalidName(String),
    #[error("the text contains a character that XML cannot hold")]
    InvalidCharacter,
    #[error("the document must have exactly one outer element")]
    NotOneRoot,
    #[error("the XML is malformed: {0}")]
    Malformed(String),
}

fn malformed(error: impl std::fmt::Display) -> XmlError {
    XmlError::Malformed(error.to_string())
}

fn is_allowed(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\r' | ' '..='\u{FFFD}' | '\u{10000}'..)
}

fn is_name(name: &str) -> bool {
    let start = |character: char| character.is_alphabetic() || matches!(character, '_' | ':');
    name.starts_with(start)
        && name.chars().all(|character| {
            start(character) || character.is_numeric() || matches!(character, '-' | '.')
        })
}

impl Element {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(|child| match child {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&Self> {
        self.elements().find(|element| element.name == name)
    }

    /// The text directly inside this element, joined together.
    pub fn text(&self) -> String {
        self.children
            .iter()
            .filter_map(|child| match child {
                Node::Text(text) => Some(text.as_str()),
                Node::Element(_) => None,
            })
            .collect()
    }

    fn read(start: &BytesStart<'_>) -> Result<Self, XmlError> {
        let name = std::str::from_utf8(start.name().as_ref())
            .map_err(malformed)?
            .to_owned();
        let mut attributes = Vec::new();
        for attribute in start.attributes() {
            let attribute = attribute.map_err(malformed)?;
            let key = std::str::from_utf8(attribute.key.as_ref()).map_err(malformed)?;
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(malformed)?;
            if !value.chars().all(is_allowed) {
                return Err(XmlError::InvalidCharacter);
            }
            attributes.push((key.to_owned(), value.into_owned()));
        }
        Ok(Self {
            name,
            attributes,
            children: Vec::new(),
        })
    }

    fn push_text(&mut self, text: &str) -> Result<(), XmlError> {
        if !text.chars().all(is_allowed) {
            return Err(XmlError::InvalidCharacter);
        }
        if let Some(Node::Text(last)) = self.children.last_mut() {
            last.push_str(text);
        } else if !text.is_empty() {
            self.children.push(Node::Text(text.to_owned()));
        }
        Ok(())
    }

    /// Writes this element as a document, or fails if a name or character is not allowed.
    pub fn to_text(&self) -> Result<String, XmlError> {
        let mut output = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        self.write(&mut output)?;
        output.push('\n');
        Ok(output)
    }

    fn write(&self, output: &mut String) -> Result<(), XmlError> {
        let checked = |name: &str| {
            if is_name(name) {
                Ok(())
            } else {
                Err(XmlError::InvalidName(name.to_owned()))
            }
        };
        checked(&self.name)?;
        output.push('<');
        output.push_str(&self.name);
        for (key, value) in &self.attributes {
            checked(key)?;
            if !value.chars().all(is_allowed) {
                return Err(XmlError::InvalidCharacter);
            }
            output.push(' ');
            output.push_str(key);
            output.push_str("=\"");
            for character in escape(value.as_str()).chars() {
                match character {
                    '\n' => output.push_str("&#10;"),
                    '\r' => output.push_str("&#13;"),
                    '\t' => output.push_str("&#9;"),
                    other => output.push(other),
                }
            }
            output.push('"');
        }
        if self.children.is_empty() {
            output.push_str("/>");
            return Ok(());
        }
        output.push('>');
        for child in &self.children {
            match child {
                Node::Element(element) => element.write(output)?,
                Node::Text(text) if text.chars().all(is_allowed) => {
                    output.push_str(&escape(text.as_str()).replace('\r', "&#13;"));
                }
                Node::Text(_) => return Err(XmlError::InvalidCharacter),
            }
        }
        output.push_str("</");
        output.push_str(&self.name);
        output.push('>');
        Ok(())
    }
}

/// Reads a document. Entities that a document defines for itself are refused, because a few
/// bytes of them can expand to gigabytes.
pub fn parse(text: &str, limits: Limits) -> Result<Element, XmlError> {
    if text.len() > limits.bytes {
        return Err(XmlError::TooLarge(text.len()));
    }
    let mut reader = Reader::from_str(text);
    let mut open: Vec<Element> = Vec::new();
    let mut root = None;
    loop {
        let finished = match reader.read_event().map_err(malformed)? {
            Event::Start(start) => {
                if open.len() >= limits.depth {
                    return Err(XmlError::TooDeep(limits.depth));
                }
                open.push(Element::read(&start)?);
                None
            }
            Event::Empty(start) => {
                if open.len() >= limits.depth {
                    return Err(XmlError::TooDeep(limits.depth));
                }
                Some(Element::read(&start)?)
            }
            Event::End(_) => open.pop(),
            Event::Text(text) => {
                let text = text
                    .xml_content(XmlVersion::Implicit1_0)
                    .map_err(malformed)?;
                match open.last_mut() {
                    Some(element) => element.push_text(&text)?,
                    None if text.trim().is_empty() || text.trim() == "\u{FEFF}" => {}
                    None => return Err(XmlError::NotOneRoot),
                }
                None
            }
            Event::CData(text) => {
                let element = open.last_mut().ok_or(XmlError::NotOneRoot)?;
                element.push_text(&text.decode().map_err(malformed)?)?;
                None
            }
            Event::GeneralRef(reference) => {
                let element = open.last_mut().ok_or(XmlError::NotOneRoot)?;
                if let Some(character) = reference.resolve_char_ref().map_err(malformed)? {
                    element.push_text(character.encode_utf8(&mut [0; 4]))?;
                } else {
                    let name = reference.decode().map_err(malformed)?;
                    let text = resolve_predefined_entity(&name)
                        .ok_or_else(|| XmlError::UnknownEntity(name.into_owned()))?;
                    element.push_text(text)?;
                }
                None
            }
            Event::Eof if !open.is_empty() => {
                return Err(XmlError::Malformed(
                    "the document ends too early".to_owned(),
                ));
            }
            Event::Eof => return root.ok_or(XmlError::NotOneRoot),
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_) => None,
        };
        if let Some(element) = finished {
            match open.last_mut() {
                Some(parent) => parent.children.push(Node::Element(element)),
                None if root.is_none() => root = Some(element),
                None => return Err(XmlError::NotOneRoot),
            }
        }
    }
}
