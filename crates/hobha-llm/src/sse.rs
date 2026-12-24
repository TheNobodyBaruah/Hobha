//! Reads the "server-sent events" format, in which providers send a reply piece by piece.

/// More than any real event, so that a faulty server cannot fill the memory.
const LONGEST_LINE: usize = 1024 * 1024;

/// Collects bytes as they arrive and gives back each complete `data:` line. The network may cut the
/// text anywhere, even in the middle of a letter, so nothing is read as text before its line ends.
#[derive(Debug, Default)]
pub struct SseReader {
    waiting: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LineTooLong;

impl SseReader {
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, LineTooLong> {
        self.waiting.extend_from_slice(bytes);
        let mut found = Vec::new();
        if let Some(end) = self.waiting.iter().rposition(|&byte| byte == b'\n') {
            let rest = self.waiting.split_off(end + 1);
            let complete = std::mem::replace(&mut self.waiting, rest);
            for line in String::from_utf8_lossy(&complete).lines() {
                if let Some(data) = line.strip_prefix("data:") {
                    found.push(data.strip_prefix(' ').unwrap_or(data).to_owned());
                }
            }
        }
        if self.waiting.len() > LONGEST_LINE {
            return Err(LineTooLong);
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llm_02_lines_survive_being_cut_anywhere() {
        let sent =
            ": hello\r\ndata: {\"a\":\"茶 🍵\"}\r\n\r\nevent: x\ndata:two\n\ndata: [DONE]\n\n";
        for size in 1..sent.len() {
            let mut reader = SseReader::default();
            let mut found = Vec::new();
            for piece in sent.as_bytes().chunks(size) {
                found.extend(reader.push(piece).unwrap());
            }
            assert_eq!(found, ["{\"a\":\"茶 🍵\"}", "two", "[DONE]"]);
        }
    }

    #[test]
    fn llm_02_an_endless_line_is_refused() {
        let mut reader = SseReader::default();
        let piece = vec![b'x'; LONGEST_LINE];
        assert_eq!(reader.push(&piece), Ok(vec![]));
        assert_eq!(reader.push(&piece), Err(LineTooLong));
    }
}
