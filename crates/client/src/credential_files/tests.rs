use super::*;
use std::path::PathBuf;

const HOME: &str = "/Users/person";

fn found(path: &str) -> Option<Store> {
    let (end, _) = steps(Path::new(path)).pop()?;
    store(&end, Some(Path::new(HOME)))
}

fn refused(path: &str) -> Error {
    refuse_in([Path::new(path)], Some(Path::new(HOME))).unwrap_err()
}

#[test]
fn every_kind_of_store_is_refused() {
    for path in [
        "/Users/person/Library/Keychains/login.keychain-db",
        "/Users/person/Library/Application Support/Google/Chrome/Default",
        "/Users/person/Library/Application Support/Google/Chrome Beta/Default/Preferences",
        "/Users/person/Library/Application Support/Chromium/Default",
        "/Users/person/Library/Application Support/BraveSoftware/Brave-Browser",
        "/Users/person/Library/Application Support/Microsoft Edge Dev/Default",
        "/Users/person/Library/Application Support/Arc/User Data/Default",
        "/Users/person/Library/Application Support/Vivaldi/Default",
        "/Users/person/Library/Application Support/com.operasoftware.OperaGX",
        "/Users/person/Library/Application Support/Firefox/Profiles/abc.default",
        "/Users/person/Library/Cookies/Cookies.binarycookies",
        "/Users/person/Library/Safari/History.db",
        "/Users/person/Library/Containers/com.apple.Safari/Data",
        "/Users/person/Library/Application Support/Slack/storage",
        "/Users/person/Library/Containers/com.tinyspeck.slackmacgap/Data",
        "/Users/person/Library/Application Support/discord/Local Storage",
        "/Users/person/.ssh/id_ed25519",
        "/Users/person/.ssh",
        "/Users/person/.gnupg/private-keys-v1.d",
        "/Users/person/.aws/credentials",
        "/Users/person/.config/gh/hosts.yml",
        "/Users/person/.netrc",
        "/Users/person/.docker/config.json",
        "/tmp/copy/Cookies",
        "/tmp/copy/Login Data",
        "/tmp/copy/Web Data",
        "/tmp/copy/cookies.sqlite",
        "/tmp/copy/logins.json",
        "/tmp/copy/key4.db",
        "/tmp/copy/cert9.db",
        "/tmp/copy/work.keychain",
        "/Volumes/Backup/login.keychain-db",
        "/Users/person/dev/app/.env",
        "/Users/person/dev/app/.env.local",
        "/Users/person/dev/app/.env.production",
        "/Users/person/dev/app/.npmrc",
    ] {
        assert!(found(path).is_some(), "{path} was not refused");
    }
}

#[test]
fn names_that_only_look_like_a_store_pass() {
    for path in [
        "/tmp/copy/my-cookies.sqlite.txt",
        "/tmp/copy/Cookies-test",
        "/Users/person/dev/app/.env.example",
        "/Users/person/dev/app/.env.sample",
        "/Users/person/dev/app/.env.template",
        "/Users/person/dev/app/environment.json",
        "/Users/person/.ssh/known_hosts",
        "/Users/person/.ssh/known_hosts.old",
        "/Users/person/.ssh/config",
        "/Users/person/.aws/config",
        "/Users/person/Library/Application Support/Google/Drive",
        "/Users/person/Library/Application Support/Firefox/Crash Reports",
        "/Users/other/.ssh/config",
    ] {
        assert_eq!(found(path), None, "{path} was refused");
    }
}

#[test]
fn names_are_compared_as_the_macs_disks_compare_them_ignoring_case() {
    assert!(found("/users/PERSON/library/keychains/login.keychain-db").is_some());
    assert!(found("/Users/person/Library/Application Support/google/chrome/Default").is_some());
    assert!(found("/tmp/COOKIES.SQLITE").is_some());
    assert!(found("/tmp/.ENV").is_some());
}

