//! Expressions whose value is a number or a point in space, as GeoGebra writes them:
//! `(t * B) + ((1 - t) * A)`, `(-y(A - B), x(A - B), 0)`, `Rotate(A, Angle(A, C, B) * t, C)`.
//!
//! Names are slider values (numbers) or points. Evaluation is bounded (length, nesting) and never
//! panics: anything undefined yields `None`.

use crate::space::Vec3;
use std::collections::BTreeSet;

const MAX_LEN: usize = 512;
const MAX_DEPTH: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Num(f64),
    Point(Vec3),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Op(char),
}

#[derive(Debug, Clone, PartialEq)]
enum Ast {
    Num(f64),
    Name(String),
    Neg(Box<Ast>),
    Bin(char, Box<Ast>, Box<Ast>),
    Call(String, Vec<Ast>),
    Tuple(Vec<Ast>),
}

fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    if text.len() > MAX_LEN {
        return Err("expression is too long".into());
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let literal: String = chars[start..i].iter().collect();
            out.push(Token::Num(
                literal
                    .parse()
                    .map_err(|_| format!("bad number {literal}"))?,
            ));
        } else if c.is_alphabetic() || c == '_' || c == '\'' || c == 'π' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '\'')
            {
                i += 1;
            }
            out.push(Token::Ident(chars[start..i].iter().collect()));
        } else if "+-*/^(),[]°".contains(c) {
            out.push(Token::Op(c));
            i += 1;
        } else {
            return Err(format!("unexpected character {c}"));
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Token::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self, depth: usize) -> Result<Ast, String> {
        if depth > MAX_DEPTH {
            return Err("expression is nested too deeply".into());
        }
        let mut left = self.term(depth)?;
        loop {
            let op = if self.eat('+') {
                '+'
            } else if self.eat('-') {
                '-'
            } else {
                return Ok(left);
            };
            let right = self.term(depth)?;
            left = Ast::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn term(&mut self, depth: usize) -> Result<Ast, String> {
        let mut left = self.unary(depth)?;
        loop {
            let op = if self.eat('*') {
                '*'
            } else if self.eat('/') {
                '/'
            } else {
                return Ok(left);
            };
            let right = self.unary(depth)?;
            left = Ast::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn unary(&mut self, depth: usize) -> Result<Ast, String> {
        if depth > MAX_DEPTH {
            return Err("expression is nested too deeply".into());
        }
        if self.eat('-') {
            return Ok(Ast::Neg(Box::new(self.unary(depth + 1)?)));
        }
        if self.eat('+') {
            return self.unary(depth + 1);
        }
        let base = self.postfix(depth)?;
        if self.eat('^') {
            let exponent = self.unary(depth + 1)?;
            return Ok(Ast::Bin('^', Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn postfix(&mut self, depth: usize) -> Result<Ast, String> {
        let mut node = self.atom(depth)?;
        while self.eat('°') {
            node = Ast::Bin(
                '*',
                Box::new(node),
                Box::new(Ast::Num(std::f64::consts::PI / 180.0)),
            );
        }
        Ok(node)
    }

    fn args(&mut self, close: char, depth: usize) -> Result<Vec<Ast>, String> {
        let mut out = Vec::new();
        if self.eat(close) {
            return Ok(out);
        }
        loop {
            out.push(self.expr(depth + 1)?);
            if self.eat(',') {
                continue;
            }
            if self.eat(close) {
                return Ok(out);
            }
            return Err("expected , or a closing bracket".into());
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Ast, String> {
        match self.tokens.get(self.at).cloned() {
            Some(Token::Num(n)) => {
                self.at += 1;
                Ok(Ast::Num(n))
            }
            Some(Token::Ident(name)) => {
                self.at += 1;
                if self.eat('(') {
                    Ok(Ast::Call(name, self.args(')', depth)?))
                } else if self.eat('[') {
                    Ok(Ast::Call(name, self.args(']', depth)?))
                } else {
                    Ok(Ast::Name(name))
                }
            }
            Some(Token::Op('(')) => {
                self.at += 1;
                let mut items = self.args(')', depth)?;
                match items.len() {
                    1 => Ok(items.remove(0)),
                    2 | 3 => Ok(Ast::Tuple(items)),
                    _ => Err("a point has two or three coordinates".into()),
                }
            }
            _ => Err("unexpected end of expression".into()),
        }
    }
}

/// A parsed expression.
#[derive(Debug, Clone, PartialEq)]
pub struct Expression(Ast);

impl Expression {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut parser = Parser {
            tokens: tokenize(text)?,
            at: 0,
        };
        let ast = parser.expr(0)?;
        if parser.at != parser.tokens.len() {
            return Err("unexpected text after the expression".into());
        }
        Ok(Self(ast))
    }

    /// Every plain name (not a function, not a constant) the expression mentions.
    pub fn names(&self) -> BTreeSet<String> {
        fn walk(ast: &Ast, out: &mut BTreeSet<String>) {
            match ast {
                Ast::Name(n) if !is_constant(n) => {
                    out.insert(n.clone());
                }
                Ast::Neg(a) => walk(a, out),
                Ast::Bin(_, a, b) => {
                    walk(a, out);
                    walk(b, out);
                }
                Ast::Call(_, args) | Ast::Tuple(args) => args.iter().for_each(|a| walk(a, out)),
                _ => {}
            }
        }
        let mut out = BTreeSet::new();
        walk(&self.0, &mut out);
        out
    }

    /// The value, with `lookup` giving the value of each name.
    pub fn eval(&self, lookup: &dyn Fn(&str) -> Option<Value>) -> Option<Value> {
        eval(&self.0, lookup, 0)
    }
}

fn is_constant(name: &str) -> bool {
    matches!(name, "pi" | "π" | "e")
}

fn num(v: Option<Value>) -> Option<f64> {
    match v? {
        Value::Num(n) => Some(n),
        Value::Point(_) => None,
    }
}

fn point(v: Option<Value>) -> Option<Vec3> {
    match v? {
        Value::Point(p) => Some(p),
        Value::Num(_) => None,
    }
}

fn eval(ast: &Ast, lookup: &dyn Fn(&str) -> Option<Value>, depth: usize) -> Option<Value> {
    if depth > MAX_DEPTH * 4 {
        return None;
    }
    let result = match ast {
        Ast::Num(n) => Value::Num(*n),
        Ast::Name(name) => match name.as_str() {
            "pi" | "π" => Value::Num(std::f64::consts::PI),
            "e" => Value::Num(std::f64::consts::E),
            _ => lookup(name)?,
        },
        Ast::Neg(a) => match eval(a, lookup, depth + 1)? {
            Value::Num(n) => Value::Num(-n),
            Value::Point(p) => Value::Point(p.scale(-1.0)),
        },
        Ast::Tuple(items) => {
            let mut c = [0.0; 3];
            for (slot, item) in c.iter_mut().zip(items) {
                *slot = num(eval(item, lookup, depth + 1))?;
            }
            Value::Point(Vec3::new(c[0], c[1], c[2]))
        }
        Ast::Bin(op, a, b) => {
            let (l, r) = (eval(a, lookup, depth + 1)?, eval(b, lookup, depth + 1)?);
            match (op, l, r) {
                ('+', Value::Num(x), Value::Num(y)) => Value::Num(x + y),
                ('-', Value::Num(x), Value::Num(y)) => Value::Num(x - y),
                ('*', Value::Num(x), Value::Num(y)) => Value::Num(x * y),
                ('/', Value::Num(x), Value::Num(y)) => Value::Num(x / y),
                ('^', Value::Num(x), Value::Num(y)) => Value::Num(x.powf(y)),
                ('+', Value::Point(p), Value::Point(q)) => Value::Point(p.add(q)),
                ('-', Value::Point(p), Value::Point(q)) => Value::Point(p.sub(q)),
                ('*', Value::Point(p), Value::Num(k)) | ('*', Value::Num(k), Value::Point(p)) => {
                    Value::Point(p.scale(k))
                }
                ('/', Value::Point(p), Value::Num(k)) => Value::Point(p.scale(1.0 / k)),
                _ => return None,
            }
        }
        Ast::Call(name, args) => call(name, args, lookup, depth)?,
    };
    match result {
        Value::Num(n) if !n.is_finite() => None,
        Value::Point(p) if !p.is_valid() => None,
        ok => Some(ok),
    }
}

fn call(
    name: &str,
    args: &[Ast],
    lookup: &dyn Fn(&str) -> Option<Value>,
    depth: usize,
) -> Option<Value> {
    let arg = |i: usize| eval(args.get(i)?, lookup, depth + 1);
    let n = |i: usize| num(arg(i));
    let p = |i: usize| point(arg(i));
    let lower = name.to_lowercase();
    let unary = |f: fn(f64) -> f64| -> Option<Value> {
        (args.len() == 1).then_some(())?;
        Some(Value::Num(f(n(0)?)))
    };
    match lower.as_str() {
        "x" | "y" | "z" if args.len() == 1 => {
            let v = p(0)?;
            Some(Value::Num(match lower.as_str() {
                "x" => v.x,
                "y" => v.y,
                _ => v.z,
            }))
        }
        "sin" => unary(f64::sin),
        "cos" => unary(f64::cos),
        "tan" => unary(f64::tan),
        "asin" | "arcsin" => unary(f64::asin),
        "acos" | "arccos" => unary(f64::acos),
        "atan" | "arctan" => unary(f64::atan),
        "sqrt" => unary(f64::sqrt),
        "abs" => unary(f64::abs),
        "exp" => unary(f64::exp),
        "ln" | "log" => unary(f64::ln),
        "floor" => unary(f64::floor),
        "ceil" => unary(f64::ceil),
        "round" => unary(f64::round),
        "min" if args.len() == 2 => Some(Value::Num(n(0)?.min(n(1)?))),
        "max" if args.len() == 2 => Some(Value::Num(n(0)?.max(n(1)?))),
        "distance" if args.len() == 2 => Some(Value::Num(p(0)?.sub(p(1)?).length())),
        "midpoint" if args.len() == 2 => Some(Value::Point(p(0)?.add(p(1)?).scale(0.5))),
        // The angle at the middle point between the two others, in radians, 0 to π.
        "angle" if args.len() == 3 => {
            let (a, v, b) = (p(0)?.sub(p(1)?), p(1)?, p(2)?.sub(p(1)?));
            let _ = v;
            let len = a.length() * b.length();
            (len > 0.0).then(|| Value::Num((a.dot(b) / len).clamp(-1.0, 1.0).acos()))
        }
        // Turns a point about the vertical axis through `centre`, anticlockwise seen from above.
        "rotate" if args.len() == 3 => {
            let (point, angle, centre) = (p(0)?, n(1)?, p(2)?);
            let d = point.sub(centre);
            let (s, c) = angle.sin_cos();
            Some(Value::Point(Vec3::new(
                centre.x + d.x * c - d.y * s,
                centre.y + d.x * s + d.y * c,
                point.z,
            )))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Option<Value> {
        let a = Vec3::new(-2.0, -6.0, 0.0);
        let b = Vec3::new(3.0, 4.0, 0.0);
        Expression::parse(text).unwrap().eval(&|name| match name {
            "A" => Some(Value::Point(a)),
            "B" => Some(Value::Point(b)),
            "t" => Some(Value::Num(0.5)),
            _ => None,
        })
    }

    #[test]
    fn points_blend_and_project() {
        assert_eq!(
            run("(t * B) + ((1 - t) * A)"),
            Some(Value::Point(Vec3::new(0.5, -1.0, 0.0)))
        );
        assert_eq!(
            run("(x(B), y(B), 0)"),
            Some(Value::Point(Vec3::new(3.0, 4.0, 0.0)))
        );
        assert_eq!(
            run("((-y(A - B)), x(A - B), 0)"),
            Some(Value::Point(Vec3::new(10.0, -5.0, 0.0)))
        );
    }

    #[test]
    fn rotation_and_angle_follow_geogebra() {
        let Some(Value::Point(p)) = run("Rotate(A, 90°, (0, 0))") else {
            panic!()
        };
        assert!(
            (p.x - 6.0).abs() < 1e-9 && (p.y + 2.0).abs() < 1e-9,
            "{p:?}"
        );
        let Some(Value::Num(a)) = run("Angle[(1, 0), (0, 0), (0, 2)]") else {
            panic!()
        };
        assert!((a - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn names_are_collected_and_bad_input_is_rejected() {
        let e = Expression::parse("(t * B) + sin(pi * s)").unwrap();
        assert_eq!(
            e.names().into_iter().collect::<Vec<_>>(),
            vec!["B", "s", "t"]
        );
        assert!(Expression::parse("1 +").is_err());
        assert!(Expression::parse(&"(".repeat(200)).is_err());
        assert_eq!(run("A * B"), None);
        assert_eq!(run("Q"), None);
    }
}
