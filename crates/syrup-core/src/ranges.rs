use std::ops::Range;

/// A set of numbers stored as ranges, such as selected rows or loaded parts of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RangeSet {
    ranges: Vec<Range<i64>>,
}

impl RangeSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// The ranges in order. They never touch or overlap.
    pub fn ranges(&self) -> &[Range<i64>] {
        &self.ranges
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// How many numbers the set holds.
    pub fn count(&self) -> u64 {
        self.ranges
            .iter()
            .map(|range| range.end.abs_diff(range.start))
            .sum()
    }

    pub fn contains(&self, value: i64) -> bool {
        let after = self.ranges.partition_point(|range| range.end <= value);
        self.ranges
            .get(after)
            .is_some_and(|range| range.start <= value)
    }

    pub fn contains_range(&self, wanted: Range<i64>) -> bool {
        let after = self
            .ranges
            .partition_point(|range| range.end <= wanted.start);
        wanted.is_empty()
            || self
                .ranges
                .get(after)
                .is_some_and(|range| range.start <= wanted.start && wanted.end <= range.end)
    }

    pub fn insert(&mut self, new: Range<i64>) {
        if new.is_empty() {
            return;
        }
        let first = self.ranges.partition_point(|range| range.end < new.start);
        let last = self.ranges.partition_point(|range| range.start <= new.end);
        let merged = if first < last {
            new.start.min(self.ranges[first].start)..new.end.max(self.ranges[last - 1].end)
        } else {
            new
        };
        self.ranges.splice(first..last, [merged]);
    }

    pub fn remove(&mut self, old: Range<i64>) {
        if old.is_empty() {
            return;
        }
        let first = self.ranges.partition_point(|range| range.end <= old.start);
        let last = self.ranges.partition_point(|range| range.start < old.end);
        if first >= last {
            return;
        }
        let before = self.ranges[first].start..old.start;
        let after = old.end..self.ranges[last - 1].end;
        let kept = [before, after]
            .into_iter()
            .filter(|range| !range.is_empty());
        self.ranges.splice(first..last, kept);
    }
}