#[test]
fn a_folder_that_holds_a_store_is_refused_as_holding_it() {
    for path in [
        "/Users/person/Library",
        "/Users/person/Library/Application Support",
        "/Users/person/Library/Application Support/Google",
        "/Users/person/.config/gh",
        "/Users/person",
        "/Users",
        "/",
    ] {
        let found = found(path).unwrap_or_else(|| panic!("{path} was not refused"));
        assert!(found.within, "{path} is a folder holding a store");
    }
    assert_eq!(
        found("/Users/person/dev"),
        None,
        "a project folder holds no known folder"
    );
}

#[test]
fn a_symlink_to_a_store_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let store = folder.path().join("cookies.sqlite");
    fs::write(&store, b"").unwrap();
    let link = folder.path().join("innocent.txt");
    std::os::unix::fs::symlink(&store, &link).unwrap();
    let error = refuse_in([link.as_path()], None).unwrap_err();
    assert_eq!(error.code, Code::Credentials);
}

#[test]
fn a_path_that_does_not_exist_is_checked_as_written_and_otherwise_passes() {
    assert!(refuse_in([Path::new("/nowhere/.env")], None).is_err());
    assert!(refuse_in([Path::new("/nowhere/notes.txt")], None).is_ok());
}

#[test]
fn the_first_store_among_several_paths_is_refused() {
    let paths = [
        PathBuf::from("/tmp/notes.txt"),
        PathBuf::from("/tmp/.npmrc"),
    ];
    let error = refuse_in(paths.iter().map(PathBuf::as_path), None).unwrap_err();
    assert!(error.error.contains(".npmrc"));
}

#[test]
fn refusals_say_what_the_store_is_and_never_the_home_folder() {
    let cases = [
        (
            "/Users/person/Library/Application Support/Firefox/Profiles/x/cookies.sqlite",
            "Backstage won't copy Firefox's cookies.sqlite into the helper: it holds your sign-ins",
        ),
        (
            "/Users/person/dev/app/.env",
            "Backstage won't copy .env into the helper: it often holds passwords and tokens",
        ),
        (
            "/Users/person/Library/Application Support/Google/Chrome/Default",
            "Backstage won't copy Default into the helper: it is part of Chrome's profiles, which holds your sign-ins",
        ),
        (
            "/Users/person/Library",
            "Backstage won't copy Library into the helper: it holds your keychains, with your sign-ins",
        ),
        (
            "/Users/person/Library/Keychains/login.keychain-db",
            "Backstage won't copy the keychain login.keychain-db into the helper: it holds your sign-ins",
        ),
    ];
    for (path, said) in cases {
        let error = refused(path);
        assert_eq!(error.code, Code::Credentials);
        assert_eq!(error.error, said);
    }
}

#[test]
fn a_store_folder_linked_to_another_place_is_still_refused_there() {
    let (_root, home, elsewhere) =
        linked_home("Library/Application Support/Google/Chrome", "Preferences");
    let selected = elsewhere.join("Preferences");
    let error = refuse_in([selected.as_path()], Some(&home)).unwrap_err();
    assert_eq!(error.code, Code::Credentials);
}

/// A home folder whose `rel` folder is a link to `outside`, which holds `file`.
fn linked_home(rel: &str, file: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let outside = root.path().join("volume/moved");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join(file), b"").unwrap();
    let shown = home.join(rel);
    fs::create_dir_all(shown.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&outside, &shown).unwrap();
    (root, home, outside)
}

#[test]
fn a_folder_above_a_store_linked_to_another_place_is_refused_as_holding_it() {
    let (root, home, _) = linked_home(
        "Library/Application Support/Firefox/Profiles",
        "logins.json.bak",
    );
    let error = refuse_in([root.path().join("volume").as_path()], Some(&home)).unwrap_err();
    assert_eq!(error.code, Code::Credentials);
    assert!(
        error.error.contains("Firefox's profiles"),
        "{}",
        error.error
    );
}

#[test]
fn a_link_named_like_a_store_is_refused_whatever_it_leads_to() {
    let folder = tempfile::tempdir().unwrap();
    let settings = folder.path().join("settings");
    fs::write(&settings, b"").unwrap();
    let link = folder.path().join(".env");
    std::os::unix::fs::symlink(&settings, &link).unwrap();
    assert!(refuse_in([link.as_path()], None).is_err());
}

