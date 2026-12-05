//! The command-line client: it turns command words into request lines and exchanges them with a server.
use super::{DEFAULT_PORT, HELP, Request, server::key_path};
use std::{
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpStream},
};

pub(super) struct Word {
    pub(super) text: String,
    pub(super) quoted: bool,
}

#[derive(Default)]
struct WordBuilder {
    text: String,
    in_quote: bool,
    strip_quotes: bool,
    saw_outer_quote: bool,
    saw_equals: bool,
    started: bool,
}

impl WordBuilder {
    fn feed(&mut self, character: char) -> Option<Word> {
        match character {
            '"' => {
                self.feed_quote();
                None
            }
            c if c.is_whitespace() && !self.in_quote => self.finish(),
            c => {
                self.feed_regular(c);
                None
            }
        }
    }

    fn feed_quote(&mut self) {
        if self.at_value_start() {
            self.strip_quotes = true;
        }
        self.in_quote = !self.in_quote;
        if self.strip_quotes {
            self.saw_outer_quote = true;
        } else {
            self.text.push('"');
        }
        self.started = true;
    }

    fn at_value_start(&self) -> bool {
        !self.started || (self.saw_equals && self.text.ends_with('='))
    }

    fn feed_regular(&mut self, character: char) {
        if character == '=' && !self.in_quote && !self.saw_equals {
            self.saw_equals = true;
        }
        self.text.push(character);
        self.started = true;
    }

    fn finish(&mut self) -> Option<Word> {
        if !self.started {
            return None;
        }
        let finished = std::mem::take(self);
        Some(Word {
            text: finished.text,
            quoted: finished.saw_outer_quote,
        })
    }
}

/// Split a request line into words. Double quotes keep spaces in a word.
#[cfg(test)]
pub(super) fn words(line: &str) -> Vec<String> {
    parsed_words(line).into_iter().map(|w| w.text).collect()
}

pub(super) fn parsed_words(line: &str) -> Vec<Word> {
    let mut words = Vec::new();
    let mut builder = WordBuilder::default();
    for character in line.chars() {
        if let Some(word) = builder.feed(character) {
            words.push(word);
        }
    }
    if let Some(word) = builder.finish() {
        words.push(word);
    }
    words
}

/// The JSON line for `COMMAND name=value ...`, or for one JSON object.
pub fn request_line(words: &[String]) -> Result<String, String> {
    let wrapped: Vec<Word> = words
        .iter()
        .map(|text| Word {
            text: text.clone(),
            quoted: false,
        })
        .collect();
    request_line_words(&wrapped)
}

fn is_always_text_field(field: &str) -> bool {
    matches!(
        field,
        "text"
            | "target"
            | "search"
            | "group"
            | "library"
            | "window"
            | "contains"
            | "role"
            | "key"
            | "lane"
            | "id"
            | "artist"
            | "tag"
            | "energy"
            | "kind"
            | "sort"
            | "reason"
            | "action"
            | "mode"
    )
}

fn parse_field_value(field: &str, value: &str, quoted: bool) -> serde_json::Value {
    let keep_string =
        is_always_text_field(field) || (quoted && !value.trim_start().starts_with(['[', '{']));
    if keep_string {
        serde_json::Value::String(value.to_owned())
    } else {
        serde_json::from_str(value).unwrap_or_else(|_| value.into())
    }
}

fn build_command_object(first: &Word, rest: &[Word]) -> Result<serde_json::Value, String> {
    let mut fields = serde_json::Map::new();
    fields.insert("command".into(), first.text.as_str().into());
    for word in rest {
        let (name, value) = word
            .text
            .split_once('=')
            .ok_or_else(|| format!("Write `{}` as name=value.", word.text))?;
        fields.insert(name.into(), parse_field_value(name, value, word.quoted));
    }
    Ok(serde_json::Value::Object(fields))
}

pub(super) fn request_line_words(words: &[Word]) -> Result<String, String> {
    let (first, rest) = words
        .split_first()
        .ok_or("Give a command. Use `agent help` for the list.")?;
    let value = if first.text.trim_start().starts_with('{') {
        if !rest.is_empty() {
            return Err("Give one JSON object, or a command with name=value fields.".into());
        }
        serde_json::from_str(&first.text).map_err(|error| format!("Invalid JSON: {error}"))?
    } else {
        build_command_object(first, rest)?
    };
    serde_json::from_value::<Request>(value.clone())
        .map_err(|error| format!("Invalid request: {error}. Use `agent help` for the list."))?;
    Ok(value.to_string())
}

