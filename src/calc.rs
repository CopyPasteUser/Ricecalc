//! Calculator engine: exact `rust_decimal::Decimal` arithmetic for Standard mode
//! (no `0.1 + 0.2` float artefacts) and an expression evaluator for Scientific mode.
use crate::config::{AngleUnit, CalcMode};
use rust_decimal::Decimal;
use std::str::FromStr;

pub const MAX_HISTORY: usize = 50;
const MAX_INPUT_DIGITS: usize = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "−",
            Self::Mul => "×",
            Self::Div => "÷",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SciFn {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Ln,
    Log10,
    TenPow,
    Exp,
    Factorial,
    Abs,
    Sqrt,
    Square,
    Recip,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalcError {
    DivisionByZero,
    InvalidInput,
    Overflow,
}

impl CalcError {
    pub fn message_key(self) -> &'static str {
        match self {
            Self::DivisionByZero => "Cannot divide by zero",
            Self::InvalidInput => "Invalid input",
            Self::Overflow => "Overflow",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryEntry {
    pub expr: String,
    pub result: String,
}

#[derive(Clone, Debug)]
pub struct CalcEngine {
    pub mode: CalcMode,
    pub angle: AngleUnit,
    pub input: String,
    pub expr_line: String,
    pub error: Option<CalcError>,
    pub history: Vec<HistoryEntry>,

    // Standard mode exact Decimal state
    acc: Option<Decimal>,
    pending: Option<Op>,
    last_op: Option<(Op, Decimal)>,
    replace_next: bool,
    memory: Option<Decimal>,

    // Scientific expression buffer
    sci_expr: String,
    sci_just_evaluated: bool,
}

impl CalcEngine {
    pub fn new(mode: CalcMode, angle: AngleUnit) -> Self {
        Self {
            mode,
            angle,
            input: "0".to_owned(),
            expr_line: String::new(),
            error: None,
            history: Vec::new(),
            acc: None,
            pending: None,
            last_op: None,
            replace_next: true,
            memory: None,
            sci_expr: String::new(),
            sci_just_evaluated: false,
        }
    }

    pub fn set_mode(&mut self, mode: CalcMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.clear_all();
    }

    pub fn set_angle(&mut self, angle: AngleUnit) {
        self.angle = angle;
    }

    pub fn has_memory(&self) -> bool {
        self.memory.is_some()
    }

    pub fn pending_op(&self) -> Option<Op> {
        if self.mode == CalcMode::Standard {
            self.pending
        } else {
            None
        }
    }

    pub fn display_text(&self) -> String {
        if let Some(err) = self.error {
            return err.message_key().to_owned();
        }
        if self.mode == CalcMode::Scientific
            && !self.sci_expr.is_empty()
            && !self.sci_just_evaluated
        {
            return self.sci_expr.clone();
        }
        self.input.clone()
    }

    pub fn display_number(&self) -> String {
        self.input.clone()
    }

    pub fn clear_all(&mut self) {
        self.input = "0".to_owned();
        self.expr_line.clear();
        self.error = None;
        self.acc = None;
        self.pending = None;
        self.last_op = None;
        self.replace_next = true;
        self.sci_expr.clear();
        self.sci_just_evaluated = false;
    }

    pub fn clear_entry(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        if self.mode == CalcMode::Scientific {
            self.sci_expr.clear();
            self.sci_just_evaluated = false;
        }
        self.input = "0".to_owned();
        self.replace_next = true;
    }

    pub fn backspace(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        if self.mode == CalcMode::Scientific {
            if self.sci_just_evaluated {
                self.sci_expr.clear();
                self.sci_just_evaluated = false;
                self.input = "0".to_owned();
                return;
            }
            if !self.sci_expr.is_empty() {
                self.sci_expr.pop();
                if self.sci_expr.is_empty() {
                    self.input = "0".to_owned();
                }
                return;
            }
        }
        if self.replace_next {
            return;
        }
        self.input.pop();
        if self.input.is_empty() || self.input == "-" {
            self.input = "0".to_owned();
            self.replace_next = true;
        }
    }

    pub fn push_digit(&mut self, digit: char) {
        if !digit.is_ascii_digit() {
            return;
        }
        if self.error.is_some() {
            self.clear_all();
        }
        if self.mode == CalcMode::Scientific {
            if self.sci_just_evaluated {
                self.sci_expr.clear();
                self.expr_line.clear();
                self.sci_just_evaluated = false;
            }
            self.sci_expr.push(digit);
            self.input = self.sci_expr.clone();
            return;
        }
        if self.replace_next {
            self.input = digit.to_string();
            self.replace_next = false;
        } else {
            let digits = self.input.chars().filter(char::is_ascii_digit).count();
            if digits >= MAX_INPUT_DIGITS {
                return;
            }
            if self.input == "0" {
                self.input = digit.to_string();
            } else {
                self.input.push(digit);
            }
        }
    }

    pub fn push_decimal(&mut self) {
        if self.error.is_some() {
            self.clear_all();
        }
        if self.mode == CalcMode::Scientific {
            if self.sci_just_evaluated {
                self.sci_expr.clear();
                self.expr_line.clear();
                self.sci_just_evaluated = false;
            }
            let last_num = self
                .sci_expr
                .rsplit(['+', '-', '*', '/', '^', '(', ' '])
                .next()
                .unwrap_or("");
            if !last_num.contains('.') {
                if last_num.is_empty() {
                    self.sci_expr.push('0');
                }
                self.sci_expr.push('.');
                self.input = self.sci_expr.clone();
            }
            return;
        }
        if self.replace_next {
            self.input = "0.".to_owned();
            self.replace_next = false;
        } else if !self.input.contains('.') {
            self.input.push('.');
        }
    }

    pub fn push_paren(&mut self, ch: char) {
        if self.mode != CalcMode::Scientific || (ch != '(' && ch != ')') {
            return;
        }
        if self.error.is_some() {
            self.clear_all();
        }
        if self.sci_just_evaluated {
            self.sci_expr.clear();
            self.expr_line.clear();
            self.sci_just_evaluated = false;
        }
        self.sci_expr.push(ch);
        self.input = self.sci_expr.clone();
    }

    pub fn push_const(&mut self, name: &str, value: f64) {
        if self.error.is_some() {
            self.clear_all();
        }
        if self.mode == CalcMode::Scientific {
            if self.sci_just_evaluated {
                self.sci_expr.clear();
                self.expr_line.clear();
                self.sci_just_evaluated = false;
            }
            self.sci_expr.push_str(name);
            self.input = self.sci_expr.clone();
        } else if let Ok(d) = Decimal::from_str(&format_f64(value)) {
            self.input = format_decimal(d);
            self.replace_next = true;
        }
    }

    pub fn push_power(&mut self) {
        if self.mode != CalcMode::Scientific {
            return;
        }
        if self.error.is_some() {
            self.clear_all();
        }
        if self.sci_just_evaluated {
            self.sci_expr = self.input.clone();
            self.sci_just_evaluated = false;
        } else if self.sci_expr.is_empty() {
            self.sci_expr = self.input.clone();
        }
        self.sci_expr.push('^');
        self.input = self.sci_expr.clone();
    }

    pub fn push_op(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        if self.mode == CalcMode::Scientific {
            let sym = match op {
                Op::Add => '+',
                Op::Sub => '-',
                Op::Mul => '*',
                Op::Div => '/',
            };
            if self.sci_just_evaluated {
                self.sci_expr = self.input.clone();
                self.sci_just_evaluated = false;
            } else if self.sci_expr.is_empty() {
                self.sci_expr = self.input.clone();
            }
            if let Some(last) = self.sci_expr.chars().last()
                && ['+', '-', '*', '/'].contains(&last)
            {
                self.sci_expr.pop();
            }
            self.sci_expr.push(sym);
            self.input = self.sci_expr.clone();
            return;
        }

        let current = self.parse_decimal_input();
        if let (Some(acc), Some(pending)) = (self.acc, self.pending) {
            if !self.replace_next {
                match apply_decimal_op(acc, pending, current) {
                    Ok(res) => {
                        self.acc = Some(res);
                        self.input = format_decimal(res);
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.acc = None;
                        self.pending = None;
                        self.expr_line.clear();
                        return;
                    }
                }
            }
        } else {
            self.acc = Some(current);
        }
        self.pending = Some(op);
        self.replace_next = true;
        self.last_op = None;
        if let Some(acc) = self.acc {
            self.expr_line = format!("{} {}", format_decimal(acc), op.symbol());
        }
    }

    pub fn equals(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.mode == CalcMode::Scientific {
            let raw = if self.sci_expr.is_empty() {
                self.input.clone()
            } else {
                self.sci_expr.clone()
            };
            match eval_sci_expr(&raw, self.angle) {
                Ok(val) => {
                    let formatted = format_f64(val);
                    self.expr_line = format!("{raw} =");
                    self.record_history(raw, formatted.clone());
                    self.input = formatted.clone();
                    self.sci_expr = formatted;
                    self.sci_just_evaluated = true;
                }
                Err(err) => {
                    self.error = Some(err);
                    self.expr_line.clear();
                }
            }
            return;
        }

        let current = self.parse_decimal_input();
        if let (Some(acc), Some(op)) = (self.acc, self.pending) {
            match apply_decimal_op(acc, op, current) {
                Ok(res) => {
                    let expr = format!(
                        "{} {} {}",
                        format_decimal(acc),
                        op.symbol(),
                        format_decimal(current)
                    );
                    let result = format_decimal(res);
                    self.expr_line = format!("{expr} =");
                    self.record_history(expr, result.clone());
                    self.input = result;
                    self.acc = Some(res);
                    self.pending = None;
                    self.last_op = Some((op, current));
                    self.replace_next = true;
                }
                Err(e) => {
                    self.error = Some(e);
                    self.acc = None;
                    self.pending = None;
                    self.last_op = None;
                    self.expr_line.clear();
                }
            }
        } else if let Some((op, rhs)) = self.last_op {
            match apply_decimal_op(current, op, rhs) {
                Ok(res) => {
                    let expr = format!(
                        "{} {} {}",
                        format_decimal(current),
                        op.symbol(),
                        format_decimal(rhs)
                    );
                    let result = format_decimal(res);
                    self.expr_line = format!("{expr} =");
                    self.record_history(expr, result.clone());
                    self.input = result;
                    self.acc = Some(res);
                    self.replace_next = true;
                }
                Err(e) => {
                    self.error = Some(e);
                    self.acc = None;
                    self.last_op = None;
                    self.expr_line.clear();
                }
            }
        }
    }

    pub fn negate(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.mode == CalcMode::Scientific {
            let val = self.eval_current_sci();
            match val {
                Ok(v) => {
                    let s = format_f64(-v);
                    self.input = s.clone();
                    self.sci_expr = s;
                    self.sci_just_evaluated = true;
                }
                Err(e) => self.error = Some(e),
            }
            return;
        }
        let d = self.parse_decimal_input();
        self.input = format_decimal(-d);
    }

    pub fn percent(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.mode == CalcMode::Scientific {
            match self.eval_current_sci() {
                Ok(v) => {
                    let s = format_f64(v / 100.0);
                    self.input = s.clone();
                    self.sci_expr = s;
                    self.sci_just_evaluated = true;
                }
                Err(e) => self.error = Some(e),
            }
            return;
        }
        let cur = self.parse_decimal_input();
        let hundred = Decimal::from(100);
        let pct = match (self.acc, self.pending) {
            (Some(acc), Some(Op::Add | Op::Sub)) => (acc * cur) / hundred,
            _ => cur / hundred,
        };
        self.input = format_decimal(pct);
        self.replace_next = true;
    }

    pub fn reciprocal(&mut self) {
        self.apply_unary_std(|d| {
            if d.is_zero() {
                Err(CalcError::DivisionByZero)
            } else {
                Decimal::ONE.checked_div(d).ok_or(CalcError::Overflow)
            }
        });
    }

    pub fn square(&mut self) {
        self.apply_unary_std(|d| d.checked_mul(d).ok_or(CalcError::Overflow));
    }

    pub fn sqrt(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.mode == CalcMode::Scientific {
            self.apply_sci_fn(SciFn::Sqrt);
            return;
        }
        let d = self.parse_decimal_input();
        if d.is_sign_negative() {
            self.error = Some(CalcError::InvalidInput);
            return;
        }
        match decimal_sqrt(d) {
            Ok(res) => {
                self.expr_line = format!("√({})", format_decimal(d));
                self.input = format_decimal(res);
                self.replace_next = true;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn apply_sci_fn(&mut self, func: SciFn) {
        if self.error.is_some() {
            return;
        }
        let val = match self.eval_current_sci() {
            Ok(v) => v,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        let to_rad = |x: f64| match self.angle {
            AngleUnit::Deg => x.to_radians(),
            AngleUnit::Rad => x,
        };
        let from_rad = |x: f64| match self.angle {
            AngleUnit::Deg => x.to_degrees(),
            AngleUnit::Rad => x,
        };
        let (label, res): (&str, Result<f64, CalcError>) = match func {
            SciFn::Sin => ("sin", Ok(to_rad(val).sin())),
            SciFn::Cos => ("cos", Ok(to_rad(val).cos())),
            SciFn::Tan => {
                if self.angle == AngleUnit::Deg && (val % 180.0).abs() == 90.0 {
                    ("tan", Err(CalcError::InvalidInput))
                } else {
                    ("tan", Ok(to_rad(val).tan()))
                }
            }
            SciFn::Asin => (
                "asin",
                if (-1.0..=1.0).contains(&val) {
                    Ok(from_rad(val.asin()))
                } else {
                    Err(CalcError::InvalidInput)
                },
            ),
            SciFn::Acos => (
                "acos",
                if (-1.0..=1.0).contains(&val) {
                    Ok(from_rad(val.acos()))
                } else {
                    Err(CalcError::InvalidInput)
                },
            ),
            SciFn::Atan => ("atan", Ok(from_rad(val.atan()))),
            SciFn::Ln => (
                "ln",
                if val > 0.0 {
                    Ok(val.ln())
                } else {
                    Err(CalcError::InvalidInput)
                },
            ),
            SciFn::Log10 => (
                "log",
                if val > 0.0 {
                    Ok(val.log10())
                } else {
                    Err(CalcError::InvalidInput)
                },
            ),
            SciFn::TenPow => ("10^", Ok(10.0_f64.powf(val))),
            SciFn::Exp => ("e^", Ok(val.exp())),
            SciFn::Factorial => ("fact", factorial(val)),
            SciFn::Abs => ("abs", Ok(val.abs())),
            SciFn::Sqrt => (
                "√",
                if val >= 0.0 {
                    Ok(val.sqrt())
                } else {
                    Err(CalcError::InvalidInput)
                },
            ),
            SciFn::Square => ("sqr", Ok(val * val)),
            SciFn::Recip => (
                "1/",
                if val == 0.0 {
                    Err(CalcError::DivisionByZero)
                } else {
                    Ok(1.0 / val)
                },
            ),
        };
        match res {
            Ok(out) if out.is_finite() => {
                let s = format_f64(out);
                let expr = format!("{label}({})", format_f64(val));
                self.expr_line = format!("{expr} =");
                self.record_history(expr, s.clone());
                self.input = s.clone();
                self.sci_expr = s;
                self.sci_just_evaluated = true;
            }
            Ok(_) => self.error = Some(CalcError::Overflow),
            Err(e) => self.error = Some(e),
        }
    }

    pub fn memory_clear(&mut self) {
        self.memory = None;
    }

    pub fn memory_recall(&mut self) {
        if let Some(m) = self.memory {
            self.error = None;
            let s = format_decimal(m);
            self.input = s.clone();
            if self.mode == CalcMode::Scientific {
                if self.sci_just_evaluated {
                    self.sci_expr = s;
                    self.sci_just_evaluated = false;
                } else {
                    self.sci_expr.push_str(&s);
                    self.input = self.sci_expr.clone();
                }
            } else {
                self.replace_next = true;
            }
        }
    }

    pub fn memory_store(&mut self) {
        if self.error.is_none() {
            self.memory = Some(self.parse_decimal_input());
            self.replace_next = true;
        }
    }

    pub fn memory_add(&mut self) {
        if self.error.is_none() {
            let cur = self.parse_decimal_input();
            let base = self.memory.unwrap_or(Decimal::ZERO);
            if let Some(sum) = base.checked_add(cur) {
                self.memory = Some(sum);
            } else {
                self.error = Some(CalcError::Overflow);
            }
            self.replace_next = true;
        }
    }

    pub fn memory_sub(&mut self) {
        if self.error.is_none() {
            let cur = self.parse_decimal_input();
            let base = self.memory.unwrap_or(Decimal::ZERO);
            if let Some(diff) = base.checked_sub(cur) {
                self.memory = Some(diff);
            } else {
                self.error = Some(CalcError::Overflow);
            }
            self.replace_next = true;
        }
    }

    pub fn recall_history(&mut self, index: usize) {
        if let Some(entry) = self.history.get(index).cloned() {
            self.error = None;
            self.expr_line = format!("{} =", entry.expr);
            self.input = entry.result.clone();
            if self.mode == CalcMode::Scientific {
                self.sci_expr = entry.result;
                self.sci_just_evaluated = true;
            } else {
                self.replace_next = true;
            }
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    /// Parse a pasted numeric string (accepts `.` or `,` decimal separator).
    pub fn paste_number(&mut self, text: &str) -> bool {
        let cleaned: String = text
            .trim()
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '\'')
            .collect();
        if cleaned.is_empty() {
            return false;
        }
        let normalized = if cleaned.contains(',') && cleaned.contains('.') {
            // Assume the last separator is the decimal point.
            if cleaned.rfind(',') > cleaned.rfind('.') {
                cleaned.replace('.', "").replace(',', ".")
            } else {
                cleaned.replace(',', "")
            }
        } else {
            cleaned.replace(',', ".")
        };
        let Ok(d) = Decimal::from_str(&normalized) else {
            return false;
        };
        let s = format_decimal(d);
        self.error = None;
        self.input = s.clone();
        if self.mode == CalcMode::Scientific {
            self.sci_expr = s;
            self.sci_just_evaluated = false;
        } else {
            self.replace_next = false;
        }
        true
    }

    fn apply_unary_std(&mut self, f: impl FnOnce(Decimal) -> Result<Decimal, CalcError>) {
        if self.error.is_some() {
            return;
        }
        if self.mode == CalcMode::Scientific {
            let Ok(v) = self.eval_current_sci() else {
                self.error = Some(CalcError::InvalidInput);
                return;
            };
            self.input = format_f64(v);
        }
        let d = self.parse_decimal_input();
        match f(d) {
            Ok(res) => {
                self.input = format_decimal(res);
                if self.mode == CalcMode::Scientific {
                    self.sci_expr = self.input.clone();
                    self.sci_just_evaluated = true;
                } else {
                    self.replace_next = true;
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn parse_decimal_input(&self) -> Decimal {
        if self.mode == CalcMode::Scientific
            && let Ok(v) = self.eval_current_sci()
            && let Ok(d) = Decimal::from_str(&format_f64(v))
        {
            return d;
        }
        Decimal::from_str(&self.input).unwrap_or(Decimal::ZERO)
    }

    fn eval_current_sci(&self) -> Result<f64, CalcError> {
        let src = if self.sci_expr.is_empty() {
            &self.input
        } else {
            &self.sci_expr
        };
        eval_sci_expr(src, self.angle)
    }

    fn record_history(&mut self, expr: String, result: String) {
        self.history.insert(0, HistoryEntry { expr, result });
        self.history.truncate(MAX_HISTORY);
    }
}

fn apply_decimal_op(lhs: Decimal, op: Op, rhs: Decimal) -> Result<Decimal, CalcError> {
    match op {
        Op::Add => lhs.checked_add(rhs).ok_or(CalcError::Overflow),
        Op::Sub => lhs.checked_sub(rhs).ok_or(CalcError::Overflow),
        Op::Mul => lhs.checked_mul(rhs).ok_or(CalcError::Overflow),
        Op::Div => {
            if rhs.is_zero() {
                Err(CalcError::DivisionByZero)
            } else {
                lhs.checked_div(rhs).ok_or(CalcError::Overflow)
            }
        }
    }
}

fn decimal_sqrt(d: Decimal) -> Result<Decimal, CalcError> {
    if d.is_zero() {
        return Ok(Decimal::ZERO);
    }
    let approx: f64 = d.to_string().parse().map_err(|_| CalcError::Overflow)?;
    let root = approx.sqrt();
    if !root.is_finite() {
        return Err(CalcError::Overflow);
    }
    Decimal::from_str(&format_f64(root)).map_err(|_| CalcError::Overflow)
}

fn factorial(val: f64) -> Result<f64, CalcError> {
    if !val.is_finite() || val < 0.0 || val.fract() != 0.0 || val > 170.0 {
        return Err(CalcError::InvalidInput);
    }
    let n = val as u64;
    let mut acc = 1.0_f64;
    for i in 2..=n {
        acc *= i as f64;
    }
    if acc.is_finite() {
        Ok(acc)
    } else {
        Err(CalcError::Overflow)
    }
}

pub fn format_decimal(d: Decimal) -> String {
    let norm = d.normalize();
    let s = norm.to_string();
    if s == "-0" { "0".to_owned() } else { s }
}

pub fn format_f64(val: f64) -> String {
    if val == 0.0 || val.abs() < 1e-14 {
        return "0".to_owned();
    }
    if val.abs() >= 1e12 || (val.abs() > 0.0 && val.abs() < 1e-9) {
        let s = format!("{val:.10e}");
        return s;
    }
    let s = format!("{val:.12}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Recursive-descent evaluator for scientific expressions:
/// `+`, `-`, `*`, `/`, `^` (right-associative), unary `-`, `( )`, `π`/`pi`, `e`.
pub fn eval_sci_expr(expr: &str, _angle: AngleUnit) -> Result<f64, CalcError> {
    let mut parser = Parser::new(expr);
    let val = parser.parse_add_sub()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(CalcError::InvalidInput);
    }
    if !val.is_finite() {
        return Err(CalcError::Overflow);
    }
    Ok(val)
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            src: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn parse_add_sub(&mut self) -> Result<f64, CalcError> {
        let mut lhs = self.parse_mul_div()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    lhs += self.parse_mul_div()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    lhs -= self.parse_mul_div()?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_mul_div(&mut self) -> Result<f64, CalcError> {
        let mut lhs = self.parse_power()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    lhs *= self.parse_power()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return Err(CalcError::DivisionByZero);
                    }
                    lhs /= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_power(&mut self) -> Result<f64, CalcError> {
        let base = self.parse_unary()?;
        self.skip_ws();
        if self.peek() == Some(b'^') {
            self.pos += 1;
            let exp = self.parse_power()?;
            return Ok(base.powf(exp));
        }
        Ok(base)
    }

    fn parse_unary(&mut self) -> Result<f64, CalcError> {
        self.skip_ws();
        match self.peek() {
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            Some(b'+') => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<f64, CalcError> {
        self.skip_ws();
        if self.peek() == Some(b'(') {
            self.pos += 1;
            let val = self.parse_add_sub()?;
            self.skip_ws();
            if self.peek() != Some(b')') {
                return Err(CalcError::InvalidInput);
            }
            self.pos += 1;
            return Ok(val);
        }
        let rest =
            std::str::from_utf8(&self.src[self.pos..]).map_err(|_| CalcError::InvalidInput)?;
        if let Some(after) = rest.strip_prefix('π') {
            self.pos = self.src.len() - after.len();
            return Ok(std::f64::consts::PI);
        }
        if let Some(after) = rest.strip_prefix("pi") {
            self.pos = self.src.len() - after.len();
            return Ok(std::f64::consts::PI);
        }
        if let Some(after) = rest.strip_prefix('e')
            && !after.starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-')
        {
            self.pos = self.src.len() - after.len();
            return Ok(std::f64::consts::E);
        }
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || b == b'.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.peek() == Some(b'e') || self.peek() == Some(b'E') {
            self.pos += 1;
            if self.peek() == Some(b'+') || self.peek() == Some(b'-') {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if self.pos == start {
            return Err(CalcError::InvalidInput);
        }
        let token =
            std::str::from_utf8(&self.src[start..self.pos]).map_err(|_| CalcError::InvalidInput)?;
        token.parse::<f64>().map_err(|_| CalcError::InvalidInput)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_mode_exact_decimal_no_float_artefact() {
        let mut c = CalcEngine::new(CalcMode::Standard, AngleUnit::Deg);
        c.push_digit('0');
        c.push_decimal();
        c.push_digit('1');
        c.push_op(Op::Add);
        c.push_digit('0');
        c.push_decimal();
        c.push_digit('2');
        c.equals();
        assert_eq!(c.display_text(), "0.3");
    }

    #[test]
    fn division_by_zero_and_recovery() {
        let mut c = CalcEngine::new(CalcMode::Standard, AngleUnit::Deg);
        c.push_digit('1');
        c.push_op(Op::Div);
        c.push_digit('0');
        c.equals();
        assert_eq!(c.error, Some(CalcError::DivisionByZero));
        c.push_digit('7');
        assert_eq!(c.error, None);
        assert_eq!(c.display_text(), "7");
    }

    #[test]
    fn repeat_equals_and_memory() {
        let mut c = CalcEngine::new(CalcMode::Standard, AngleUnit::Deg);
        c.push_digit('5');
        c.push_op(Op::Add);
        c.push_digit('3');
        c.equals();
        assert_eq!(c.display_text(), "8");
        c.equals();
        assert_eq!(c.display_text(), "11");

        assert!(!c.has_memory());
        c.memory_store();
        assert!(c.has_memory());
        c.clear_entry();
        c.push_digit('4');
        c.memory_add();
        c.clear_entry();
        c.memory_recall();
        assert_eq!(c.display_text(), "15");
        c.memory_clear();
        assert!(!c.has_memory());
    }

    #[test]
    fn scientific_functions_and_precedence() {
        let mut c = CalcEngine::new(CalcMode::Scientific, AngleUnit::Deg);
        c.input = "30".to_owned();
        c.sci_expr = "30".to_owned();
        c.apply_sci_fn(SciFn::Sin);
        assert_eq!(c.display_text(), "0.5");

        c.input = "0".to_owned();
        c.sci_expr = "0".to_owned();
        c.apply_sci_fn(SciFn::Cos);
        assert_eq!(c.display_text(), "1");

        c.input = "5".to_owned();
        c.sci_expr = "5".to_owned();
        c.apply_sci_fn(SciFn::Factorial);
        assert_eq!(c.display_text(), "120");

        c.input = "1000".to_owned();
        c.sci_expr = "1000".to_owned();
        c.apply_sci_fn(SciFn::Log10);
        assert_eq!(c.display_text(), "3");

        assert_eq!(eval_sci_expr("2^10", AngleUnit::Deg).unwrap(), 1024.0);
        assert_eq!(eval_sci_expr("(2+3)*4", AngleUnit::Deg).unwrap(), 20.0);
        assert!((eval_sci_expr("ln", AngleUnit::Rad).is_err()));
        c.input = "e".to_owned();
        c.sci_expr = "e".to_owned();
        c.apply_sci_fn(SciFn::Ln);
        assert_eq!(c.display_text(), "1");
    }

    #[test]
    fn paste_accepts_german_comma_and_whitespace() {
        let mut c = CalcEngine::new(CalcMode::Standard, AngleUnit::Deg);
        assert!(c.paste_number("  12,5 "));
        assert_eq!(c.display_text(), "12.5");
        assert!(!c.paste_number("not a number"));
    }
}
