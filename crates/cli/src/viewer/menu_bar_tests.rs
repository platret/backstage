use super::*;

fn bar(process: Instance) -> MenuBar {
    MenuBar {
        url: "http://127.0.0.1:8123/private/".into(),
        process,
        started_at: "1".into(),
    }
}

#[test]
fn a_menu_bar_runs_only_while_the_very_process_that_recorded_itself_does() {
    const PID: i32 = 4242;
    let me = nix::unistd::getuid().as_raw();
    let recorded = Instance::new(PID, [1, 2]);
    let live = |start, uid, zombie| Info {
        instance: Instance::new(PID, start),
        ppid: 1,
        pgid: PID,
        uid,
        ruid: uid,
        svuid: uid,
        zombie,
        stopped: false,
        name: "backstage".into(),
    };
    let output = tempfile::tempdir().unwrap();
    bar(recorded).save(output.path()).unwrap();
    let found = |info: Result<Option<Info>>| match described(output.path(), |pid| {
        assert_eq!(pid, PID);
        info
    }) {
        Presence::Alive(found) => {
            assert_eq!(found, bar(recorded));
            "alive".to_owned()
        }
        Presence::Absent => "absent".to_owned(),
        Presence::Unknown(error) => error.error,
    };

    for (case, info, expected) in [
        ("its process", Ok(Some(live([1, 2], me, false))), "alive"),
        ("no process", Ok(None), "absent"),
        (
            "a reused process ID",
            Ok(Some(live([1, 3], me, false))),
            "absent",
        ),
        (
            "an exited process",
            Ok(Some(live([1, 2], me, true))),
            "absent",
        ),
        (
            "another account's",
            Ok(Some(live([1, 2], me + 1, false))),
            "absent",
        ),
        (
            "an unreadable process",
            Err(Error::new(Code::State, "unreadable")),
            "Backstage could not tell whether the menu bar runs",
        ),
    ] {
        assert_eq!(found(info), expected, "{case}");
    }
}

#[test]
fn the_record_of_a_menu_bar_that_was_killed_names_none_whoever_holds_its_port() {
    let mut killed = backstage_core::spawn::spawn(
        std::process::Command::new("/bin/cat").stdin(std::process::Stdio::piped()),
    )
    .unwrap();
    let process = process::info(killed.id().try_into().unwrap())
        .unwrap()
        .unwrap()
        .instance;
    let output = tempfile::tempdir().unwrap();
    bar(process).save(output.path()).unwrap();
    assert!(matches!(menu_bar(output.path()), Presence::Alive(_)));
    killed.kill().unwrap();
    killed.wait().unwrap();

    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut left = bar(process);
    left.url = format!("http://{}/private/", port.local_addr().unwrap());
    left.save(output.path()).unwrap();
    assert!(matches!(menu_bar(output.path()), Presence::Absent));
}

#[test]
fn a_record_that_says_nothing_certain_is_unknown_and_none_is_absent() {
    let output = tempfile::tempdir().unwrap();
    let look = || described(output.path(), |_| panic!("no process is named"));
    assert!(matches!(look(), Presence::Absent));

    let path = output.path().join(MENUBAR_RECORD);
    for torn in [
        "",
        r#"{"url":"#,
        r#"{"url":"http://127.0.0.1:8123/private/"}"#,
        r#"{"url":"http://elsewhere/","process":{"pid":7,"start":[1,2]},"startedAt":"1"}"#,
    ] {
        std::fs::write(&path, torn).unwrap();
        let Presence::Unknown(error) = look() else {
            panic!("{torn}");
        };
        assert_eq!(error.code, Code::Menubar);
        assert!(error.error.contains("can't be read"), "{}", error.error);
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(matches!(look(), Presence::Unknown(_)), "not a file");
}

#[test]
fn a_menu_bar_forgets_only_its_own_record() {
    let output = tempfile::tempdir().unwrap();
    let mine = MenuBar::here("http://127.0.0.1:8123/private/").unwrap();
    mine.save(output.path()).unwrap();
    bar(mine.process).forget(output.path());
    assert_eq!(menu_bar(output.path()).alive(), Some(mine.clone()));
    mine.forget(output.path());
    assert!(matches!(menu_bar(output.path()), Presence::Absent));
}
