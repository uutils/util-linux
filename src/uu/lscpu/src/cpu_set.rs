// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use std::collections::BTreeSet;
use std::str::FromStr;

use uucore::error::{UError, UResult, USimpleError};

const MAX_CPU_INDEX: usize = 65_535;

/// A set of CPU indices.
///
/// The set keeps CPU indices unique and sorted, which makes it suitable for
/// representing kernel CPU lists regardless of the order or duplicates in the
/// input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuSet {
    cpus: BTreeSet<usize>,
}

impl CpuSet {
    /// Parse a human-readable CPU list.
    ///
    /// The input may contain individual CPU indices and inclusive ranges
    /// separated by commas, for example `0-3,8,10-11`. An empty (or
    /// whitespace-only) input represents an empty set.
    pub fn parse(list: &str) -> UResult<Self> {
        list.parse()
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.cpus.iter().copied()
    }

    /// Format the set as a comma-separated CPU list, collapsing consecutive
    /// indices into inclusive ranges (for example `0-3,8,10-11`).
    pub fn to_list(&self) -> String {
        let mut parts = Vec::new();
        let mut iter = self.cpus.iter().copied().peekable();

        while let Some(start) = iter.next() {
            let mut end = start;

            while let Some(&next) = iter.peek() {
                if end.checked_add(1) != Some(next) {
                    break;
                }
                end = next;
                iter.next();
            }

            if start == end {
                parts.push(start.to_string());
            } else {
                parts.push(format!("{start}-{end}"));
            }
        }

        parts.join(",")
    }

    /// Format the set as a lowercase hexadecimal CPU mask.
    ///
    /// CPU `n` corresponds to bit `n` of the mask, without a leading `0x` or
    /// leading zeroes. An empty set is formatted as `0`.
    pub fn to_hex(&self) -> String {
        let Some(&max_cpu) = self.cpus.last() else {
            return "0".to_string();
        };

        let max_nibble = max_cpu / 4;
        let mut out = String::with_capacity(max_nibble + 1);

        for nibble in (0..=max_nibble).rev() {
            let mut value = 0u32;

            for bit in 0..4 {
                let cpu = nibble * 4 + bit;
                if self.cpus.contains(&cpu) {
                    value |= 1 << bit;
                }
            }

            out.push(char::from_digit(value, 16).expect("value is a valid hex digit"));
        }

        out
    }
}

impl FromStr for CpuSet {
    type Err = Box<dyn UError>;

    fn from_str(list: &str) -> Result<Self, Self::Err> {
        let mut cpus = BTreeSet::new();
        let list = list.trim();

        if list.is_empty() {
            return Ok(Self { cpus });
        }

        for part in list.split(',') {
            let part = part.trim();

            if part.is_empty() {
                return Err(USimpleError::new(1, "Invalid empty CPU list entry"));
            }

            if let Some((start, end)) = part.split_once('-') {
                let start = parse_cpu_index(start)?;
                let end = parse_cpu_index(end)?;

                if start > end {
                    return Err(USimpleError::new(1, format!("Invalid CPU range: {part}")));
                }

                cpus.extend(start..=end);
            } else {
                cpus.insert(parse_cpu_index(part)?);
            }
        }

        Ok(Self { cpus })
    }
}

