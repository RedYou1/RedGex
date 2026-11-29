use std::rc::Rc;

pub const PREFAB: [(char, &str); 3] = [
    (
        'w',
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_",
    ),
    ('d', "0123456789"),
    ('s', " \t\n"),
];

enum GroupScanTarget {
    RootAlternative,
    GroupEnd,
}

pub const fn next_or_in_root(text: &str) -> Option<usize> {
    scan_group_expression(text, GroupScanTarget::RootAlternative)
}

pub const fn get_end_of_group(text: &str) -> Option<usize> {
    scan_group_expression(text, GroupScanTarget::GroupEnd)
}

const fn scan_group_expression(text: &str, target: GroupScanTarget) -> Option<usize> {
    let mut inside: usize = 0;
    let mut escaped = false;
    let mut big_escaped = false;
    let mut i = 0;
    while i < text.len() {
        if text[i..=i] == *"\\" || escaped {
            escaped = !escaped;
        } else if !big_escaped && text[i..=i] == *"(" {
            inside += 1;
        } else if !big_escaped && text[i..=i] == *")" {
            if inside == 0 {
                return None;
            }
            inside -= 1;
            if inside == 0
                && let GroupScanTarget::GroupEnd = target
            {
                return Some(i);
            }
        } else if text[i..=i] == *"[" {
            big_escaped = true;
            inside += 1;
        } else if text[i..=i] == *"]" {
            big_escaped = false;
            if inside == 0 {
                return None;
            }
            inside -= 1;
        } else if inside == 0
            && text[i..=i] == *"|"
            && let GroupScanTarget::RootAlternative = target
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub const fn get_end_of_any(text: &str) -> Option<usize> {
    let mut inside: usize = 0;
    let mut escaped = false;
    let mut i = 0;
    while i < text.len() {
        if text[i..=i] == *"\\" || escaped {
            escaped = !escaped;
        } else if text[i..=i] == *"[" {
            inside += 1;
        } else if text[i..=i] == *"]" {
            if inside == 0 {
                return None;
            }
            inside -= 1;
            if inside == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

const ALPHA1: &str = "abcdefghijklmnopqrstuvwxyz";
const ALPHA2: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ALPHA3: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const NUMS: &str = "0123456789";
fn expand_range(start: char, end: char, pattern: &str) -> &'static str {
    if end.is_numeric() {
        let start_index = NUMS.find(start).unwrap();
        let end_index = NUMS.find(end).unwrap();
        &NUMS[start_index..=end_index]
    } else {
        let alphabet = if start.to_ascii_lowercase() == start {
            assert!(end.to_ascii_lowercase() == end, "expand_any:{pattern}");
            ALPHA1
        } else if end.to_ascii_lowercase() == end {
            ALPHA3
        } else {
            ALPHA2
        };
        let start_index = alphabet.find(start).unwrap();
        let end_index = alphabet.find(end).unwrap();
        &alphabet[start_index..=end_index]
    }
}

pub fn expand_any(text: &str) -> Rc<str> {
    let mut res = String::with_capacity(text.len());
    let mut escaped = false;
    let mut escaped_hyphen = false;
    for c in text.chars() {
        if escaped {
            if let Some(p) = PREFAB
                .iter()
                .find_map(|&(p1, p2)| p1.eq_ignore_ascii_case(&c).then_some(p2))
            {
                if c.to_ascii_lowercase() != c {
                    panic!("negative wildcard in [] not supported");
                }
                res += p;
                escaped_hyphen = false;
            } else {
                res.push(c);
                escaped_hyphen = c == '-';
            }
            escaped = false;
        } else if c == '\\' {
            escaped = true;
            escaped_hyphen = false;
        } else if !escaped_hyphen
            && let Some(last) = res.chars().last()
            && last == '-'
            && res
                .chars()
                .rev()
                .nth(1)
                .is_some_and(|previous| previous != '-')
        {
            res.pop();
            let prev = res.pop().unwrap();
            res += expand_range(prev, c, text);
            escaped_hyphen = false;
        } else {
            res.push(c);
            escaped_hyphen = false;
        }
    }
    Rc::from(res.as_str())
}

pub fn get_end_of_static(text: &str) -> usize {
    let mut res = 0;
    let mut escaped = false;
    for c in text.chars() {
        if escaped {
            if c.is_numeric()
                || PREFAB
                    .iter()
                    .find(|&(p, _)| c.eq_ignore_ascii_case(p))
                    .is_some()
            {
                return res - 1;
            }
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if "(){}[]|^$.*+?".contains(c) {
            return res;
        }
        res += 1;
    }
    res
}
