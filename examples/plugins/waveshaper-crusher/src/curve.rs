use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use syrup::core::json::{self, Limits};
use syrup::core::rt::{TripleBufferReader, TripleBufferWriter, triple_buffer};
use syrup::data_structures::{Tree, TreeData, Value};
use syrup::processors::PluginError;

pub(crate) const MOST_POINTS: usize = 16;
/// The least distance between two points from left to right.
pub(crate) const GAP: f64 = 0.01;
const STEPS: usize = 1024;

pub(crate) type Point = (f64, f64);
pub(crate) type Table = Vec<f32>;

const STRAIGHT: [Point; 2] = [(-1.0, -1.0), (1.0, 1.0)];

/// The curve as the window, the saved state and the audio thread share it.
#[derive(Clone)]
pub(crate) struct Curve(Arc<Shared>);

struct Shared {
    data: Mutex<TreeData>,
    /// Counts changes from outside of the window.
    version: AtomicU64,
    table: Mutex<Option<TripleBufferWriter<Table>>>,
    /// The loudest input of the last block, with its sign.
    input: AtomicU32,
}

impl Default for Curve {
    fn default() -> Self {
        Self(Arc::new(Shared {
            data: Mutex::new(to_data(&STRAIGHT)),
            version: AtomicU64::new(0),
            table: Mutex::new(None),
            input: AtomicU32::new(0),
        }))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Curve {
    /// Connects the audio thread. The last one gets the changes.
    pub(crate) fn reader(&self) -> TripleBufferReader<Table> {
        let (writer, reader) = triple_buffer(table(&points_of(&self.data())));
        *lock(&self.0.table) = Some(writer);
        reader
    }

    pub(crate) fn data(&self) -> TreeData {
        lock(&self.0.data).clone()
    }

    /// Takes a change from the window.
    pub(crate) fn set(&self, data: TreeData) {
        if let Some(writer) = lock(&self.0.table).as_mut() {
            writer.write(table(&points_of(&data)));
        }
        *lock(&self.0.data) = data;
    }

    /// Takes a curve from a preset or a session, which the window then shows.
    pub(crate) fn load(&self, data: &TreeData) {
        self.set(to_data(&points_of(data)));
        self.0.version.fetch_add(1, Ordering::Release);
    }

    pub(crate) fn version(&self) -> u64 {
        self.0.version.load(Ordering::Acquire)
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        self.data().to_bytes().unwrap_or_default()
    }

    pub(crate) fn load_bytes(&self, bytes: &[u8]) -> Result<(), PluginError> {
        if bytes.is_empty() {
            self.load(&to_data(&STRAIGHT));
            return Ok(());
        }
        self.load(&TreeData::from_bytes(bytes, Limits::default())?);
        Ok(())
    }

    pub(crate) fn to_json(&self) -> json::Value {
        self.data().to_json()
    }

    /// A preset without a curve gets a straight line.
    pub(crate) fn load_json(&self, value: &json::Value) {
        let data = TreeData::from_json(value);
        self.load(&data.unwrap_or_else(|_| to_data(&STRAIGHT)));
    }

    pub(crate) fn set_input(&self, input: f32) {
        self.0.input.store(input.to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn input(&self) -> f64 {
        f32::from_bits(self.0.input.load(Ordering::Relaxed)).into()
    }
}

pub(crate) fn point((x, y): Point) -> Tree {
    let tree = Tree::new("point");
    tree.set("x", x);
    tree.set("y", y);
    tree
}

fn to_data(points: &[Point]) -> TreeData {
    let children = points.iter().map(|&(x, y)| TreeData {
        kind: "point".to_owned(),
        properties: vec![
            ("x".to_owned(), Value::Float(x)),
            ("y".to_owned(), Value::Float(y)),
        ],
        children: Vec::new(),
    });
    TreeData {
        kind: "curve".to_owned(),
        properties: Vec::new(),
        children: children.collect(),
    }
}

/// The points from left to right, repaired if a file was damaged.
pub(crate) fn points_of(data: &TreeData) -> Vec<Point> {
    let read = |point: &TreeData, name: &str| {
        let found = point.properties.iter().find(|(key, _)| key == name);
        let value = found.and_then(|(_, value)| value.as_f64())?;
        value.is_finite().then(|| value.clamp(-1.0, 1.0))
    };
    let points = data.children.iter();
    let points = points.filter_map(|point| Some((read(point, "x")?, read(point, "y")?)));
    let mut points: Vec<Point> = points.collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points.dedup_by(|b, a| b.0 - a.0 < GAP * 0.5);
    points.truncate(MOST_POINTS);
    if points.len() < 2 {
        return STRAIGHT.to_vec();
    }
    points[0].0 = -1.0;
    let last = points.len() - 1;
    points[last].0 = 1.0;
    points
}

/// A smooth line through the points that never overshoots them.
pub(crate) struct Line {
    points: Vec<Point>,
    slopes: Vec<f64>,
}

impl Line {
    pub(crate) fn new(points: Vec<Point>) -> Self {
        let rise = |a: Point, b: Point| (b.1 - a.1) / (b.0 - a.0);
        let steps: Vec<_> = points.windows(2).map(|two| rise(two[0], two[1])).collect();
        let slopes = (0..points.len()).map(|index| {
            let before = index.checked_sub(1).map(|index| steps[index]);
            match (before, steps.get(index).copied()) {
                (Some(before), Some(after)) if before * after > 0.0 => {
                    let left = points[index].0 - points[index - 1].0;
                    let right = points[index + 1].0 - points[index].0;
                    let (a, b) = (2.0 * right + left, right + 2.0 * left);
                    (a + b) / (a / before + b / after)
                }
                (Some(_), Some(_)) => 0.0,
                (step, None) | (None, step) => step.unwrap_or(1.0),
            }
        });
        let slopes = slopes.collect();
        Self { points, slopes }
    }

    pub(crate) fn at(&self, x: f64) -> f64 {
        let x = x.clamp(-1.0, 1.0);
        let place = self.points.partition_point(|point| point.0 <= x);
        let right = place.clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[right - 1], self.points[right]);
        let width = b.0 - a.0;
        let t = (x - a.0) / width;
        let (square, cube) = (t * t, t * t * t);
        (2.0 * cube - 3.0 * square + 1.0) * a.1
            + (cube - 2.0 * square + t) * width * self.slopes[right - 1]
            + (3.0 * square - 2.0 * cube) * b.1
            + (cube - square) * width * self.slopes[right]
    }
}

fn table(points: &[Point]) -> Table {
    let line = Line::new(points.to_vec());
    let place = |index| index as f64 / STEPS as f64 * 2.0 - 1.0;
    (0..=STEPS)
        .map(|index| line.at(place(index)) as f32)
        .collect()
}

/// The output of a table for an input from -1 to 1.
pub(crate) fn look_up(table: &[f32], x: f64) -> f64 {
    let place = (x.clamp(-1.0, 1.0) + 1.0) / 2.0 * STEPS as f64;
    let index = (place as usize).min(STEPS - 1);
    let (a, b) = (f64::from(table[index]), f64::from(table[index + 1]));
    a + (b - a) * (place - index as f64)
}