#[test]
fn a_path_through_dot_dot_is_judged_by_where_it_leads() {
    assert_eq!(found("/Users/person/.ssh/../notes.txt"), None);
    assert!(found("/Users/person/dev/../.ssh/id_ed25519").is_some());
    assert!(found("/Users/person/./.aws/credentials").is_some());
}

#[test]
fn the_folder_this_runs_in_and_its_parent_are_judged_where_they_are() {
    // The tests run in their crate's folder, which holds no store, under no home of this test.
    let home = Path::new("/Users/nobody-here");
    for given in [".", "./", ".."] {
        assert!(
            refuse_in([Path::new(given)], Some(home)).is_ok(),
            "{given} was refused"
        );
    }
}

#[test]
fn a_dot_dot_after_a_link_is_judged_where_the_link_leads() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let deep = root.path().join("project/deep");
    fs::create_dir_all(&deep).unwrap();
    fs::create_dir_all(root.path().join("project/Library/Mail")).unwrap();
    fs::write(root.path().join("project/Library/Mail/notes.txt"), b"").unwrap();
    fs::create_dir_all(&home).unwrap();
    // A relative link: it leads on from the folder it sits in.
    std::os::unix::fs::symlink("../project/deep", home.join("alias")).unwrap();
    let through = home.join("alias/../Library/Mail/notes.txt");
    assert!(
        refuse_in([through.as_path()], Some(&home)).is_ok(),
        "judged as the home's own Library/Mail"
    );
    let named = home.join("alias/../Library/Mail/.env");
    fs::write(root.path().join("project/Library/Mail/.env"), b"").unwrap();
    assert!(
        refuse_in([named.as_path()], Some(&home)).is_err(),
        "its own name still counts"
    );
}

#[test]
fn a_linked_key_reached_through_dot_dot_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    fs::create_dir_all(home.join(".ssh")).unwrap();
    fs::create_dir_all(home.join("dev")).unwrap();
    let key = root.path().join("volume/key");
    fs::create_dir_all(key.parent().unwrap()).unwrap();
    fs::write(&key, b"").unwrap();
    std::os::unix::fs::symlink(&key, home.join(".ssh/id_ed25519")).unwrap();
    let through = home.join("dev/../.ssh/id_ed25519");
    assert!(refuse_in([through.as_path()], Some(&home)).is_err());
}

#[test]
fn a_linked_key_reached_through_a_folder_alias_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    fs::create_dir_all(home.join(".ssh")).unwrap();
    let key = root.path().join("volume/key");
    fs::create_dir_all(key.parent().unwrap()).unwrap();
    fs::write(&key, b"").unwrap();
    std::os::unix::fs::symlink(&key, home.join(".ssh/id_ed25519")).unwrap();
    std::os::unix::fs::symlink(home.join(".ssh"), home.join("alias")).unwrap();
    assert!(refuse_in([home.join("alias/id_ed25519").as_path()], Some(&home)).is_err());
}

#[test]
fn a_linked_key_in_a_moved_ssh_folder_reached_through_an_alias_is_refused() {
    let (root, home, outside) = linked_home(".ssh", "config");
    let key = root.path().join("keys/key");
    fs::create_dir_all(key.parent().unwrap()).unwrap();
    fs::write(&key, b"").unwrap();
    std::os::unix::fs::symlink(&key, outside.join("id_ed25519")).unwrap();
    std::os::unix::fs::symlink(&outside, root.path().join("alias")).unwrap();
    assert!(
        refuse_in(
            [root.path().join("alias/id_ed25519").as_path()],
            Some(&home)
        )
        .is_err()
    );
    assert!(refuse_in([root.path().join("alias/config").as_path()], Some(&home)).is_ok());
}

#[test]
fn the_home_through_the_systems_data_volume_is_the_home() {
    assert!(found_through_homes(
        "/System/Volumes/Data/Users/person/.ssh/id_ed25519"
    ));
    assert!(found_through_homes(
        "/System/Volumes/Data/Users/person/Library/Keychains/login.keychain-db"
    ));
    assert!(!found_through_homes(
        "/System/Volumes/Data/Users/person/dev/notes.txt"
    ));
}

