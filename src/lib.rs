#![feature(yield_expr)]
#![feature(gen_blocks)]
#![feature(const_cmp)]
#![feature(const_trait_impl)]
#![feature(const_index)]

mod parse;
#[cfg(test)]
mod test;
mod world;

use std::rc::Rc;
use world::{Node, World};

#[derive(Clone, Debug)]
pub struct RedGex {
    nodes: Rc<[Node]>,
    groups: usize,
    visible_groups: Rc<[bool]>,
    time_same: usize,
    ignore_case: bool,
    multiline: bool,
    dot_all: bool,
}

impl RedGex {
    pub fn new(pattern: &str) -> Self {
        Self::new_with_flags(pattern, "")
    }

    pub fn new_with_flags(pattern: &str, flags: &str) -> Self {
        let mut nodes = Vec::new();
        let mut groups = Vec::new();
        let mut sames = 0;

        let mut res = Vec::new();
        World::sub_construct(
            format!("({pattern})").as_str(),
            &mut nodes,
            &mut groups,
            &mut sames,
            vec![],
            &mut |_, elem| res.push(elem),
            true,
        );
        assert_eq!(res[0], 0);
        Self {
            nodes: Rc::from(nodes),
            groups: groups.len(),
            visible_groups: Rc::from(
                groups
                    .iter()
                    .map(|group| *group != usize::MAX)
                    .collect::<Vec<_>>(),
            ),
            time_same: sames,
            ignore_case: flags.contains('i'),
            multiline: flags.contains('m'),
            dot_all: flags.contains('s'),
        }
    }

    pub fn first_match<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        self.all_matchs(text).next()
    }

    pub fn all_matchs_vec<'a>(&self, text: &'a str) -> Vec<Vec<&'a str>> {
        self.all_matchs(text).collect()
    }

    pub fn all_matchs<'a>(&self, text: &'a str) -> impl Iterator<Item = Vec<&'a str>> {
        World::all_matchs(self, text)
    }

    pub(crate) fn matches_at(&self, text: &str, index: usize) -> bool {
        World::matches_at(self, text, index)
    }
}

impl From<&str> for RedGex {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
