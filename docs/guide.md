# nmea-hdm guide

## Sentence

```text
$--HDM,x.x,M*hh
```

Field 1 is magnetic heading in degrees. Field 2 is the letter `M`.

## Integer storage

Magnetic heading is tenths of a degree on `heading_mag_e1deg`. `123.4` becomes `1234`. Heading stops at `360.0`. Extra fractional digits are `Malformed`.

## No deviation or variation

HDM carries no deviation pair and no variation pair. This crate emits neither. `nmea-hdg` lifts HDG, including those pairs. `hdg-true` still needs a present variation pair.

## Missing heading

An empty heading is `Malformed`. It is not stored as zero. Heading `0.0` is stored as `0`.

## Community parse

`nmea-0183-rs` 0.9.16 stores `heading_mag: Option<f32>`. `parse_frame` accepts a missing checksum. This crate requires the checksum and keeps integers.
