use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use syrup_core::json::{self, Limits};
use syrup_core::xml::{Element, Node as XmlNode, XmlError};

/// A property of a [`Tree`].
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The number, when this is a whole or fractional one.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int(value) => Some(*value as f64),
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(value) => Some(value),
            _ => None,
        }
    }

    /// Whether both hold the same bits, so that NaN equals itself.
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => a.to_bits() == b.to_bits(),
            _ => self == other,
        }
    }

    pub(crate) fn size(&self) -> usize {
        size_of::<Self>()
            + match self {
                Self::Text(text) => text.len(),
                Self::Bytes(bytes) => bytes.len(),
                _ => 0,
            }
    }
}

macro_rules! value_from {
    ($($source:ty => $variant:ident),+ $(,)?) => {
        $(impl From<$source> for Value {
            fn from(value: $source) -> Self {
                Self::$variant(value.into())
            }
        })+
    };
}

value_from!(bool => Bool, i32 => Int, i64 => Int, f32 => Float, f64 => Float, &str => Text, String => Text, Vec<u8> => Bytes);

#[derive(Debug, thiserror::Error)]
pub enum TreeError {
    #[error("the tree already has a parent")]
    HasParent,
    #[error("a tree cannot be placed inside itself")]
    Cycle,
    #[error("there is no child at index {0}")]
    NoChild(usize),
    #[error("this is not a saved tree")]
    NotATree,
    #[error("tree version {0} was written by a newer release")]
    NewerVersion(u32),
    #[error("the saved tree is damaged or cut short")]
    Damaged,
    #[error("the tree is larger or deeper than allowed")]
    OverLimit,
    #[error(transparent)]
    Json(#[from] json::JsonError),
    #[error(transparent)]
    Xml(#[from] XmlError),
}

/// Something that happened to a tree.
#[derive(Clone, Debug)]
pub struct Change {
    /// The tree that changed, which may be below the one being listened to.
    pub tree: Tree,
    pub what: ChangeKind,
}

#[derive(Clone, Debug)]
pub enum ChangeKind {
    Property {
        name: String,
        old: Option<Value>,
        new: Option<Value>,
    },
    ChildAdded {
        index: usize,
        child: Tree,
    },
    ChildRemoved {
        index: usize,
        child: Tree,
    },
    ChildMoved {
        from: usize,
        to: usize,
    },
}

type Listener = dyn Fn(&Change);

#[derive(Default)]
struct Inner {
    properties: Vec<(String, Value)>,
    children: Vec<Tree>,
    parent: Weak<Node>,
    listeners: Vec<Weak<Listener>>,
}

struct Node {
    kind: String,
    inner: RefCell<Inner>,
}

/// A node with named properties and child nodes, which tells listeners about every change.
///
/// Cloning gives another handle to the same node. A tree stays on the thread that made it. Use
/// [`Tree::mirror`] or [`Tree::to_data`] to share values with other threads.
#[derive(Clone)]
pub struct Tree(Rc<Node>);

impl std::fmt::Debug for Tree {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.0.inner.borrow();
        formatter
            .debug_struct(&self.0.kind)
            .field("properties", &inner.properties)
            .field("children", &inner.children)
            .finish()
    }
}

/// Keeps a listener active until it is dropped.
#[must_use = "the listener stops as soon as this is dropped"]
pub struct Subscription {
    _listener: Rc<Listener>,
}

impl std::fmt::Debug for Subscription {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Subscription")
            .finish_non_exhaustive()
    }
}

/// A number in a tree that any thread can read without locking.
#[derive(Clone, Debug)]
pub struct Mirror(Arc<AtomicU64>);

impl Mirror {
    pub fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
}

impl Tree {
    pub fn new(kind: &str) -> Self {
        Self(Rc::new(Node {
            kind: kind.to_owned(),
            inner: RefCell::default(),
        }))
    }

    pub fn kind(&self) -> &str {
        &self.0.kind
    }

