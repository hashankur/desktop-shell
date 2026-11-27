use std::env;
use std::fs;
use std::path::PathBuf;

use super::usage::{Usage, parse};
use crate::google::{jq, run};

// what claude code's own /usage asks, with the same login
const URL: &str = "https://api.anthropic.com/api/oauth/usage";
const BETA: &str = "anthropic-beta: oauth-2025-04-20";

fn credentials() -> Option<PathBuf> {
    let folder = env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".claude")))?;

    Some(folder.join(".credentials.json"))
}

/*
 * the current limits, or none when claude code isn't signed in, its token
 * has run out, or the request failed. the token is only read: renewing it
 * is claude code's job, and a second client using the refresh token could
 * make it a stale one for claude code. an expired token just waits until
 * claude code renews it by being used. the token goes to curl on stdin, so
 * it never shows in ps
 */
pub fn usage(now: i64) -> Option<Usage> {
    let file = fs::read_to_string(credentials()?).ok()?;

    let fields = jq(
        r#".claudeAiOauth | (.accessToken // ""), (.expiresAt // 0)"#,
        &file,
    )?;
    let mut lines = fields.lines();

    let token = lines.next()?;
    let expires: i64 = lines.next()?.parse().ok()?;

    // expiresAt is in milliseconds
    if token.is_empty() || expires / 1000 <= now {
        return None;
    }

    let reply = run(
        "curl",
        &[
            "--fail",
            "--silent",
            "--show-error",
            "--connect-timeout",
            "5",
            "--max-time",
            "20",
            "--header",
            "@-",
            URL,
        ],
        &format!("Authorization: Bearer {token}\n{BETA}\n"),
    )?;

    parse(&reply)
}
