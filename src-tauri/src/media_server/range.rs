pub fn parse_byte_range(header: &str, file_size: u64) -> Option<(u64, u64)> {
    let last = file_size.checked_sub(1)?;
    let (unit, range) = header.split_once('=')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (start, end) = range.split_once('-')?;
    if start.is_empty() {
        let suffix = decimal(end)?;
        return (suffix != 0).then_some((file_size.saturating_sub(suffix), last));
    }
    let start = decimal(start)?;
    let end = if end.is_empty() {
        last
    } else {
        decimal(end)?.min(last)
    };
    (start <= end).then_some((start, end))
}

fn decimal(text: &str) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    text.bytes().try_fold(0_u64, |number, digit| {
        digit.is_ascii_digit().then(|| {
            number
                .saturating_mul(10)
                .saturating_add(u64::from(digit - b'0'))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::parse_byte_range;

    #[test]
    fn parses_closed_open_and_suffix_ranges() {
        for (header, expected) in [
            ("bytes=0-9", (0, 9)),
            ("bytes=10-", (10, 19)),
            ("bytes=-5", (15, 19)),
            ("bytes=0-9999999999999999999999999", (0, 19)),
            ("bytes=-9999999999999999999999999", (0, 19)),
            ("BYTES=001-001", (1, 1)),
        ] {
            assert_eq!(parse_byte_range(header, 20), Some(expected), "{header}");
        }
    }

    #[test]
    fn rejects_unsatisfiable_malformed_and_multiple_ranges() {
        for header in [
            "bytes=20-",
            "bytes=999999999999999999999-",
            "bytes=10-5",
            "bytes=-0",
            "bytes=",
            "bytes=-",
            "bytes=1-2,3-4",
            "bytes=1-2-3",
            "bytes=+1-2",
            "bytes=1 -2",
            "items=1-2",
            "bytes=--3",
        ] {
            assert_eq!(parse_byte_range(header, 20), None, "{header}");
        }
        assert_eq!(parse_byte_range("bytes=0-", 0), None);
    }
}
