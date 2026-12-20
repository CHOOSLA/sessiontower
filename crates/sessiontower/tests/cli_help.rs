//! T098: `--help` follows the interface language; usage errors keep exit 2.

mod common;

use common::TestHome;

fn stdout(home: &TestHome, args: &[&str]) -> String {
    let out = home.command().args(args).assert().success();
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

#[test]
fn help_is_in_the_chosen_language() {
    let home = TestHome::new();
    let ko = stdout(&home, &["--lang", "ko", "--help"]);
    for text in [
        "사용법: ",
        "명령:",
        "옵션:",
        "최근 세션부터 보기",
        "도움말 보기",
    ] {
        assert!(ko.contains(text), "{text} in {ko}");
    }
    for english in ["Usage:", "Options:", "Print help", "possible values"] {
        assert!(!ko.contains(english), "{english} in {ko}");
    }

    // A command's help, through the flag and through `help`.
    let list = stdout(&home, &["--lang=ko", "list", "--help"]);
    assert!(list.contains("세션을 N개까지만"), "{list}");
    assert_eq!(stdout(&home, &["--lang", "ko", "help", "list"]), list);
    let integrate = stdout(&home, &["--lang", "ko", "integrate", "-h"]);
    assert!(integrate.contains("인수:") && integrate.contains("wezterm, tmux"));

    home.config("[ui]\nlanguage = \"ko\"\n");
    assert_eq!(stdout(&home, &["--help"]), ko, "the config chooses it too");
    let en = stdout(&home, &["--lang", "en", "--help"]);
    assert!(en.contains("Usage: ") && en.contains("Commands:") && en.contains("Print help"));
}

#[test]
fn usage_errors_and_the_version_are_unchanged() {
    let home = TestHome::new();
    home.command()
        .args(["--lang", "ko", "list", "--nope"])
        .assert()
        .code(2);
    home.command()
        .args(["--lang", "ko", "help", "nonsense"])
        .assert()
        .code(2);
    let version = stdout(&home, &["--lang", "ko", "--version"]);
    assert_eq!(
        version.trim(),
        format!("sessiontower {}", env!("CARGO_PKG_VERSION"))
    );
}