/// Whether `path` is refused with `/Users/person` as the home, every path of it included.
fn found_through_homes(path: &str) -> bool {
    refuse_in([Path::new(path)], Some(Path::new(HOME))).is_err()
}

#[test]
fn a_key_behind_a_second_link_inside_a_linked_ssh_folder_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    fs::create_dir_all(home.join(".ssh")).unwrap();
    let secrets = root.path().join("volume/secrets");
    fs::create_dir_all(&secrets).unwrap();
    fs::write(secrets.join("private-key"), b"").unwrap();
    std::os::unix::fs::symlink(&secrets, home.join(".ssh/keys")).unwrap();
    std::os::unix::fs::symlink(home.join(".ssh"), home.join("alias")).unwrap();
    let through = home.join("alias/keys/private-key");
    assert!(refuse_in([through.as_path()], Some(&home)).is_err());
}

#[test]
fn a_walk_that_ends_at_the_root_or_after_a_last_dot_dot_is_judged_where_it_ends() {
    let root = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(root.path()).unwrap().join("home");
    fs::create_dir_all(home.join("dev")).unwrap();
    assert!(
        refuse_in([Path::new("/")], Some(&home)).is_err(),
        "the root holds every home"
    );
    let back = home.join("dev/..");
    assert!(
        refuse_in([back.as_path()], Some(&home)).is_err(),
        "it ends at the home folder"
    );
}

#[test]
fn a_linked_ssh_folder_named_as_usual_keeps_its_files_that_hold_no_key() {
    let (_root, home, outside) = linked_home(".ssh", "config");
    fs::write(outside.join("known_hosts"), b"").unwrap();
    fs::write(outside.join("id_ed25519"), b"").unwrap();
    for allowed in ["config", "known_hosts"] {
        let selected = home.join(".ssh").join(allowed);
        assert!(
            refuse_in([selected.as_path()], Some(&home)).is_ok(),
            "{allowed} was refused"
        );
    }
    let key = home.join(".ssh/id_ed25519");
    assert!(refuse_in([key.as_path()], Some(&home)).is_err());
}

#[test]
fn a_moved_store_folder_named_through_the_data_volume_is_refused() {
    let (_root, home, outside) = linked_home(".ssh", "config");
    fs::write(outside.join("id_ed25519"), b"").unwrap();
    let real = fs::canonicalize(&outside).unwrap();
    let aliased = Path::new(DATA)
        .join(real.strip_prefix("/").unwrap())
        .join("id_ed25519");
    // Only where the data volume shows this folder too, as it does for the temporary folders.
    if aliased.exists() {
        assert!(refuse_in([aliased.as_path()], Some(&home)).is_err());
    }
    assert!(
        relocated(&home)
            .iter()
            .any(|(name, _, _)| name.starts_with(DATA))
    );
}

#[test]
fn a_store_folder_linked_through_the_data_volume_is_refused_by_its_plain_spelling() {
    let root = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(root.path()).unwrap();
    let home = real.join("home");
    let keys = real.join("keys");
    fs::create_dir_all(&keys).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(keys.join("id_ed25519"), b"").unwrap();
    let through_data = Path::new(DATA).join(keys.strip_prefix("/").unwrap());
    // Only where the data volume shows this folder too, as it does for the temporary folders.
    if !through_data.exists() {
        return;
    }
    std::os::unix::fs::symlink(&through_data, home.join(".ssh")).unwrap();
    assert!(refuse_in([keys.join("id_ed25519").as_path()], Some(&home)).is_err());
}

