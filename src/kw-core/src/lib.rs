//! Everything that KW knows and does, without a screen: notes, labels, search, merge, Excel, sync and Ask.
//! The desktop app, the Android app and the `kw` command all use this crate.

pub mod ask;
pub mod excel;
pub mod llm;
pub mod merge;
pub mod model;
pub mod schema;
pub mod store;
pub mod sync;

pub use model::{Label, Note};

/// The labels of a new database. Their ids are the same on each device, so two devices agree on them before the first sync.
pub const KNOWLEDGE: &str = "00000000-0000-7000-8000-000000000001";
pub const SLICE_OF_LIFE: &str = "00000000-0000-7000-8000-000000000002";
pub const TASK: &str = "00000000-0000-7000-8000-000000000003";
pub const GOALS: &str = "00000000-0000-7000-8000-000000000004";
/// The labels that come with KW. They can change, but not go away.
pub const BUILT_IN: [&str; 4] = [KNOWLEDGE, SLICE_OF_LIFE, TASK, GOALS];

pub type Result<T> = std::result::Result<T, Error>;

/// One variant for each reaction of the caller. `Invalid` has a sentence for the user.
#[derive(Debug)]
pub enum Error {
    Invalid(String),
    NotFound,
    Db(rusqlite::Error),
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(text) => f.write_str(text),
            Self::NotFound => f.write_str("This note is not here any more."),
            Self::Db(e) => write!(f, "The notes database reported an error: {e}"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

pub(crate) fn invalid<T>(text: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(text.into()))
}
