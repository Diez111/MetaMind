//! Expresiones: el texto que escribe el operador se vuelve un árbol evaluable.
//!
//! Acepta lo que un teclado de calculadora produce, incluida la multiplicación implícita
//! (2x, (x+1)(x-1), 2sin(x)), el factorial y las funciones de Grafito.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Lo que puede salir mal al leer una expresión.
#[derive(Clone, Debug, PartialEq)]
pub enum PlotError {
    /// El texto no es una expresión válida; el mensaje dice dónde.
    Expr(String),
    /// No había nada que leer.
    Empty,
    /// La función no está definida en ese punto.
    Domain,
}

impl fmt::Display for PlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlotError::Expr(why) => write!(f, "{why}"),
            PlotError::Empty => write!(f, "expresión vacía"),
            PlotError::Domain => write!(f, "fuera del dominio"),
        }
    }
}

impl std::error::Error for PlotError {}

/// Las funciones de una variable del motor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    Sin, Cos, Tan, Asin, Acos, Atan,
    Sinh, Cosh, Tanh, Asinh, Acosh, Atanh,
    Sec, Csc, Cot,
    Sqrt, Cbrt, Abs,
    Ln, Log10, Log2, Exp,
    Floor, Ceil, Round, Sign,
}

impl Func {
    /// El nombre tal como se escribe en la calculadora, sin distinguir mayúsculas.
    pub fn parse(name: &str) -> Option<Func> {
        Some(match name.to_ascii_lowercase().as_str() {
            "sin" => Func::Sin,
            "cos" => Func::Cos,
            "tan" => Func::Tan,
            "asin" | "arcsin" => Func::Asin,
            "acos" | "arccos" => Func::Acos,
            "atan" | "arctan" => Func::Atan,
            "sinh" => Func::Sinh,
            "cosh" => Func::Cosh,
            "tanh" => Func::Tanh,
            "asinh" => Func::Asinh,
            "acosh" => Func::Acosh,
            "atanh" => Func::Atanh,
            "sec" => Func::Sec,
            "csc" => Func::Csc,
            "cot" => Func::Cot,
            "sqrt" | "raiz" => Func::Sqrt,
            "cbrt" => Func::Cbrt,
            "abs" => Func::Abs,
            "ln" => Func::Ln,
            "log10" => Func::Log10,
            "log2" => Func::Log2,
            "exp" => Func::Exp,
            "floor" => Func::Floor,
            "ceil" | "techo" => Func::Ceil,
            "round" | "redondear" => Func::Round,
            "sign" | "signo" => Func::Sign,
            _ => return None,
        })
    }

    /// Aplica la función. El logaritmo de dos argumentos se resuelve en el nodo de llamada.
    pub fn apply(self, v: f64) -> f64 {
        match self {
            Func::Sin => v.sin(),
            Func::Cos => v.cos(),
            Func::Tan => v.tan(),
            Func::Asin => v.asin(),
            Func::Acos => v.acos(),
            Func::Atan => v.atan(),
            Func::Sinh => v.sinh(),
            Func::Cosh => v.cosh(),
            Func::Tanh => v.tanh(),
            Func::Asinh => v.asinh(),
            Func::Acosh => v.acosh(),
            Func::Atanh => v.atanh(),
            Func::Sec => 1.0 / v.cos(),
            Func::Csc => 1.0 / v.sin(),
            Func::Cot => 1.0 / v.tan(),
            Func::Sqrt => v.sqrt(),
            Func::Cbrt => v.cbrt(),
            Func::Abs => v.abs(),
            Func::Ln => v.ln(),
            Func::Log10 => v.log10(),
            Func::Log2 => v.log2(),
            Func::Exp => v.exp(),
            Func::Floor => v.floor(),
            Func::Ceil => v.ceil(),
            Func::Round => v.round(),
            Func::Sign => {
                if v == 0.0 { 0.0 } else { v.signum() }
            }
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Asin => "asin",
            Func::Acos => "acos",
            Func::Atan => "atan",
            Func::Sinh => "sinh",
            Func::Cosh => "cosh",
            Func::Tanh => "tanh",
            Func::Asinh => "asinh",
            Func::Acosh => "acosh",
            Func::Atanh => "atanh",
            Func::Sec => "sec",
            Func::Csc => "csc",
            Func::Cot => "cot",
            Func::Sqrt => "sqrt",
            Func::Cbrt => "cbrt",
            Func::Abs => "abs",
            Func::Ln => "ln",
            Func::Log10 => "log10",
            Func::Log2 => "log2",
            Func::Exp => "exp",
            Func::Floor => "floor",
            Func::Ceil => "ceil",
            Func::Round => "round",
            Func::Sign => "sign",
        }
    }
}

