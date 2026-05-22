use std::{
    collections::VecDeque,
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

    StartGroup(usize),
    EndGroup(usize),

    Static(Rc<str>),
    AnyOf(Rc<str>),
    NoneOf(Rc<str>),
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

    fn create_dont_append_parent(
        check: Check,
        pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        parents: Vec<usize>,
        push_end: bool,
    ) -> usize {
        let id = nodes.len();
        nodes.push(Node {
            check,
            nexts: Vec::new(),
        });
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
        }
    }
}

impl World {
    pub gen fn all_matchs<'a>(redgex: &RedGex, text: &'a str) -> Vec<&'a str> {
        let mut futures = VecDeque::new();
        let mut i = 0;

        let mut res = Vec::new();
        loop {
            let current = if let Some(current) = futures.pop_front() {
                current
            } else if i < text.len() {
                let mut w: World = redgex.into();
                w.current_idx = i;
                i += 1;
                w
            } else {
                break;
            };

            if let Some(nexts) = current.next(text) {
                let mut i = 0;
                for next in nexts {
                    if let Some(node) = next.current_node {
                        if let Check::End(false) = next.nodes[node].check {
                            let r: Vec<&str> = next
                                .groups
                                .iter()
                                .map(|g| {
                                    if let Some(g) = g {
                                        &text[g.clone()]
                                    } else {
                                        &text[0..0]
                                    }
                                })
                                .collect();
                            if !res.contains(&r) {
                                res.push(r.clone());
                                yield r;
                            }
                        } else {
                            futures.insert(i, next);
                            i += 1;
                        }
                    }
                }
            }
        }
    }

    fn next(mut self, text: &str) -> Option<Vec<Self>> {
        let current_node = &self.nodes[self.current_node.unwrap()];
        if !match &current_node.check {
            Check::Start() => self.current_idx == 0,
            Check::End(end) => !end || self.current_idx == text.len(),
            Check::StartGroup(_) => true,
            Check::EndGroup(id) => self.register_group[*id].is_some(),
            Check::Static(check) => {
                self.current_idx < text.len()
                    && text[self.current_idx..].starts_with(check.as_ref())
            }
            Check::AnyOf(poss) => {
                self.current_idx < text.len()
                    && poss.contains(&text[self.current_idx..=self.current_idx])
            }
            Check::NoneOf(poss) => {
                self.current_idx < text.len()
                    && !poss.contains(&text[self.current_idx..=self.current_idx])
            }
            Check::MultipleOf(_, _, _, _) => true, //later
            Check::SameAs(id) => {
                if let Some(r) = &self.groups[*id] {
                    self.current_idx < text.len()
                        && text[self.current_idx..].starts_with(&text[r.clone()])
                } else {
                    false
                }
            }
        } {
            return None;
        }
        let current_idx = self.current_idx
            + match &current_node.check {
                Check::Start() | Check::End(_) => 0,
                Check::StartGroup(id) => {
                    self.register_group[*id] = Some(self.current_idx);
                    0
                }
                Check::EndGroup(id) => {
                    self.groups[*id] = Some(self.register_group[*id].unwrap()..self.current_idx);
                    0
                }
                Check::Static(text) => text.len(),
                Check::AnyOf(_) | Check::NoneOf(_) => 1,
                Check::MultipleOf(_, same_id, _, _) => {
                    self.time_same[*same_id] += 1;
                    0
                }
                Check::SameAs(id) => self.groups[*id].as_ref().unwrap().len(),
            };
        let mut nexts = current_node.nexts.clone();
        if let Check::MultipleOf(id, same_id, range_inclusive, big_first) = &current_node.check {
            let time = self.time_same[*same_id];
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
        if of == id_to_add {
        } else if nodes[of].nexts.is_empty() {
            nodes[of].nexts.push(id_to_add);
        } else {
            let nexts = nodes[of].nexts.clone();
            let mut i = 0;
            while i < nexts.len() {
                World::push_to_leafs(nodes, nexts[i], id_to_add);
                i += 1;
            }
        }
    }

    pub fn sub_construct(
        mut pattern: &str,
        nodes: &mut Vec<Node>,
        groups: &mut Vec<usize>,
        sames: &mut usize,
        mut parents: Vec<usize>,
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

        match pattern.as_bytes() {
            [b'(', b'?', ..] => panic!("none capturing group not supported."),
            [b'(', ..] => {
                let end =
                    get_end_of_group(pattern).expect("pattern not valide. end of group not found.");
                let gid = groups.len();
                groups.push(usize::MAX); //allocate the location
                let id = Node::create(
                    Check::StartGroup(gid),
                    &pattern[1..end],
                    nodes,
                    groups,
                    sames,
                    vec![],
                    false,
                );
                groups[gid] = id;

                parents.push(id);
                let end_id = Node::create_dont_append_parent(
                    Check::EndGroup(gid),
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
                )
            }
            [b'.', ..] => parent_push(
                nodes,
                Node::create(
                    Check::NoneOf(Rc::from("")),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            ),
            [b'?', ..] => {
                if let Check::MultipleOf(_, _, _, big_first) =
                    &mut nodes[*parents.last().unwrap()].check
                {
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
                    let r = Node::create(
                        Check::MultipleOf(*parents.last().unwrap(), same, 0..=1, true),
                        &pattern[1..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        push_end,
                    );
                    nodes[ggp].nexts.push(r);
                    parent_push(nodes, r)
                }
            }
            [b'*', ..] => {
                let ggp = *parents.iter().nth_back(1).unwrap();
                let same = *sames;
                *sames += 1;
                let r = Node::create(
                    Check::MultipleOf(*parents.last().unwrap(), same, 0..=usize::MAX, true),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                );
                nodes[ggp].nexts.push(r);
                parent_push(nodes, r)
            }
            [b'+', ..] => {
                let same = *sames;
                *sames += 1;
                let r = Node::create(
                    Check::MultipleOf(*parents.last().unwrap(), same, 1..=usize::MAX, true),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                );
                parent_push(nodes, r)
            }
            [b'^', ..] => parent_push(
                nodes,
                Node::create(
                    Check::Start(),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            ),
            [b'$', ..] => parent_push(
                nodes,
                Node::create(
                    Check::End(true),
                    &pattern[1..],
                    nodes,
                    groups,
                    sames,
                    parents,
                    push_end,
                ),
            ),
            [b'\\', c, ..] if !".*+?(){}[]|^$\\".as_bytes().contains(c) => {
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
                    )
                } else if c.is_numeric() {
                    let mut group = c.to_string();
                    let mut pattern = &pattern[2..];
                    while let Some(c) = pattern.chars().next()
                        && c.is_numeric()
                    {
                        group.push(c);
                        pattern = &pattern[1..];
                    }
                    *sames += 1;
                    parent_push(
                        nodes,
                        Node::create(
                            Check::SameAs(group.parse().unwrap()),
                            pattern,
                            nodes,
                            groups,
                            sames,
                            parents,
                            push_end,
                        ),
                    )
                } else {
                    panic!("escape '{c}' not supported.");
                }
            }
            [b'{', ..] => {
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
                    let same = *sames;
                    *sames += 1;
                    let r = Node::create(
                        Check::MultipleOf(*parents.last().unwrap(), same, min..=max, true),
                        &pattern[(end + 1)..],
                        nodes,
                        groups,
                        sames,
                        parents,
                        push_end,
                    );
                    if min == 0 {
                        nodes[ggp].nexts.push(r);
                    }
                    parent_push(nodes, r)
                } else {
                    let amount = inner.parse().unwrap();
                    let same = *sames;
                    *sames += 1;
                    assert!(amount > 0);
                    parent_push(
                        nodes,
                        Node::create(
                            Check::MultipleOf(
                                *parents.last().unwrap(),
                                same,
                                amount..=amount,
                                true,
                            ),
                            &pattern[(end + 1)..],
                            nodes,
                            groups,
                            sames,
                            parents,
                            push_end,
                        ),
                    )
                }
            }
            _ => {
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
                )
            }
        }
    }
}
