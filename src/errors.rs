use std::fmt::Display;

pub enum Error {
    ErrorIO(String),
}

impl Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let msg = match self {
            Error::ErrorIO(msg_err) => format!("I/O error: {}", msg_err),
        };
        write!(f, "{}", msg)
    }
}

// mapea todos los errores de IO a Error
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::ErrorIO(e.to_string())
    }
}