/// Las constantes que el motor conoce sin que el operador las defina.
// Solo lo que no puede ser una variable de una fórmula: las letras sueltas quedan libres.
pub const CONSTS: [(&str, f64); 2] = [
    ("pi", std::f64::consts::PI),
    ("e", std::f64::consts::E),
];

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Num(f64),
    Var(String),
    Neg(Box<Node>),
    Bin(char, Box<Node>, Box<Node>),
    Call(Func, Vec<Node>),
    Lab(String, Vec<Node>),
    Fact(Box<Node>),
}

impl Node {
    fn eval(&self, x: f64, y: f64, ans: f64, vars: &BTreeMap<String, f64>) -> f64 {
        match self {
            Node::Num(v) => *v,
            Node::Var(name) => match name.as_str() {
                "x" => x,
                "y" => y,
                "t" => x,
                "ans" => ans,
                _ => vars.get(name).copied().unwrap_or(f64::NAN),
            },
            Node::Neg(a) => -a.eval(x, y, ans, vars),
            Node::Bin(op, a, b) => {
                let (a, b) = (a.eval(x, y, ans, vars), b.eval(x, y, ans, vars));
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    '^' => a.powf(b),
                    _ => f64::NAN,
                }
            }
            Node::Call(f, args) => {
                if *f == Func::Ln && args.len() == 2 {
                    let b = args[1].eval(x, y, ans, vars);
                    return b.log(args[0].eval(x, y, ans, vars));
                }
                let v = args.first().map_or(f64::NAN, |a| a.eval(x, y, ans, vars));
                f.apply(v)
            }
            Node::Lab(name, args) => {
                let vals: Vec<f64> = args.iter().map(|a| a.eval(x, y, ans, vars)).collect();
                lab(name, &vals).unwrap_or(f64::NAN)
            }
            Node::Fact(a) => fact(a.eval(x, y, ans, vars)),
        }
    }

    fn vars(&self, out: &mut BTreeSet<String>, uses_y: &mut bool) {
        match self {
            Node::Var(name) => {
                if name == "y" {
                    *uses_y = true;
                }
                if !matches!(name.as_str(), "x" | "y" | "t" | "ans") {
                    out.insert(name.clone());
                }
            }
            Node::Num(_) => {}
            Node::Neg(a) | Node::Fact(a) => a.vars(out, uses_y),
            Node::Bin(_, a, b) => {
                a.vars(out, uses_y);
                b.vars(out, uses_y);
            }
            Node::Call(_, args) | Node::Lab(_, args) => {
                for a in args {
                    a.vars(out, uses_y);
                }
            }
        }
    }
}

/// Una expresión lista para evaluar.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    root: Node,
    free: BTreeSet<String>,
    uses_y: bool,
    source: String,
}

impl Expr {
    /// Lee el texto. Acepta y = f(x) y se queda con el lado derecho.
    pub fn parse(src: &str) -> Result<Expr, PlotError> {
        Expr::parse_with_vars(src, &BTreeMap::new())
    }

    /// Lo mismo, con variables ya definidas (por ejemplo, el valor de un slider).
    pub fn parse_with_vars(src: &str, vars: &BTreeMap<String, f64>) -> Result<Expr, PlotError> {
        let text = sanitize(Expr::strip_lhs(src));
        if text.trim().is_empty() {
            return Err(PlotError::Empty);
        }
        let mut p = Parser { toks: lex(&text)?, i: 0 };
        let root = p.expr()?;
        if p.i != p.toks.len() {
            return Err(PlotError::Expr(format!("sobra «{}»", p.peek_text())));
        }
        let mut free = BTreeSet::new();
        let mut uses_y = false;
        root.vars(&mut free, &mut uses_y);
        for v in vars.keys() {
            free.remove(v);
        }
        Ok(Expr { root, free, uses_y, source: text })
    }

    /// El valor en x.
    pub fn eval(&self, x: f64) -> f64 {
        self.root.eval(x, f64::NAN, 0.0, &BTreeMap::new())
    }

    /// El valor en (x, y); es lo que usan las implícitas y los campos.
    pub fn eval2(&self, x: f64, y: f64) -> f64 {
        self.root.eval(x, y, 0.0, &BTreeMap::new())
    }

    /// El valor con ans y las variables de los sliders.
    pub fn eval_with(&self, x: f64, y: f64, ans: f64, vars: &BTreeMap<String, f64>) -> f64 {
        self.root.eval(x, y, ans, vars)
    }

    /// Las variables libres, sin x, y, t ni ans.
    pub fn free_vars(&self) -> &BTreeSet<String> {
        &self.free
    }

