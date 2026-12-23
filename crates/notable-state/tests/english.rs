//! Mensajes en inglés. Va en un archivo aparte porque el idioma es global del proceso y las demás
//! pruebas esperan español.

use notable_api::{Change, FactorSettings, Mode, RulesSettings, SyncStatus, format_grade};
use notable_i18n::{Lang, set_lang};
use notable_state::Data;

#[test]
fn everything_shown_is_in_english() {
    set_lang(Lang::En);
    let dir = std::env::temp_dir().join(format!("notable-english-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut data = Data::open(&dir.join("notable.db")).unwrap();

    let course = data.create(None, "Calculus").unwrap();
    let first = data.create(Some(&course), "Exam 1").unwrap();
    let second = data.create(Some(&course), "Exam 2").unwrap();
    let lab = data.create(Some(&course), "Lab").unwrap();
    data.set_grade(&first, Some(5.5)).unwrap();
    data.set_grade(&lab, Some(7.0)).unwrap();
    data.update(&course, Change::Target(Some(5.0))).unwrap();
    data.update(
        &lab,
        Change::Rules(RulesSettings {
            factor: Some(FactorSettings::default()),
            ..Default::default()
        }),
    )
    .unwrap();
    data.update(&course, Change::Mode(Mode::Weighted)).unwrap();
    data.update(&second, Change::Weight(Some(40.0))).unwrap();

    let screen = data.screen(Some(&course)).unwrap();
    let details = screen.details.unwrap();
    assert_eq!(details.warnings, ["Weights add up to 90%, not 100%."]);
    let goal = details.goal.unwrap();
    assert!(goal.title.starts_with("You need "), "{}", goal.title);
    assert_eq!(goal.detail, "in Exam 2");
    assert_eq!(screen.children[0].display, "5.5");
    let lab = &screen.children[2];
    assert_eq!(lab.badges, ["Factor 0.9 to 1.1"]);
    assert_eq!(lab.effect.as_deref(), Some("Multiplies the grade by 1.1"));
    assert!(!lab.excluded);

    assert_eq!(format_grade(4.5, 1), "4.5");
    assert_eq!(data.destinations(&course).unwrap()[0].name, "Home");
    assert_eq!(
        data.rename(&course, " ").unwrap_err(),
        "the name cannot be empty"
    );
    assert!(
        data.account(SyncStatus::SignedOut, "", 0)
            .unwrap()
            .message
            .starts_with("No account")
    );
    assert_eq!(
        data.import_backup("{}").unwrap_err().split(':').next(),
        Some("could not import")
    );
    drop(data);
    let _ = std::fs::remove_dir_all(dir);
}
