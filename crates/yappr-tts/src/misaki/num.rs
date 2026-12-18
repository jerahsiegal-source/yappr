//! The parts of num2words (lang EN) that misaki uses: cardinal, ordinal, year and float readings.
//! misaki splits the result on non-letters and drops "and", so the commas/hyphens/"and" num2words
//! puts in are reproduced only as far as they affect the word sequence.

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: [&str; 12] = [
    "", "thousand", "million", "billion", "trillion", "quadrillion", "quintillion", "sextillion", "septillion",
    "octillion", "nonillion", "decillion",
];

fn below_thousand(n: u128, out: &mut Vec<String>) {
    let h = n / 100;
    let r = n % 100;
    if h > 0 {
        out.push(ONES[h as usize].into());
        out.push("hundred".into());
        if r > 0 {
            out.push("and".into());
        }
    }
    if r > 0 || h == 0 {
        if r < 20 {
            out.push(ONES[r as usize].into());
        } else {
            out.push(if r % 10 == 0 { TENS[(r / 10) as usize].to_string() } else { format!("{}-{}", TENS[(r / 10) as usize], ONES[(r % 10) as usize]) });
        }
    }
}

/// num2words(n) for a non-negative integer.
pub fn cardinal(n: u128) -> String {
    if n == 0 {
        return "zero".into();
    }
    let mut groups = Vec::new();
    let mut m = n;
    while m > 0 {
        groups.push(m % 1000);
        m /= 1000;
    }
    let mut out: Vec<String> = Vec::new();
    for (i, g) in groups.iter().enumerate().rev() {
        if *g == 0 {
            continue;
        }
        // num2words: "one thousand and five" (a last group below 100 after a higher one gets "and")
        if i == 0 && !out.is_empty() && *g < 100 {
            out.push("and".into());
        }
        below_thousand(*g, &mut out);
        if i > 0 {
            out.push(SCALES[i.min(SCALES.len() - 1)].into());
        }
    }
    out.join(" ")
}

fn parse_int(s: &str) -> Option<u128> {
    let t = s.trim_start_matches('+');
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse().ok()
}

/// `num2words(int(s))` (digits beyond u128 are read one by one).
pub fn cardinal_str(s: &str) -> String {
    match parse_int(s) {
        Some(n) => cardinal(n),
        None => s.chars().filter(|c| c.is_ascii_digit()).map(|c| ONES[c.to_digit(10).unwrap() as usize]).collect::<Vec<_>>().join(" "),
    }
}

/// `num2words(int(s), to='ordinal')`
pub fn ordinal_str(s: &str) -> String {
    let card = cardinal_str(s);
    let mut words: Vec<String> = card.split(' ').map(|w| w.to_string()).collect();
    let last = words.pop().unwrap_or_default();
    let mut parts: Vec<String> = last.split('-').map(|w| w.to_string()).collect();
    let lw = parts.pop().unwrap_or_default();
    let ord = match lw.as_str() {
        "one" => "first".to_string(),
        "two" => "second".into(),
        "three" => "third".into(),
        "four" => "fourth".into(),
        "five" => "fifth".into(),
        "six" => "sixth".into(),
        "seven" => "seventh".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "ten" => "tenth".into(),
        "eleven" => "eleventh".into(),
        "twelve" => "twelfth".into(),
        w if w.ends_with('y') => format!("{}ieth", &w[..w.len() - 1]),
        w => format!("{w}th"),
    };
    parts.push(ord);
    words.push(parts.join("-"));
    words.join(" ")
}

/// `num2words(int(s), to='year')`
pub fn year_str(s: &str) -> String {
    let Some(val) = parse_int(s) else { return cardinal_str(s) };
    let (high, low) = (val / 100, val % 100);
    if high == 0 || (high % 10 == 0 && low < 10) || high >= 100 {
        return cardinal(val);
    }
    let hi = cardinal(high);
    let lo = if low == 0 {
        "hundred".to_string()
    } else if low < 10 {
        format!("oh-{}", cardinal(low))
    } else {
        cardinal(low)
    };
    format!("{hi} {lo}")
}

/// `num2words(float(s))`: integer part, "point", then each digit of the shortest float repr.
pub fn float_str(s: &str) -> String {
    let v: f64 = match s.parse() {
        Ok(v) => v,
        Err(_) => return cardinal_str(s),
    };
    if v.fract() == 0.0 && v.abs() < 1e30 {
        return cardinal(v.abs() as u128);
    }
    let repr = format!("{}", v.abs());
    let (int_part, frac) = repr.split_once('.').unwrap_or((&repr, ""));
    let mut out = vec![cardinal_str(int_part)];
    if !frac.is_empty() {
        out.push("point".into());
        for d in frac.chars() {
            out.push(cardinal_str(&d.to_string()));
        }
    }
    out.join(" ")
}

/// `re.split(r'[^a-z]+', s)`
pub fn split_non_alpha(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut in_sep = false;
    for c in s.chars() {
        if c.is_ascii_lowercase() {
            if in_sep {
                out.push(String::new());
                in_sep = false;
            }
            out.last_mut().unwrap().push(c);
        } else {
            in_sep = true;
        }
    }
    if in_sep {
        out.push(String::new());
    }
    out
}

/// `Lexicon.numeric_if_needed`: a non-ASCII digit becomes its ASCII value.
pub fn numeric_if_needed(c: char) -> char {
    if c.is_ascii_digit() || !crate::pyre::is_digit(c) {
        return c;
    }
    // Nd digits come in contiguous runs of ten (0..9); others (superscripts, circled) via NFKC already
    let mut start = c as u32;
    while start > 0 && char::from_u32(start - 1).map_or(false, crate::pyre::is_digit) && (c as u32 - (start - 1)) < 60 {
        start -= 1;
    }
    let v = (c as u32 - start) % 10;
    char::from_digit(v, 10).unwrap_or(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings() {
        assert_eq!(cardinal(1299), "one thousand two hundred and ninety-nine");
        assert_eq!(cardinal(1005), "one thousand and five");
        assert_eq!(cardinal(1_000_000), "one million");
        assert_eq!(ordinal_str("21"), "twenty-first");
        assert_eq!(ordinal_str("100"), "one hundredth");
        assert_eq!(ordinal_str("20"), "twentieth");
        assert_eq!(year_str("1999"), "nineteen ninety-nine");
        assert_eq!(year_str("2026"), "twenty twenty-six");
        assert_eq!(year_str("2005"), "two thousand and five");
        assert_eq!(year_str("1905"), "nineteen oh-five");
        assert_eq!(year_str("1900"), "nineteen hundred");
        assert_eq!(float_str("3.2"), "three point two");
        assert_eq!(float_str("8.50"), "eight point five");
        assert_eq!(split_non_alpha("twenty-one"), vec!["twenty", "one"]);
        assert_eq!(numeric_if_needed('٣'), '3');
    }
}