    /// Whether both handles lead to the same node.
    pub fn is_same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        let inner = self.0.inner.borrow();
        let property = inner.properties.iter().find(|(key, _)| key == name);
        property.map(|(_, value)| value.clone())
    }

    pub fn property_names(&self) -> Vec<String> {
        let inner = self.0.inner.borrow();
        inner
            .properties
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Sets a property. Listeners hear about it only if the value differs.
    pub fn set(&self, name: &str, value: impl Into<Value>) {
        self.replace(name, Some(value.into()));
    }

    pub fn remove(&self, name: &str) {
        self.replace(name, None);
    }

    pub(crate) fn replace(&self, name: &str, new: Option<Value>) {
        let old = {
            let mut inner = self.0.inner.borrow_mut();
            let index = inner.properties.iter().position(|(key, _)| key == name);
            match (index, &new) {
                (None, None) => return,
                (Some(index), Some(new)) if inner.properties[index].1.is_same(new) => return,
                (Some(index), Some(new)) => Some(std::mem::replace(
                    &mut inner.properties[index].1,
                    new.clone(),
                )),
                (Some(index), None) => Some(inner.properties.remove(index).1),
                (None, Some(new)) => {
                    inner.properties.push((name.to_owned(), new.clone()));
                    None
                }
            }
        };
        self.announce(ChangeKind::Property {
            name: name.to_owned(),
            old,
            new,
        });
    }

    pub fn child_count(&self) -> usize {
        self.0.inner.borrow().children.len()
    }

    pub fn child(&self, index: usize) -> Option<Self> {
        self.0.inner.borrow().children.get(index).cloned()
    }

    pub fn children(&self) -> Vec<Self> {
        self.0.inner.borrow().children.clone()
    }

    pub fn child_of_kind(&self, kind: &str) -> Option<Self> {
        let inner = self.0.inner.borrow();
        inner
            .children
            .iter()
            .find(|child| child.kind() == kind)
            .cloned()
    }

    pub fn parent(&self) -> Option<Self> {
        self.0.inner.borrow().parent.upgrade().map(Self)
    }

    /// The position in the parent.
    pub fn index(&self) -> Option<usize> {
        let parent = self.parent()?;
        let inner = parent.0.inner.borrow();
        inner.children.iter().position(|child| child.is_same(self))
    }

    pub fn push(&self, child: &Self) -> Result<(), TreeError> {
        self.insert(self.child_count(), child)
    }

    /// Adds a child, at the end if `index` is past it.
    pub fn insert(&self, index: usize, child: &Self) -> Result<(), TreeError> {
        if child.parent().is_some() {
            return Err(TreeError::HasParent);
        }
        let mut above = Some(self.clone());
        while let Some(tree) = above {
            if tree.is_same(child) {
                return Err(TreeError::Cycle);
            }
            above = tree.parent();
        }
        let index = index.min(self.child_count());
        child.0.inner.borrow_mut().parent = Rc::downgrade(&self.0);
        self.0
            .inner
            .borrow_mut()
            .children
            .insert(index, child.clone());
        self.announce(ChangeKind::ChildAdded {
            index,
            child: child.clone(),
        });
        Ok(())
    }

    pub fn remove_child(&self, index: usize) -> Result<Self, TreeError> {
        if index >= self.child_count() {
            return Err(TreeError::NoChild(index));
        }
        let child = self.0.inner.borrow_mut().children.remove(index);
        child.0.inner.borrow_mut().parent = Weak::new();
        self.announce(ChangeKind::ChildRemoved {
            index,
            child: child.clone(),
        });
        Ok(child)
    }

    pub fn move_child(&self, from: usize, to: usize) -> Result<(), TreeError> {
        let count = self.child_count();
        for index in [from, to] {
            if index >= count {
                return Err(TreeError::NoChild(index));
            }
        }
        if from != to {
            {
                let mut inner = self.0.inner.borrow_mut();
                let child = inner.children.remove(from);
                inner.children.insert(to, child);
            }
            self.announce(ChangeKind::ChildMoved { from, to });
        }
        Ok(())
    }

    /// Calls `listener` after every change to this tree or anything below it.
    /// The listener may change the tree again.
    pub fn listen(&self, listener: impl Fn(&Change) + 'static) -> Subscription {
        let listener: Rc<Listener> = Rc::new(listener);
        let mut inner = self.0.inner.borrow_mut();
        inner.listeners.retain(|other| other.strong_count() > 0);
        inner.listeners.push(Rc::downgrade(&listener));
        Subscription {
            _listener: listener,
        }
    }

    fn announce(&self, what: ChangeKind) {
        let mut listeners = Vec::new();
        let mut above = Some(self.clone());
        while let Some(tree) = above {
            listeners.extend(
                tree.0
                    .inner
                    .borrow()
                    .listeners
                    .iter()
                    .filter_map(Weak::upgrade),
            );
            above = tree.parent();
        }
        let change = Change {
            tree: self.clone(),
            what,
        };
        for listener in listeners {
            listener(&change);
        }
    }

    /// Follows a number from any thread, such as the audio thread, for as long as the
    /// subscription lives. It reads `missing` while the property is absent or not a number.
    pub fn mirror(&self, name: &str, missing: f64) -> (Mirror, Subscription) {
        let read = |value: Option<&Value>| match value {
            Some(Value::Bool(value)) => f64::from(u8::from(*value)),
            other => other.and_then(Value::as_f64).unwrap_or(missing),
        };
        let mirror = Mirror(Arc::new(AtomicU64::new(
            read(self.get(name).as_ref()).to_bits(),
        )));
        let target = mirror.clone();
        let (wanted, node) = (name.to_owned(), Rc::downgrade(&self.0));
        let subscription = self.listen(move |change| {
            if !Weak::ptr_eq(&node, &Rc::downgrade(&change.tree.0)) {
                return;
            }
            if let ChangeKind::Property { name, new, .. } = &change.what {
                if *name == wanted {
                    let value = match new {
                        Some(Value::Bool(value)) => f64::from(u8::from(*value)),
                        other => other.as_ref().and_then(Value::as_f64).unwrap_or(missing),
                    };
                    target.0.store(value.to_bits(), Ordering::Relaxed);
                }
            }
        });
        (mirror, subscription)
    }

    /// Copies the tree into plain data that can be saved or sent to another thread.
    pub fn to_data(&self) -> TreeData {
        let inner = self.0.inner.borrow();
        TreeData {
            kind: self.0.kind.clone(),
            properties: inner.properties.clone(),
            children: inner.children.iter().map(Self::to_data).collect(),
        }
    }

    pub fn from_data(data: &TreeData) -> Self {
        let tree = Self::new(&data.kind);
        for (name, value) in &data.properties {
            tree.set(name, value.clone());
        }
        for child in &data.children {
            let child = Self::from_data(child);
            child.0.inner.borrow_mut().parent = Rc::downgrade(&tree.0);
            tree.0.inner.borrow_mut().children.push(child);
        }
        tree
    }
}

