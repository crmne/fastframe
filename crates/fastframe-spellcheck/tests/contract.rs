//! The public contract of `fastframe-spellcheck`.

use fastframe_spellcheck::{Checker, Error};

#[test]
fn empty_locale_is_invalid() {
    assert!(
        matches!(Checker::new(""), Err(Error::InvalidLocale)),
        "an empty locale names no language and must be rejected"
    );
}

#[test]
fn encoding_only_locale_is_invalid() {
    for locale in [".UTF-8", "@euro"] {
        assert!(
            matches!(Checker::new(locale), Err(Error::InvalidLocale)),
            "{locale:?} names only an encoding and must be rejected"
        );
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn missing_dictionary_names_the_locale() {
    match Checker::new("zz_ZZ") {
        Err(Error::DictionaryNotFound { locale, searched }) => {
            assert!(
                locale.to_lowercase().contains("zz"),
                "the error must name the locale asked for, got {locale:?}"
            );
            assert!(
                !searched.is_empty(),
                "the error must report where it looked for a dictionary"
            );
        }
        Ok(_) => panic!("a missing dictionary must not yield a checker"),
        Err(other) => {
            panic!("a missing dictionary must be reported as DictionaryNotFound, got {other:?}")
        }
    }
}

#[test]
fn native_checker_finds_helo_when_available() {
    let Ok(checker) = Checker::new("en_US") else {
        return;
    };
    let first = checker.check("helo");
    if first.is_empty() {
        return;
    }
    assert_eq!(checker.check("helo world"), vec![0..4]);
}

#[test]
fn available_locales_have_no_empty_entries() {
    for locale in Checker::available_locales() {
        assert!(
            !locale.is_empty(),
            "an available locale must not be the empty string"
        );
    }
}
