//! Browser sign-in. The CLI listens on a random port of 127.0.0.1, opens the server's sign-in page,
//! and receives a one-time code on that port. The code is then exchanged for a token.

use std::thread;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use dto::{CliTokenRequest, CreatedToken};

use crate::client::post_anonymous;

/// How long the browser has to finish the sign-in.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

/// Runs the browser sign-in against `server` and returns the new token.
pub fn sign_in(server: &str, device: &str) -> Result<CreatedToken> {
    sign_in_with(server, device, LOGIN_TIMEOUT, open_browser)
}

/// Opens the sign-in address in the browser. If that fails, the address was printed already.
fn open_browser(url: &str) {
    if open::that(url).is_err() {
        println!("(could not start the browser)");
    }
}

/// The sign-in with the browser and the time limit as parameters, so a test can play the browser.
fn sign_in_with(
    server: &str,
    device: &str,
    timeout: Duration,
    open_url: impl FnOnce(&str),
) -> Result<CreatedToken> {
    let base = server.trim().trim_end_matches('/');
    let listener =
        TcpListener::bind("127.0.0.1:0").context("could not open a local port for the login")?;
    let port = listener.local_addr()?.port();
    let state = random_state();

    let login_url = login_url(base, port, &state)?;

    println!("Opening the browser to sign in...");
    println!("If it does not open, visit:\n  {login_url}");
    open_url(login_url.as_str());

    let code = wait_for_code(&listener, &state, timeout)?;
    post_anonymous(
        base,
        "/api/v1/cli/token",
        &CliTokenRequest {
            code,
            device: device.to_string(),
        },
    )
}

/// The address that opens the sign-in in the browser. After the sign-in, the server sends the browser
/// to `/api/v1/cli/login`, which hands the code to the local port.
fn login_url(base: &str, port: u16, state: &str) -> Result<reqwest::Url> {
    let mut url = reqwest::Url::parse(&format!("{base}/auth"))
        .context("the server address is not a valid URL")?;
    url.query_pairs_mut().append_pair(
        "return_to",
        &format!("/api/v1/cli/login?port={port}&state={state}"),
    );
    Ok(url)
}

/// A random value for the login. The browser must send it back unchanged, which protects the login from forged callbacks.
fn random_state() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Waits for the browser to call back with the code. Answers the browser with a short page.
fn wait_for_code(listener: &TcpListener, state: &str, timeout: Duration) -> Result<String> {
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false)?;
                match read_callback(&mut stream, state) {
                    Ok(code) => {
                        respond(
                            &mut stream,
                            "Signed in. You can close this tab and return to the terminal.",
                        );
                        return Ok(code);
                    }
                    Err(err) => {
                        // Stray requests (favicon, a repeated visit) are ignored until the deadline.
                        respond(
                            &mut stream,
                            "This sign-in link is not valid. Run `t-rex login` again.",
                        );
                        let _ = err; // stray request: nothing to do
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(err) => return Err(err).context("waiting for the browser"),
        }
        if Instant::now() >= deadline {
            bail!("the browser did not finish the sign-in in time; run `t-rex login` again");
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Reads the request line and returns the code if the state matches.
fn read_callback(stream: &mut TcpStream, state: &str) -> Result<String> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut buffer = [0u8; 4096];
    let read = stream
        .read(&mut buffer)
        .context("the browser sent nothing")?;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let target = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .context("the request has no path")?;
    let url = reqwest::Url::parse(&format!("http://127.0.0.1{target}"))
        .context("the path is not valid")?;
    if url.path() != "/callback" {
        bail!("unexpected path {}", url.path());
    }
    let mut code = None;
    let mut got_state = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => got_state = Some(value.into_owned()),
            _ => {}
        }
    }
    if got_state.as_deref() != Some(state) {
        bail!("the state does not match");
    }
    code.context("the callback has no code")
}