/// A copy of a [`Tree`] without listeners. To give the audio thread whole trees, send this
/// through [`syrup_core::rt::triple_buffer`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeData {
    pub kind: String,
    pub properties: Vec<(String, Value)>,
    pub children: Vec<Self>,
}

const MAGIC: &[u8; 4] = b"SYRT";
const VERSION: u32 = 1;

struct Reader<'a> {
    bytes: &'a [u8],
    depth: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], TreeError> {
        if length > self.bytes.len() {
            return Err(TreeError::Damaged);
        }
        let (taken, rest) = self.bytes.split_at(length);
        self.bytes = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], TreeError> {
        self.take(N)?.try_into().map_err(|_| TreeError::Damaged)
    }

    fn block(&mut self) -> Result<&'a [u8], TreeError> {
        let length = u32::from_le_bytes(self.array()?);
        self.take(usize::try_from(length).map_err(|_| TreeError::Damaged)?)
    }

    fn text(&mut self) -> Result<String, TreeError> {
        let text = std::str::from_utf8(self.block()?).map_err(|_| TreeError::Damaged)?;
        Ok(text.to_owned())
    }

    fn value(&mut self) -> Result<Value, TreeError> {
        Ok(match self.array::<1>()?[0] {
            0 => Value::Bool(false),
            1 => Value::Bool(true),
            2 => Value::Int(i64::from_le_bytes(self.array()?)),
            3 => Value::Float(f64::from_le_bytes(self.array()?)),
            4 => Value::Text(self.text()?),
            5 => Value::Bytes(self.block()?.to_vec()),
            _ => return Err(TreeError::Damaged),
        })
    }

    fn tree(&mut self) -> Result<TreeData, TreeError> {
        self.depth = self.depth.checked_sub(1).ok_or(TreeError::OverLimit)?;
        let mut tree = TreeData {
            kind: self.text()?,
            ..TreeData::default()
        };
        for _ in 0..u32::from_le_bytes(self.array()?) {
            tree.properties.push((self.text()?, self.value()?));
        }
        for _ in 0..u32::from_le_bytes(self.array()?) {
            tree.children.push(self.tree()?);
        }
        self.depth += 1;
        Ok(tree)
    }
}

