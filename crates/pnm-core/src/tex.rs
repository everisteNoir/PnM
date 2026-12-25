//! Formulas in texts: what stands between two `$` is LaTeX. The canvas typesets it; here it is found, read as plain
//! words for the places that cannot typeset, and written for TikZ.

/// Where the formulas of a text stand, in characters and without their dollar signs. `\$` is a dollar sign and so is each
/// of `$$`; a formula ends on the line it begins on, so a single `$` is one too.
pub(crate) fn formulas(chars: &[char]) -> Vec<(usize, usize)> {
    let (mut found, mut i) = (Vec::new(), 0);
    while i < chars.len() {
        match (chars[i], chars.get(i + 1)) {
            ('\\' | '$', Some('$')) => i += 2,
            ('$', _) => {
                let mut to = i + 1;
                while to < chars.len() && !matches!(chars[to], '$' | '\n') {
                    to += if chars[to] == '\\' { 2 } else { 1 };
                }
                if chars.get(to) == Some(&'$') {
                    found.push((i + 1, to));
                    i = to;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    found
}

/// A line of a text with formulas, cut into its words (`\$` read as a dollar sign) and its formulas.
fn parts(line: &str) -> Vec<(bool, String)> {
    let chars: Vec<char> = line.chars().collect();
    let words = |from: usize, to: usize| {
        let words: String = chars[from..to].iter().collect();
        (false, words.replace("\\$", "$"))
    };
    let (mut out, mut from) = (Vec::new(), 0);
    for (a, b) in formulas(&chars) {
        out.push(words(from, a - 1));
        out.push((true, chars[a..b].iter().collect()));
        from = b + 1;
    }
    out.push(words(from, chars.len()));
    out.retain(|(_, text)| !text.is_empty());
    out
}

/// Whether a text of this content has a formula in it.
pub fn has_formulas(text: &str) -> bool {
    !formulas(&text.chars().collect::<Vec<_>>()).is_empty()
}

/// A text with formulas as plain words: `$a^2 = \val{25}$` is `a² = 25`.
pub fn plain_text(text: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let read = |(math, part): &(bool, String)| {
                if *math {
                    plain(part)
                } else {
                    part.clone()
                }
            };
            parts(line).iter().map(read).collect()
        })
        .collect();
    lines.join("\n")
}

/// A line of a text with formulas in LaTeX: its formulas as they are, its words as `words` writes them. A formula with
/// braces that do not match would spoil the file it stands in, and is written as words.
pub(crate) fn latex_line(line: &str, words: impl Fn(&str) -> String) -> String {
    parts(line)
        .iter()
        .map(|(math, part)| match math {
            true if matched(part) => format!("${}$", part.replace("\\val{", "{")),
            true => words(&format!("${part}$")),
            false => words(part),
        })
        .collect()
}

/// A text with formulas as one formula, its words in `\\text{…}`. What cannot be a part of one is a word too.
pub fn whole(text: &str) -> String {
    let words = |words: &str| {
        let mut out = String::from("\\text{");
        for c in words.chars() {
            match c {
                '\\' => out += "\\backslash ",
                '{' | '}' | '$' | '%' | '&' | '#' | '_' => out.extend(['\\', c]),
                c => out.push(c),
            }
        }
        out + "}"
    };
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let write = |(math, part): &(bool, String)| match math {
                true if matched(part) => part.replace("\\val{", "{"),
                true => words(&format!("${part}$")),
                false => words(part),
            };
            parts(line).iter().map(write).collect()
        })
        .collect();
    match lines.as_slice() {
        [line] => line.clone(),
        lines => format!(r"\begin{{array}}{{l}}{}\end{{array}}", lines.join(r" \\ ")),
    }
}