/// Answers the browser on the local listener with a short HTML page that shows `message`.
fn respond(stream: &mut TcpStream, message: &str) {
    let body =
        format!("<!doctype html><meta charset=\"utf-8\"><title>t-rex</title><p>{message}</p>");
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_url_asks_the_server_to_return_to_the_cli_endpoint() {
        let url = login_url("https://t-rex.example.com", 5123, "abc").unwrap();
        assert_eq!(url.path(), "/auth");
        let pairs: Vec<_> = url.query_pairs().collect();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].0, "return_to");
        assert_eq!(pairs[0].1, "/api/v1/cli/login?port=5123&state=abc");
    }

    #[test]
    fn a_server_address_that_is_not_a_url_is_an_error() {
        assert!(login_url("not a url", 1, "x").is_err());
    }

    use crate::test_server::{MockServer, Reply};
    use serde_json::json;

    /// Sends a request line to the local port the way a browser would, and returns the answer.
    fn visit(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    /// A listener on a free local port and that port.
    fn listener() -> (TcpListener, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    /// Runs `read_callback` on what a client sends as its first bytes.
    fn read_request(request: &str, state: &str) -> Result<String> {
        let (listener, port) = listener();
        let request = request.to_string();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
        });
        let (mut stream, _) = listener.accept().unwrap();
        let result = read_callback(&mut stream, state);
        client.join().unwrap();
        result
    }

    #[test]
    fn the_state_is_random_hex() {
        let first = random_state();
        assert_eq!(first.len(), 32);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, random_state());
    }

    #[test]
    fn a_callback_with_the_right_state_gives_the_code() {
        let code = read_request("GET /callback?code=abc123&state=s1 HTTP/1.1\r\n\r\n", "s1");
        assert_eq!(code.unwrap(), "abc123");
    }

    #[test]
    fn the_order_of_the_parameters_and_extra_ones_do_not_matter() {
        let code = read_request(
            "GET /callback?x=1&state=s1&code=c%2Fd HTTP/1.1\r\n\r\n",
            "s1",
        );
        assert_eq!(code.unwrap(), "c/d");
    }

    #[test]
    fn a_callback_with_another_state_is_refused() {
        let err = read_request("GET /callback?code=abc&state=other HTTP/1.1\r\n\r\n", "s1");
        assert_eq!(err.unwrap_err().to_string(), "the state does not match");
        let err = read_request("GET /callback?code=abc HTTP/1.1\r\n\r\n", "s1");
        assert_eq!(err.unwrap_err().to_string(), "the state does not match");
    }

    #[test]
    fn a_callback_without_a_code_is_refused() {
        let err = read_request("GET /callback?state=s1 HTTP/1.1\r\n\r\n", "s1");
        assert_eq!(err.unwrap_err().to_string(), "the callback has no code");
    }

    #[test]
    fn another_path_is_refused() {
        let err = read_request("GET /favicon.ico HTTP/1.1\r\n\r\n", "s1");
        assert_eq!(err.unwrap_err().to_string(), "unexpected path /favicon.ico");
    }

    #[test]
    fn a_request_without_a_path_is_refused() {
        let err = read_request("GET\r\n\r\n", "s1");
        assert_eq!(err.unwrap_err().to_string(), "the request has no path");
    }

    #[test]
    fn the_browser_gets_a_page_and_the_code_is_returned() {
        let (listener, port) = listener();
        let browser = thread::spawn(move || visit(port, "/callback?code=the-code&state=s1"));
        let code = wait_for_code(&listener, "s1", Duration::from_secs(10)).unwrap();
        assert_eq!(code, "the-code");
        let answer = browser.join().unwrap();
        assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
        assert!(
            answer.contains("Signed in. You can close this tab"),
            "{answer}"
        );
    }

    #[test]
    fn stray_requests_are_answered_and_ignored_until_the_real_callback() {
        let (listener, port) = listener();
        let browser = thread::spawn(move || {
            let favicon = visit(port, "/favicon.ico");
            let forged = visit(port, "/callback?code=evil&state=wrong");
            let real = visit(port, "/callback?code=good&state=s1");
            (favicon, forged, real)
        });
        let code = wait_for_code(&listener, "s1", Duration::from_secs(10)).unwrap();
        assert_eq!(code, "good", "a forged callback must not give a code");
        let (favicon, forged, real) = browser.join().unwrap();
        assert!(favicon.contains("This sign-in link is not valid"));
        assert!(forged.contains("This sign-in link is not valid"));
        assert!(real.contains("Signed in."));
    }

    #[test]
    fn without_a_callback_the_wait_ends_at_the_deadline() {
        let (listener, _port) = listener();
        let err = wait_for_code(&listener, "s1", Duration::from_millis(150)).unwrap_err();
        assert!(
            err.to_string()
                .contains("did not finish the sign-in in time"),
            "{err}"
        );
    }

    /// Plays the browser: reads the port and the state from the sign-in address and calls back.
    fn browser_that_signs_in(code: &'static str) -> impl FnOnce(&str) {
        move |url| {
            let url = reqwest::Url::parse(url).unwrap();
            assert_eq!(url.path(), "/auth");
            let return_to = url.query_pairs().next().unwrap().1.into_owned();
            let target = reqwest::Url::parse(&format!("http://127.0.0.1{return_to}")).unwrap();
            let pairs: std::collections::HashMap<_, _> = target.query_pairs().collect();
            let port: u16 = pairs["port"].parse().unwrap();
            let target = format!("/callback?code={code}&state={}", pairs["state"]);
            thread::spawn(move || visit(port, &target));
        }
    }

    /// A browser that does not open anything.
    fn do_nothing(_url: &str) {}

    fn created_token() -> String {
        json!({
            "id": 9, "name": "CLI test", "created_at": "2026-12-23T10:00:00Z",
            "token": "trx_new", "expires_at": "2027-12-23T10:00:00Z"
        })
        .to_string()
    }

    #[test]
    fn the_whole_sign_in_exchanges_the_code_for_a_token() {
        let server = MockServer::start(vec![Reply::with_status(201, created_token())]);

        let token = sign_in_with(
            &format!("{}/", server.base),
            "CLI test",
            Duration::from_secs(10),
            browser_that_signs_in("one-time"),
        )
        .unwrap();

        assert_eq!((token.id, token.token.as_str()), (9, "trx_new"));
        let received = server.finish();
        assert_eq!(received[0].method, "POST");
        assert_eq!(received[0].path, "/api/v1/cli/token");
        let body: serde_json::Value = serde_json::from_str(&received[0].body).unwrap();
        assert_eq!(body, json!({ "code": "one-time", "device": "CLI test" }));
    }

    #[test]
    fn a_refused_code_is_an_error() {
        let server = MockServer::start(vec![Reply::with_status(401, "")]);
        let result = sign_in_with(
            &server.base,
            "CLI test",
            Duration::from_secs(10),
            browser_that_signs_in("expired"),
        );
        assert!(result.is_err());
        server.finish();
    }

    #[test]
    fn a_sign_in_that_the_browser_never_finishes_ends_with_an_error() {
        let result = sign_in_with(
            "http://127.0.0.1:9",
            "CLI test",
            Duration::from_millis(150),
            do_nothing,
        );
        assert!(result.unwrap_err().to_string().contains("in time"));
    }

    #[test]
    fn a_server_address_that_is_no_url_is_refused_before_the_browser_would_open() {
        // The address is parsed before the opener is called, so the error is the one of the address.
        let result = sign_in_with("not a url", "CLI test", Duration::from_secs(1), do_nothing);
        let message = format!("{:#}", result.unwrap_err());
        assert!(message.contains("not a valid URL"), "{message}");
    }
}
