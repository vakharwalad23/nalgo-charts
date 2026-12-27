//! The mapper's state: translated values, what Pine names stand for, the vars that keep state,
//! and the statement bodies being built.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::ast::{E, Pos, S};
use super::model::{Model, Unit};
use super::names::Names;

/// The type of a translated value, as far as the mapper needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ty {
    Num,
    Bool,
    Str,
    Color,
    /// `na` alone, which fits any type.
    Na,
}

impl Ty {
    /// The declared type of a var, and the value it starts with.
    pub(super) fn var_type(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Num | Self::Na => Some(("number", "na")),
            Self::Bool => Some(("bool", "false")),
            Self::Str => Some(("text", "\"\"")),
            Self::Color => None,
        }
    }

    /// The type of a Pine type keyword.
    pub(super) fn of_keyword(word: &str) -> Option<Self> {
        match word {
            "int" | "float" => Some(Self::Num),
            "bool" => Some(Self::Bool),
            "string" => Some(Self::Str),
            "color" => Some(Self::Color),
            _ => None,
        }
    }
}

/// A translated expression.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tx {
    pub text: String,
    pub ty: Ty,
    /// Reads only series, inputs and constants, so indicators and history may take it.
    pub pure: bool,
    /// Fixed before the run: numbers, texts, colors and inputs.
    pub constant: bool,
    /// Needs no parentheses as an operand.
    pub atom: bool,
    /// The bar field it is exactly, such as `close`.
    pub field: Option<&'static str>,
    /// Pine transparency of a color, 0 to 100.
    pub alpha: Option<f64>,
}

impl Tx {
    /// A value that needs no parentheses.
    pub(super) fn atom(text: impl Into<String>, ty: Ty, pure: bool, constant: bool) -> Self {
        Self {
            text: text.into(),
            ty,
            pure,
            constant,
            atom: true,
            field: None,
            alpha: None,
        }
    }

    /// A constant number.
    pub(super) fn num(value: f64) -> Self {
        let text = super::expr::number_text(value);
        let atom = !text.starts_with('-');
        Self {
            atom,
            ..Self::atom(text, Ty::Num, true, true)
        }
    }

    /// A compound expression built from `parts`.
    pub(super) fn from(text: String, ty: Ty, parts: &[&Tx]) -> Self {
        Self {
            text,
            ty,
            pure: parts.iter().all(|p| p.pure),
            constant: parts.iter().all(|p| p.constant),
            atom: false,
            field: None,
            alpha: None,
        }
    }

    /// The text as an operand.
    pub(super) fn arg(&self) -> String {
        if self.atom {
            self.text.clone()
        } else {
            format!("({})", self.text)
        }
    }

    /// The number this is when it is a plain number.
    pub(super) fn literal(&self) -> Option<f64> {
        if self.constant {
            self.text.parse().ok()
        } else {
            None
        }
    }
}

/// One value or the values of a tuple.
#[derive(Clone, Debug)]
pub(super) enum Val {
    One(Tx),
    Many(Vec<Tx>),
}

/// Why a construct could not be translated.
#[derive(Clone, Debug)]
pub(super) struct Miss {
    pub pos: Pos,
    pub what: String,
    pub message: String,
}

impl Miss {
    pub(super) fn new(pos: Pos, what: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            pos,
            what: what.into(),
            message: message.into(),
        }
    }
}

pub(super) type TResult<T> = Result<T, Miss>;

/// A user function.
#[derive(Clone, Debug)]
pub(super) struct FuncDef {
    pub name: String,
    pub params: Vec<(String, Option<E>)>,
    pub body: Vec<S>,
    pub pos: Pos,
}

/// What a Pine name stands for.
#[derive(Clone, Debug)]
pub(super) enum Sym {
    /// A value spliced where the name is read: inputs, constants, loop counters, parameters.
    Value(Tx),
    /// A let, with its Pine definition for reading it at a longer timeframe.
    Let {
        tx: Tx,
        ast: E,
    },
    /// A var, by index into the mapper's vars.
    Var(usize),
    /// A plot, by title, for `fill`.
    Plot(String),
    /// A horizontal line, by title, for `fill`.
    Hline(String),
    Func(Rc<FuncDef>),
    /// Something that was dropped; reading it drops the reader too.
    Dropped,
}

