# nmea-hdm

`nmea-hdm` lifts one checksum-checked NMEA 0183 HDM sentence into integer magnetic heading. Heading is tenths of a degree. HDM has no deviation or variation pair.

`nmea-hdg` stays the HDG lifter. `hdg-true` still needs a present variation pair. Community `nmea-0183-rs` 0.9.16 stores `heading_mag: Option<f32>`.

This crate does not open a serial port. Source identity stays on every fact.

This is an independent crate. The library has no dependencies.

## Install

The library name is `nmea_hdm`.

```rust
use nmea_hdm::{lift_sentence, Arg, Lifted};

match lift_sentence("nmea1", "$HCHDM,123.4,M*2D") {
    Lifted::Facts(facts) => {
        let heading = facts.iter().find(|fact| fact.pred == "heading_mag_e1deg").unwrap();
        assert_eq!(heading.args[1], Arg::Int(1234));
    }
    Lifted::Rejected(reason) => println!("rejected: {reason:?}"),
}
```

## Level 1 — checksum required

A missing or bad checksum emits no facts.

## Level 2 — magnetic heading only

`123.4` is stored as `1234` on `heading_mag_e1deg`. The letter must be `M`.

## Level 3 — no deviation or variation

HDM emits no `deviation_e1deg` and no `variation_e1deg`. An HDG sentence is `UnknownSentence`.

## Level 4 — what a successful lift does not prove

A good checksum does not prove the compass. Magnetic heading is not true heading. Missing variation on HDM is not a variation of zero.

## For agents

1. Require the checksum.
2. Keep `heading_mag_e1deg` as an integer.
3. Do not invent a deviation or variation pair.
4. Do not treat HDM as true heading.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## License

MIT OR Apache-2.0.