#[test]
fn a_linked_store_folder_whose_parent_cannot_be_listed_is_still_refused_where_it_leads() {
    use std::os::unix::fs::PermissionsExt;
    let (_root, home, _) = linked_home("Library/Application Support/Google/Chrome", "Preferences");
    let google = home.join("Library/Application Support/Google");
    // Can be passed through, not listed.
    fs::set_permissions(&google, fs::Permissions::from_mode(0o311)).unwrap();
    let through = google.join("Chrome/Preferences");
    let refused = refuse_in([through.as_path()], Some(&home)).is_err();
    fs::set_permissions(&google, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(refused);
}

#[test]
fn a_store_behind_a_linked_library_and_an_unlistable_folder_is_refused_by_its_path_as_written() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let library = root.path().join("elsewhere/Library");
    let google = library.join("Application Support/Google");
    fs::create_dir_all(&google).unwrap();
    let profile = root.path().join("profile");
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("Preferences"), b"{}").unwrap();
    std::os::unix::fs::symlink(&profile, google.join("Chrome")).unwrap();
    std::os::unix::fs::symlink(&library, home.join("Library")).unwrap();
    fs::set_permissions(&google, fs::Permissions::from_mode(0o311)).unwrap();
    fs::create_dir_all(home.join("dev")).unwrap();
    let selected = home.join("Library/Application Support/Google/Chrome/Preferences");
    let through_dev = home.join("dev/../Library/Application Support/Google/Chrome/Preferences");
    let refused =
        [selected, through_dev].map(|path| refuse_in([path.as_path()], Some(&home)).is_err());
    fs::set_permissions(&google, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(refused, [true, true]);
}

#[test]
fn a_recorded_choice_to_copy_sign_ins_no_longer_counts() {
    let home = tempfile::tempdir().unwrap();
    let kept = home.path().join("Library/Application Support/Backstage");
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("sign-in-copies"), b"allowed\n").unwrap();
    let key = home.path().join(".ssh/id_ed25519");
    let refused = refuse_in([key.as_path()], Some(home.path())).unwrap_err();
    assert_eq!(refused.code, Code::Credentials);
}

#[test]
fn common_credential_files_are_refused() {
    let stores: &[(&str, &[&str])] = &[
        (
            "SSH keys outside ~/.ssh",
            &[
                "Desktop/id_rsa",
                "Desktop/id_ed25519",
                "Desktop/id_ecdsa",
                "Desktop/aws-server.pem",
                "dotfiles/.ssh/id_ed25519",
            ],
        ),
        (
            "environment files by another name",
            &[
                "dev/app/.envrc",
                "dev/app/prod.env",
                "dev/app/.env-local",
                "dev/app/.dev.vars",
            ],
        ),
        (
            "git and code hosts",
            &[
                ".git-credentials",
                ".config/git/credentials",
                ".config/hub",
                ".config/glab-cli/config.yml",
                ".config/github-copilot/apps.json",
            ],
        ),
        (
            "package registries",
            &[
                ".pypirc",
                ".cargo/credentials.toml",
                ".gem/credentials",
                ".m2/settings.xml",
                ".composer/auth.json",
                ".yarnrc.yml",
            ],
        ),
        (
            "clouds, clusters and databases",
            &[
                ".kube/config",
                ".config/gcloud/credentials.db",
                ".config/gcloud/application_default_credentials.json",
                ".azure/msal_token_cache.json",
                ".aws/sso/cache/token.json",
                ".aws/cli/cache/session.json",
                ".pgpass",
                ".my.cnf",
                ".terraform.d/credentials.tfrc.json",
                ".vault-token",
                ".config/rclone/rclone.conf",
            ],
        ),
        (
            "agents' own sign-ins",
            &[
                ".claude/.credentials.json",
                ".claude.json",
                ".codex/auth.json",
                ".local/share/opencode/auth.json",
                ".gemini/oauth_creds.json",
                "Library/Application Support/Claude",
                "Library/Application Support/Cursor/User/globalStorage/state.vscdb",
                "Library/Application Support/Code/User/globalStorage/state.vscdb",
            ],
        ),
        (
            "browsers not listed",
            &[
                "Library/Application Support/Orion/Defaults",
                "Library/Application Support/zen/Profiles/x.default",
                "Library/Application Support/Comet/Default",
                "Library/Application Support/Dia/User Data/Default",
                "Library/Application Support/librewolf/Profiles/x.default",
                "Library/Application Support/Waterfox/Profiles/x.default",
                "Library/Application Support/TorBrowser-Data/Browser/x.default",
            ],
        ),
        (
            "browser store files by another name",
            &[
                "copy/cookies.sqlite-wal",
                "copy/Cookies-journal",
                "copy/Cookies.binarycookies",
                "copy/Login Data For Account",
                "copy/Local Storage/leveldb",
                "copy/Session Storage",
            ],
        ),
        (
            "password managers",
            &[
                "Library/Group Containers/2BUA8C4S2C.com.1password",
                "Library/Application Support/Bitwarden/data.json",
                "Documents/Passwords.kdbx",
                ".password-store",
            ],
        ),
        (
            "mail and messengers",
            &[
                "Library/Messages/chat.db",
                "Library/Mail",
                "Library/Application Support/Signal",
                "Library/Group Containers/6N38VWS5BX.ru.keepcoder.Telegram",
                "Library/Group Containers/group.net.whatsapp.WhatsApp.shared",
                "Library/Containers/com.microsoft.teams2",
            ],
        ),
        (
            "listed stores away from the home root",
            &[
                "dotfiles/.netrc",
                "dotfiles/.aws/credentials",
                "dotfiles/.docker/config.json",
                "dotfiles/.config/gh/hosts.yml",
                "dotfiles/.gnupg/private-keys-v1.d",
            ],
        ),
    ];
    let missed: Vec<String> = stores
        .iter()
        .flat_map(|(kind, paths)| paths.iter().map(move |path| (kind, path)))
        .filter(|(_, path)| {
            let path = Path::new(HOME).join(path);
            refuse_in([path.as_path()], Some(Path::new(HOME))).is_ok()
        })
        .map(|(kind, path)| format!("{kind}: {path}"))
        .collect();
    let listed: usize = stores.iter().map(|(_, paths)| paths.len()).sum();
    assert!(
        missed.is_empty(),
        "{} of {listed} pass unrefused:\n{}",
        missed.len(),
        missed.join("\n")
    );
}

