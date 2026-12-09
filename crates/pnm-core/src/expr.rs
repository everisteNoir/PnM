//! A small, safe expression language for plotted functions `y = f(x)`.
//!
//! Numbers, `x`, `pi`, `e`, `+ - * / ^`, unary minus, parentheses, implicit multiplication (`2x`,
//! `3(x+1)`), and the functions sin, cos, tan, asin, acos, atan, sinh, cosh, tanh, sqrt, abs, ln, log
//! (base 10), exp, floor, ceil. Input is length- and depth-limited; evaluation never panics.

use crate::GeometryError;

pub const MAX_EXPRESSION_CHARS: usize = 256;
const MAX_DEPTH: usize = 48;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    X,
    Neg(Box<Expr>),
    Binary(char, Box<Expr>, Box<Expr>),
    Call(Func, Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Sqrt,
    Abs,
    Ln,
    Log,
    Exp,
    Floor,
    Ceil,
}

impl Func {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "tan" => Self::Tan,
            "asin" | "arcsin" => Self::Asin,
            "acos" | "arccos" => Self::Acos,
            "atan" | "arctan" => Self::Atan,
            "sinh" => Self::Sinh,
            "cosh" => Self::Cosh,
            "tanh" => Self::Tanh,
            "sqrt" => Self::Sqrt,
            "abs" => Self::Abs,
            "ln" => Self::Ln,
            "log" | "lg" => Self::Log,
            "exp" => Self::Exp,
            "floor" => Self::Floor,
            "ceil" => Self::Ceil,
            _ => return None,
        })
    }

    fn apply(self, v: f64) -> f64 {
        match self {
            Self::Sin => v.sin(),
            Self::Cos => v.cos(),
            Self::Tan => v.tan(),
            Self::Asin => v.asin(),
            Self::Acos => v.acos(),
            Self::Atan => v.atan(),
            Self::Sinh => v.sinh(),
            Self::Cosh => v.cosh(),
            Self::Tanh => v.tanh(),
            Self::Sqrt => v.sqrt(),
            Self::Abs => v.abs(),
            Self::Ln => v.ln(),
            Self::Log => v.log10(),
            Self::Exp => v.exp(),
            Self::Floor => v.floor(),
            Self::Ceil => v.ceil(),
        }
    }
}

impl Expr {
    pub fn parse(source: &str) -> Result<Self, GeometryError> {
        let fail = |message: &str| GeometryError::InvalidProject(format!("expression: {message}"));
        if source.chars().count() > MAX_EXPRESSION_CHARS {
            return Err(fail("too long"));
        }
        let mut parser = Parser {
            chars: source.chars().filter(|c| !c.is_whitespace()).collect(),
            at: 0,
            depth: 0,
        };
        if parser.chars.is_empty() {
            return Err(fail("empty"));
        }
        let expr = parser.sum().map_err(|m| fail(&m))?;
        if parser.at != parser.chars.len() {
            return Err(fail(&format!("unexpected '{}'", parser.chars[parser.at])));
        }
        Ok(expr)
    }

