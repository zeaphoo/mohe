//! Expression parser/evaluator, port of Expr.java (ExprState, Expr, ExprParser).

use std::f64::consts::{E, PI};

// Java ExprState: values[9] for variables a..i, values[4] = e
#[derive(Clone, Debug)]
pub struct ExprState {
    pub values: Vec<f64>,
    pub t: f64,
}

impl ExprState {
    pub fn new() -> Self {
        let mut values = vec![0.0; 9];
        values[4] = E;
        ExprState { values, t: 0.0 }
    }
}

impl Default for ExprState {
    fn default() -> Self {
        ExprState::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EType {
    Add,
    Sub,
    T,
    Val,
    Mul,
    Div,
    Pow,
    UMinus,
    Sin,
    Cos,
    Abs,
    Exp,
    Log,
    Sqrt,
    Tan,
    Max,
    Min,
    Clamp,
    Pwl,
    Triangle,
    Sawtooth,
    Mod,
    Step,
    Select,
    Pwr,
    Pwrs,
    Var(usize), // Java E_A + index
}

#[derive(Clone, Debug)]
pub struct Expr {
    t: EType,
    children: Vec<Expr>,
    value: f64,
}

impl Expr {
    fn binary(e1: Expr, e2: Expr, t: EType) -> Self {
        Expr {
            t,
            children: vec![e1, e2],
            value: 0.0,
        }
    }
    fn unary(e1: Expr, t: EType) -> Self {
        Expr {
            t,
            children: vec![e1],
            value: 0.0,
        }
    }
    fn val(v: f64) -> Self {
        Expr {
            t: EType::Val,
            children: Vec::new(),
            value: v,
        }
    }

    pub fn eval(&self, es: &ExprState) -> f64 {
        let left = self.children.first();
        let right = self.children.get(1);
        match self.t {
            EType::Add => left.unwrap().eval(es) + right.unwrap().eval(es),
            EType::Sub => left.unwrap().eval(es) - right.unwrap().eval(es),
            EType::Mul => left.unwrap().eval(es) * right.unwrap().eval(es),
            EType::Div => left.unwrap().eval(es) / right.unwrap().eval(es),
            EType::Pow => left.unwrap().eval(es).powf(right.unwrap().eval(es)),
            EType::UMinus => -left.unwrap().eval(es),
            EType::Val => self.value,
            EType::T => es.t,
            EType::Sin => left.unwrap().eval(es).sin(),
            EType::Cos => left.unwrap().eval(es).cos(),
            EType::Abs => left.unwrap().eval(es).abs(),
            EType::Exp => left.unwrap().eval(es).exp(),
            EType::Log => left.unwrap().eval(es).ln(),
            EType::Sqrt => left.unwrap().eval(es).sqrt(),
            EType::Tan => left.unwrap().eval(es).tan(),
            EType::Min => {
                let mut x = left.unwrap().eval(es);
                for c in &self.children[1..] {
                    x = x.min(c.eval(es));
                }
                x
            }
            EType::Max => {
                let mut x = left.unwrap().eval(es);
                for c in &self.children[1..] {
                    x = x.max(c.eval(es));
                }
                x
            }
            EType::Clamp => {
                let v = left.unwrap().eval(es).max(self.children[1].eval(es));
                v.min(self.children[2].eval(es))
            }
            EType::Step => {
                let x = left.unwrap().eval(es);
                match right {
                    None => {
                        if x < 0.0 {
                            0.0
                        } else {
                            1.0
                        }
                    }
                    Some(r) => {
                        if x > r.eval(es) {
                            0.0
                        } else if x < 0.0 {
                            0.0
                        } else {
                            1.0
                        }
                    }
                }
            }
            EType::Select => {
                let x = left.unwrap().eval(es);
                self.children[if x > 0.0 { 2 } else { 1 }].eval(es)
            }
            EType::Triangle => {
                let x = posmod(left.unwrap().eval(es), PI * 2.0) / PI;
                if x < 1.0 {
                    -1.0 + x * 2.0
                } else {
                    3.0 - x * 2.0
                }
            }
            EType::Sawtooth => {
                let x = posmod(left.unwrap().eval(es), PI * 2.0) / PI;
                x - 1.0
            }
            EType::Mod => left.unwrap().eval(es) % right.unwrap().eval(es),
            EType::Pwl => pwl(es, &self.children),
            EType::Pwr => left.unwrap().eval(es).abs().powf(right.unwrap().eval(es)),
            EType::Pwrs => {
                let x = left.unwrap().eval(es);
                let y = right.unwrap().eval(es);
                if x < 0.0 {
                    -(-x).powf(y)
                } else {
                    x.powf(y)
                }
            }
            EType::Var(i) => es.values[i],
        }
    }
}

// Java Expr.pwl
fn pwl(es: &ExprState, args: &[Expr]) -> f64 {
    let x = args[0].eval(es);
    let mut x0 = args[1].eval(es);
    let mut y0 = args[2].eval(es);
    if x < x0 {
        return y0;
    }
    let mut x1 = args[3].eval(es);
    let mut y1 = args[4].eval(es);
    let mut i = 5;
    loop {
        if x < x1 {
            return y0 + (x - x0) * (y1 - y0) / (x1 - x0);
        }
        if i + 1 >= args.len() {
            break;
        }
        x0 = x1;
        y0 = y1;
        x1 = args[i].eval(es);
        y1 = args[i + 1].eval(es);
        i += 2;
    }
    y1
}

fn posmod(mut x: f64, y: f64) -> f64 {
    x %= y;
    if x >= 0.0 {
        x
    } else {
        x + y
    }
}

// ---- parser, port of ExprParser.java ----

struct ExprParser {
    text: Vec<char>,
    token: String,
    pos: usize,
    err: bool,
}

impl ExprParser {
    fn new(s: &str) -> Self {
        let text: Vec<char> = s.to_lowercase().chars().collect();
        let mut p = ExprParser {
            text,
            token: String::new(),
            pos: 0,
            err: false,
        };
        p.get_token();
        p
    }

    fn get_token(&mut self) {
        let tlen = self.text.len();
        while self.pos < tlen && self.text[self.pos] == ' ' {
            self.pos += 1;
        }
        if self.pos == tlen {
            self.token = String::new();
            return;
        }
        let mut i = self.pos;
        let c = self.text[i];
        if c.is_ascii_digit() || c == '.' {
            while i < tlen {
                if self.text[i] == 'e' || self.text[i] == 'E' {
                    i += 1;
                    if i < tlen && (self.text[i] == '+' || self.text[i] == '-') {
                        i += 1;
                    }
                }
                if i >= tlen {
                    break;
                }
                if !(self.text[i].is_ascii_digit() || self.text[i] == '.') {
                    break;
                }
                i += 1;
            }
        } else if ('a'..='z').contains(&c) {
            while i < tlen {
                if !('a'..='z').contains(&self.text[i]) {
                    break;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
        self.token = self.text[self.pos..i].iter().collect();
        self.pos = i;
    }

    fn skip(&mut self, s: &str) -> bool {
        if self.token != s {
            return false;
        }
        self.get_token();
        true
    }

    fn skip_or_error(&mut self, s: &str) {
        if !self.skip(s) {
            self.err = true;
        }
    }

    fn parse_expression(&mut self) -> Expr {
        if self.token.is_empty() {
            return Expr::val(0.0);
        }
        let e = self.parse();
        if !self.token.is_empty() {
            self.err = true;
        }
        e
    }

    fn parse(&mut self) -> Expr {
        let mut e = self.parse_mult();
        loop {
            if self.skip("+") {
                let r = self.parse_mult();
                e = Expr::binary(e, r, EType::Add);
            } else if self.skip("-") {
                let r = self.parse_mult();
                e = Expr::binary(e, r, EType::Sub);
            } else {
                break;
            }
        }
        e
    }

    fn parse_mult(&mut self) -> Expr {
        let mut e = self.parse_uminus();
        loop {
            if self.skip("*") {
                let r = self.parse_uminus();
                e = Expr::binary(e, r, EType::Mul);
            } else if self.skip("/") {
                let r = self.parse_uminus();
                e = Expr::binary(e, r, EType::Div);
            } else {
                break;
            }
        }
        e
    }

    fn parse_uminus(&mut self) -> Expr {
        self.skip("+");
        if self.skip("-") {
            return Expr::unary(self.parse_pow(), EType::UMinus);
        }
        self.parse_pow()
    }

    fn parse_pow(&mut self) -> Expr {
        let mut e = self.parse_term();
        while self.skip("^") {
            let r = self.parse_term();
            e = Expr::binary(e, r, EType::Pow);
        }
        e
    }

    fn parse_func(&mut self, t: EType) -> Expr {
        self.skip_or_error("(");
        let e = self.parse();
        self.skip_or_error(")");
        Expr::unary(e, t)
    }

    fn parse_func_multi(&mut self, t: EType, min_args: usize, max_args: usize) -> Expr {
        let mut args = 1;
        self.skip_or_error("(");
        let e1 = self.parse();
        let mut e = Expr::unary(e1, t);
        while self.skip(",") {
            let enext = self.parse();
            e.children.push(enext);
            args += 1;
        }
        self.skip_or_error(")");
        if args < min_args || args > max_args {
            self.err = true;
        }
        e
    }

    fn parse_term(&mut self) -> Expr {
        if self.skip("(") {
            let e = self.parse();
            self.skip_or_error(")");
            return e;
        }
        if self.skip("t") {
            return Expr {
                t: EType::T,
                children: Vec::new(),
                value: 0.0,
            };
        }
        // single-letter variables a..i
        let chars: Vec<char> = self.token.chars().collect();
        if chars.len() == 1 && ('a'..='i').contains(&chars[0]) {
            let idx = (chars[0] as u32 - 'a' as u32) as usize;
            self.get_token();
            return Expr {
                t: EType::Var(idx),
                children: Vec::new(),
                value: 0.0,
            };
        }
        if self.skip("pi") {
            return Expr::val(PI);
        }
        if self.skip("sin") {
            return self.parse_func(EType::Sin);
        }
        if self.skip("cos") {
            return self.parse_func(EType::Cos);
        }
        if self.skip("abs") {
            return self.parse_func(EType::Abs);
        }
        if self.skip("exp") {
            return self.parse_func(EType::Exp);
        }
        if self.skip("log") {
            return self.parse_func(EType::Log);
        }
        if self.skip("sqrt") {
            return self.parse_func(EType::Sqrt);
        }
        if self.skip("tan") {
            return self.parse_func(EType::Tan);
        }
        if self.skip("tri") {
            return self.parse_func(EType::Triangle);
        }
        if self.skip("saw") {
            return self.parse_func(EType::Sawtooth);
        }
        if self.skip("min") {
            return self.parse_func_multi(EType::Min, 2, 1000);
        }
        if self.skip("max") {
            return self.parse_func_multi(EType::Max, 2, 1000);
        }
        if self.skip("pwl") {
            return self.parse_func_multi(EType::Pwl, 2, 1000);
        }
        if self.skip("mod") {
            return self.parse_func_multi(EType::Mod, 2, 2);
        }
        if self.skip("step") {
            return self.parse_func_multi(EType::Step, 1, 2);
        }
        if self.skip("select") {
            return self.parse_func_multi(EType::Select, 3, 3);
        }
        if self.skip("clamp") {
            return self.parse_func_multi(EType::Clamp, 3, 3);
        }
        if self.skip("pwr") {
            return self.parse_func_multi(EType::Pwr, 2, 2);
        }
        if self.skip("pwrs") {
            return self.parse_func_multi(EType::Pwrs, 2, 2);
        }
        match self.token.parse::<f64>() {
            Ok(v) => {
                let e = Expr::val(v);
                self.get_token();
                e
            }
            Err(_) => {
                // Java: unrecognized token -> error, still returns a 0 node
                self.err = true;
                let e = Expr::val(0.0);
                self.get_token();
                e
            }
        }
    }
}

// Parse an expression string; error if the grammar doesn't fully match.
pub fn parse_expr(s: &str) -> Result<Expr, String> {
    let mut p = ExprParser::new(s);
    let e = p.parse_expression();
    if p.err {
        return Err(format!("error parsing expression: {}", s));
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let es = ExprState::new();
        let e = parse_expr("2+3*4").unwrap();
        assert_eq!(e.eval(&es), 14.0);
        let e = parse_expr("-2^2").unwrap();
        assert_eq!(e.eval(&es), -4.0); // Java precedence: uminus outside pow
        let e = parse_expr("2^3^2").unwrap();
        assert_eq!(e.eval(&es), 64.0); // left-associative like Java parsePow loop
        assert!(parse_expr("2 +").is_err());
        assert!(parse_expr("foo(3)").is_err());
    }

    #[test]
    fn functions_and_vars() {
        let mut es = ExprState::new();
        es.values[0] = 3.0; // a
        es.t = 3.0;
        let e = parse_expr("min(a, 2, 5)").unwrap();
        assert_eq!(e.eval(&es), 2.0);
        let e = parse_expr("max(a, 2)").unwrap();
        assert_eq!(e.eval(&es), 3.0);
        let e = parse_expr("mod(7, 3)").unwrap();
        assert_eq!(e.eval(&es), 1.0);
        let e = parse_expr("select(a, 10, 20)").unwrap();
        assert_eq!(e.eval(&es), 20.0);
        let e = parse_expr("step(t-2)").unwrap();
        assert_eq!(e.eval(&es), 1.0);
        let e = parse_expr("sin(0)+cos(0)").unwrap();
        assert_eq!(e.eval(&es), 1.0);
        let e = parse_expr("1e3").unwrap();
        assert_eq!(e.eval(&es), 1000.0);
        let e = parse_expr("").unwrap();
        assert_eq!(e.eval(&es), 0.0);
        let e = parse_expr("pi").unwrap();
        assert!((e.eval(&es) - PI).abs() < 1e-12);
        let e = parse_expr("clamp(5, 0, 3)").unwrap();
        assert_eq!(e.eval(&es), 3.0);
        let e = parse_expr("pwrs(-2, 2)").unwrap();
        assert_eq!(e.eval(&es), -4.0);
        let e = parse_expr("pwl(1.5, 0, 0, 1, 10)").unwrap();
        assert_eq!(e.eval(&es), 10.0);
    }
}
