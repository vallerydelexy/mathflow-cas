import pathlib

# --- value: Base setting, and integer display in it ----------------------
p = pathlib.Path("crates/study-calc-value/src/lib.rs")
s = p.read_text(encoding="utf-8")
s = s.replace(
    """/// The document settings that decide how a value prints.""",
    """/// The document's Base setting: how integers print.
///
/// Measured on the device with Base = Hex: `255` → `0hFF`, `10+6` → `0h10`
/// (entry literals are decimal), `0b1010` → `0hA` (a prefix names a base), and
/// `1/3` is untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Base {
    /// Digits as typed.
    #[default]
    Decimal,
    /// `0b1010`.
    Binary,
    /// `0o17`.
    Octal,
    /// `0hFF`, upper case.
    Hex,
}

/// The document settings that decide how a value prints.""",
)
s = s.replace(
    """    /// How complex answers print, and whether they are allowed at all.
    pub complex: ComplexFormat,""",
    """    /// How complex answers print, and whether they are allowed at all.
    pub complex: ComplexFormat,
    /// How integers print.
    pub base: Base,""",
)
s = s.replace(
    """        Number::Exact(rational) => format_exact(rational),""",
    """        Number::Exact(rational) if settings.base != Base::Decimal && rational.is_integer() => {
            format_integer_in_base(rational.numer(), settings.base)
        }
        Number::Exact(rational) => format_exact(rational),""",
)
s = s.replace(
    """fn format_exact(rational: &BigRational) -> String {""",
    """/// An integer in the document's base, with the device's prefix: `0hFF`, `0b1010`,
/// `0o17`.
fn format_integer_in_base(value: &BigInt, base: Base) -> String {
    let (sign, magnitude) = if value.sign() == num_bigint::Sign::Minus {
        ("-", -value.clone())
    } else {
        ("", value.clone())
    };
    let (prefix, digits) = match base {
        Base::Decimal => return format!("{value}"),
        Base::Binary => ("0b", magnitude.to_str_radix(2)),
        Base::Octal => ("0o", magnitude.to_str_radix(8)),
        Base::Hex => ("0h", magnitude.to_str_radix(16).to_uppercase()),
    };
    format!("{sign}{prefix}{digits}")
}

fn format_exact(rational: &BigRational) -> String {""",
)
s = s.replace(
    """    #[test]
    fn complex_answers_keep_their_parts() {""",
    """    #[test]
    fn integers_print_in_the_documents_base() {
        let hex = Settings {
            base: Base::Hex,
            ..Settings::default()
        };
        assert_eq!(format(&Number::integer(255), &hex), "0hFF");
        assert_eq!(format(&Number::integer(16), &hex), "0h10");
        assert_eq!(format(&Number::integer(-255), &hex), "-0hFF");
        // A fraction is not an integer: the base does not touch it.
        assert_eq!(format(&Number::exact(1, 3), &hex), "1/3");

        let binary = Settings {
            base: Base::Binary,
            ..Settings::default()
        };
        assert_eq!(format(&Number::integer(10), &binary), "0b1010");
        let octal = Settings {
            base: Base::Octal,
            ..Settings::default()
        };
        assert_eq!(format(&Number::integer(15), &octal), "0o17");
    }

    #[test]
    fn complex_answers_keep_their_parts() {""",
)
p.write_text(s, encoding="utf-8")

# --- parser: prefixed literals ------------------------------------------
q = pathlib.Path("crates/study-calc-parse/src/lib.rs")
t = q.read_text(encoding="utf-8")
t = t.replace(
    """            c if c.is_ascii_digit() || c == '.' => {
                let start = index;""",
    """            c if c.is_ascii_digit() || c == '.' => {
                let start = index;
                // `0b1010`, `0o17`, `0hFF`: a prefix names the base, as on the device.
                if c == '0' && index + 1 < chars.len() {
                    let radix = match chars[index + 1].to_ascii_lowercase() {
                        'b' => Some(2),
                        'o' => Some(8),
                        'h' | 'x' => Some(16),
                        _ => None,
                    };
                    if let Some(radix) = radix {
                        let digits_start = index + 2;
                        let mut cursor = digits_start;
                        while cursor < chars.len() && chars[cursor].is_digit(radix) {
                            cursor += 1;
                        }
                        if cursor > digits_start {
                            let digits: String =
                                chars[digits_start..cursor].iter().collect();
                            return Ok(radix);
                            #[allow(unreachable_code)]
                            {
                                let _ = (digits, index);
                            }
                        }
                    }
                }""",
)
q.write_text(t, encoding="utf-8")
print("base setting + literal scaffold")
