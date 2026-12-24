use super::*;
use fluent_syntax::ast::{Expression, InlineExpression, Pattern, PatternElement};
use std::collections::BTreeSet;
use strum::IntoEnumIterator;

// Visit even variants that the sample arguments never select. Fail closed when
// a catalog starts using syntax for which the argument contract isn't defined.
fn variables<'a>(pattern: &Pattern<&'a str>) -> BTreeSet<&'a str> {
    let mut names = BTreeSet::new();
    for element in &pattern.elements {
        let PatternElement::Placeable { expression } = element else {
            continue;
        };
        let inline = match expression {
            Expression::Inline(value) => value,
            Expression::Select { selector, variants } => {
                for variant in variants {
                    names.extend(variables(&variant.value));
                }
                selector
            }
        };
        match inline {
            InlineExpression::VariableReference { id } => {
                names.insert(id.name);
            }
            InlineExpression::StringLiteral { .. } | InlineExpression::NumberLiteral { .. } => {}
            _ => panic!("unsupported catalog expression: {inline:?}"),
        }
    }
    names
}

#[test]
fn every_catalog_matches_the_typed_messages_without_fallback() {
    for locale in Locale::iter() {
        let bundle = locale.bundle().expect("valid catalog with unique keys");
        let resource = FluentResource::try_new(locale.source().to_owned()).unwrap();
        let mut keys = resource
            .entries()
            .filter_map(|entry| match entry {
                fluent_syntax::ast::Entry::Message(message) => Some(message.id.name),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut expected = Message::iter()
            .map(|message| message.id())
            .collect::<Vec<_>>();
        keys.sort_unstable();
        expected.sort_unstable();
        assert_eq!(keys, expected, "{locale:?}");
        for message in Message::iter() {
            // EnumIter defaults string fields to empty, including raw diagnostic text.
            let message = match message {
                Message::ConcurrencyFailure { .. } => Message::ConcurrencyFailure {
                    detail: "limit".into(),
                },
                Message::UpdatesDisabled { .. } => Message::UpdatesDisabled {
                    detail: "policy".into(),
                },
                Message::UpdateFailure { .. } => Message::UpdateFailure {
                    detail: "offline".into(),
                },
                other => other,
            };
            let entry = bundle.get_message(message.id()).unwrap();
            let args = message.arguments();
            assert_eq!(
                variables(entry.value().unwrap()),
                args.iter().map(|(name, _)| name).collect(),
                "{locale:?}: {}",
                message.id()
            );
            assert!(
                message
                    .format(bundle)
                    .is_some_and(|text| !text.trim().is_empty()),
                "{locale:?}: {}",
                message.id()
            );
        }
    }
}

#[test]
fn system_language_respects_priority_regions_and_manual_overrides() {
    for (tags, expected) in [
        (&["fr", "RU-ru", "en-US"][..], Locale::Russian),
        (&["en_GB", "ru"], Locale::English),
        (&["ru_RU.UTF-8"], Locale::Russian),
        (&["rust", "fr", "C"], Locale::English),
        (&[], Locale::English),
    ] {
        assert_eq!(
            Language::System.resolve(|| Locale::preferred(tags)),
            expected
        );
    }
    for locale in Locale::iter() {
        let fixed = Language::Fixed(locale);
        assert_eq!(fixed.resolve(|| panic!("unexpected OS query")), locale);
        assert_eq!(Language::from_persisted(Some(fixed.code())), fixed);
    }
    assert_eq!(Language::from_persisted(Some("system")), Language::System);
    assert_eq!(Language::default(), Language::System);
    assert_eq!(Language::from_persisted(None), Language::System);
    assert_eq!(
        Language::from_persisted(Some("unsupported")),
        Language::Fixed(Locale::English)
    );
    let russian = Language::System.resolve(|| Locale::preferred(["ru-RU"]));
    let english = Language::System.resolve(|| Locale::preferred(["fr-FR"]));
    assert_eq!(english.text(Message::NativeQuit), "Quit");
    if cfg!(feature = "localization-preview") {
        assert_eq!(russian.text(Message::Settings), "Настройки");
        assert_eq!(russian.text(Message::NativeQuit), "Завершить Frame");
    }
}

#[test]
fn english_recovery_labels_preserve_original_copy() {
    let labels = [
        (Message::RecoveryLoading, "Loading saved queue…"),
        (
            Message::RecoveryChecking,
            "Checking the previous workspace.",
        ),
        (Message::RecoveryTitle, "Restore prepared queue?"),
        (Message::RecoveryUnavailable, "Queue recovery unavailable"),
        (Message::Cancel, "Cancel"),
        (Message::RecoveryRestore, "Restore queue"),
        (Message::RecoveryDiscard, "Discard queue"),
        (Message::Later, "Later"),
        (Message::Continue, "Continue"),
        (Message::RecoveryClose, "Close recovery dialog"),
    ];
    for (message, english) in labels {
        assert_eq!(Locale::English.text(message), english);
    }
}

#[test]
fn recovery_uses_numeric_arguments_and_preserves_english_copy() {
    for (counts, form) in [
        (&[1, 21, 101][..], "подготовленный файл"),
        (&[2, 4, 22], "подготовленных файла"),
        (
            &[0, 5, 11, 12, 13, 14, 25, 111, 1000],
            "подготовленных файлов",
        ),
    ] {
        for &count in counts {
            let message = Message::RecoveryDescription { count };
            let files = if count == 1 { "file" } else { "files" };
            assert_eq!(
                Locale::English.text(&message),
                format!(
                    "{count} prepared {files} can be restored. Conversions will not start automatically. Later keeps this queue for the next start; new changes will not be saved for recovery."
                )
            );
            let russian = message.format(Locale::Russian.bundle().unwrap()).unwrap();
            assert!(
                russian.starts_with(&format!("Можно восстановить {count} {form}.")),
                "{russian}"
            );
        }
    }
}

#[test]
fn broken_translations_fall_back_to_complete_english_messages() {
    for source in [
        "recovery-title = Заголовок",
        "recovery-description = { $typo }",
        "recovery-description = {",
        "recovery-description = A\nrecovery-description = B",
    ] {
        let translation = Locale::Russian.load(source);
        let message = Message::RecoveryDescription { count: 2 };
        assert_eq!(
            Locale::resolve(translation.as_ref(), &message),
            Locale::English.text(message)
        );
    }
}

#[test]
fn incomplete_locale_requires_explicit_preview() {
    let expected = if cfg!(feature = "localization-preview") {
        "Восстановить подготовленную очередь?"
    } else {
        "Restore prepared queue?"
    };
    assert_eq!(
        Locale::from_persisted(Some("ru")).text(Message::RecoveryTitle),
        expected
    );
    for value in [None, Some("en"), Some("future")] {
        assert_eq!(Locale::from_persisted(value), Locale::English);
    }
}

#[test]
fn batch_summary_preserves_english_and_localizes_russian_plural_forms() {
    let en = Locale::English.bundle().unwrap();
    let ru = Locale::Russian.bundle().unwrap();
    for (count, english, russian) in [
        (0, "0 files; 2 skipped.", "0 файлов; пропущено 2."),
        (1, "1 file; 2 skipped.", "1 файл; пропущено 2."),
        (2, "2 files; 2 skipped.", "2 файла; пропущено 2."),
        (5, "5 files; 2 skipped.", "5 файлов; пропущено 2."),
        (11, "11 files; 2 skipped.", "11 файлов; пропущено 2."),
        (21, "21 files; 2 skipped.", "21 файл; пропущено 2."),
        (22, "22 files; 2 skipped.", "22 файла; пропущено 2."),
    ] {
        let message = Message::BatchSummary { count, skipped: 2 };
        assert_eq!(message.format(en).as_deref(), Some(english));
        assert_eq!(message.format(ru).as_deref(), Some(russian));
    }
}

#[test]
fn russian_number_sign_keeps_a_nonbreaking_space_before_track_numbers() {
    let bundle = Locale::Russian.bundle().unwrap();
    let cases = [
        (
            Message::AudioTrackIndex { index: "2".into() },
            "Дорожка №\u{00a0}2",
        ),
        (
            Message::AudioTrackReason {
                index: "2".into(),
                reason: "diagnostic".into(),
            },
            "Дорожка №\u{00a0}2: diagnostic",
        ),
        (
            Message::AudioTrackMetadataReason {
                index: "2".into(),
                reason: "diagnostic".into(),
            },
            "Аудиодорожка №\u{00a0}2: diagnostic",
        ),
        (
            Message::SubtitleRemoveExternal { index: "2".into() },
            "Удалить переключаемые субтитры №\u{00a0}2",
        ),
        (
            Message::SourceTrackNumber { index: "2".into() },
            "Дорожка №\u{00a0}2",
        ),
    ];
    for (message, expected) in cases {
        assert_eq!(message.format(bundle).unwrap(), expected);
    }
    assert!(
        Locale::Russian
            .source()
            .split('№')
            .skip(1)
            .all(|tail| tail.starts_with('\u{00a0}'))
    );
}
