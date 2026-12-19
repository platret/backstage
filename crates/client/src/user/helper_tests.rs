use super::*;

#[test]
fn only_a_change_nobody_carries_out_any_more_is_an_unknown_outcome() {
    let directory = tempfile::tempdir().unwrap();
    let uid = 60001;
    let controller = Controller::at(uid, directory.path());
    let state = || read(&controller, uid, Answer::Silent).state();
    assert_eq!(state(), State::NotChosen);

    let claim = controller.quarantine().unwrap();
    assert_eq!(state(), State::NotChosen, "its writer still runs");
    drop(claim);
    assert_eq!(state(), State::UnknownOutcome);
}

#[test]
fn a_helper_whose_account_is_gone_was_not_chosen_and_says_why_only_when_silent() {
    let directory = tempfile::tempdir().unwrap();
    let controller = Controller::at(60001, directory.path());
    for (answer, absence) in [
        (Answer::Silent, Some(Absence::Missing)),
        (Answer::Unreachable, None),
    ] {
        let look = read(&controller, 60001, answer);
        assert_eq!(look.facts.setup, Setup::NotChosen);
        assert_eq!(look.absence, absence);
    }
}

#[test]
fn a_receipt_counts_only_for_the_request_it_was_written_for() {
    let directory = tempfile::tempdir().unwrap();
    let receipt = directory.path().join("receipt.json");
    let request = Pairing {
        ticket: "a".into(),
        controller_uid: 501,
        controller_name: "person".into(),
        helper_uid: 60001,
        helper_name: "helper".into(),
        helper_identity: backstage_daemon::identity::Identity {
            uid: 60001,
            name: "helper".into(),
            generated_uid: "6DB4B7AF-BE3C-486C-BD46-1B4558946919".into(),
        },
    };
    assert!(!handed_over(&receipt, &request));
    fs::write(&receipt, serde_json::to_vec(&request).unwrap()).unwrap();
    assert!(handed_over(&receipt, &request));
    let later = Pairing {
        ticket: "b".into(),
        ..request
    };
    assert!(!handed_over(&receipt, &later));
}