/// Send request lines and write each reply. Stops at the first failed
/// request and returns whether every request succeeded.
pub fn send(
    port: u16,
    key: &str,
    lines: impl IntoIterator<Item = Result<String, String>>,
    output: &mut impl Write,
) -> Result<bool, String> {
    let mut connection: Option<(TcpStream, BufReader<TcpStream>)> = None;
    for line in lines {
        let line = line?;
        if connection.is_none() {
            let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
                format!(
                    "Cannot reach MixJam Techno on port {port}: {error}. Start it with `gui \
                     --agent`."
                )
            })?;
            let reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
            writeln!(&stream, "{key}")
                .map_err(|error| format!("Cannot send the session key: {error}"))?;
            connection = Some((stream, reader));
        }
        let (stream, reader) = connection
            .as_mut()
            .expect("The connection was just opened.");
        writeln!(stream, "{line}").map_err(|error| format!("Cannot send the request: {error}"))?;
        let mut reply = String::new();
        reader
            .read_line(&mut reply)
            .map_err(|error| format!("Cannot read the reply: {error}"))?;
        if reply.is_empty() {
            return Err("The application closed the connection.".into());
        }
        output
            .write_all(reply.as_bytes())
            .and_then(|()| output.flush())
            .map_err(|error| error.to_string())?;
        let ok = serde_json::from_str::<serde_json::Value>(&reply)
            .ok()
            .and_then(|reply| reply.get("ok")?.as_bool())
            .unwrap_or(false);
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The `agent` command: `[--port N] COMMAND [name=value ...]`, or `-` to read
/// request lines from standard input.
pub fn run_client(arguments: &[String]) -> Result<bool, String> {
    run_client_on(DEFAULT_PORT, arguments)
}

/// [`run_client`] with an explicit fallback port (for example `--agent-port`).
pub fn run_client_on(default_port: u16, arguments: &[String]) -> Result<bool, String> {
    let (port, rest) = client_port(default_port, arguments)?;
    let mut output = std::io::stdout().lock();
    if matches!(rest, [word] if matches!(word.as_str(), "help" | "--help" | "-h")) {
        writeln!(output, "{HELP}").map_err(|error| error.to_string())?;
        return Ok(true);
    }
    let key_file = key_path(&crate::project_io::data_root(), port);
    let key = read_session_key(&key_file)?;
    let key = key.trim();
    if matches!(rest, [word] if word == "-") {
        let lines = std::io::stdin().lines().filter_map(input_request);
        return send(port, key, lines, &mut output);
    }
    send(port, key, [request_line(rest)], &mut output)
}

fn read_session_key(key_file: &std::path::Path) -> Result<String, String> {
    std::fs::read_to_string(key_file).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!(
                "No session key at {}. Start the application with `gui --agent`, with the same \
                 port and the same MIXJAM_TECHNO_DATA_DIR as this command.",
                key_file.display()
            )
        } else {
            format!(
                "Cannot read the session key at {}: {error}",
                key_file.display()
            )
        }
    })
}

fn client_port(default_port: u16, arguments: &[String]) -> Result<(u16, &[String]), String> {
    let mut port = default_port;
    let mut rest = arguments;
    if let [flag, tail @ ..] = rest
        && flag == "--port"
    {
        let [value, rest_tail @ ..] = tail else {
            return Err("--port needs a port number.".to_string());
        };
        port = value
            .parse()
            .map_err(|_| "--port needs a port number.".to_string())?;
        rest = rest_tail;
    }
    Ok((port, rest))
}

fn input_request(line: std::io::Result<String>) -> Option<Result<String, String>> {
    match line {
        Ok(line) if line.trim().is_empty() || line.trim_start().starts_with('#') => None,
        Ok(line) if line.trim_start().starts_with('{') => Some(request_line(&[line])),
        Ok(line) => Some(request_line_words(&parsed_words(&line))),
        Err(error) => Some(Err(error.to_string())),
    }
}
