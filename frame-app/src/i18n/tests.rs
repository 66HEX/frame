use super::*;

#[test]
fn catalogs_resolve_every_label_without_fallback() {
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
    for locale in [Locale::English, Locale::Russian] {
        assert_eq!(Locale::from_persisted(Some(locale.code())), locale);
        let bundle = locale.bundle().expect("valid catalog with unique keys");
        for (message, english) in labels {
            let value = message
                .format(bundle)
                .unwrap_or_else(|| panic!("unresolved {}", message.id()));
            assert!(!value.trim().is_empty());
            if locale == Locale::English {
                assert_eq!(value, english);
            }
        }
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
                Locale::English.text(message),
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
            Locale::resolve(translation.as_ref(), message),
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
