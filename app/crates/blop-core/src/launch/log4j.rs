//! The game's stdout in readable form. With the version's `logging.client` config (all vanilla versions since 1.7),
//! Log4j writes events to stdout as `LegacyXMLLayout`:
//!
//! ```text
//! <log4j:Event logger="net.minecraft.client.Minecraft" timestamp="1734170000000" level="INFO" thread="Render thread">
//!   <log4j:Message><![CDATA[Setting user: Kassek]]></log4j:Message>
//!   <log4j:Throwable><![CDATA[java.lang.RuntimeException: boom
//!     at a.b.C.d(C.java:1)
//! ]]></log4j:Throwable>
//! </log4j:Event>
//! ```
//!
//! [`XmlLog`] turns that, line by line, into the `latest.log` style `[12:34:56] [Render thread/INFO]: …`; anything
//! else (stderr, mods printing to stdout, pre-Log4j output) passes through unchanged (wiki: mc-logs-crashes).

use std::sync::OnceLock;

const EVENT: &str = "<log4j:Event";
const EVENT_END: &str = "</log4j:Event>";
const MESSAGE: &str = "<log4j:Message><![CDATA[";
const MESSAGE_END: &str = "]]></log4j:Message>";
const THROWABLE: &str = "<log4j:Throwable><![CDATA[";
const THROWABLE_END: &str = "]]></log4j:Throwable>";
/// An event that never closes (the game died mid-write) is flushed after this many lines.
const MAX_EVENT_LINES: usize = 5000;

#[derive(Default)]
struct Event {
    time: String,
    thread: String,
    level: String,
    message: Vec<String>,
    throwable: Vec<String>,
    lines: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Message,
    Throwable,
}

/// Streaming converter: feed stdout lines with [`XmlLog::push`], call [`XmlLog::finish`] at EOF.
#[derive(Default)]
pub struct XmlLog {
    event: Option<Event>,
    cdata: Option<Field>,
}

impl XmlLog {
    /// Readable lines for one stdout line (none while an event is still open).
    pub fn push(&mut self, line: &str) -> Vec<String> {
        let Some(ev) = self.event.as_mut() else {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix(EVENT) {
                self.event = Some(Event {
                    time: attr(rest, "timestamp")
                        .and_then(|t| t.parse().ok())
                        .map(clock)
                        .unwrap_or_default(),
                    thread: attr(rest, "thread").unwrap_or_default(),
                    level: attr(rest, "level").unwrap_or_default(),
                    ..Event::default()
                });
                self.cdata = None;
                // Rest of the line after the start tag (a one-line event).
                return match rest.find('>') {
                    Some(i) => self.body(&rest[i + 1..]),
                    None => Vec::new(),
                };
            }
            return vec![line.to_string()];
        };
        ev.lines += 1;
        if ev.lines > MAX_EVENT_LINES {
            let mut out = self.flush();
            out.extend(self.push(line));
            return out;
        }
        self.body(line)
    }

    /// Whatever is left of an unfinished event.
    pub fn finish(&mut self) -> Vec<String> {
        self.flush()
    }

    /// Handles text inside an open event.
    fn body(&mut self, mut s: &str) -> Vec<String> {
        loop {
            let Some(ev) = self.event.as_mut() else {
                // Text after `</log4j:Event>` on the same line.
                return if s.trim().is_empty() {
                    Vec::new()
                } else {
                    let mut out = self.push(s);
                    out.retain(|l| !l.is_empty());
                    out
                };
            };
            if let Some(field) = self.cdata {
                let end = if field == Field::Message {
                    MESSAGE_END
                } else {
                    THROWABLE_END
                };
                let (text, rest) = match s.find(end) {
                    Some(i) => (&s[..i], Some(&s[i + end.len()..])),
                    None => (s, None),
                };
                let text = text.replace("]]]]><![CDATA[>", "]]>");
                let target = if field == Field::Message {
                    &mut ev.message
                } else {
                    &mut ev.throwable
                };
                target.push(text);
                match rest {
                    Some(r) => {
                        self.cdata = None;
                        s = r;
                    }
                    None => return Vec::new(),
                }
                continue;
            }
            let t = s.trim_start();
            if let Some(r) = t.strip_prefix(MESSAGE) {
                self.cdata = Some(Field::Message);
                s = r;
            } else if let Some(r) = t.strip_prefix(THROWABLE) {
                self.cdata = Some(Field::Throwable);
                s = r;
            } else if let Some(r) = t.strip_prefix(EVENT_END) {
                let out = self.flush();
                let rest = self.body(r);
                return out.into_iter().chain(rest).collect();
            } else {
                // Whitespace or an unknown tag inside the event.
                return Vec::new();
            }
        }
    }