const KEY: &str = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmU\n";

fn sqlite(schema: &str) -> Vec<u8> {
    [
        b"SQLite format 3\0".as_slice(),
        &[0; 200],
        schema.as_bytes(),
    ]
    .concat()
}

#[test]
fn a_file_is_refused_by_what_it_holds_whatever_its_name() {
    let cookies = sqlite("CREATE TABLE moz_cookies (id INTEGER)");
    let logins = sqlite("CREATE TABLE logins (origin_url VARCHAR)");
    let notes = sqlite("CREATE TABLE notes (id INTEGER)");
    let account = format!("{{\"private_key\": \"{}\"}}", KEY.replace('\n', "\\n"));
    let certificate = "-----BEGIN CERTIFICATE-----\nMIIDdzCCAl+gAwIBAgIEbGVkZ2Vy\n";
    let large = [KEY.as_bytes(), &vec![b'a'; contents::SMALL as usize]].concat();
    let large_keychain = [b"kych".as_slice(), &vec![0; contents::SMALL as usize]].concat();
    for (name, bytes, refused) in [
        ("notes.txt", KEY.as_bytes(), true),
        ("account.json", account.as_bytes(), true),
        ("copy.db", &cookies, true),
        ("copy.db", &logins, true),
        ("copy.db", &notes, false),
        ("notes.txt", b"a plain note", false),
        ("parser.rs", b"find(\"-----BEGIN PRIVATE KEY-----\")", false),
        ("large.txt", &large, false),
        ("large.pem", &large, true),
        ("server.pem", KEY.as_bytes(), true),
        ("authorities.pem", certificate.as_bytes(), false),
        ("slides.key", b"PK\x03\x04 a presentation", false),
        ("server.key", KEY.as_bytes(), true),
        ("notes.txt", b"kych\x00\x01\x00\x00", true),
        ("notes.txt", b"\x03\xd9\xa2\x9a\x67\xfb\x4b\xb5\x01", true),
        ("notes.txt", b"\x03\xd9\xa2\x9a\x65\xfb\x4b\xb5\x01", true),
        ("notes.txt", b"\x03\xd9\xa2\x9a other", false),
        ("notes.txt", b"kyc rules", false),
        ("large.bin", &large_keychain, true),
        ("server.key", b"\x30\x82\x04\xa4 binary", true),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(name);
        fs::write(&path, bytes).unwrap();
        let said = refuse_in([path.as_path()], None);
        assert_eq!(said.is_err(), refused, "{name}: {said:?}");
        if refused && name != "large.pem" && !name.ends_with(".key") {
            assert!(refuse_bytes(&path, bytes).is_err(), "{name} as read");
        }
    }
}

