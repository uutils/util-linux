// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use uucore::error::{UResult, USimpleError};

// Bound range expansion and mask generation for malformed sysroot input.
const MAX_CPU_INDEX: usize = (1 << 20) - 1;
const BITS_PER_WORD: usize = u64::BITS as usize;
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// A set of CPU indices.
///
/// The set keeps CPU indices unique and sorted, which makes it suitable for
/// representing kernel CPU lists regardless of the order or duplicates in the
/// input. It is stored as a bitset, so both sparse and dense ranges use
/// bounded memory and ranges can be inserted without expanding them first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuSet {
    // One bit per CPU index. Trailing zero words are never stored, so equal
    // sets have identical representations.
    bits: Vec<u64>,
}

impl CpuSet {
    /// Parse a human-readable CPU list.
    ///
    /// The input may contain individual CPU indices and inclusive ranges
    /// separated by commas, for example `0-3,8,10-11`. An empty (or
    /// whitespace-only) input represents an empty set.
    pub fn parse(list: &str) -> UResult<Self> {
        let mut cpus = Self { bits: Vec::new() };
        let list = list.trim();

        if list.is_empty() {
            return Ok(cpus);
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

                cpus.insert_range(start, end);
            } else {
                cpus.insert(parse_cpu_index(part)?);
            }
        }

        Ok(cpus)
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.bits
            .iter()
            .enumerate()
            .flat_map(|(word_index, &word)| {
                let mut word = word;
                std::iter::from_fn(move || {
                    if word == 0 {
                        return None;
                    }
                    let bit = word.trailing_zeros() as usize;
                    word &= word - 1;
                    Some(word_index * BITS_PER_WORD + bit)
                })
            })
    }

    fn contains(&self, cpu: usize) -> bool {
        let word_index = cpu / BITS_PER_WORD;
        let bit = cpu % BITS_PER_WORD;
        self.bits
            .get(word_index)
            .is_some_and(|word| word & (1u64 << bit) != 0)
    }

    fn max(&self) -> Option<usize> {
        let word_index = self.bits.len().checked_sub(1)?;
        let word = self.bits[word_index];
        let highest_bit = (u64::BITS - 1 - word.leading_zeros()) as usize;
        Some(word_index * BITS_PER_WORD + highest_bit)
    }

    fn insert(&mut self, cpu: usize) {
        let word_index = cpu / BITS_PER_WORD;
        if self.bits.len() <= word_index {
            self.bits.resize(word_index + 1, 0);
        }
        self.bits[word_index] |= 1u64 << (cpu % BITS_PER_WORD);
    }

    fn insert_range(&mut self, start: usize, end: usize) {
        let first_word = start / BITS_PER_WORD;
        let last_word = end / BITS_PER_WORD;
        if self.bits.len() <= last_word {
            self.bits.resize(last_word + 1, 0);
        }

        let first_bit = start % BITS_PER_WORD;
        let last_bit = end % BITS_PER_WORD;

        if first_word == last_word {
            let width = end - start + 1;
            let mask = if width == BITS_PER_WORD {
                u64::MAX
            } else {
                ((1u64 << width) - 1) << first_bit
            };
            self.bits[first_word] |= mask;
        } else {
            self.bits[first_word] |= u64::MAX << first_bit;
            if first_word + 1 < last_word {
                self.bits[first_word + 1..last_word].fill(u64::MAX);
            }
            let last_mask = if last_bit == BITS_PER_WORD - 1 {
                u64::MAX
            } else {
                (1u64 << (last_bit + 1)) - 1
            };
            self.bits[last_word] |= last_mask;
        }
    }

    /// Format the set as a comma-separated CPU list, collapsing consecutive
    /// indices into inclusive ranges (for example `0-3,8,10-11`).
    pub fn to_list(&self) -> String {
        let mut out = String::new();
        let mut iter = self.iter().peekable();

        while let Some(start) = iter.next() {
            let mut end = start;

            while let Some(&next) = iter.peek() {
                if end.checked_add(1) != Some(next) {
                    break;
                }
                end = next;
                iter.next();
            }

            if !out.is_empty() {
                out.push(',');
            }
            out.push_str(&start.to_string());
            if start != end {
                out.push('-');
                out.push_str(&end.to_string());
            }
        }

        out
    }

    /// Format the set as a lowercase hexadecimal CPU mask.
    ///
    /// CPU `n` corresponds to bit `n` of the mask, without a leading `0x` or
    /// leading zeroes. An empty set is formatted as `0`.
    pub fn to_hex(&self) -> String {
        let Some(max_cpu) = self.max() else {
            return "0".to_string();
        };

        let max_nibble = max_cpu / 4;
        let mut out = String::with_capacity(max_nibble + 1);

        for nibble in (0..=max_nibble).rev() {
            let base = nibble * 4;
            let mut value = 0usize;

            for bit in 0..4 {
                if self.contains(base + bit) {
                    value |= 1 << bit;
                }
            }

            out.push(HEX_DIGITS[value] as char);
        }

        out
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
    fn test_parse_ranges_across_words() {
        assert_eq!(
            CpuSet::parse("63-65").unwrap().iter().collect::<Vec<_>>(),
            vec![63, 64, 65]
        );
        assert_eq!(CpuSet::parse("1-130").unwrap().to_list(), "1-130");
        assert_eq!(
            CpuSet::parse("63-65").unwrap().to_hex(),
            "38000000000000000"
        );
    }

    #[test]
    fn test_parse_max_range() {
        let set = CpuSet::parse(&format!("0-{MAX_CPU_INDEX}")).unwrap();

        assert_eq!(set.to_list(), format!("0-{MAX_CPU_INDEX}"));
        assert_eq!(set.iter().count(), MAX_CPU_INDEX + 1);
        assert_eq!(set.to_hex(), "f".repeat(MAX_CPU_INDEX / 4 + 1));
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
        assert_eq!(
            CpuSet::parse("1,2,5,9,10,31,32,130").unwrap().to_hex(),
            "400000000000000000000000180000626"
        );
    }
}
