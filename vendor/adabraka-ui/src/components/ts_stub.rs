//! tree-sitter stand-ins for wasm — tree-sitter-language 0.1.x has no 0.26
//! wasm shim, so grammars stay native-only. These types satisfy the editor's
//! call sites while parsing nothing: every query and traversal returns
//! empty, which degrades to plain text with no folds or highlighting.

use std::ops::Range;

#[derive(Clone, Copy, Debug, Default)]
pub struct Point {
    pub row: usize,
    pub column: usize,
}

impl Point {
    pub fn new(row: usize, column: usize) -> Self {
        Self { row, column }
    }
}

pub struct Language;

#[derive(Default)]
pub struct Parser;

impl Parser {
    pub fn new() -> Self {
        Self
    }

    pub fn set_language(&mut self, _lang: &Language) -> Result<(), ()> {
        Ok(())
    }

    pub fn parse(&mut self, _text: &str, _old: Option<&Tree>) -> Option<Tree> {
        Some(Tree)
    }

    pub fn parse_with_options<T: AsRef<[u8]>, F: FnMut(usize, Point) -> T>(
        &mut self,
        _callback: &mut F,
        _old: Option<&Tree>,
        _options: Option<ParseOptions>,
    ) -> Option<Tree> {
        Some(Tree)
    }
}

pub struct Tree;

impl Tree {
    pub fn root_node(&self) -> Node {
        Node
    }

    pub fn edit(&mut self, _edit: &InputEdit) {}
}

#[derive(Clone, Copy)]
pub struct Node;

impl Node {
    pub fn kind(&self) -> &'static str {
        ""
    }

    pub fn start_position(&self) -> Point {
        Point::default()
    }

    pub fn end_position(&self) -> Point {
        Point::default()
    }

    pub fn start_byte(&self) -> usize {
        0
    }

    pub fn end_byte(&self) -> usize {
        0
    }

    pub fn byte_range(&self) -> Range<usize> {
        0..0
    }

    pub fn child(&self, _i: u32) -> Option<Node> {
        None
    }

    pub fn child_count(&self) -> usize {
        0
    }

    pub fn parent(&self) -> Option<Node> {
        None
    }

    pub fn descendant_for_point_range(&self, _start: Point, _end: Point) -> Option<Node> {
        None
    }

    pub fn walk(&self) -> TreeCursor {
        TreeCursor
    }
}

pub struct TreeCursor;

impl TreeCursor {
    pub fn node(&self) -> Node {
        Node
    }

    pub fn goto_first_child(&mut self) -> bool {
        false
    }

    pub fn goto_next_sibling(&mut self) -> bool {
        false
    }

    pub fn goto_parent(&mut self) -> bool {
        false
    }
}

pub struct Query;

impl Query {
    pub fn new(_lang: &Language, _src: &str) -> Result<Query, ()> {
        Ok(Query)
    }

    pub fn capture_names(&self) -> &[&'static str] {
        &[]
    }
}

pub struct QueryCursor;

impl QueryCursor {
    pub fn new() -> Self {
        Self
    }

    pub fn set_byte_range(&mut self, _range: Range<usize>) {}

    pub fn matches<'a, T: Iterator>(
        &'a mut self,
        _query: &'a Query,
        _node: Node,
        _text_provider: impl FnMut(Node) -> T,
    ) -> Matches {
        Matches
    }
}

pub struct Matches;

impl Matches {
    pub fn next(&mut self) -> Option<QueryMatch<'static>> {
        None
    }
}

pub struct QueryMatch<'a> {
    pub captures: &'a [QueryCapture],
}

#[derive(Clone, Copy)]
pub struct QueryCapture {
    pub index: u32,
    pub node: Node,
}

pub struct InputEdit {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub start_position: Point,
    pub old_end_position: Point,
    pub new_end_position: Point,
}

pub struct ParseOptions;
