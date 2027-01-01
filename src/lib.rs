//! Lift one NMEA 0183 HDM sentence into ground facts.
//!
//! The checksum is required. A rejected sentence yields no facts.
//! Magnetic heading is integer tenths of a degree. HDM has no deviation
//! or variation pair. This crate does not add variation and does not
//! treat HDM as true heading.
//!
//! ```
//! use nmea_hdm::{lift_sentence, Arg, Lifted};
//!
//! let line = "$HCHDM,123.4,M*2D";
//! match lift_sentence("nmea1", line) {
//!     Lifted::Facts(facts) => {
//!         let heading = facts.iter().find(|fact| fact.pred == "heading_mag_e1deg").unwrap();
//!         assert_eq!(heading.args[1], Arg::Int(1234));
//!     }
//!     Lifted::Rejected(reason) => panic!("{reason:?}"),
//! }
//! ```

#![forbid(unsafe_code)]

/// One ground fact, written so another crate can parse the text form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<Arg>,
    pub source_id: String,
    pub sentence: String,
}

/// Fact argument. Integers stay integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Atom(String),
    Int(i64),
}

/// Why a sentence produced no facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    MissingDollar,
    MissingChecksum,
    BadChecksum { expected: u8, found: u8 },
    UnknownSentence(String),
    Malformed(String),
}

/// Result of lifting one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lifted {
    Facts(Vec<Fact>),
    Rejected(Reject),
}

/// HDM magnetic letter accepted by this crate.
pub const HDM_MAG_LETTER: &str = "M";

/// Lift every non-empty line. Ids are `nmea1`, `nmea2`, ... in acceptance order.
/// Rejected lines keep their line number and do not consume an id.
pub fn lift_log(text: &str) -> Vec<(usize, Lifted)> {
    let mut next = 1usize;
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = format!("nmea{next}");
        let lifted = lift_sentence(&id, line);
        if matches!(lifted, Lifted::Facts(_)) {
            next += 1;
        }
        out.push((index + 1, lifted));
    }
    out
}

/// Lift one sentence. `source_id` is copied onto every fact.
pub fn lift_sentence(source_id: &str, line: &str) -> Lifted {
    let line = line.trim();
    let Some(body) = line.strip_prefix('$') else {
        return Lifted::Rejected(Reject::MissingDollar);
    };
    let Some((payload, checksum_text)) = body.split_once('*') else {
        return Lifted::Rejected(Reject::MissingChecksum);
    };
    if checksum_text.len() != 2 || payload.contains('*') {
        return Lifted::Rejected(Reject::Malformed("checksum field".into()));
    }
    let Ok(found) = u8::from_str_radix(checksum_text, 16) else {
        return Lifted::Rejected(Reject::Malformed("checksum digits".into()));
    };
    let expected = xor_checksum(payload);
    if expected != found {
        return Lifted::Rejected(Reject::BadChecksum { expected, found });
    }
    let mut fields = payload.split(',');
    let Some(address) = fields.next() else {
        return Lifted::Rejected(Reject::Malformed("empty address".into()));
    };
    if address.len() != 5 || !address.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Lifted::Rejected(Reject::Malformed("address".into()));
    }
    let talker = &address[..2];
    let sentence = &address[2..];
    let fields: Vec<&str> = fields.collect();
    let parsed = match sentence {
        "HDM" => parse_hdm(source_id, line, talker, &fields),
        other => return Lifted::Rejected(Reject::UnknownSentence(other.to_string())),
    };
    match parsed {
        Ok(facts) => Lifted::Facts(facts),
        Err(reason) => Lifted::Rejected(Reject::Malformed(reason)),
    }
}

/// XOR of the payload bytes. The payload excludes `$` and `*hh`.
pub fn xor_checksum(payload: &str) -> u8 {
    payload.bytes().fold(0u8, |acc, byte| acc ^ byte)
}

