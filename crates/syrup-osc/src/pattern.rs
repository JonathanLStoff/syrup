/// Whether an address pattern such as `/synth/*/{gain,mix}` matches an address.
///
/// `?` stands for one character, `*` for any number of them, `[a-f]` for one of a set, `[!a-f]`
/// for one outside it and `{one,two}` for one of several words. None of them match a `/`.
pub fn matches(pattern: &str, address: &str) -> bool {
    try_match(pattern.as_bytes(), address.as_bytes()).unwrap_or(false)
}

fn is_in_set(set: &[u8], byte: u8) -> bool {
    let (is_outside, set) = match set {
        [b'!', rest @ ..] => (true, rest),
        _ => (false, set),
    };
    let mut rest = set;
    let mut is_found = false;
    while let [first, after @ ..] = rest {
        rest = after;
        if let [b'-', last, after @ ..] = rest {
            let (low, high) = (first.min(last), first.max(last));
            is_found |= (*low..=*high).contains(&byte);
            rest = after;
        } else {
            is_found |= *first == byte;
        }
    }
    is_found != is_outside
}

/// Follows every possible match at once, so no pattern takes long. Returns `None` when the
/// pattern has an open bracket.
fn try_match(mut pattern: &[u8], address: &[u8]) -> Option<bool> {
    let mut reached = vec![false; address.len() + 1];
    reached[0] = true;
    while let [first, rest @ ..] = pattern {
        pattern = rest;
        let mut next = vec![false; reached.len()];
        let mut step = |accepts: &dyn Fn(u8) -> bool| {
            for (index, byte) in address.iter().enumerate() {
                next[index + 1] = reached[index] && accepts(*byte);
            }
        };
        match first {
            b'?' => step(&|byte| byte != b'/'),
            b'*' => {
                let mut is_open = false;
                for (index, next) in next.iter_mut().enumerate() {
                    is_open |= reached[index];
                    *next = is_open;
                    is_open &= address.get(index) != Some(&b'/');
                }
            }
            b'[' => {
                let end = pattern.iter().position(|byte| *byte == b']')?;
                let set = &pattern[..end];
                step(&|byte| byte != b'/' && is_in_set(set, byte));
                pattern = &pattern[end + 1..];
            }
            b'{' => {
                let end = pattern.iter().position(|byte| *byte == b'}')?;
                for word in pattern[..end].split(|byte| *byte == b',') {
                    for start in (0..address.len()).filter(|start| reached[*start]) {
                        if address[start..].starts_with(word) {
                            next[start + word.len()] = true;
                        }
                    }
                }
                pattern = &pattern[end + 1..];
            }
            literal => step(&|byte| byte == *literal),
        }
        if !next.contains(&true) {
            return Some(false);
        }
        reached = next;
    }
    reached.last().copied()
}
