//! Every web request Plants makes (0.20.4's `Net`, handover §3): https, or plain http only to the person's own
//! network (every address a name has must be on it), no redirects followed (a moved address is said), Plants' own
//! agent (`PlentyPlants (+https://github.com/plentysoftware/plenty-plants)`), answers up to a limit. Only the
//! sources a person turned on are ever asked; this never decides that, it only carries the request.

use std::sync::Arc;

use plenty_sync::http::{Body, Http, Request, AWAY_TIMEOUT};

/// Plants' agent.
pub const AGENT: &str = "PlentyPlants (+https://github.com/plentysoftware/plenty-plants)";
/// The biggest answer read (a forecast, an identification): 8 MB.
pub const MAX_ANSWER: usize = 8 * 1024 * 1024;

/// What went wrong, in plain words.
pub fn plain(status: u16) -> String {
    match status {
        401 | 403 => "The key wasn't accepted.".into(),
        404 => "That address wasn't found.".into(),
        429 => "Too many requests for now. Try again later.".into(),
        s if s >= 500 => "The service had a problem. Try again later.".into(),
        s => format!("The service answered {s}."),
    }
}

/// Whether a request may go to `url`: https, or plain http to this network only.
pub fn allowed(url: &str) -> bool {
    plenty_sync::net::safe_to_connect(url, &plenty_sync::net::system_resolve)
}

/// Sends a request and gives the answer's bytes. `body` with its type, or none for GET.
pub fn send(
    http: &Arc<dyn Http>,
    method: &str,
    url: &str,
    headers: &[(&'static str, String)],
    body: Option<(&[u8], &str)>,
) -> Result<Vec<u8>, String> {
    if !allowed(url) {
        return Err("Only secure (https) addresses, or ones on your own network, are used.".into());
    }
    let mut h: Vec<(&'static str, String)> = vec![("User-Agent", AGENT.into())];
    h.extend(headers.iter().cloned());
    if let Some((_, kind)) = body {
        h.push(("Content-Type", kind.to_string()));
    }
    let r = http
        .send(
            Request {
                method,
                url: url.to_string(),
                headers: h,
                body: Body::Bytes(body.map_or(&[][..], |b| b.0)),
                connect_timeout: AWAY_TIMEOUT,
            },
            None,
        )
        .map_err(|_| "No connection. Check the internet and try again.".to_string())?;
    if (300..400).contains(&r.status) {
        // redirects aren't followed (the network piece never follows one): a moved address is said plainly
        return Err("That address has moved. Check it in Sources and AI.".into());
    }
    if !(200..300).contains(&r.status) {
        return Err(plain(r.status));
    }
    if r.body.len() > MAX_ANSWER {
        return Err("The answer was too big.".into());
    }
    Ok(r.body)
}

/// GET, the answer as words.
pub fn get_text(http: &Arc<dyn Http>, url: &str) -> Result<String, String> {
    send(http, "GET", url, &[], None).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// POST of JSON, the answer as words.
pub fn post_json(
    http: &Arc<dyn Http>,
    url: &str,
    headers: &[(&'static str, String)],
    json: &str,
) -> Result<String, String> {
    send(
        http,
        "POST",
        url,
        headers,
        Some((json.as_bytes(), "application/json")),
    )
    .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// A multipart form: text fields and JPEG files (Pl@ntNet's `organs` and `images`).
pub fn multipart(fields: &[(&str, &str)], files: &[(&str, &[u8])]) -> (Vec<u8>, String) {
    let boundary = "----PlentyPlants7d9f2c4e1b";
    let mut out = Vec::new();
    for (k, v) in fields {
        out.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    for (i, (k, bytes)) in files.iter().enumerate() {
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"; filename=\"photo{i}.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(bytes);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (out, format!("multipart/form-data; boundary={boundary}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_addresses() {
        assert!(!allowed("http://example.com/x"));
        assert!(allowed("http://192.168.1.4:11434/api"));
        assert!(!allowed("ftp://x"));
    }

    #[test]
    fn a_form_with_photos() {
        let (b, kind) = multipart(&[("organs", "leaf")], &[("images", b"JPEG")]);
        let s = String::from_utf8_lossy(&b);
        assert!(kind.starts_with("multipart/form-data; boundary="));
        assert!(s.contains("name=\"organs\"\r\n\r\nleaf\r\n"));
        assert!(s.contains("filename=\"photo0.jpg\"\r\nContent-Type: image/jpeg\r\n\r\nJPEG\r\n"));
    }
}