    pub fn uses_y(&self) -> bool {
        self.uses_y
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// y = sin(x) -> sin(x). Lo que está a la izquierda no se grafica.
    pub fn strip_lhs(src: &str) -> &str {
        match src.split_once('=') {
            Some((left, right)) if left.trim().len() <= 2 => right,
            _ => src,
        }
    }

    /// Si el texto es una asignación de variable (a = 2), la variable que define.
    pub fn assignment(src: &str) -> Option<&str> {
        let (left, _) = src.split_once('=')?;
        let name = left.trim();
        let ok = !name.is_empty()
            && name.chars().next().is_some_and(|c| c.is_alphabetic())
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !matches!(name, "x" | "y" | "t" | "ans")
            && Func::parse(name).is_none();
        ok.then_some(name)
    }
}

/// Normaliza lo que un teclado real escribe.
pub fn sanitize(text: &str) -> String {
    text.replace('×', "*")
        .replace('·', "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace('–', "-")
        .replace('π', "pi")
        .replace('θ', "theta")
        .replace('√', "sqrt")
        .replace(' ', "")
}

/// El factorial de un entero no negativo, o NaN.
fn fact(v: f64) -> f64 {
    if v < 0.0 || v.fract() != 0.0 || v > 170.0 {
        return f64::NAN;
    }
    (1..=(v as u64)).map(|n| n as f64).product::<f64>().max(1.0)
}

/// Los laboratorios de física del contrato FIS.
pub fn lab(name: &str, args: &[f64]) -> Option<f64> {
    let a = |i: usize| args.get(i).copied().unwrap_or(f64::NAN);
    Some(match name.to_ascii_lowercase().as_str() {
        "velocidadonda" => a(0) * a(1),
        "leygravitacion" => 6.674_30e-11 * a(0) * a(1) / (a(2) * a(2)),
        "energiabohr" => -13.6 / (a(0) * a(0)),
        "aceleracioncentripeta" => a(0) * a(0) / a(1),
        "cantidadmovimiento" => a(0) * a(1),
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    Open(char),
    Close(char),
    Comma,
}

impl Tok {
    fn text(&self) -> String {
        match self {
            Tok::Num(v) => v.to_string(),
            Tok::Ident(s) => s.clone(),
            Tok::Op(c) | Tok::Open(c) | Tok::Close(c) => c.to_string(),
            Tok::Comma => ",".to_string(),
        }
    }
}

fn lex(src: &str) -> Result<Vec<Tok>, PlotError> {
    let mut out = Vec::new();
    let mut it = src.chars().peekable();
    while let Some(&c) = it.peek() {
        match c {
            c if c.is_whitespace() => {
                it.next();
            }
            c if c.is_ascii_digit() || c == '.' => {
                let mut s = String::new();
                while let Some(&d) = it.peek() {
                    if d.is_ascii_digit() || d == '.' {
                        s.push(d);
                        it.next();
                    } else {
                        break;
                    }
                }
                let v = s.parse::<f64>().map_err(|_| PlotError::Expr(format!("número «{s}»")))?;
                out.push(Tok::Num(v));
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut s = String::new();
                while let Some(&d) = it.peek() {
                    if d.is_alphanumeric() || d == '_' {
                        s.push(d);
                        it.next();
                    } else {
                        break;
                    }
                }
                out.push(Tok::Ident(s));
            }
            '+' | '-' | '*' | '/' | '^' | '!' => {
                out.push(Tok::Op(c));
                it.next();
            }
            '(' | '[' => {
                out.push(Tok::Open(c));
                it.next();
            }
            ')' | ']' => {
                out.push(Tok::Close(c));
                it.next();
            }
            ',' => {
                out.push(Tok::Comma);
                it.next();
            }
            other => return Err(PlotError::Expr(format!("carácter «{other}»"))),
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn peek_text(&self) -> String {
        self.peek().map(Tok::text).unwrap_or_else(|| "fin".to_string())
    }

    fn eat(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.i).cloned();
        if t.is_some() {
            self.i += 1;
        }
        t
    }

    fn expect_close(&mut self, open: char) -> Result<(), PlotError> {
        match self.eat() {
            Some(Tok::Close(c)) if (open == '(' && c == ')') || (open == '[' && c == ']') => Ok(()),
            _ => Err(PlotError::Expr(format!("falta cerrar «{open}»"))),
        }
    }

    fn expr(&mut self) -> Result<Node, PlotError> {
        let mut left = self.term()?;
        loop {
            match self.peek() {
                Some(Tok::Op(c @ ('+' | '-'))) => {
                    let op = *c;
                    self.i += 1;
                    let right = self.term()?;
                    left = Node::Bin(op, Box::new(left), Box::new(right));
                }
                _ => return Ok(left),
            }
        }
    }

    fn term(&mut self) -> Result<Node, PlotError> {
        let mut left = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op(c @ ('*' | '/'))) => {
                    let op = *c;
                    self.i += 1;
                    let right = self.unary()?;
                    left = Node::Bin(op, Box::new(left), Box::new(right));
                }
                Some(Tok::Num(_)) | Some(Tok::Ident(_)) | Some(Tok::Open('(')) => {
                    let right = self.unary()?;
                    left = Node::Bin('*', Box::new(left), Box::new(right));
                }
                _ => return Ok(left),
            }
        }
    }

    fn unary(&mut self) -> Result<Node, PlotError> {
        match self.peek() {
            Some(Tok::Op(c @ ('-' | '+'))) => {
                let neg = *c == '-';
                self.i += 1;
                let v = self.unary()?;
                Ok(if neg { Node::Neg(Box::new(v)) } else { v })
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<Node, PlotError> {
        let base = self.postfix()?;
        match self.peek() {
            Some(Tok::Op('^')) => {
                self.i += 1;
                let exp = self.unary()?;
                Ok(Node::Bin('^', Box::new(base), Box::new(exp)))
            }
            _ => Ok(base),
        }
    }

    fn postfix(&mut self) -> Result<Node, PlotError> {
        let mut node = self.primary()?;
        while matches!(self.peek(), Some(Tok::Op('!'))) {
            self.i += 1;
            node = Node::Fact(Box::new(node));
        }
        Ok(node)
    }

    fn primary(&mut self) -> Result<Node, PlotError> {
        match self.eat() {
            Some(Tok::Num(v)) => Ok(Node::Num(v)),
            Some(Tok::Open(open)) => {
                let inner = self.expr()?;
                self.expect_close(open)?;
                Ok(inner)
            }
            Some(Tok::Ident(name)) => match self.peek() {
                Some(Tok::Open('(')) => {
                    self.i += 1;
                    let args = self.args()?;
                    self.expect_close('(')?;
                    if name.eq_ignore_ascii_case("log") && args.len() == 2 {
                        Ok(Node::Call(Func::Ln, args))
                    } else if let Some(f) = Func::parse(&name) {
                        Ok(Node::Call(f, args))
                    } else {
                        Ok(Node::Lab(name, args))
                    }
                }
                Some(Tok::Open('[')) => {
                    self.i += 1;
                    let args = self.args()?;
                    self.expect_close('[')?;
                    Ok(Node::Lab(name, args))
                }
                _ => {
                    if let Some((_, v)) = CONSTS.iter().find(|(n, _)| *n == name) {
                        return Ok(Node::Num(*v));
                    }
                    Ok(Node::Var(name))
                }
            },
            other => Err(PlotError::Expr(format!(
                "se esperaba un número o una variable, no «{}»",
                other.map(|t| t.text()).unwrap_or_else(|| "fin".into())
            ))),
        }
    }

    fn args(&mut self) -> Result<Vec<Node>, PlotError> {
        let mut out = Vec::new();
        if matches!(self.peek(), Some(Tok::Close(_))) {
            return Ok(out);
        }
        loop {
            out.push(self.expr()?);
            match self.peek() {
                Some(Tok::Comma) => {
                    self.i += 1;
                }
                _ => return Ok(out),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(src: &str, x: f64) -> f64 {
        Expr::parse(src).unwrap().eval(x)
    }

    #[test]
    fn aritmetica_y_precedencia() {
        assert_eq!(v("1+2*3", 0.0), 7.0);
        assert_eq!(v("2^3^2", 0.0), 512.0);
        assert_eq!(v("-2^2", 0.0), -4.0);
        assert_eq!(v("2*(3+4)", 0.0), 14.0);
        assert_eq!(v("7/2", 0.0), 3.5);
    }

    #[test]
    fn implicita() {
        assert_eq!(v("2x", 3.0), 6.0);
        assert_eq!(v("(x+1)(x-1)", 3.0), 8.0);
        assert_eq!(v("2sin(0)", 0.0), 0.0);
        assert!(v("x y", 2.0).is_nan());
    }

    #[test]
    fn funciones_y_factorial() {
        assert!((v("sin(pi/2)", 0.0) - 1.0).abs() < 1e-12);
        assert_eq!(v("5!", 0.0), 120.0);
        assert_eq!(v("sqrt(9)", 0.0), 3.0);
        assert_eq!(v("log(2,8)", 0.0), 3.0);
        assert_eq!(v("sign(-3)", 0.0), -1.0);
    }

    #[test]
    fn variables_libres() {
        let e = Expr::parse("y = a*sin(b*x)+c").unwrap();
        let vars: Vec<_> = e.free_vars().iter().cloned().collect();
        assert_eq!(vars, vec!["a", "b", "c"]);
        assert!(!e.uses_y());
        assert!(Expr::parse("x^2+y^2").unwrap().uses_y());
    }

    #[test]
    fn errores_claros() {
        assert!(Expr::parse("sin(").is_err());
        assert!(Expr::parse("2+").is_err());
        assert!(Expr::parse("").is_err());
        assert!(Expr::parse("2 & 3").is_err());
    }
}
