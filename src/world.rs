use std::{
    collections::{HashSet, VecDeque},
    ops::{Range, RangeInclusive},
    rc::Rc,
};

use crate::{
    RedGex,
    parse::{
        PREFAB, expand_any, get_end_of_any, get_end_of_group, get_end_of_static, next_or_in_root,
    },
};

#[derive(Debug)]
enum Check {
    Start(),
    End(bool),

    LookAhead(Rc<RedGex>),
    StartGroup(Option<usize>),
    EndGroup(Option<usize>, usize),

    Static(Rc<str>),
    AnyOf(Rc<str>),
    NoneOf(Rc<str>),
    Dot,
    MultipleOf(usize, usize, RangeInclusive<usize>, bool),
    SameAs(usize),
}

#[derive(Debug)]
pub struct Node {
    check: Check,
    nexts: Vec<usize>,
}

impl Node {
    fn create(
        check: Check,
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        mut parents: Vec<usize>,
        push_end: bool,
    ) -> usize {
        let id = nodes.len();
        nodes.push(Node {
            check,
            nexts: Vec::new(),
        });
        parents.push(id);
        World::sub_construct(
            pattern,
            nodes,
            groups,
            sames,
            parents,
            &mut |nodes, elem| unsafe { nodes.as_mut_unchecked()[id].nexts.insert(0, elem) },
            push_end,
        );
        id
    }
}

#[derive(Debug, Clone)]
pub struct World {
    current_idx: usize,

    groups: Vec<Option<Range<usize>>>,
    register_group: Vec<Option<usize>>,
    nodes: Rc<[Node]>,
    current_node: Option<usize>,
    time_same: Vec<usize>,
    ignore_case: bool,
    multiline: bool,
    dot_all: bool,
}

impl From<&RedGex> for World {
    fn from(value: &RedGex) -> Self {
        Self {
            current_idx: 0,
            groups: vec![None; value.groups],
            register_group: vec![None; value.groups],
            nodes: value.nodes.clone(),
            current_node: Some(0),
            time_same: vec![0; value.time_same],
            ignore_case: value.ignore_case,
            multiline: value.multiline,
            dot_all: value.dot_all,
        }
    }
}

impl World {
    pub(crate) fn matches_at(regex: &RedGex, text: &str, index: usize) -> bool {
        if index > text.len() || !text.is_char_boundary(index) {
            return false;
        }
        let mut initial = World::from(regex);
        initial.current_idx = index;
        let mut pending = VecDeque::from([initial]);
        let mut visited = HashSet::new();
        while let Some(current) = pending.pop_front() {
            let Some(node) = current.current_node else {
                continue;
            };
            let key = (
                node,
                current.current_idx,
                current.groups.clone(),
                current.register_group.clone(),
                current.time_same.clone(),
            );
            if !visited.insert(key) {
                continue;
            }
            if matches!(current.nodes[node].check, Check::End(false)) {
                return true;
            }
            if let Some(next) = current.next(text) {
                pending.extend(next);
            }
        }
        false
    }

