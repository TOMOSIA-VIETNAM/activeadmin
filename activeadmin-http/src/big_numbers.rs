//! JavaScript rounds a whole number beyond 2^53, so those leave the panel's
//! API as strings of digits. Smaller ones stay numbers. The REST API isn't
//! touched.

use axum::{
    body::{to_bytes, Body},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};

/// `Number.MAX_SAFE_INTEGER`.
const MAX_SAFE: u64 = 9_007_199_254_740_991;

/// Quote the big numbers of a JSON answer. A download is left as it is.
pub(super) async fn keep_digits(response: Response) -> Response {
    let headers = response.headers();
    let json = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"application/json"))
        && !headers.contains_key(header::CONTENT_DISPOSITION);
    if !json {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, usize::MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let body = match quoted(&bytes) {
        Some(changed) => {
            parts.headers.remove(header::CONTENT_LENGTH);
            Body::from(changed)
        }
        None => Body::from(bytes),
    };
    Response::from_parts(parts, body)
}

/// `json` with each big whole number in quotes, or `None` if it has none.
/// Everything else is left byte for byte, so keys keep their order.
fn quoted(json: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut copied, mut at) = (0, 0);
    while at < json.len() {
        match json[at] {
            b'"' => {
                at += 1;
                while at < json.len() && json[at] != b'"' {
                    at += if json[at] == b'\\' { 2 } else { 1 };
                }
                at += 1;
            }
            b'-' | b'0'..=b'9' => {
                let start = at;
                while at < json.len()
                    && matches!(json[at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    at += 1;
                }
                if is_big(&json[start..at]) {
                    out.extend_from_slice(&json[copied..start]);
                    out.push(b'"');
                    out.extend_from_slice(&json[start..at]);
                    out.push(b'"');
                    copied = at;
                }
            }
            _ => at += 1,
        }
    }
    (copied > 0).then(|| {
        out.extend_from_slice(&json[copied..]);
        out
    })
}

fn is_big(number: &[u8]) -> bool {
    let digits = number.strip_prefix(b"-").unwrap_or(number);
    // A fraction or an exponent makes it a float, which is left alone.
    digits.len() >= 16
        && digits.iter().all(u8::is_ascii_digit)
        && std::str::from_utf8(digits)
            .is_ok_and(|text| !text.parse::<u64>().is_ok_and(|n| n <= MAX_SAFE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_only_whole_numbers_a_browser_would_round() {
        let json = br#"{"z":9007199254740993,"a":[-9223372036854775808,9007199254740991,18446744073709551615],"s":"\"9007199254740993","f":1.234567890123456789,"e":1e300}"#;
        let expected = br#"{"z":"9007199254740993","a":["-9223372036854775808",9007199254740991,"18446744073709551615"],"s":"\"9007199254740993","f":1.234567890123456789,"e":1e300}"#;
        assert_eq!(quoted(json).as_deref(), Some(&expected[..]));
        assert_eq!(quoted(br#"{"id":1}"#), None);
    }
}
