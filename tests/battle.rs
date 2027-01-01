use nmea_hdm::{facts_as_lines, lift_log, lift_sentence, xor_checksum, Arg, Lifted, Reject};

fn sentence(payload: &str) -> String {
    format!("${payload}*{:02X}", xor_checksum(payload))
}

fn int_pred(facts: &[nmea_hdm::Fact], pred: &str) -> i64 {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Int(value)) => *value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn atom_pred<'a>(facts: &'a [nmea_hdm::Fact], pred: &str) -> &'a str {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Atom(value)) => value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn assert_source(facts: &[nmea_hdm::Fact], source_id: &str, line: &str) {
    assert!(facts
        .iter()
        .all(|f| f.source_id == source_id && f.sentence == line));
}

fn assert_no_pred(facts: &[nmea_hdm::Fact], pred: &str) {
    assert!(facts.iter().all(|f| f.pred != pred), "unexpected {pred}");
}

#[test]
fn magnetic_heading_stores_integer_tenths() {
    let line = "$HCHDM,123.4,M*2D";
    match lift_sentence("nmea1", line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "sentence"), "hdm");
            assert_eq!(int_pred(&facts, "heading_mag_e1deg"), 1234);
            assert_source(&facts, "nmea1", line);
        }
        other => panic!("{other:?}"),
    }
}

/// First falsifier: HDM has no deviation or variation pair.
#[test]
fn hdm_emits_no_deviation_or_variation() {
    match lift_sentence("nmea1", "$HCHDM,123.4,M*2D") {
        Lifted::Facts(facts) => {
            assert_no_pred(&facts, "deviation_e1deg");
            assert_no_pred(&facts, "deviation_hemi");
            assert_no_pred(&facts, "variation_e1deg");
            assert_no_pred(&facts, "variation_hemi");
            assert_no_pred(&facts, "heading_e1deg");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_heading_is_not_zero() {
    match lift_sentence("nmea1", "$HCHDM,,M*07") {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        Lifted::Facts(facts) => panic!("missing heading emitted facts: {facts:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn heading_zero_stays_zero() {
    match lift_sentence("nmea1", "$HCHDM,0.0,M*29") {
        Lifted::Facts(facts) => {
            assert_eq!(int_pred(&facts, "heading_mag_e1deg"), 0);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn heading_cap_is_3600() {
    match lift_sentence("nmea1", "$HCHDM,360.0,M*2C") {
        Lifted::Facts(facts) => {
            assert_eq!(int_pred(&facts, "heading_mag_e1deg"), 3600);
        }
        other => panic!("{other:?}"),
    }
    match lift_sentence("nmea1", &sentence("HCHDM,360.1,M")) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_magnetic_letter_is_malformed() {
    match lift_sentence("nmea1", &sentence("HCHDM,123.4,T")) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("{other:?}"),
    }
    match lift_sentence("nmea1", &sentence("HCHDM,123.4,")) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn hdg_is_unknown_sentence() {
    match lift_sentence("nmea1", "$HCHDG,123.4,1.2,E,2.3,W*56") {
        Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "HDG"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn bad_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$HCHDM,123.4,M*00") {
        Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
            assert_eq!(expected, 0x2D);
            assert_eq!(found, 0x00);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$HCHDM,123.4,M") {
        Lifted::Rejected(Reject::MissingChecksum) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn extra_fractional_digit_is_malformed() {
    match lift_sentence("nmea1", &sentence("HCHDM,123.45,M")) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn facts_as_lines_quotes_atoms() {
    let line = "$HCHDM,123.4,M*2D";
    match lift_sentence("nmea1", line) {
        Lifted::Facts(facts) => {
            let text = facts_as_lines(&facts);
            assert!(text.contains("sentence('nmea1', 'hdm', 'HC')."));
            assert!(text.contains("heading_mag_e1deg('nmea1', 1234)."));
            assert!(!text.contains("deviation"));
            assert!(!text.contains("variation"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rejected_lines_do_not_consume_ids() {
    let log = "$HCHDM,123.4,M*2D\n$HCHDM,123.4,M*00\n$HEHDM,274.0,M*2E\n";
    let lifted = lift_log(log);
    let ids: Vec<_> = lifted
        .iter()
        .filter_map(|(_, item)| match item {
            Lifted::Facts(facts) => Some(facts[0].source_id.clone()),
            Lifted::Rejected(_) => None,
        })
        .collect();
    assert_eq!(ids, vec!["nmea1", "nmea2"]);
}

#[test]
fn every_single_bit_checksum_flip_is_rejected() {
    let good = "$HCHDM,123.4,M*2D";
    let Lifted::Facts(_) = lift_sentence("nmea1", good) else {
        panic!("fixture");
    };
    let (payload, _) = good[1..].split_once('*').unwrap();
    for bit in 0..8 {
        let bad = format!("${payload}*{:02X}", xor_checksum(payload) ^ (1 << bit));
        match lift_sentence("nmea1", &bad) {
            Lifted::Rejected(Reject::BadChecksum { .. }) => {}
            other => panic!("bit {bit}: {other:?}"),
        }
    }
}

#[test]
fn talker_may_vary() {
    match lift_sentence("nmea1", "$HEHDM,274.0,M*2E") {
        Lifted::Facts(facts) => {
            let sentence_fact = facts.iter().find(|f| f.pred == "sentence").unwrap();
            assert_eq!(sentence_fact.args[2], Arg::Atom("HE".into()));
            assert_eq!(int_pred(&facts, "heading_mag_e1deg"), 2740);
        }
        other => panic!("{other:?}"),
    }
}
