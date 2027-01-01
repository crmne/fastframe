//! Cross-platform spell checking through the operating system's own checker.
//!
//! The crate wraps `spellkit`, which reaches Hunspell on Linux, NSSpellChecker
//! on macOS and ISpellChecker on Windows, so no dictionary is bundled here.
//! Linux needs a Hunspell dictionary installed at runtime: without one,
//! [`Checker::new`] returns [`Error::DictionaryNotFound`].
//!
//! [`Checker::check`] reports misspelled words as UTF-8 byte ranges into the
//! checked text, in the order the words appear, never character or grapheme
//! indices. It reports what the platform reports, unfiltered: skipping URLs
//! and the application's personal dictionary, caching results and drawing the
//! underline belong to the application.
//!
//! [`Checker::available_locales`] lists the locales the platform can check, in
//! the platform's own naming, so the list differs between operating systems.
//!
//! A [`Checker`] is not `Send` or `Sync`: the platform checker it holds is
//! bound to the thread that made it, so build it there and keep it there.
//! [`Checker::new`] opens the dictionary synchronously, so call it off the
//! interface thread.
//!
//! # Example
//!
//! ```no_run
//! use fastframe_spellcheck::{Checker, Error};
//!
//! fn main() -> Result<(), Error> {
//!     let checker = Checker::new("en_US")?;
//!     let text = "helo world";
//!     for range in checker.check(text) {
//!         let word = &text[range];
//!         println!("{word}: {:?}", checker.suggest(word));
//!     }
//!     Ok(())
//! }
//! ```

use std::fmt;
use std::ops::Range;
use std::path::PathBuf;

/// Why a [`Checker`] could not be built.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The locale names no language: it is empty, or only an encoding.
    InvalidLocale,
    /// The operating system has no checker for this locale.
    UnsupportedLocale {
        /// The locale as the caller spelled it.
        locale: String,
    },
    /// No dictionary for this locale was found on disk.
    DictionaryNotFound {
        /// The locale as the caller spelled it.
        locale: String,
        /// The places searched for a dictionary.
        searched: Vec<PathBuf>,
    },
    /// The platform checker was found but could not start.
    InitializationFailed {
        /// The locale asked for, when one was known.
        locale: Option<String>,
        /// What the platform reported.
        message: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidLocale => write!(f, "invalid locale: no language named"),
            Error::UnsupportedLocale { locale } => write!(f, "no checker for locale {locale}"),
            Error::DictionaryNotFound { locale, searched } => {
                write!(
                    f,
                    "no dictionary for locale {locale}, searched {searched:?}"
                )
            }
            Error::InitializationFailed {
                locale: Some(locale),
                message,
            } => write!(
                f,
                "could not start the checker for locale {locale}: {message}"
            ),
            Error::InitializationFailed {
                locale: None,
                message,
            } => write!(f, "could not start the checker: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<spellkit::Error> for Error {
    fn from(error: spellkit::Error) -> Self {
        match error {
            spellkit::Error::InvalidLocale => Error::InvalidLocale,
            spellkit::Error::UnsupportedLocale { locale } => Error::UnsupportedLocale { locale },
            spellkit::Error::DictionaryNotFound { locale, searched } => {
                Error::DictionaryNotFound { locale, searched }
            }
            spellkit::Error::InitializationFailed { locale, message } => {
                Error::InitializationFailed { locale, message }
            }
        }
    }
}

/// A checker for one locale.
///
/// A `Checker` is not `Send` or `Sync`: keep it on the thread that built it.
#[derive(Debug)]
pub struct Checker(spellkit::Checker);

impl Checker {
    /// Builds the checker for a locale such as `"en_US"`.
    ///
    /// It opens the platform dictionary synchronously, so call it off the
    /// interface thread. On Linux that means a Hunspell dictionary must be
    /// installed at runtime, for example `hunspell-en-us`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidLocale`] when `locale` names no language,
    /// [`Error::DictionaryNotFound`] when Linux finds no Hunspell dictionary,
    /// and the other [`Error`] variants when no checker can be made.
    pub fn new(locale: &str) -> Result<Self, Error> {
        spellkit::Checker::with_locale(locale)
            .map(Self)
            .map_err(Error::from)
    }

    /// Returns the UTF-8 byte ranges of the words `text` does not spell.
    ///
    /// Ranges are half-open, in text order, and index into `text` itself.
    /// They are reported unfiltered: skipping URLs and the application's
    /// personal dictionary is the caller's job.
    #[must_use]
    pub fn check(&self, text: &str) -> Vec<Range<usize>> {
        self.0.check(text).map(|error| error.range()).collect()
    }

    /// Returns spelling suggestions for `word`, best first.
    #[must_use]
    pub fn suggest(&self, word: &str) -> Vec<String> {
        self.0.suggest(word)
    }

    /// Returns the locales the operating system can check, as it names them.
    ///
    /// On Linux these are the Hunspell dictionaries found in `DICPATH`, the
    /// XDG data directories, the system dictionary directories and Flatpak's
    /// `/app/share/hunspell`.
    #[must_use]
    pub fn available_locales() -> Vec<String> {
        spellkit::Checker::available_locales()
    }
}