fn write_length(output: &mut Vec<u8>, length: usize) -> Result<(), TreeError> {
    let length = u32::try_from(length).map_err(|_| TreeError::OverLimit)?;
    output.extend_from_slice(&length.to_le_bytes());
    Ok(())
}

fn write_block(output: &mut Vec<u8>, bytes: &[u8]) -> Result<(), TreeError> {
    write_length(output, bytes.len())?;
    output.extend_from_slice(bytes);
    Ok(())
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| (byte as char).to_digit(16).map(|digit| digit as u8);
    if text.len() % 2 != 0 {
        return None;
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| Some(digit(pair[0])? << 4 | digit(pair[1])?))
        .collect()
}

impl TreeData {
    /// Saves the tree in a compact form that every later release can read.
    pub fn to_bytes(&self) -> Result<Vec<u8>, TreeError> {
        let mut output = Vec::new();
        output.extend_from_slice(MAGIC);
        output.extend_from_slice(&VERSION.to_le_bytes());
        self.write(&mut output)?;
        Ok(output)
    }

    fn write(&self, output: &mut Vec<u8>) -> Result<(), TreeError> {
        write_block(output, self.kind.as_bytes())?;
        write_length(output, self.properties.len())?;
        for (name, value) in &self.properties {
            write_block(output, name.as_bytes())?;
            match value {
                Value::Bool(value) => output.push(u8::from(*value)),
                Value::Int(value) => {
                    output.push(2);
                    output.extend_from_slice(&value.to_le_bytes());
                }
                Value::Float(value) => {
                    output.push(3);
                    output.extend_from_slice(&value.to_le_bytes());
                }
                Value::Text(value) => {
                    output.push(4);
                    write_block(output, value.as_bytes())?;
                }
                Value::Bytes(value) => {
                    output.push(5);
                    write_block(output, value)?;
                }
            }
        }
        write_length(output, self.children.len())?;
        self.children
            .iter()
            .try_for_each(|child| child.write(output))
    }

    pub fn from_bytes(bytes: &[u8], limits: Limits) -> Result<Self, TreeError> {
        if bytes.len() > limits.bytes {
            return Err(TreeError::OverLimit);
        }
        let mut reader = Reader {
            bytes,
            depth: limits.depth,
        };
        if reader.take(4).map_err(|_| TreeError::NotATree)? != MAGIC {
            return Err(TreeError::NotATree);
        }
        let version = u32::from_le_bytes(reader.array()?);
        if version > VERSION {
            return Err(TreeError::NewerVersion(version));
        }
        let tree = reader.tree()?;
        if reader.bytes.is_empty() {
            Ok(tree)
        } else {
            Err(TreeError::Damaged)
        }
    }

