//! garnish network sessions: what a page or a remote app asks, and how it is answered.
//!
//! - [`protocol`]: the requests and answers, versioned like every contract (ARCHITECTURE.md).
//!   JSON for now; protobuf (`proto/`, prost) when the first large answer needs it.
//! - [`Engine`]: answers requests against a session document and the files it opened. The same
//!   engine runs behind `garnish serve` and in a browser worker (`garnish-engine-web`), so a page
//!   does not know which one it talks to.
//!
//! Who may connect (the server's certificate authority, pairing with a short code, TLS for QUIC)
//! is `kitchen-net`'s; the connections and the browser endpoint come with the first server.

pub mod protocol;

use protocol::{Answer, PROTOCOL_VERSION, Request};
use garnish_io::Formats;
use garnish_session::Session;
use garnish_view::Pyramid;

/// Answers [`Request`]s for one session.
pub struct Engine {
    session: Session,
    formats: Formats,
}

impl Engine {
    pub fn new(session: Session, formats: Formats) -> Self {
        Self { session, formats }
    }

    pub fn answer(&mut self, request: Request) -> Answer {
        match request {
            Request::Hello { version } if version != PROTOCOL_VERSION => {
                Answer::Error { message: format!("protocol {version}, this server speaks {PROTOCOL_VERSION}") }
            }
            Request::Hello { .. } => Answer::Hello { version: PROTOCOL_VERSION },
            Request::Document => Answer::Document { document: self.session.document().clone() },
            Request::Apply { command } => self.apply(|s| s.apply(command)),
            Request::Undo => self.apply(Session::undo),
            Request::Redo => self.apply(Session::redo),
            Request::Envelope { source, row, base } => self.envelope(source, row, base),
        }
    }

    fn apply(&mut self, change: impl FnOnce(&mut Session) -> garnish_session::SessionResult<()>) -> Answer {
        match change(&mut self.session) {
            Ok(()) => Answer::Document { document: self.session.document().clone() },
            Err(e) => Answer::Error { message: e.to_string() },
        }
    }

    /// The pyramid of one row of a source the session opened.
    fn envelope(&self, source: usize, row: usize, base: usize) -> Answer {
        let result = (|| {
            let path = self.session.document().sources.get(source).ok_or(format!("no source {source}"))?;
            let mut data = self.formats.open(std::path::Path::new(path), None).map_err(|e| e.to_string())?;
            let dims = data.shape().dims.clone();
            let cols = *dims.last().ok_or("a source without dimensions")?;
            let rows = data.shape().len() / cols.max(1);
            if row >= rows {
                return Err(format!("row {row} of {rows}"));
            }
            let values = data.read(row * cols, cols).map_err(|e| e.to_string())?;
            Ok(Pyramid::build(&values, base))
        })();
        match result {
            Ok(pyramid) => Answer::Pyramid { pyramid },
            Err(message) => Answer::Error { message },
        }
    }
}