/// A var and the vars that keep its earlier values.
#[derive(Clone, Debug)]
pub(super) struct VarInfo {
    pub name: String,
    pub ty: Ty,
    /// Holds a value before the first bar, which its history must not show.
    pub started: bool,
    /// `name_prev`, `name_prev2`, ...: the value one, two, ... bars ago.
    pub chain: Vec<String>,
}

/// A longer timeframe an expression is read at.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Htf {
    pub series: String,
    pub lookahead: bool,
    pub daily: bool,
}

/// Where an expression is translated.
#[derive(Clone, Debug, Default)]
pub(super) struct Cx {
    pub htf: Option<Htf>,
}

/// The mapper.
#[derive(Debug, Default)]
pub(super) struct Mapper {
    pub model: Model,
    pub names: Names,
    pub scopes: Vec<HashMap<String, Sym>>,
    /// Bodies being built; the first is the rule.
    pub bodies: Vec<Vec<Unit>>,
    pub vars: Vec<VarInfo>,
    pub first_bar: Option<String>,
    pub bar_index: Option<String>,
    /// Series by timeframe text, such as `1d`.
    pub series: HashMap<String, String>,
    pub titles: HashSet<String>,
    /// Defines written, by Pine function name; `None` for a function that cannot be one.
    pub defines: HashMap<String, Option<super::functions::Define>>,
    /// Functions being translated, to refuse recursion.
    pub calling: Vec<String>,
    /// Set when a define parameter lands where a value fixed before the run is needed.
    pub param_fixed: bool,
    /// Depth of let definitions read again at a longer timeframe.
    pub htf_depth: usize,
}

impl Mapper {
    pub(super) fn lookup(&self, name: &str) -> Option<&Sym> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    pub(super) fn bind(&mut self, name: &str, sym: Sym) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), sym);
        }
    }

    /// Appends a statement to the body being built.
    pub(super) fn push(&mut self, unit: Unit) {
        if let Some(body) = self.bodies.last_mut() {
            body.push(unit);
        }
    }

    /// A new var with its declaration.
    pub(super) fn new_var(
        &mut self,
        pos: Pos,
        wanted: &str,
        ty: Ty,
        initial: Option<&Tx>,
    ) -> TResult<usize> {
        let Some((type_word, start)) = ty.var_type() else {
            return Err(Miss::new(
                pos,
                "color var",
                "a color that changes from bar to bar cannot be kept; compute it where it is drawn",
            ));
        };
        let name = self.names.fresh(wanted);
        let initial = initial.filter(|t| t.constant && t.ty != Ty::Na);
        let text = match initial {
            Some(t) => format!("var {name} = {}", t.text),
            None => format!("var {name}: {type_word} = {start}"),
        };
        self.model.vars.push(Unit::line(pos, wanted, text));
        self.vars.push(VarInfo {
            name,
            ty,
            started: initial.is_some(),
            chain: Vec::new(),
        });
        Ok(self.vars.len() - 1)
    }

    /// The var holding the value of var `id` `back` bars ago.
    pub(super) fn earlier(&mut self, id: usize, back: usize) -> Option<String> {
        if back == 0 {
            return self.vars.get(id).map(|v| v.name.clone());
        }
        while self.vars.get(id)?.chain.len() < back {
            let info = self.vars.get(id)?;
            let k = info.chain.len() + 1;
            let wanted = if k == 1 {
                format!("{}_prev", info.name)
            } else {
                format!("{}_prev{k}", info.name)
            };
            let name = self.names.fresh(&wanted);
            self.vars.get_mut(id)?.chain.push(name);
        }
        self.vars.get(id)?.chain.get(back - 1).cloned()
    }

    /// The flag that holds on the first bar only.
    pub(super) fn first_bar(&mut self) -> String {
        if let Some(name) = &self.first_bar {
            return name.clone();
        }
        let name = self.names.fresh("first_bar");
        self.first_bar = Some(name.clone());
        name
    }

    /// The count of bars before this one, from 0.
    pub(super) fn bar_index(&mut self) -> String {
        if let Some(name) = &self.bar_index {
            return name.clone();
        }
        let name = self.names.fresh("bar_index");
        self.bar_index = Some(name.clone());
        name
    }
}
