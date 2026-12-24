use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

// the outside programs the services lean on: text in on stdin, text out

// a web page in the user's browser
pub fn open(url: &str) {
    let opened = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    match opened {
        // a finished child that nobody waits for stays behind as a zombie
        Ok(mut browser) => {
            thread::spawn(move || browser.wait());
        }
        Err(error) => eprintln!("yohaku: can't open the browser: {error}"),
    }
}

// jq -r with the text on stdin
pub fn jq(filter: &str, input: &str) -> Option<String> {
    run("jq", &["-r", filter], input)
}

// a program with text on stdin; its output when it succeeds, none otherwise
pub fn run(program: &str, args: &[&str], input: &str) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    /*
     * written from its own thread: a long reply could fill the output pipe
     * while the input is still going in, and both sides would wait. the
     * pipe closes when the thread ends, so the program sees the end
     */
    let mut stdin = child.stdin.take()?;
    let input = input.to_string();
    let writer = thread::spawn(move || stdin.write_all(input.as_bytes()).is_ok());

    let output = child.wait_with_output().ok()?;

    if !writer.join().unwrap_or(false) {
        return None;
    }

    if !output.status.success() {
        return None;
    }

    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}
