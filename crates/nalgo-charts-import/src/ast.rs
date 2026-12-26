//! The Pine subset as a tree: expressions, statements and the blocks indentation makes.

/// A position in the Pine text, 1-based.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pos {
    pub line: u32,
    pub col: u32,
}

/// An expression and where it starts.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct E {
    pub ex: Ex,
    pub pos: Pos,
}

/// What an expression is.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ex {
    Num(f64),
    Str(String),
    Bool(bool),
    Na,
    Color(String),
    /// A name, namespaces joined by dots.
    Name(String),
    /// `x[n]`.
    Index(Box<E>, Box<E>),
    /// A call of a dotted name.
    Call(String, Vec<Arg>),
    /// `-x`, `+x` or `not x`.
    Unary(&'static str, Box<E>),
    Binary(&'static str, Box<E>, Box<E>),
    /// `c ? a : b`.
    Ternary(Box<E>, Box<E>, Box<E>),
    /// `[a, b]`.
    Tuple(Vec<E>),
    /// An `if` or `switch` block used as a value.
    Block(Box<Block>),
}

/// A call argument, positional or named.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Arg {
    pub name: Option<String>,
    pub value: E,
}

/// An `if` or `switch` block.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    If(IfBlock),
    Switch(SwitchBlock),
}

/// `if` with its `else if` branches and its `else`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct IfBlock {
    pub branches: Vec<(E, Vec<S>)>,
    pub otherwise: Option<Vec<S>>,
}

/// `switch [subject]` with its cases; a case without a value is the default.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SwitchBlock {
    pub subject: Option<E>,
    pub cases: Vec<(Option<E>, Vec<S>)>,
}

/// A statement, where it starts and its source line.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct S {
    pub st: St,
    pub pos: Pos,
    pub text: String,
}

/// What a statement is.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum St {
    /// `[var] [type] name = value` or `[a, b] = value`.
    Decl {
        targets: Vec<String>,
        var: bool,
        ty: Option<String>,
        value: E,
    },
    /// `name := value`, `name += value` and the other compound assignments.
    Assign {
        target: String,
        op: &'static str,
        value: E,
    },
    If(IfBlock),
    Switch(SwitchBlock),
    /// `for var = from to to [by step]`.
    For {
        var: String,
        from: E,
        to: E,
        step: Option<E>,
        body: Vec<S>,
    },
    /// A call or other expression on its own.
    Expr(E),
    /// `name(params) => body`; a one-line body is a single expression statement.
    Func {
        name: String,
        params: Vec<(String, Option<E>)>,
        body: Vec<S>,
    },
    /// Something the translator does not read.
    Unsupported {
        what: String,
        message: String,
    },
}