#[test]
fn an_app_is_searched_before_it_is_copied_whole() {
    let app = |files: &[(&str, &[u8])]| {
        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("Probe.app");
        for (name, bytes) in files {
            let file = app.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        (folder, app)
    };
    let (_ordinary, path) = app(&[
        ("Contents/Info.plist", b"<plist/>"),
        (
            "Contents/Resources/cacert.pem",
            b"-----BEGIN CERTIFICATE-----",
        ),
        (
            "Contents/Resources/node_modules/a/.npmrc",
            b"loglevel=error",
        ),
        ("Contents/Resources/.env.example", b"TOKEN="),
        ("Contents/Resources/Studio.env", b"MODE=release"),
        ("Contents/Resources/test/server.key", KEY.as_bytes()),
        ("Contents/Resources/test/client.p12", b"\x30\x82 invented"),
    ]);
    refuse_whole(&path).unwrap();
    let full = refuse_whole_within(&path, 3).unwrap_err();
    assert_eq!(full.code, Code::Credentials);
    assert!(full.error.contains("more than 3 files"), "{full}");

    for (file, bytes) in [
        ("Contents/Resources/.env", b"TOKEN=invented".as_slice()),
        ("Contents/Resources/.ssh/deploy", b"invented"),
        ("Contents/Resources/id_ed25519", KEY.as_bytes()),
        ("Contents/Resources/.npmrc", b"//host/:_authToken=invented"),
        ("Contents/Resources/Cookies", b""),
    ] {
        let (_folder, path) = app(&[("Contents/Info.plist", b"<plist/>"), (file, bytes)]);
        let refused = refuse_whole(&path).unwrap_err();
        assert_eq!(refused.code, Code::Credentials);
        assert!(refused.error.contains("Probe.app"), "{refused}");
        assert!(refused.error.contains(file.split('/').nth(2).unwrap()));
        assert!(!refused.error.contains("invented"), "{refused}");
    }

    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("notes.txt"), KEY).unwrap();
    assert!(refuse_whole(folder.path()).is_err(), "a plain folder");
}

#[test]
fn only_a_real_app_in_what_is_copied_may_hold_keys_of_its_own() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let file = folder.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    write("cal.app/key/server-key.txt", KEY);
    write("cal.app/env/prod.env", "TOKEN=invented");
    write("work/Probe.app/Contents/Info.plist", "<plist/>");
    write("work/Probe.app/Contents/Resources/test/server.key", KEY);
    write(
        "work/Probe.app/Contents/Resources/Studio.env",
        "MODE=release",
    );

    for refused in [
        "cal.app",
        "cal.app/key",
        "cal.app/env",
        "",
        "work/Probe.app/Contents/Resources/test",
        "work/Probe.app/Contents/Resources",
    ] {
        let said = refuse_whole(&folder.path().join(refused));
        assert!(said.is_err(), "{refused} was let through");
    }
    for passed in ["work/Probe.app", "work"] {
        refuse_whole(&folder.path().join(passed)).unwrap();
    }
}

