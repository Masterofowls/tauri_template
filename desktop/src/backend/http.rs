//! The two requests that the app makes itself: the health check and the events.
//! Everything else goes from the page straight to the backend.

use std::time::Duration;

use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};

use crate::notifications::Notification;

const TIMEOUT: Duration = Duration::from_secs(5);
/// A line longer than this is not an event for the desktop.
const MAX_LINE: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Connection {
    pub url: String,
    pub token: String,
}

/// What the backend tells the desktop, one kind for each name of an event.
#[derive(Debug, PartialEq)]
pub enum Event {
    Notification(Notification),
    Badge(u32),
}

#[derive(Deserialize)]
struct Badge {
    count: u32,
}

impl Event {
    /// Other names are for the page, which listens on its own.
    fn read(name: &str, data: &str) -> Option<Self> {
        let result = match name {
            "notification" => serde_json::from_str(data).map(Self::Notification),
            "badge" => serde_json::from_str(data).map(|Badge { count }| Self::Badge(count)),
            _ => return None,
        };
        result
            .inspect_err(|error| log::warn!("event {name}: {error}"))
            .ok()
    }
}

#[derive(Clone)]
pub struct Http {
    client: Client,
    pub connection: Connection,
}

impl Http {
    pub fn new(url: &str, token: &str) -> reqwest::Result<Self> {
        let mut client = Client::builder().connect_timeout(TIMEOUT);
        if url.starts_with("http://") {
            // A system proxy cannot reach the server on this computer.
            client = client.no_proxy();
        }
        Ok(Self {
            client: client.build()?,
            connection: Connection {
                url: url.trim_end_matches('/').into(),
                token: token.into(),
            },
        })
    }

    pub async fn succeeds(&self, method: Method, path: &str) -> bool {
        let answer = self.request(method, path).timeout(TIMEOUT).send().await;
        answer.is_ok_and(|answer| answer.status().is_success())
    }

    pub async fn post(&self, path: &str, body: &impl Serialize) -> bool {
        let Ok(body) = serde_json::to_vec(body) else {
            return false;
        };
        let request = self
            .request(Method::POST, path)
            .header("content-type", "application/json")
            .body(body);
        let answer = request.timeout(TIMEOUT).send().await;
        answer.is_ok_and(|answer| answer.status().is_success())
    }

    /// Reads events until the connection ends.
    pub async fn listen(&self, path: &str, mut report: impl FnMut(Event)) -> reqwest::Result<()> {
        let mut answer = self
            .request(Method::GET, path)
            .header("accept", "text/event-stream")
            .send()
            .await?
            .error_for_status()?;
        let mut parser = Parser::default();
        while let Some(chunk) = answer.chunk().await? {
            parser.read(&chunk).into_iter().for_each(&mut report);
        }
        Ok(())
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        let request = self
            .client
            .request(method, format!("{}{path}", self.connection.url));
        if self.connection.token.is_empty() {
            request
        } else {
            request.bearer_auth(&self.connection.token)
        }
    }
}

/// Server-Sent Events, reduced to what the desktop needs.
#[derive(Default)]
struct Parser {
    line: Vec<u8>,
    event: String,
    data: String,
}

impl Parser {
    fn read(&mut self, chunk: &[u8]) -> Vec<Event> {
        let mut found = Vec::new();
        for &byte in chunk {
            if byte != b'\n' {
                if self.line.len() < MAX_LINE {
                    self.line.push(byte);
                }
                continue;
            }
            let line = std::mem::take(&mut self.line);
            let line = String::from_utf8_lossy(&line);
            found.extend(self.finish_line(line.trim_end_matches('\r')));
        }
        found
    }

    fn finish_line(&mut self, line: &str) -> Option<Event> {
        if line.is_empty() {
            let event = std::mem::take(&mut self.event);
            let data = std::mem::take(&mut self.data);
            return Event::read(&event, &data);
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.event = value.into(),
            "data" => {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(value);
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_is_read_from_any_pieces() {
        let text = ": hello\r\n\r\nevent: other\ndata: {}\n\nevent: notification\ndata: {\"title\": \"Привет\",\ndata: \"body\": \"1\"}\n\n";
        let expected = Event::Notification(Notification {
            title: "Привет".into(),
            body: "1".into(),
            ..Notification::default()
        });
        for size in [1, 7, text.len()] {
            let mut parser = Parser::default();
            let found: Vec<_> = text
                .as_bytes()
                .chunks(size)
                .flat_map(|chunk| parser.read(chunk))
                .collect();
            assert_eq!(found, std::slice::from_ref(&expected), "{size}");
        }
    }

    #[test]
    fn buttons_and_the_counter_are_read() {
        let mut parser = Parser::default();
        let found = parser.read(
            "event: badge\ndata: {\"count\":3}\n\nevent: notification\ndata: {\"title\":\"a\",\"id\":\"7\",\"buttons\":[{\"id\":\"b\",\"label\":\"B\"}],\"reply\":{\"id\":\"r\",\"label\":\"R\"}}\n\n"
                .as_bytes(),
        );
        assert_eq!(found[0], Event::Badge(3));
        let Event::Notification(notification) = &found[1] else {
            panic!("{found:?}");
        };
        assert_eq!(notification.id.as_deref(), Some("7"));
        assert_eq!(notification.buttons[0].id, "b");
        assert_eq!(notification.reply.as_ref().unwrap().placeholder, "");
    }

    #[test]
    fn broken_data_is_skipped() {
        let mut parser = Parser::default();
        assert!(
            parser
                .read(b"event: notification\ndata: oops\n\n")
                .is_empty()
        );
        assert_eq!(
            parser
                .read(b"event: notification\ndata: {\"title\":\"a\"}\n\n")
                .len(),
            1
        );
    }
}