/// `text` as a text must write it to say exactly that: without values and formulas.
pub fn literal(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, '{' | '}' | '$') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Whether every brace of a formula has its other one.
fn matched(tex: &str) -> bool {
    let (mut open, mut chars) = (0_i32, tex.chars());
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => open += 1,
            '}' => open -= 1,
            _ => {}
        }
        if open < 0 {
            return false;
        }
    }
    open == 0
}

/// Commands that stand for a letter or a sign, and what that is.
const SIGNS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "ϑ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("ell", "ℓ"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("angle", "∠"),
    ("measuredangle", "∡"),
    ("triangle", "△"),
    ("circ", "∘"),
    ("degree", "°"),
    ("prime", "′"),
    ("cdot", "·"),
    ("times", "×"),
    ("div", "÷"),
    ("pm", "±"),
    ("mp", "∓"),
    ("le", "≤"),
    ("leq", "≤"),
    ("leqslant", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("geqslant", "≥"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("approx", "≈"),
    ("equiv", "≡"),
    ("cong", "≅"),
    ("sim", "~"),
    ("propto", "∝"),
    ("perp", "⊥"),
    ("parallel", "∥"),
    ("in", "∈"),
    ("notin", "∉"),
    ("subset", "⊂"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("emptyset", "∅"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("Rightarrow", "⇒"),
    ("Leftrightarrow", "⇔"),
    ("iff", "⇔"),
    ("implies", "⇒"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("ldots", "…"),
    ("dots", "…"),
    ("cdots", "…"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("vert", "|"),
    ("mid", "|"),
    ("lVert", "‖"),
    ("rVert", "‖"),
    ("Vert", "‖"),
    ("quad", " "),
    ("qquad", "  "),
];

/// Commands that only say how the next thing looks.
const LOOKS: &[&str] = &[
    "val",
    "left",
    "right",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "bigl",
    "bigr",
    "displaystyle",
    "textstyle",
    "limits",
    "nolimits",
    "mathrm",
    "mathbf",
    "mathit",
    "mathsf",
    "mathbb",
    "mathcal",
    "boldsymbol",
    "bm",
    "operatorname",
    "vec",
    "hat",
    "bar",
    "tilde",
    "dot",
    "widehat",
    "widetilde",
    "overline",
    "underline",
    "overrightarrow",
    "overleftrightarrow",
    "boxed",
];

const RAISED: (&str, &str) = ("0123456789+-−=()nTi′∘°", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁻⁼⁽⁾ⁿᵀⁱ′°°");
const LOWERED: (&str, &str) = (
    "0123456789+-−=()aehijklmnoprstuvx",
    "₀₁₂₃₄₅₆₇₈₉₊₋₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ",
);

/// A formula as plain words: `\frac{a}{b}` is `a/b` and `^2` is `²`.
pub fn plain(tex: &str) -> String {
    let chars: Vec<char> = tex.chars().collect();
    let read = Reading {
        chars: &chars,
        at: 0,
    }
    .until_end();
    read.trim().replace('-', "−")
}

struct Reading<'a> {
    chars: &'a [char],
    at: usize,
}

impl Reading<'_> {
    fn until_end(mut self) -> String {
        let mut out = String::new();
        while self.at < self.chars.len() {
            let next = self.one(&out);
            out += &next;
        }
        out
    }

    fn spaces(&mut self) {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }

    /// What stands between the bracket `open` here and the one that closes it, as it is written.
    fn group(&mut self, open: char, close: char) -> Option<String> {
        if self.chars.get(self.at) != Some(&open) {
            return None;
        }
        let from = self.at + 1;
        let (mut depth, mut i) = (0, from);
        while i < self.chars.len() {
            match self.chars[i] {
                '\\' => i += 1,
                c if c == close && depth == 0 => {
                    self.at = i + 1;
                    return Some(self.chars[from..i].iter().collect());
                }
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        // Not closed: all that is left.
        self.at = self.chars.len();
        Some(self.chars[from..].iter().collect())
    }

    /// What a command or `^` applies to: a group, or the next thing.
    fn argument(&mut self) -> String {
        self.spaces();
        match self.group('{', '}') {
            Some(inside) => plain(&inside),
            None if self.at < self.chars.len() => self.one(""),
            None => String::new(),
        }
    }

    /// The name of the command that begins here, which is a sign or all letters that follow.
    fn command(&mut self) -> String {
        self.at += 1;
        let from = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(char::is_ascii_alphabetic)
        {
            self.at += 1;
        }
        if self.at == from && self.at < self.chars.len() {
            self.at += 1;
        }
        self.chars[from..self.at].iter().collect()
    }

    /// The next thing, read after `before`.
    fn one(&mut self, before: &str) -> String {
        match self.chars[self.at] {
            '{' => self
                .group('{', '}')
                .map(|inside| plain(&inside))
                .unwrap_or_default(),
            '^' => {
                self.at += 1;
                let raised = self.argument();
                small(&raised, RAISED).unwrap_or_else(|| format!("^{}", grouped(&raised)))
            }
            '_' => {
                self.at += 1;
                let lowered = self.argument();
                small(&lowered, LOWERED).unwrap_or_else(|| format!("_{}", grouped(&lowered)))
            }
            '\\' => {
                let name = self.command();
                self.said(&name, before)
            }
            '}' => {
                self.at += 1;
                String::new()
            }
            c => {
                self.at += 1;
                match c {
                    '~' | '&' => " ".into(),
                    '\'' => "′".into(),
                    c => c.into(),
                }
            }
        }
    }

    /// What the command `name` says, with what it applies to.
    fn said(&mut self, name: &str, before: &str) -> String {
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let (over, under) = (self.argument(), self.argument());
                format!("{}/{}", grouped(&over), grouped(&under))
            }
            "sqrt" => {
                self.spaces();
                let degree = self.group('[', ']').map(|d| plain(&d));
                let of = grouped(&self.argument());
                let degree = degree.map(|d| small(&d, RAISED).unwrap_or(d));
                format!("{}√{of}", degree.unwrap_or_default())
            }
            // Words, whose spaces count.
            "text" | "textrm" | "textbf" | "textit" | "mbox" => {
                self.spaces();
                // There `\%` is a sign too.
                self.group('{', '}').unwrap_or_default().replace('\\', "")
            }
            "begin" | "end" => {
                self.spaces();
                self.group('{', '}');
                String::new()
            }
            "color" | "textcolor" => {
                self.spaces();
                self.group('{', '}');
                String::new()
            }
            "," | ":" | ";" | " " | "\\" => " ".into(),
            "!" => String::new(),
            _ if LOOKS.contains(&name) => {
                self.spaces();
                // `\left.` shows nothing.
                if matches!(name, "left" | "right") && self.chars.get(self.at) == Some(&'.') {
                    self.at += 1;
                }
                String::new()
            }
            _ => {
                if let Some((_, sign)) = SIGNS.iter().find(|(n, _)| *n == name) {
                    // The space that ends a command is none; beside a sign between two things, one is on both sides or on neither.
                    let letter = sign.chars().all(|c| c.is_alphabetic() || c == '∠');
                    if letter || !before.ends_with(' ') {
                        self.spaces();
                    }
                    return (*sign).into();
                }
                // A function, or a sign such as `\{` or `\%`.
                let word = name.chars().all(|c| c.is_ascii_alphabetic());
                let lead = word && before.ends_with(|c: char| c.is_alphanumeric());
                self.spaces();
                let close = !word
                    || self
                        .chars
                        .get(self.at)
                        .is_none_or(|c| matches!(c, '(' | '^' | '_' | '}' | ')' | ','));
                let (lead, end) = (if lead { " " } else { "" }, if close { "" } else { " " });
                format!("{lead}{name}{end}")
            }
        }
    }
}

/// `text` in the small letters of `table`, if it has them all.
fn small(text: &str, (from, to): (&str, &str)) -> Option<String> {
    let letter = |c: char| {
        from.chars()
            .position(|f| f == c)
            .and_then(|i| to.chars().nth(i))
    };
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(letter)
        .collect()
}

/// `text`, in brackets unless it is one thing.
fn grouped(text: &str) -> String {
    let one = |c: char| {
        c.is_alphanumeric() || matches!(c, '.' | '√' | '°' | '′' | '∠' | '²' | '³' | '∞' | '|')
    };
    if text.chars().all(one) {
        text.into()
    } else {
        format!("({text})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_stand_between_dollar_signs() {
        let cut = |text: &str| -> Vec<String> {
            let chars: Vec<char> = text.chars().collect();
            formulas(&chars)
                .into_iter()
                .map(|(a, b)| chars[a..b].iter().collect())
                .collect()
        };
        assert_eq!(cut("so $a^2$ and $b$"), ["a^2", "b"]);
        assert_eq!(cut("$a$$b$"), ["a", "b"]);
        assert_eq!(cut(r"it costs \$5 or $x$"), ["x"]);
        assert_eq!(cut(r"$\$ 5$"), [r"\$ 5"]);
        assert_eq!(cut(r"$a\\$ b"), [r"a\\"]);
        // A dollar sign by itself, over the end of a line, and two of them.
        assert!(cut("it costs $5").is_empty());
        assert!(cut("$5 now\n$7 then").is_empty());
        assert!(cut("$$").is_empty() && cut("$").is_empty() && cut(r"$a\").is_empty());
    }

    #[test]
    fn formulas_are_read_as_plain_words() {
        for (tex, words) in [
            (r"a^2 = \val{25.00}", "a² = 25.00"),
            (r"\frac{BC}{\sin A} = \val{5}", "BC/(sin A) = 5"),
            (r"\frac12", "1/2"),
            (r"\sqrt{a^2+b^2}", "√(a²+b²)"),
            (r"\sqrt[3]{x}", "³√x"),
            (r"2\pi r", "2πr"),
            (r"a \le b", "a ≤ b"),
            (r"a\cdot b", "a·b"),
            (r"\val{53.13^\circ}", "53.13°"),
            (r"x_1 + x_{12}", "x₁ + x₁₂"),
            (r"S_{ABC} = \text{the area, \$}", "S_ABC = the area, $"),
            (r"\left(\tfrac{a+b}{2}\right)^n", "((a+b)/2)ⁿ"),
            (r"2\sin\alpha", "2 sin α"),
            (r"\widehat{BAC} = -\val{3}", "BAC = −3"),
            (r"e^{x+1}", "e^(x+1)"),
            (r"f'(x) \Rightarrow 100\%", "f′(x) ⇒ 100%"),
            // Broken ones end somewhere too.
            (r"\frac{a", "a/"),
            (r"a^", "a"),
            (r"\", ""),
        ] {
            assert_eq!(plain(tex), words, "{tex}");
        }
        let text = "So $a^2$ costs \\$5\nand $b$";
        assert_eq!(plain_text(text), "So a² costs $5\nand b");
        // Nothing that is not known shows as LaTeX.
        assert!(!plain(r"\begin{cases} \foo & \bar{x} \\ \end{cases}").contains('\\'));
    }

    #[test]
    fn latex_keeps_formulas_that_can_be_read() {
        let words = |text: &str| text.replace('$', "\\$").replace('{', "\\{");
        let line = |text: &str| latex_line(text, words);
        assert_eq!(line(r"so $a^2 = \val{25}$, \$5"), r"so $a^2 = {25}$, \$5");
        assert_eq!(line(r"$\frac{a$"), r"\$\frac\{a\$");
        assert_eq!(
            whole("50% of $a^2$\n$\\frac{a$"),
            r"\begin{array}{l}\text{50\% of }a^2 \\ \text{\$\backslash frac\{a\$}\end{array}"
        );
    }
}