#[test]
fn copies_and_backups_of_sign_in_files_are_refused_like_the_originals() {
    for path in [
        "Desktop/login.keychain-db.bak",
        "Desktop/login.keychain-db copy",
        "Desktop/Passwords.kdbx.bak",
        "Desktop/Passwords.kdbx.old",
        "dev/app/.env copy",
        "dev/app/.env copy 2",
        "dev/app/.env 2",
        "dev/app/.env~",
        "dev/app/prod.env.bak",
        "dev/app/prod.env.bak.1",
        "dev/app/.npmrc copy",
        "dev/app/.npmrc.bak",
        ".netrc.bak",
        ".netrc.orig",
        ".git-credentials~",
        ".claude.json.backup",
        ".aws/credentials.bak",
        ".aws copy/credentials",
        ".kube/config.bak",
        ".docker/config.json.bak",
        ".docker/config copy 2.json",
        ".claude/.credentials.json.bak",
        ".codex/auth copy.json",
        ".codex/auth.old.json.bak",
        ".ssh copy/deploy",
        "Desktop/id_ed25519 copy",
        "Desktop/id_rsa.bak",
        "Desktop/client.p12",
        "Desktop/client copy.pfx",
        "Desktop/client.P12.bak",
        "Desktop/cookies copy.sqlite",
        "Desktop/cookies.sqlite-wal.bak",
        "Desktop/Login Data copy",
        "Desktop/logins-backup.json",
        "Desktop/logins-backup 2.json",
        "Desktop/state.vscdb.backup",
    ] {
        let path = format!("{HOME}/{path}");
        assert!(found(&path).is_some(), "{path} was not refused");
    }
    for path in [
        "Desktop/report copy 2.pdf",
        "Desktop/Cookies 2024",
        "Desktop/Cookies recipe copy.txt",
        "Desktop/Passwords copy.txt",
        "Desktop/Passwords.txt.bak",
        "Desktop/auth copy.json",
        "Desktop/config.bak",
        "Desktop/credentials copy.txt",
        "Desktop/settings copy.xml",
        "Desktop/keychain copy.swift",
        "Desktop/p12",
        "Desktop/key4 notes.txt",
        "Desktop/photo copy",
        "Desktop/ copy",
        "Desktop/.bak",
        "Desktop/~",
        "dev/app/environment 2.json",
        "dev/app/env copy",
        "dev/app/main.rs.orig",
        "dev/app/notes.env.md",
        "dev/app/package copy.json",
        "dev/app/.env.example",
        "dev/app/id_rsa.pub.bak",
        ".aws/config.bak",
        ".docker/daemon.json.bak",
        ".ssh/known_hosts.old",
        "Library/Application Support/Firefox/Crash Reports copy",
    ] {
        let path = format!("{HOME}/{path}");
        assert_eq!(found(&path), None, "{path} was refused");
    }
}

#[test]
fn a_copied_package_setting_is_searched_for_a_sign_in_like_the_original() {
    for (settings, refused) in [("loglevel=error", false), ("//host/:_authToken=x", true)] {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(".npmrc copy"), settings).unwrap();
        assert_eq!(refuse_whole(folder.path()).is_err(), refused, "{settings}");
    }
}

#[test]
fn a_folder_copied_whole_is_searched_for_stores_its_own_name_is_part_of() {
    for (folder, file) in [
        (".aws", "credentials"),
        (".config/gh", "hosts.yml"),
        (".docker copy", "config.json"),
    ] {
        let dotfiles = tempfile::tempdir().unwrap();
        let folder = dotfiles.path().join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(file), "token = invented").unwrap();
        let said = refuse_whole(&folder);
        assert!(said.is_err(), "{} was let through", folder.display());
    }
}

#[test]
fn a_backup_of_settings_or_of_a_database_side_file_hides_no_secret() {
    let key = "-----BEGIN PRIVATE KEY-----\nMIIBVAIBADANBgkqhkiG9w0BAQEFAASCAT4wggE6AgEAAkEA\n-----END PRIVATE KEY-----\n";
    for (name, text) in [
        (".npmrc.bak", format!("registry=https://r/\n{key}")),
        (".npmrc copy", key.to_owned()),
        ("state.vscdb.backup-wal", "x".to_owned()),
        ("state.vscdb.backup-journal", "x".to_owned()),
        ("state.vscdb-wal.bak", "x".to_owned()),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        fs::write(&file, text).unwrap();
        assert!(refuse_whole(folder.path()).is_err(), "{name} in a folder");
        assert!(refuse([file.as_path()]).is_err(), "{name} alone");
    }
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(".npmrc.bak"), "registry=https://r/\n").unwrap();
    refuse_whole(folder.path()).unwrap();
}