fn parse_cpu_index(value: &str) -> UResult<usize> {
    let cpu_index = value
        .trim()
        .parse::<usize>()
        .map_err(|_| USimpleError::new(1, format!("Invalid CPU index value: {value}")))?;

    if cpu_index > MAX_CPU_INDEX {
        return Err(USimpleError::new(
            1,
            format!("CPU index exceeds maximum supported value: {MAX_CPU_INDEX}"),
        ));
    }

    Ok(cpu_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cpu_list() {
        assert_eq!(CpuSet::parse("").unwrap(), CpuSet::parse(" \n").unwrap());
        assert_eq!(CpuSet::parse("").unwrap().iter().count(), 0);

        assert_eq!(
            CpuSet::parse("1-3").unwrap().iter().collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(
            CpuSet::parse("1,2,3").unwrap().iter().collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(
            CpuSet::parse("1,3-6,8").unwrap().iter().collect::<Vec<_>>(),
            vec![1, 3, 4, 5, 6, 8]
        );
        assert_eq!(
            CpuSet::parse("1-2,3-5,7")
                .unwrap()
                .iter()
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 7]
        );
    }

    #[test]
    fn test_parse_canonicalizes_order_and_duplicates() {
        let set = CpuSet::parse("5,1-3,2,7-8,1").unwrap();

        assert_eq!(set.iter().collect::<Vec<_>>(), vec![1, 2, 3, 5, 7, 8]);
        assert_eq!(set, CpuSet::parse("1-3,5,7-8").unwrap());
    }

    #[test]
    fn test_parse_cpu_list_errors() {
        for (input, expected) in [
            ("1-", "Invalid CPU index value: "),
            ("a", "Invalid CPU index value: a"),
            ("3-1", "Invalid CPU range: 3-1"),
            ("1,,2", "Invalid empty CPU list entry"),
        ] {
            let err = CpuSet::parse(input).unwrap_err();
            assert_eq!(err.to_string(), expected, "unexpected error for {input}");
        }
    }

    #[test]
    fn test_parse_cpu_list_rejects_excessive_indices() {
        let above_limit = (MAX_CPU_INDEX + 1).to_string();

        assert!(CpuSet::parse(&above_limit)
            .unwrap_err()
            .to_string()
            .contains("CPU index exceeds maximum supported value"));
        assert!(CpuSet::parse(&format!("0-{above_limit}"))
            .unwrap_err()
            .to_string()
            .contains("CPU index exceeds maximum supported value"));
        assert!(CpuSet::parse(&MAX_CPU_INDEX.to_string()).is_ok());
    }

    #[test]
    fn test_to_list() {
        assert_eq!(CpuSet::parse("").unwrap().to_list(), "");
        assert_eq!(CpuSet::parse("1").unwrap().to_list(), "1");
        assert_eq!(CpuSet::parse("1-3").unwrap().to_list(), "1-3");
        assert_eq!(CpuSet::parse("0-2,4,6-7").unwrap().to_list(), "0-2,4,6-7");
        assert_eq!(
            CpuSet::parse("8,1-3,5,10-11").unwrap().to_list(),
            "1-3,5,8,10-11"
        );
    }

    #[test]
    fn test_to_hex() {
        assert_eq!(CpuSet::parse("").unwrap().to_hex(), "0");
        assert_eq!(CpuSet::parse("0").unwrap().to_hex(), "1");
        assert_eq!(CpuSet::parse("0-1").unwrap().to_hex(), "3");
        assert_eq!(CpuSet::parse("4").unwrap().to_hex(), "10");
        assert_eq!(CpuSet::parse("0,6").unwrap().to_hex(), "41");
        assert_eq!(
            CpuSet::parse("0,4,8,12,16,20,24,28").unwrap().to_hex(),
            "11111111"
        );
        assert_eq!(CpuSet::parse("0,63").unwrap().to_hex(), "8000000000000001");
        assert_eq!(
            CpuSet::parse("128").unwrap().to_hex(),
            format!("1{}", "0".repeat(32))
        );
    }

    #[test]
    fn test_to_hex_round_trip_through_bits() {
        let set = CpuSet::parse("1,2,5,9,10,31,32,130").unwrap();
        let hex = set.to_hex();

        let mut decoded = BTreeSet::new();
        for (nibble, digit) in hex.chars().rev().enumerate() {
            let value = digit.to_digit(16).unwrap();
            for bit in 0..4 {
                if value & (1 << bit) != 0 {
                    decoded.insert(nibble * 4 + bit);
                }
            }
        }

        assert!(decoded.iter().copied().eq(set.iter()));
    }
}
