# nmea-hdm agent contract

## Call

- `lift_sentence(source_id, line) -> Lifted`
- `lift_log(text) -> Vec<(line_number, Lifted)>`
- `facts_as_lines(facts) -> String`
- `xor_checksum(payload) -> u8`
- `HDM_MAG_LETTER` is `M`

## Success

`Lifted::Facts` is a non-empty vector. Every fact has the same `source_id` and the same original `sentence`. Predicates are only `sentence`, `heading_mag_e1deg`, and `lifted_from`.

| Predicate | Arguments | When emitted |
|---|---|---|
| `sentence` | `source_id`, `'hdm'`, talker | every accepted HDM |
| `heading_mag_e1deg` | `source_id`, integer tenths | every accepted HDM |
| `lifted_from` | `source_id`, original sentence | every accepted HDM |

## Failure

`Lifted::Rejected` means emit nothing for that line. Do not retry by stripping the checksum.

## Invariants

- Integers stay integers.
- Magnetic heading is required. An empty heading is `Malformed`, not zero.
- The letter must be `M`.
- HDM has no deviation or variation pair. This crate emits neither.
- Heading stops at 360.0 degrees.
- HDG is `UnknownSentence`.
- Source identity stays on every fact.

## Out of scope

Serial I/O, framing, HDG, HDT, applying variation, converting magnetic heading into true heading, and unit conversion.

## Does not prove

A successful lift does not prove that HDM is true heading.

HDM does not prove that a variation pair was present.

A missing HDG variation is a different sentence. HDM does not prove variation `0`.

A good checksum does not prove the compass.