    pub gen fn all_matchs<'a>(redgex: &RedGex, text: &'a str) -> Vec<&'a str> {
        let mut futures = VecDeque::new();
        let mut start_index = 0;

        let mut res = Vec::new();
        loop {
            let current = if let Some(current) = futures.pop_front() {
                current
            } else if start_index <= text.len() {
                let mut w: World = redgex.into();
                w.current_idx = start_index;
                start_index += 1;
                w
            } else {
                break;
            };

            if let Some(node) = current.current_node
                && matches!(current.nodes[node].check, Check::End(false))
            {
                let r: Vec<&str> = current
                    .groups
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| redgex.visible_groups[*index])
                    .map(|(_, group)| {
                        if let Some(group) = group {
                            &text[group.clone()]
                        } else {
                            &text[0..0]
                        }
                    })
                    .collect();
                if !res.contains(&r) {
                    res.push(r.clone());
                    yield r;
                }
                continue;
            }

            if let Some(nexts) = current.next(text) {
                let mut insertion_index = 0;
                for next in nexts {
                    if next.current_node.is_some() {
                        futures.insert(insertion_index, next);
                        insertion_index += 1;
                    }
                }
            }
        }
    }

    fn char_at(text: &str, index: usize) -> Option<char> {
        text.get(index..)
            .and_then(|remaining| remaining.chars().next())
    }

    fn matches_check(&self, check: &Check, text: &str) -> bool {
        match check {
            Check::Start() => {
                self.current_idx == 0
                    || (self.multiline
                        && self.current_idx > 0
                        && text[..self.current_idx].ends_with('\n'))
            }
            Check::End(end) => {
                !end || self.current_idx == text.len()
                    || (self.multiline
                        && text
                            .get(self.current_idx..)
                            .is_some_and(|remaining| remaining.starts_with('\n')))
            }
            Check::StartGroup(_) => true,
            Check::LookAhead(assertion) => assertion.matches_at(text, self.current_idx),
            Check::Dot => Self::char_at(text, self.current_idx).is_some_and(|character| {
                self.dot_all || !matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}')
            }),
            Check::EndGroup(id, _) => id.is_none_or(|id| self.register_group[id].is_some()),
            Check::Static(check) => text
                .get(self.current_idx..)
                .and_then(|remaining| remaining.get(..check.len()))
                .is_some_and(|actual| {
                    if self.ignore_case {
                        actual.eq_ignore_ascii_case(check)
                    } else {
                        actual == check.as_ref()
                    }
                }),
            Check::AnyOf(poss) => Self::char_at(text, self.current_idx).is_some_and(|character| {
                poss.chars().any(|candidate| {
                    if self.ignore_case {
                        candidate.eq_ignore_ascii_case(&character)
                    } else {
                        candidate == character
                    }
                })
            }),
            Check::NoneOf(poss) => Self::char_at(text, self.current_idx).is_some_and(|character| {
                !poss.chars().any(|candidate| {
                    if self.ignore_case {
                        candidate.eq_ignore_ascii_case(&character)
                    } else {
                        candidate == character
                    }
                })
            }),
            Check::MultipleOf(_, _, _, _) => true, //later
            Check::SameAs(id) => {
                if let Some(r) = &self.groups[*id] {
                    self.current_idx < text.len()
                        && text[self.current_idx..].starts_with(&text[r.clone()])
                } else {
                    false
                }
            }
        }
    }

    fn consumed_length(
        current_idx: usize,
        check: &Check,
        text: &str,
        register_group: &mut [Option<usize>],
        groups: &mut [Option<Range<usize>>],
        time_same: &mut [usize],
    ) -> usize {
        match check {
            Check::Start() | Check::End(_) | Check::LookAhead(_) => 0,
            Check::StartGroup(id) => {
                if let Some(id) = id {
                    register_group[*id] = Some(current_idx);
                }
                0
            }
            Check::EndGroup(id, _) => {
                if let Some(id) = id {
                    groups[*id] = Some(register_group[*id].unwrap()..current_idx);
                }
                0
            }
            Check::Static(text) => text.len(),
            Check::AnyOf(_) | Check::NoneOf(_) | Check::Dot => {
                Self::char_at(text, current_idx).map_or(0, char::len_utf8)
            }
            Check::MultipleOf(_, same_id, _, _) => {
                time_same[*same_id] += 1;
                0
            }
            Check::SameAs(id) => groups[*id].as_ref().unwrap().len(),
        }
    }

    fn next(mut self, text: &str) -> Option<Vec<Self>> {
        let node_index = self.current_node.unwrap();
        let check = &self.nodes[node_index].check;
        if !self.matches_check(check, text) {
            return None;
        }
        let current_idx = self.current_idx
            + Self::consumed_length(
                self.current_idx,
                check,
                text,
                &mut self.register_group,
                &mut self.groups,
                &mut self.time_same,
            );
        let mut nexts = self.nodes[node_index].nexts.clone();
        if let Check::MultipleOf(id, same_id, range_inclusive, big_first) = check {
            let time = self.time_same[*same_id];
            let max_repetitions = text
                .chars()
                .count()
                .saturating_add(*range_inclusive.start())
                .saturating_add(1);
            if time > max_repetitions {
                return None;
            }
            if time < *range_inclusive.start() {
                nexts = vec![*id];
            } else if range_inclusive.contains(&time) {
                nexts.push(*id);
                if *big_first {
                    nexts.reverse();
                }
            } else {
                return None;
            }
        }
        Some(
            nexts
                .iter()
                .map(|&node| {
                    let mut w = self.clone();
                    w.current_node = Some(node);
                    w.current_idx = current_idx;
                    w
                })
                .collect(),
        )
    }

    fn push_to_leafs(nodes: &mut [Node], of: usize, id_to_add: usize) {
        fn push(nodes: &mut [Node], of: usize, id_to_add: usize, visited: &mut HashSet<usize>) {
            if of == id_to_add || !visited.insert(of) {
                return;
            }
            if nodes[of].nexts.is_empty() {
                nodes[of].nexts.push(id_to_add);
                return;
            }
            let nexts = nodes[of].nexts.clone();
            for next in nexts {
                push(nodes, next, id_to_add, visited);
            }
        }

        push(nodes, of, id_to_add, &mut HashSet::new());
    }

    const fn repeat_start(nodes: &[Node], parent: usize) -> usize {
        match &nodes[parent].check {
            Check::EndGroup(_, start) => *start,
            _ => parent,
        }
    }

    pub fn sub_construct(
        mut pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        if pattern.is_empty() {
            if push_end {
                let id = nodes.len();
                nodes.push(Node {
                    check: Check::End(false),
                    nexts: Vec::new(),
                });
                parent_push(nodes, id);
            }
            return;
        }
        if let Some(or) = next_or_in_root(pattern) {
            Self::sub_construct(
                &pattern[..or],
                nodes,
                groups,
                sames,
                parents.clone(),
                parent_push,
                push_end,
            );
            pattern = &pattern[(or + 1)..];
            while let Some(or) = next_or_in_root(pattern) {
                Self::sub_construct(
                    &pattern[..or],
                    nodes,
                    groups,
                    sames,
                    parents.clone(),
                    parent_push,
                    push_end,
                );
                pattern = &pattern[(or + 1)..];
            }
            Self::sub_construct(
                pattern,
                nodes,
                groups,
                sames,
                parents,
                parent_push,
                push_end,
            );
            return;
        }

        Self::construct_atom(
            pattern,
            nodes,
            groups,
            sames,
            parents,
            parent_push,
            push_end,
        );
    }

    fn construct_atom(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        match pattern.as_bytes() {
            [b'(', ..] => Self::construct_group(
                pattern,
                nodes,
                groups,
                sames,
                parents,
                parent_push,
                push_end,
            ),
            [b'[', ..] => Self::construct_character_class(
                pattern,
                nodes,
                groups,
                sames,
                parents,
                parent_push,
                push_end,
            ),
            [b'.', ..] | [b'^', ..] | [b'$', ..] | [b'\\', b'/', ..] => {
                Self::construct_simple_atom(
                    pattern,
                    nodes,
                    groups,
                    sames,
                    parents,
                    parent_push,
                    push_end,
                );
            }
            [b'?', ..] | [b'*', ..] | [b'+', ..] => Self::construct_quantifier(
                pattern,
                nodes,
                groups,
                sames,
                parents,
                parent_push,
                push_end,
            ),
            [b'\\', c, ..] if !".*+?(){}[]|^$\\".as_bytes().contains(c) => {
                Self::construct_escape(
                    pattern,
                    nodes,
                    groups,
                    sames,
                    parents,
                    parent_push,
                    push_end,
                );
            }
            [b'{', ..] => Self::construct_bounded_repetition(
                pattern,
                nodes,
                groups,
                sames,
                parents,
                parent_push,
                push_end,
            ),
            _ => Self::construct_static(
                pattern,
                nodes,
                groups,
                sames,
                parents,
                parent_push,
                push_end,
            ),
        }
    }

    fn construct_group(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        match pattern.as_bytes() {
            [b'(', b'?', b'=', ..] => {
                let end = get_end_of_group(pattern)
                    .expect("pattern not valid. end of assertion not found.");
                let assertion = Rc::new(RedGex::new(&pattern[3..end]));
                parent_push(
                    nodes,
                    Node::create(
                        Check::LookAhead(assertion),
                        &pattern[(end + 1)..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        push_end,
                    ),
                );
            }
            [b'(', b'?', b':', ..] => {
                let end =
                    get_end_of_group(pattern).expect("pattern not valid. end of group not found.");
                let id = Node::create(
                    Check::StartGroup(None),
                    &pattern[3..end],
                    nodes,
                    groups,
                    sames,
                    vec![],
                    false,
                );
                let end_id = Node::create(
                    Check::EndGroup(None, id),
                    &pattern[(end + 1)..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                );
                Self::push_to_leafs(nodes, id, end_id);
                parent_push(nodes, id);
            }
            [b'(', b'?', ..] => panic!("unsupported group syntax."),
            [b'(', ..] => {
                let end =
                    get_end_of_group(pattern).expect("pattern not valide. end of group not found.");
                let gid = groups.len();
                groups.push(usize::MAX); // Reserve the index before parsing nested groups.
                let id = Node::create(
                    Check::StartGroup(Some(gid)),
                    &pattern[1..end],
                    nodes,
                    groups,
                    sames,
                    vec![],
                    false,
                );
                groups[gid] = id;
                let end_id = Node::create(
                    Check::EndGroup(Some(gid), id),
                    &pattern[(end + 1)..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                );
                Self::push_to_leafs(nodes, id, end_id);
                parent_push(nodes, id);
            }
            _ => unreachable!(),
        }
    }

    fn construct_character_class(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        match pattern.as_bytes() {
            [b'[', b'^', b']', ..] => parent_push(
                nodes,
                Node::create(
                    Check::Dot,
                    &pattern[3..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            ),
            [b'[', b'^', ..] => {
                let end =
                    get_end_of_any(pattern).expect("pattern not valide. end of any not found.");
                parent_push(
                    nodes,
                    Node::create(
                        Check::NoneOf(expand_any(&pattern[2..end])),
                        &pattern[(end + 1)..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        push_end,
                    ),
                );
            }
            [b'[', ..] => {
                let end =
                    get_end_of_any(pattern).expect("pattern not valide. end of any not found.");
                parent_push(
                    nodes,
                    Node::create(
                        Check::AnyOf(expand_any(&pattern[1..end])),
                        &pattern[(end + 1)..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        push_end,
                    ),
                );
            }
            _ => unreachable!(),
        }
    }

    fn construct_simple_atom(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        let (check, rest) = match pattern.as_bytes() {
            [b'.', ..] => (Check::Dot, &pattern[1..]),
            [b'^', ..] => (Check::Start(), &pattern[1..]),
            [b'$', ..] => (Check::End(true), &pattern[1..]),
            [b'\\', b'/', ..] => (Check::Static(Rc::from("/")), &pattern[2..]),
            _ => unreachable!(),
        };
        parent_push(
            nodes,
            Node::create(check, rest, nodes, groups, sames, parents, push_end),
        );
    }

    fn construct_quantifier(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        let parent = *parents.last().unwrap();
        let atom_start = Self::repeat_start(nodes, parent);
        match pattern.as_bytes() {
            [b'?', ..] => {
                if let Check::MultipleOf(_, _, _, big_first) = &mut nodes[parent].check {
                    assert!(*big_first);
                    *big_first = false;
                    Self::sub_construct(
                        &pattern[1..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        parent_push,
                        push_end,
                    );
                } else {
                    let ggp = *parents.iter().nth_back(1).unwrap();
                    let same = *sames;
                    *sames += 1;
                    let id = Node::create(
                        Check::MultipleOf(atom_start, same, 0..=1, true),
                        &pattern[1..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        push_end,
                    );
                    nodes[ggp].nexts.push(id);
                    parent_push(nodes, id);
                }
            }
            [b'*', ..] => {
                let ggp = *parents.iter().nth_back(1).unwrap();
                let same = *sames;
                *sames += 1;
                let id = Node::create(
                    Check::MultipleOf(atom_start, same, 0..=usize::MAX, true),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                );
                nodes[ggp].nexts.push(id);
                parent_push(nodes, id);
            }
            [b'+', ..] => {
                let same = *sames;
                *sames += 1;
                let id = Node::create(
                    Check::MultipleOf(atom_start, same, 1..=usize::MAX, true),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                );
                parent_push(nodes, id);
            }
            _ => unreachable!(),
        }
    }

    fn construct_escape(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        let c = pattern.chars().nth(1).unwrap();
        if let Some(s) = PREFAB
            .iter()
            .find_map(|&(p, s)| p.eq_ignore_ascii_case(&c).then_some(s))
        {
            parent_push(
                nodes,
                Node::create(
                    if c.to_ascii_lowercase() == c {
                        Check::AnyOf(Rc::from(s))
                    } else {
                        Check::NoneOf(Rc::from(s))
                    },
                    &pattern[2..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            );
        } else if c.is_numeric() {
            let mut group = c.to_string();
            let mut rest = &pattern[2..];
            while let Some(c) = rest.chars().next()
                && c.is_numeric()
            {
                group.push(c);
                rest = &rest[1..];
            }
            *sames += 1;
            parent_push(
                nodes,
                Node::create(
                    Check::SameAs(group.parse().unwrap()),
                    rest,
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            );
        } else if c.is_ascii_punctuation() {
            parent_push(
                nodes,
                Node::create(
                    Check::Static(Rc::from(c.to_string())),
                    &pattern[2..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            );
        } else {
            panic!("escape '{c}' not supported.");
        }
    }

    fn construct_bounded_repetition(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        let end = pattern.find("}").unwrap();
        let inner = &pattern[1..end];
        if inner.contains(',') {
            let &[a, b] = &inner.split(',').collect::<Vec<&str>>()[..] else {
                panic!("MultipleOf {{}} format error");
            };
            let min = if a.is_empty() { 0 } else { a.parse().unwrap() };
            let max = if b.is_empty() {
                usize::MAX
            } else {
                b.parse().unwrap()
            };
            let ggp = if min == 0 {
                *parents.iter().nth_back(1).unwrap()
            } else {
                0
            };
            let atom_start = Self::repeat_start(nodes, *parents.last().unwrap());
            let same = *sames;
            *sames += 1;
            let id = Node::create(
                Check::MultipleOf(atom_start, same, min..=max, true),
                &pattern[(end + 1)..],
                nodes,
                groups,
                sames,
                parents,
                push_end,
            );
            if min == 0 {
                nodes[ggp].nexts.push(id);
            }
            parent_push(nodes, id);
        } else {
            let amount = inner.parse().unwrap();
            let atom_start = Self::repeat_start(nodes, *parents.last().unwrap());
            let same = *sames;
            *sames += 1;
            assert!(amount > 0);
            parent_push(
                nodes,
                Node::create(
                    Check::MultipleOf(atom_start, same, amount..=amount, true),
                    &pattern[(end + 1)..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            );
        }
    }

    fn construct_static(
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        parent_push: &mut impl FnMut(*mut Vec<Node>, usize),
        push_end: bool,
    ) {
        let end = get_end_of_static(pattern);
        let mut escape = false;
        parent_push(
            nodes,
            Node::create(
                Check::Static(Rc::from(
                    pattern[..end]
                        .chars()
                        .filter(|c| {
                            if *c == '\\' {
                                if escape {
                                    escape = false;
                                    true
                                } else {
                                    escape = true;
                                    false
                                }
                            } else {
                                escape = false;
                                true
                            }
                        })
                        .collect::<String>(),
                )),
                &pattern[end..],
                nodes,
                groups,
                sames,
                parents,
                push_end,
            ),
        );
    }
}