    /// Value at `x`; NaN where undefined (division by zero, sqrt of a negative, ...).
    pub fn eval(&self, x: f64) -> f64 {
        match self {
            Self::Number(v) => *v,
            Self::X => x,
            Self::Neg(inner) => -inner.eval(x),
            Self::Call(f, inner) => f.apply(inner.eval(x)),
            Self::Binary(op, a, b) => {
                let (a, b) = (a.eval(x), b.eval(x));
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => a.powf(b),
                }
            }
        }
    }
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn sum(&mut self) -> Result<Expr, String> {
        let mut left = self.product()?;
        while let Some(op @ ('+' | '-')) = self.peek() {
            self.at += 1;
            let right = self.product()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn product(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        loop {
            match self.peek() {
                Some(op @ ('*' | '/')) => {
                    self.at += 1;
                    let right = self.unary()?;
                    left = Expr::Binary(op, Box::new(left), Box::new(right));
                }
                // Implicit multiplication: `2x`, `2(x+1)`, `x sin(x)`.
                Some(c) if c == '(' || c.is_alphabetic() || c.is_ascii_digit() || c == '.' => {
                    let right = self.unary()?;
                    left = Expr::Binary('*', Box::new(left), Box::new(right));
                }
                _ => return Ok(left),
            }
        }
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            Some('-') => {
                self.at += 1;
                self.enter()?;
                let inner = self.unary();
                self.depth -= 1;
                Ok(Expr::Neg(Box::new(inner?)))
            }
            Some('+') => {
                self.at += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<Expr, String> {
        let base = self.atom()?;
        if self.peek() == Some('^') {
            self.at += 1;
            self.enter()?;
            let exponent = self.unary(); // right associative, allows 2^-1
            self.depth -= 1;
            return Ok(Expr::Binary('^', Box::new(base), Box::new(exponent?)));
        }
        Ok(base)
    }

    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("nested too deeply".into());
        }
        Ok(())
    }

    fn atom(&mut self) -> Result<Expr, String> {
        match self.peek() {
            None => Err("unexpected end".into()),
            Some('(') => {
                self.at += 1;
                self.enter()?;
                let inner = self.sum();
                self.depth -= 1;
                let inner = inner?;
                if self.peek() != Some(')') {
                    return Err("missing ')'".into());
                }
                self.at += 1;
                Ok(inner)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let start = self.at;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    self.at += 1;
                }
                let text: String = self.chars[start..self.at].iter().collect();
                text.parse::<f64>()
                    .map(Expr::Number)
                    .map_err(|_| format!("bad number '{text}'"))
            }
            Some(c) if c.is_alphabetic() => {
                let start = self.at;
                while self.peek().is_some_and(char::is_alphabetic) {
                    self.at += 1;
                }
                let name: String = self.chars[start..self.at]
                    .iter()
                    .collect::<String>()
                    .to_lowercase();
                if let Some(func) = Func::from_name(&name) {
                    if self.peek() != Some('(') {
                        return Err(format!("{name} needs parentheses"));
                    }
                    let argument = self.atom()?;
                    return Ok(Expr::Call(func, Box::new(argument)));
                }
                match name.as_str() {
                    "x" => Ok(Expr::X),
                    "pi" | "π" => Ok(Expr::Number(std::f64::consts::PI)),
                    "e" | "ℯ" => Ok(Expr::Number(std::f64::consts::E)),
                    // `xsin(x)`-style runs are split into letters only when they are single known names.
                    other => Err(format!("unknown name '{other}'")),
                }
            }
            Some(c) => Err(format!("unexpected '{c}'")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(source: &str, x: f64) -> f64 {
        Expr::parse(source).unwrap().eval(x)
    }

    #[test]
    fn evaluates_precedence_powers_and_implicit_multiplication() {
        assert_eq!(at("1+2*3", 0.0), 7.0);
        assert_eq!(at("2^3^2", 0.0), 512.0);
        assert_eq!(at("-x^2", 3.0), -9.0);
        assert_eq!(at("2x+1", 4.0), 9.0);
        assert_eq!(at("3(x+1)", 1.0), 6.0);
        assert!((at("sin(pi/2)+cos(0)", 0.0) - 2.0).abs() < 1e-12);
        assert_eq!(at("2^-1", 0.0), 0.5);
        assert_eq!(at("abs(x)", -4.0), 4.0);
    }

    #[test]
    fn undefined_values_are_nan_not_panics() {
        assert!(at("1/x", 0.0).is_infinite());
        assert!(at("sqrt(x)", -1.0).is_nan());
        assert!(at("ln(x)", -1.0).is_nan());
    }

    #[test]
    fn rejects_bad_and_hostile_input() {
        for bad in ["", "1+", "(1", "foo(x)", "sin x", "1..2", "x$", "1 2 )"] {
            assert!(Expr::parse(bad).is_err(), "{bad}");
        }
        assert!(Expr::parse(&"(".repeat(200)).is_err());
        assert!(Expr::parse(&"-".repeat(200)).is_err());
        assert!(Expr::parse(&"1+".repeat(400)).is_err());
    }
}