/// Render facts as lines ending in `.` so a fact file can be loaded elsewhere.
pub fn facts_as_lines(facts: &[Fact]) -> String {
    let mut out = String::new();
    for fact in facts {
        out.push_str(&fact.pred);
        out.push('(');
        for (i, arg) in fact.args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match arg {
                Arg::Atom(text) => {
                    out.push('\'');
                    out.push_str(&text.replace('\'', "''"));
                    out.push('\'');
                }
                Arg::Int(value) => out.push_str(&value.to_string()),
            }
        }
        out.push_str(").\n");
    }
    out
}

fn fact(pred: &str, args: Vec<Arg>, source_id: &str, sentence: &str) -> Fact {
    Fact {
        pred: pred.to_string(),
        args,
        source_id: source_id.to_string(),
        sentence: sentence.to_string(),
    }
}

fn atom(text: &str) -> Arg {
    Arg::Atom(text.to_string())
}

fn field<'a>(fields: &'a [&str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

fn parse_hdm(
    source_id: &str,
    line: &str,
    talker: &str,
    fields: &[&str],
) -> Result<Vec<Fact>, String> {
    let heading = field(fields, 0);
    let letter = field(fields, 1);
    if heading.is_empty() {
        return Err("HDM heading missing".into());
    }
    if letter != "M" {
        return Err("HDM magnetic letter".into());
    }
    let tenths = parse_heading_e1deg(heading)?;
    Ok(vec![
        fact(
            "sentence",
            vec![atom(source_id), atom("hdm"), atom(talker)],
            source_id,
            line,
        ),
        fact(
            "heading_mag_e1deg",
            vec![atom(source_id), Arg::Int(tenths)],
            source_id,
            line,
        ),
        fact(
            "lifted_from",
            vec![atom(source_id), atom(line)],
            source_id,
            line,
        ),
    ])
}

fn parse_heading_e1deg(text: &str) -> Result<i64, String> {
    let tenths = parse_decimal_scaled(text, 1).map_err(|_| "HDM heading".to_string())?;
    if tenths > 3600 {
        return Err("HDM heading out of range".into());
    }
    Ok(tenths)
}

fn parse_decimal_scaled(text: &str, scale: u32) -> Result<i64, ()> {
    if text.is_empty() || text.starts_with('-') {
        return Err(());
    }
    let (whole, frac) = match text.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (text, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) || frac.len() as u32 > scale {
        return Err(());
    }
    let mut value: i64 = whole.parse().map_err(|_| ())?;
    let mut frac_value: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().map_err(|_| ())?
    };
    for _ in frac.len() as u32..scale {
        frac_value *= 10;
    }
    for _ in 0..scale {
        value = value.checked_mul(10).ok_or(())?;
    }
    value.checked_add(frac_value).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_hdm_checksum_matches() {
        let line = "$HCHDM,123.4,M*2D";
        match lift_sentence("nmea1", line) {
            Lifted::Facts(facts) => {
                let heading = facts
                    .iter()
                    .find(|f| f.pred == "heading_mag_e1deg")
                    .unwrap();
                assert_eq!(heading.args[1], Arg::Int(1234));
                assert!(facts.iter().all(|f| f.pred != "deviation_e1deg"));
                assert!(facts.iter().all(|f| f.pred != "variation_e1deg"));
                assert!(facts
                    .iter()
                    .all(|f| f.source_id == "nmea1" && f.sentence == line));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn missing_heading_is_malformed_not_zero() {
        match lift_sentence("nmea1", "$HCHDM,,M*07") {
            Lifted::Rejected(Reject::Malformed(_)) => {}
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn hdg_sentence_is_unknown() {
        match lift_sentence("nmea1", "$HCHDG,123.4,1.2,E,2.3,W*56") {
            Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "HDG"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn bad_checksum_emits_no_facts() {
        match lift_sentence("nmea1", "$HCHDM,123.4,M*00") {
            Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
                assert_eq!(found, 0);
                assert_eq!(expected, 0x2D);
            }
            other => panic!("{other:?}"),
        }
    }
}
