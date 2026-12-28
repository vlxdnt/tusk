use std::io;

pub fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn find_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(":"))
        .map(str::trim)
}

pub fn find_bytes(text: &str, key: &str) -> io::Result<Option<u64>> {
    match find_value(text, key) {
        Some(value) => {
            let number = value
                .split_whitespace()
                .next()
                .and_then(|number| number.parse::<u64>().ok())
                .ok_or_else(|| invalid_data(&format!("invalid {key}")))?;
            Ok(Some(number * 1024)) // convert to bytes
        }
        None => Ok(None),
    }
}
