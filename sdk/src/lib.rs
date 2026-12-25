//! A registered job receives fixed arguments from its operator and writes one
//! result to stdout. Keep diagnostics off stdout. The gateway limits stdout to
//! 96 KiB and treats the exit status as the job outcome.

use serde::Serialize;
use std::io::{self, Write};

pub const MAX_OUTPUT: usize = 96 * 1024;

/// Encode the whole result before writing. A rejected result leaves no partial
/// JSON on stdout. The newline counts toward the gateway's output limit.
pub fn write_result(writer: &mut impl Write, result: &impl Serialize) -> io::Result<()> {
    let mut encoded = serde_json::to_vec(result)?;
    if encoded.len() >= MAX_OUTPUT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Job output exceeds 96 KiB",
        ));
    }
    encoded.push(b'\n');
    writer.write_all(&encoded)
}

pub fn emit(result: &impl Serialize) -> io::Result<()> {
    write_result(&mut io::stdout().lock(), result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_one_line() {
        let mut bytes = Vec::new();
        write_result(&mut bytes, &"a\nb").unwrap();
        assert_eq!(&bytes, b"\"a\\nb\"\n");
    }
    #[test]
    fn oversized_result_does_not_touch_output() {
        let mut bytes = Vec::new();
        assert!(write_result(&mut bytes, &"x".repeat(MAX_OUTPUT - 2)).is_err());
        assert!(bytes.is_empty());
        write_result(&mut bytes, &"x".repeat(MAX_OUTPUT - 3)).unwrap();
        assert_eq!(bytes.len(), MAX_OUTPUT);
    }
}
