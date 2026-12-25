use std::sync::{Mutex, PoisonError};

use super::credentials::Credentials;
use super::encode::form;
use super::{account, while_same};
use crate::tools::{jq, run};

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

// an access token this close to running out is renewed first
const EXPIRY_MARGIN: i64 = 120;

/*
 * a working access token, renewed with the refresh token when it's about
 * to run out. a renewal is written back at once, so a restart reuses it.
 * the calendar and tasks fetch on threads of their own, so the whole
 * check-and-renew is one step under a lock, with the credentials read
 * inside it: a token the other thread just renewed is reused, not renewed
 * again and written over. none when signed out
 */
pub fn access_token(now: i64) -> Option<String> {
    let _renewing = RENEWING.lock().unwrap_or_else(PoisonError::into_inner);

    let account = account();
    let mut credentials = Credentials::load().filter(Credentials::signed_in)?;

    if !credentials.access_token.is_empty() && credentials.expires - EXPIRY_MARGIN > now {
        return Some(credentials.access_token.clone());
    }

    let body = form(&[
        ("client_id", &credentials.client_id),
        ("client_secret", &credentials.client_secret),
        ("refresh_token", &credentials.refresh_token),
        ("grant_type", "refresh_token"),
    ]);

    let reply = token_reply(&post_token(&body)?)?;

    credentials.access_token = reply.token.clone();
    credentials.expires = now + reply.lasts;

    // google says what the token covers; a reply without it changes nothing
    if !reply.scope.is_empty() {
        credentials.scope = reply.scope;
    }

    // signing out while this was out must not bring the file back, nor write over a new sign-in
    while_same(account, || credentials.save());

    Some(reply.token)
}

static RENEWING: Mutex<()> = Mutex::new(());

// the token endpoint, with the secrets in the body on stdin, not in curl's arguments
pub fn post_token(body: &str) -> Option<String> {
    run(
        "curl",
        &curl_args(&["--fail", "--data", "@-", TOKEN_URL]),
        body,
    )
}

// what the token endpoint gives back: the token, its lifetime in seconds, and what it may do
#[derive(Debug, PartialEq)]
pub struct TokenReply {
    pub token: String,
    pub lasts: i64,
    pub scope: String,
}

pub fn token_reply(reply: &str) -> Option<TokenReply> {
    let fields = jq(
        r#".access_token // "", .expires_in // 0, .scope // """#,
        reply,
    )?;
    let mut lines = fields.lines();

    let token = lines.next()?.to_string();
    let lasts = lines.next()?.parse().ok()?;
    let scope = lines.next().unwrap_or_default().to_string();

    (!token.is_empty()).then_some(TokenReply {
        token,
        lasts,
        scope,
    })
}

// a get with the token as a header read from stdin, so it never shows in ps
pub fn get(url: &str, token: &str) -> Option<String> {
    run(
        "curl",
        &curl_args(&["--fail", "--header", "@-", url]),
        &format!("Authorization: Bearer {token}\n"),
    )
}

// why a change didn't go through
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    // no network, a sign-in that has run out, or google being busy: the same change can work later
    Later,
    // google won't ever take it, like a tick on a task that is gone
    Refused,
}

/*
 * a change: a method with a json body and the reply's body. the headers
 * come on stdin like a get's, so the token stays out of ps; the body goes
 * in the arguments, since what it says is no secret. the status comes after
 * the reply, on a line of its own, to tell a refusal from a bad moment
 */
pub fn send(method: &str, url: &str, token: &str, body: &str) -> Result<String, Failure> {
    let reply = run(
        "curl",
        &curl_args(&[
            "--request",
            method,
            "--header",
            "@-",
            "--data-binary",
            body,
            "--write-out",
            "\n%{http_code}",
            url,
        ]),
        &format!("Authorization: Bearer {token}\nContent-Type: application/json\n"),
    )
    .ok_or(Failure::Later)?;

    answer(&reply)
}

// signing in again, waiting out a limit or a timeout can turn 401, 403, 408 and 429 around
fn answer(reply: &str) -> Result<String, Failure> {
    let (body, status) = reply.rsplit_once('\n').ok_or(Failure::Later)?;

    match status.trim().parse::<u16>() {
        Ok(200..=299) => Ok(body.to_string()),
        Ok(401 | 403 | 408 | 429) => Err(Failure::Later),
        Ok(400..=499) => Err(Failure::Refused),
        _ => Err(Failure::Later),
    }
}

fn curl_args<'a>(rest: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "--silent",
        "--show-error",
        "--connect-timeout",
        "5",
        "--max-time",
        "20",
    ];

    args.extend_from_slice(rest);

    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_refusal_from_a_bad_moment() {
        assert_eq!(
            answer("{\"id\": 1}\n\n200"),
            Ok(String::from("{\"id\": 1}\n"))
        );
        assert_eq!(answer("\n204"), Ok(String::new()));
        assert_eq!(answer("gone\n404"), Err(Failure::Refused));

        for later in ["\n401", "\n403", "\n429", "\n503", "\n000", ""] {
            assert_eq!(answer(later), Err(Failure::Later));
        }
    }

    #[test]
    fn reads_a_token_reply() {
        let reply = r#"{"access_token": "ya29.x", "expires_in": 3599, "token_type": "Bearer"}"#;

        let read = token_reply(reply).unwrap();

        assert_eq!(
            (read.token.as_str(), read.lasts, read.scope.as_str()),
            ("ya29.x", 3599, "")
        );
        assert_eq!(token_reply(r#"{"error": "invalid_grant"}"#), None);

        let scoped = r#"{"access_token": "a", "expires_in": 1, "scope": "https://www.googleapis.com/auth/tasks https://www.googleapis.com/auth/calendar.readonly"}"#;

        assert!(
            token_reply(scoped)
                .unwrap()
                .scope
                .ends_with("calendar.readonly")
        );
    }

    // a server on this machine that answers one request, and passes on what it was asked
    fn one_answer(status: &str, body: &str) -> (String, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let reply = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );

        let (asked, request) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let read = stream.read(&mut buffer).unwrap();

            let _ = asked.send(String::from_utf8_lossy(&buffer[..read]).into_owned());

            stream.write_all(reply.as_bytes()).unwrap();
        });

        (url, request)
    }

    #[test]
    fn a_get_carries_the_token_from_stdin() {
        let (url, request) = one_answer("200 OK", "hello");

        assert_eq!(get(&url, "secret").as_deref(), Some("hello"));
        assert!(
            request
                .recv()
                .unwrap()
                .contains("Authorization: Bearer secret\r\n")
        );

        let (url, _request) = one_answer("401 Unauthorized", "no");
        assert_eq!(get(&url, "secret"), None);
    }

    #[test]
    fn a_change_says_how_it_went() {
        let send = |url: &str| send("POST", url, "token", "{}");

        assert_eq!(
            send(&one_answer("200 OK", r#"{"id": "t1"}"#).0),
            Ok(String::from(r#"{"id": "t1"}"#))
        );
        assert_eq!(
            send(&one_answer("404 Not Found", "gone").0),
            Err(Failure::Refused)
        );
        assert_eq!(
            send(&one_answer("503 Service Unavailable", "").0),
            Err(Failure::Later)
        );

        // nothing listens there, which is what being offline looks like
        assert_eq!(send("http://127.0.0.1:1/"), Err(Failure::Later));
    }
}