    fn flush(&mut self) -> Vec<String> {
        self.cdata = None;
        let Some(ev) = self.event.take() else {
            return Vec::new();
        };
        let mut message = ev.message.into_iter();
        let first = message.next().unwrap_or_default();
        let prefix = match (
            ev.time.is_empty(),
            ev.thread.is_empty() && ev.level.is_empty(),
        ) {
            (_, true) => String::new(),
            (true, false) => format!("[{}/{}]: ", ev.thread, ev.level),
            (false, false) => format!("[{}] [{}/{}]: ", ev.time, ev.thread, ev.level),
        };
        let mut out = vec![format!("{prefix}{first}")];
        out.extend(message);
        // A throwable's CDATA usually ends with a newline: drop the empty last line.
        let mut throwable = ev.throwable;
        while throwable.last().is_some_and(|l| l.trim().is_empty()) {
            throwable.pop();
        }
        out.extend(throwable);
        out
    }
}

/// `name="value"` from a start tag, XML entities decoded.
fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let start = format!(" {tag}").find(&key)? + key.len() - 1;
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(
        rest[..end]
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// `HH:MM:SS` of a Unix time in milliseconds, in the local time zone when known (see [`init_local_offset`]).
fn clock(ms: i64) -> String {
    let secs = ms.div_euclid(1000) + i64::from(local_offset());
    let day = secs.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", day / 3600, day / 60 % 60, day % 60)
}

static LOCAL_OFFSET: OnceLock<i32> = OnceLock::new();

/// Seconds east of UTC. Reading it is only reliable while the process has one thread (Unix), so the launcher calls
/// this first thing at start-up; later calls return that value, or 0 (UTC) when it could not be read.
pub fn init_local_offset() -> i32 {
    *LOCAL_OFFSET.get_or_init(|| {
        time::UtcOffset::current_local_offset()
            .map(|o| o.whole_seconds())
            .unwrap_or(0)
    })
}

fn local_offset() -> i32 {
    LOCAL_OFFSET.get().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(input: &str) -> Vec<String> {
        let mut x = XmlLog::default();
        let mut out: Vec<String> = input.lines().flat_map(|l| x.push(l)).collect();
        out.extend(x.finish());
        out
    }

    #[test]
    fn converts_events_and_keeps_other_lines() {
        let out = run(r#"Loading Minecraft 1.21.4 with Fabric Loader 0.16.9
<log4j:Event logger="net.minecraft.client.Minecraft" timestamp="3723000" level="INFO" thread="Render thread">
  <log4j:Message><![CDATA[Setting user: Kassek]]></log4j:Message>
</log4j:Event>
<log4j:Event logger="x" timestamp="3724000" level="ERROR" thread="Worker &quot;1&quot;">
  <log4j:Message><![CDATA[Two
lines with ]]]]><![CDATA[> inside]]></log4j:Message>
  <log4j:Throwable><![CDATA[java.lang.RuntimeException: boom
	at a.b.C.d(C.java:1)
]]></log4j:Throwable>
</log4j:Event>
Exception in thread "main" java.lang.OutOfMemoryError: Java heap space"#);
        assert_eq!(
            out,
            vec![
                "Loading Minecraft 1.21.4 with Fabric Loader 0.16.9",
                "[01:02:03] [Render thread/INFO]: Setting user: Kassek",
                "[01:02:04] [Worker \"1\"/ERROR]: Two",
                "lines with ]]> inside",
                "java.lang.RuntimeException: boom",
                "\tat a.b.C.d(C.java:1)",
                "Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space",
            ]
        );
    }

    #[test]
    fn one_line_and_unfinished_events() {
        let out = run(
            r#"<log4j:Event logger="x" timestamp="0" level="WARN" thread="main"><log4j:Message><![CDATA[a]]></log4j:Message></log4j:Event>
<log4j:Event logger="x" timestamp="0" level="FATAL" thread="main">
  <log4j:Message><![CDATA[Mixin [x.mixins.json:Foo] from mod x FAILED during APPLY"#,
        );
        assert_eq!(
            out,
            vec![
                "[00:00:00] [main/WARN]: a",
                "[00:00:00] [main/FATAL]: Mixin [x.mixins.json:Foo] from mod x FAILED during APPLY",
            ]
        );
        assert_eq!(
            crate::crash::hint(&out.join("\n")),
            Some(crate::crash::Hint::Mods)
        );
    }
}
