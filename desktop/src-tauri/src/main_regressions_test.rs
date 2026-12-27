//! Regression tests for the app's start.
use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gtm-reg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

/// What the start does with the keys (main: `key_state`, then `fill_keys` only when it says Ok), and the screen.
fn start_keys(dir: &std::path::Path, refused: bool) -> (Keys, Option<Screen>) {
    let s = read_secrets(dir);
    let state = key_state(dir, &s, refused);
    let screen = match state {
        Keys::Ok => {
            fill_keys(dir, s).expect("keys saved");
            None
        }
        Keys::Locked => Some(Screen::keys_locked()),
        Keys::Missing => Some(Screen::keys_missing("No saved key for this data folder.")),
    };
    (state, screen)
}

// stuck on start, then an error: the build couldn't read the keychain, made new keys, and the database refused
// them; the screen blamed "click Always Allow". An existing data folder with an empty (or refusing) keychain must get
// the reconnect screen, no new key file, and an untouched database.
#[test]
fn existing_data_and_no_keys_shows_reconnect_and_makes_no_new_keys() {
    let d = temp("r3");
    std::fs::create_dir_all(d.join("postgres")).expect("db dir");
    std::fs::write(d.join("postgres/PG_VERSION"), "17\n").expect("db");
    std::fs::write(d.join("postgres/postgresql.conf"), "port = 5999\n").expect("db");
    let db_before = std::fs::read(d.join("postgres/postgresql.conf")).expect("db");

    // The keychain had nothing for this folder (a new Mac from Time Machine, a keychain reset).
    let (state, screen) = start_keys(&d, false);
    assert_eq!(
        state,
        Keys::Missing,
        "new keys would be made over existing data"
    );
    let screen = screen.expect("a screen");
    assert_eq!(screen.title, "Your saved sign-ins need reconnecting");
    assert!(
        !screen.text.contains("Always Allow"),
        "the reconnect screen blames the keychain prompt"
    );
    let acts: Vec<&str> = screen.actions.iter().map(|(a, _)| *a).collect();
    assert!(
        acts.contains(&"reconnect") && acts.contains(&"restore"),
        "{acts:?}"
    );
    assert!(
        !d.join("local-secrets.json").exists(),
        "a new key file was made over existing data"
    );
    assert!(keys::get(&d, "secrets").is_none(), "new keys were saved");
    assert_eq!(
        std::fs::read(d.join("postgres/postgresql.conf")).expect("db"),
        db_before,
        "the database was touched"
    );

    // The keychain refused: nothing is made either, and the screen says it couldn't read the keys.
    let (state, _) = start_keys(&d, true);
    assert_eq!(state, Keys::Locked);
    assert!(!d.join("local-secrets.json").exists());

    // A brand-new install still gets its keys.
    let fresh = temp("r3-fresh");
    let (state, screen) = start_keys(&fresh, false);
    assert_eq!(state, Keys::Ok);
    assert!(screen.is_none());
    assert!(
        read_secrets(&fresh)["DB_PASSWORD"]
            .as_str()
            .is_some_and(|p| !p.is_empty())
    );
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&fresh);
}

// Mac-only words on Windows ("click Always Allow", "your Mac"), and no Intel Mac build. Recover screens built for
// another system never name the Mac's keychain; the release builds an Intel or universal Mac app.
#[test]
#[ignore = "open: recover.rs:95/110 say \"your Mac … Always Allow\" on every system; release.yml builds aarch64-apple-darwin only"]
fn no_mac_words_off_the_mac_and_an_intel_mac_build() {
    use crate::upgrade::Problem;
    let all = [
        Screen::start_failed("x"),
        Screen::folder_busy("x"),
        Screen::keys_missing("x"),
        Screen::keys_locked(),
        Screen::restore_unfinished("x"),
        Screen::from_upgrade(&Problem::Newer),
        Screen::from_upgrade(&Problem::BackupFailed("disk".into())),
    ];
    if !cfg!(target_os = "macos") {
        for s in &all {
            let words = format!("{} {}", s.title, s.text);
            for bad in ["Mac", "Always Allow", "⌘"] {
                assert!(
                    !words.contains(bad),
                    "{} says {bad:?} on this system",
                    s.kind
                );
            }
        }
    }
    let release = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.github/workflows/release.yml"),
    )
    .expect("release.yml");
    assert!(
        release.contains("x86_64-apple-darwin") || release.contains("universal-apple-darwin"),
        "the release builds no Intel or universal Mac app"
    );
}