    pub fn to_json(&self) -> json::Value {
        let properties: json::Map<String, json::Value> = self
            .properties
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    Value::Bool(value) => json::Value::from(*value),
                    Value::Int(value) => json::Value::from(*value),
                    Value::Float(value) if value.is_finite() => json::Value::from(*value),
                    Value::Float(value) => json::json!({ "float": value.to_string() }),
                    Value::Text(value) => json::Value::from(value.as_str()),
                    Value::Bytes(value) => json::json!({ "bytes": to_hex(value) }),
                };
                (name.clone(), value)
            })
            .collect();
        let children: Vec<json::Value> = self.children.iter().map(Self::to_json).collect();
        json::json!({ "type": self.kind, "properties": properties, "children": children })
    }

    pub fn from_json(value: &json::Value) -> Result<Self, TreeError> {
        let kind = value.get("type").and_then(json::Value::as_str);
        let mut tree = Self {
            kind: kind.ok_or(TreeError::NotATree)?.to_owned(),
            ..Self::default()
        };
        if let Some(properties) = value.get("properties") {
            for (name, value) in properties.as_object().ok_or(TreeError::Damaged)? {
                let field = |name: &str| value.get(name).and_then(json::Value::as_str);
                let value = match value {
                    json::Value::Bool(value) => Value::Bool(*value),
                    json::Value::String(value) => Value::Text(value.clone()),
                    json::Value::Number(number) => match number.as_i64() {
                        Some(value) => Value::Int(value),
                        None => Value::Float(number.as_f64().ok_or(TreeError::Damaged)?),
                    },
                    _ => match (field("bytes"), field("float")) {
                        (Some(bytes), _) => {
                            Value::Bytes(from_hex(bytes).ok_or(TreeError::Damaged)?)
                        }
                        (_, Some(float)) => {
                            Value::Float(float.parse().map_err(|_| TreeError::Damaged)?)
                        }
                        _ => return Err(TreeError::Damaged),
                    },
                };
                tree.properties.push((name.clone(), value));
            }
        }
        if let Some(children) = value.get("children") {
            for child in children.as_array().ok_or(TreeError::Damaged)? {
                tree.children.push(Self::from_json(child)?);
            }
        }
        Ok(tree)
    }

    pub fn to_xml(&self) -> Element {
        let mut element = Element::new("tree");
        element
            .attributes
            .push(("type".to_owned(), self.kind.clone()));
        for (name, value) in &self.properties {
            let (kind, text) = match value {
                Value::Bool(value) => ("bool", value.to_string()),
                Value::Int(value) => ("int", value.to_string()),
                Value::Float(value) => ("float", value.to_string()),
                Value::Text(value) => ("text", value.clone()),
                Value::Bytes(value) => ("bytes", to_hex(value)),
            };
            let mut property = Element::new("property");
            property.attributes = vec![("name".to_owned(), name.clone()), (kind.to_owned(), text)];
            element.children.push(XmlNode::Element(property));
        }
        let children = self
            .children
            .iter()
            .map(|child| XmlNode::Element(child.to_xml()));
        element.children.extend(children);
        element
    }

    pub fn from_xml(element: &Element) -> Result<Self, TreeError> {
        if element.name != "tree" {
            return Err(TreeError::NotATree);
        }
        let mut tree = Self {
            kind: element
                .attribute("type")
                .ok_or(TreeError::NotATree)?
                .to_owned(),
            ..Self::default()
        };
        for child in element.elements() {
            if child.name == "tree" {
                tree.children.push(Self::from_xml(child)?);
                continue;
            }
            let name = child.attribute("name").ok_or(TreeError::Damaged)?;
            let value = child
                .attributes
                .iter()
                .find_map(|(kind, text)| match kind.as_str() {
                    "bool" => text.parse().ok().map(Value::Bool),
                    "int" => text.parse().ok().map(Value::Int),
                    "float" => text.parse().ok().map(Value::Float),
                    "text" => Some(Value::Text(text.clone())),
                    "bytes" => from_hex(text).map(Value::Bytes),
                    _ => None,
                });
            tree.properties
                .push((name.to_owned(), value.ok_or(TreeError::Damaged)?));
        }
        Ok(tree)
    }
}
