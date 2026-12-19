//! What Backstage never copies into the helper: the person's sign-ins and
//! secrets. A selection is refused by where it is: its path, with symlinks
//! resolved, names a store by its folder or by its file name, and a folder
//! that holds such a folder is refused too. A file is also refused by what
//! it holds when its first bytes show a private key, a keychain, a password
//! database or a database of cookies or logins. A copy or backup of a store is
//! refused like the store. A folder copied whole is searched for both, an app
//! only for the names, as apps ship keys of their own. Nothing read is kept or
//! logged.
use backstage_core::error::{Code, Error, Result};
use contents::Contents;
use std::{
    collections::VecDeque,
    fs,
    path::{Component, Path, PathBuf},
};

/// What a store holds, which says why it stays out of the helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    /// The person's sign-ins: cookies, keychains, app sessions, keys.
    SignIns,
    /// Passwords and tokens, as a project's settings often do.
    Secrets,
    PrivateKey,
    Database,
}

impl Holds {
    fn reason(self) -> &'static str {
        match self {
            Self::SignIns => "holds your sign-ins",
            Self::Secrets => "often holds passwords and tokens",
            Self::PrivateKey => "holds a private key",
            Self::Database => "holds cookies or saved logins",
        }
    }
}

/// A store found at, or under, a selected path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Store {
    /// What it is, in words: "Firefox's cookies.sqlite", "Chrome's profiles".
    pub(crate) what: String,
    /// What it holds.
    pub(crate) holds: Holds,
    /// Whether the selection is a folder that holds the store, not the store
    /// itself.
    pub(crate) within: bool,
}

/// Folders that hold sign-ins, with what they are: those in the Library by
/// their path under the home folder, any other wherever it is. A last part
/// ending in `*` matches any name it starts.
const FOLDERS: &[(&str, &str)] = &[
    ("Library/Keychains", "your keychains"),
    (
        "Library/Application Support/Google/Chrome*",
        "Chrome's profiles",
    ),
    (
        "Library/Application Support/Chromium",
        "Chromium's profiles",
    ),
    (
        "Library/Application Support/BraveSoftware",
        "Brave's profiles",
    ),
    (
        "Library/Application Support/Microsoft Edge*",
        "Edge's profiles",
    ),
    (
        "Library/Application Support/Arc/User Data",
        "Arc's profiles",
    ),
    ("Library/Application Support/Vivaldi", "Vivaldi's profiles"),
    (
        "Library/Application Support/com.operasoftware.Opera*",
        "Opera's profiles",
    ),
    (
        "Library/Application Support/Firefox/Profiles",
        "Firefox's profiles",
    ),
    ("Library/Cookies", "Safari's cookies"),
    ("Library/Safari", "Safari's data"),
    ("Library/Containers/com.apple.Safari", "Safari's data"),
    (
        "Library/Application Support/Slack",
        "Slack's sign-in storage",
    ),
    (
        "Library/Containers/com.tinyspeck.slackmacgap",
        "Slack's sign-in storage",
    ),
    (
        "Library/Application Support/discord",
        "Discord's sign-in storage",
    ),
    ("Library/Application Support/Orion", "Orion's profiles"),
    ("Library/Application Support/zen", "Zen's profiles"),
    ("Library/Application Support/Comet", "Comet's profiles"),
    ("Library/Application Support/Dia", "Dia's profiles"),
    (
        "Library/Application Support/librewolf",
        "LibreWolf's profiles",
    ),
    (
        "Library/Application Support/Waterfox",
        "Waterfox's profiles",
    ),
    (
        "Library/Application Support/TorBrowser-Data",
        "Tor Browser's profiles",
    ),
    (
        "Library/Application Support/Claude",
        "the Claude app's sign-in storage",
    ),
    (
        "Library/Group Containers/2BUA8C4S2C.com.1password",
        "1Password's data",
    ),
    ("Library/Application Support/Bitwarden", "Bitwarden's data"),
    (
        "Library/Containers/com.bitwarden.desktop",
        "Bitwarden's data",
    ),
    ("Library/Messages", "your messages"),
    ("Library/Mail", "your mail"),
    (
        "Library/Application Support/Signal",
        "Signal's sign-in storage",
    ),
    (
        "Library/Group Containers/6N38VWS5BX.ru.keepcoder.Telegram",
        "Telegram's sign-in storage",
    ),
    (
        "Library/Application Support/Telegram Desktop",
        "Telegram's sign-in storage",
    ),
    (
        "Library/Group Containers/group.net.whatsapp.*",
        "WhatsApp's sign-in storage",
    ),
    (
        "Library/Containers/com.microsoft.teams2",
        "Teams' sign-in storage",
    ),
    (SSH, "your SSH keys"),
    (".gnupg", "your GPG keys"),
    (".password-store", "your password store"),
    (".aws/credentials", "your AWS credentials"),
    (".aws/sso/cache", "your AWS sign-in"),
    (".aws/cli/cache", "your AWS sign-in"),
    (".azure", "Azure's sign-in"),
    (".config/gcloud", "Google Cloud's sign-in"),
    (".kube/config", "your Kubernetes sign-ins"),
    (".terraform.d/credentials.tfrc.json", "Terraform's sign-in"),
    (".config/rclone/rclone.conf", "rclone's sign-ins"),
    (".config/gh/hosts.yml", "GitHub CLI's sign-in"),
    (".config/git/credentials", "your Git passwords"),
    (".config/hub", "GitHub's sign-in"),
    (".config/glab-cli/config.yml", "GitLab CLI's sign-in"),
    (".config/github-copilot", "GitHub Copilot's sign-in"),
    (".docker/config.json", "Docker's sign-ins"),
    (".cargo/credentials*", "Cargo's sign-in"),
    (".gem/credentials", "RubyGems' sign-in"),
    (".m2/settings.xml", "Maven's passwords"),
    (".composer/auth.json", "Composer's sign-ins"),
    (".claude/.credentials.json", "Claude Code's sign-in"),
    (".codex/auth.json", "Codex's sign-in"),
    (".local/share/opencode/auth.json", "opencode's sign-in"),
    (".gemini/oauth_creds.json", "Gemini's sign-in"),
    ("Local Storage/leveldb", "a browser's or app's storage"),
    ("Session Storage", "a browser's or app's storage"),
];

const SSH: &str = ".ssh";

const IN_LIBRARY: &str = "Library/";

/// Files in `~/.ssh` that hold no key.
const SSH_PUBLIC: &[&str] = &["known_hosts", "known_hosts.old", "config"];

/// Store files a browser keeps in its profile, wherever they are, with whose
/// they are.
const STORE_FILES: &[(&str, &str)] = &[
    ("Cookies", "a browser's"),
    ("Login Data", "a browser's"),
    ("Web Data", "a browser's"),
    ("cookies.sqlite", "Firefox's"),
    ("logins.json", "Firefox's"),
    ("logins-backup.json", "Firefox's"),
    ("key4.db", "Firefox's"),
    ("cert9.db", "Firefox's"),
    ("Login Data For Account", "a browser's"),
    ("Cookies.binarycookies", "Safari's"),
    ("state.vscdb", "an editor's"),
];

const STORE_SIDES: &[&str] = &["-wal", "-shm", "-journal"];

const COPY_ENDINGS: &[&str] = &[" copy", ".bak", ".backup", ".old", ".orig", "~"];

const KEY_STORES: &[&str] = &[".p12", ".pfx"];

const SECRET_FILES: &[&str] = &[
    ".npmrc",
    ".yarnrc.yml",
    ".envrc",
    ".dev.vars",
    ".git-credentials",
    ".netrc",
    ".pypirc",
    ".pgpass",
    ".my.cnf",
    ".vault-token",
    ".claude.json",
];

const PACKAGE_SETTINGS: &[(&str, &[&str])] = &[
    (".npmrc", &["_auth", "_password"]),
    (".yarnrc.yml", &["npmauth"]),
];

const SSH_KEYS: &[&str] = &[
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ecdsa_sk",
    "id_ed25519",
    "id_ed25519_sk",
];

const SEARCHED: usize = 500_000;

/// The `.env` files that are examples, with no secrets in them.
const ENV_EXAMPLES: &[&str] = &[
    ".env.example",
    ".env.sample",
    ".env.template",
    "example.env",
    "sample.env",
    "template.env",
];

/// Refuses the first of `paths` that is, or holds, one of the person's
/// stores of sign-ins or secrets, before anything is copied. Each path is
/// checked as written and with its symlinks resolved; one that does not
/// exist is checked as written, so its own refusal comes later as before.
///
/// # Errors
///
/// Returns a `credentials` refusal naming the store and the selection's file
/// name, never its full path.
pub(crate) fn refuse<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Result<()> {
    refuse_in(paths, backstage_core::config::home().ok().as_deref())
}

/// [`refuse`] with `home` as the home folder; with none, only the store
/// files known by name anywhere are recognized.
pub(crate) fn refuse_in<'a>(
    paths: impl IntoIterator<Item = &'a Path>,
    home: Option<&Path>,
) -> Result<()> {
    let moved = home.map(relocated).unwrap_or_default();
    let homes = home.map(homes).unwrap_or_default();
    for path in paths {
        let steps = steps(path);
        // A store folder the walk passes through as a link is where it really is: what lies there is judged as in it.
        let mut moved = moved.clone();
        for (step, _) in steps.iter().filter(|(_, link)| *link) {
            moved.extend(followed_root(step, &homes));
        }
        // Where it ends: a store, inside one, or a folder that holds one.
        let at_end = steps
            .last()
            .and_then(|(end, _)| judged(end, &homes, &moved));
        // The path as written: one that reads as a store's, whatever links lie under it, is refused too. A `..` is
        // taken back as written, unless what it goes back from is a link, which only the walk can follow.
        let as_written = written(path).and_then(|written| judged(&written, &homes, &moved));
        // Each link on the way, as written, before it is followed: one named like a store, or inside a store folder,
        // refuses, so no link can hide where the path came from. A link that is a store folder itself, as a `~/.ssh`
        // kept on another disk, is followed: what lies in it is judged where it really is, its exceptions too.
        let inside = |step: &Path| {
            let found = judged(step, &homes, &moved).filter(|found| !found.within)?;
            let named = step
                .file_name()
                .and_then(|name| by_name(&name.to_string_lossy()))
                .is_some();
            let in_folder = step
                .parent()
                .and_then(|parent| judged(parent, &homes, &moved))
                .is_some_and(|parent| !parent.within);
            (named || in_folder).then_some(found)
        };
        let link = || {
            steps
                .iter()
                .filter(|(_, link)| *link)
                .find_map(|(step, _)| inside(step))
        };
        // A store itself, or inside one, first, then a link that hides one, then a folder that holds one.
        let (holding, store): (Vec<Store>, Vec<Store>) = [at_end, as_written]
            .into_iter()
            .flatten()
            .partition(|found| found.within);
        let found = store
            .into_iter()
            .next()
            .or_else(link)
            .or_else(|| holding.into_iter().next())
            .or_else(|| by_contents(path));
        if let Some(found) = found {
            return Err(refusal(path, &found));
        }
    }
    Ok(())
}

pub(crate) fn refuse_whole(path: &Path) -> Result<()> {
    refuse_whole_within(path, SEARCHED)
}

fn refuse_whole_within(path: &Path, limit: usize) -> Result<()> {
    if !path.is_dir() {
        return Ok(());
    }
    let named = shown_name(path);
    let unsearched = |why: &str| {
        Error::new(
            Code::Credentials,
            format!(
                "Backstage won't copy {named} into the helper: {why}, so it cannot tell whether \
                 there are sign-ins or secrets inside"
            ),
        )
    };
    let mut folders = vec![(path.to_path_buf(), real_app(path))];
    let mut searched = 0;
    while let Some((folder, in_app)) = folders.pop() {
        let unreadable = |cause| unsearched("part of it cannot be read").with_source(cause);
        for entry in fs::read_dir(&folder).map_err(unreadable)? {
            searched += 1;
            if searched > limit {
                return Err(unsearched(&format!("it has more than {limit} files")));
            }
            let entry = entry.map_err(unreadable)?;
            let kind = entry.file_type().map_err(unreadable)?;
            let at = entry.path();
            let inside = at.strip_prefix(path).unwrap_or(&at);
            if let Some(found) = inside_whole(&at, kind, in_app).map_err(unreadable)? {
                return Err(Error::new(
                    Code::Credentials,
                    format!(
                        "Backstage won't copy {named} into the helper: {} in it {}; nothing was copied",
                        inside.display(),
                        found.holds.reason()
                    ),
                ));
            }
            if kind.is_dir() {
                let in_app = in_app || real_app(&at);
                folders.push((at, in_app));
            }
        }
    }
    Ok(())
}

fn real_app(folder: &Path) -> bool {
    folder
        .extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("app"))
        && folder.join("Contents/Info.plist").is_file()
}

fn inside_whole(at: &Path, kind: fs::FileType, in_app: bool) -> std::io::Result<Option<Store>> {
    if kind.is_symlink() {
        return Ok(None);
    }
    let name = shown_name(at).to_ascii_lowercase();
    let copied = original(&name);
    let package = PACKAGE_SETTINGS.iter().find(|(file, _)| *file == copied);
    if !kind.is_file() {
        return Ok(anywhere(&parts(at)));
    }
    if let Some((_, marks)) = package {
        let settings = backstage_core::files::read_up_to(fs::File::open(at)?, contents::SMALL)?;
        let settings = String::from_utf8_lossy(&settings).to_ascii_lowercase();
        let signs_in = marks.iter().any(|mark| settings.contains(mark));
        if signs_in {
            return Ok(Some(secrets(&name)));
        }
    }
    let shipped = in_app
        && (copied.ends_with(".env") && !copied.starts_with('.') || ends_in(&copied, KEY_STORES));
    let named = by_name(&name).filter(|_| !shipped && package.is_none());
    if let Some(found) = named.or_else(|| anywhere(&parts(at))) {
        return Ok(Some(found));
    }
    if in_app {
        return Ok(None);
    }
    Ok(of_contents(&name, contents::look(at)?))
}

pub(crate) fn refuse_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    let name = shown_name(path);
    match of_contents(&name, contents::judge(bytes, bytes.len() as u64)) {
        Some(found) => Err(refusal(path, &found)),
        None => Ok(()),
    }
}

fn by_contents(path: &Path) -> Option<Store> {
    let name = shown_name(path);
    let pem = name.to_ascii_lowercase().ends_with(".pem");
    let key = name.to_ascii_lowercase().ends_with(".key");
    let file = fs::metadata(path).is_ok_and(|found| found.is_file());
    let found = if file {
        contents::look(path).ok()
    } else {
        None
    };
    match found {
        Some(Contents::Nothing | Contents::TooLarge) if key => Some(private_key(&name)),
        Some(Contents::Keynote | Contents::TooLarge) | None if pem => Some(private_key(&name)),
        found => of_contents(&name, found?),
    }
}

fn of_contents(name: &str, found: Contents) -> Option<Store> {
    match found {
        Contents::PrivateKey => Some(private_key(name)),
        Contents::SignInDatabase => Some(Store {
            what: name.to_owned(),
            holds: Holds::Database,
            within: false,
        }),
        Contents::Keychain => Some(keychain(name)),
        Contents::Passwords => Some(passwords(name)),
        Contents::Keynote | Contents::Nothing | Contents::TooLarge => None,
    }
}

fn private_key(name: &str) -> Store {
    Store {
        what: name.to_owned(),
        holds: Holds::PrivateKey,
        within: false,
    }
}

fn keychain(name: &str) -> Store {
    Store {
        what: format!("the keychain {name}"),
        holds: Holds::SignIns,
        within: false,
    }
}

fn passwords(name: &str) -> Store {
    Store {
        what: format!("the password database {name}"),
        holds: Holds::SignIns,
        within: false,
    }
}

fn secrets(name: &str) -> Store {
    Store {
        what: name.to_owned(),
        holds: Holds::Secrets,
        within: false,
    }
}

fn shown_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "that folder".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `path` made absolute with `.` dropped and each `..` taking away the name before it; None once a `..` would go
/// back from a link, as where it leads is not where it is written.
pub(crate) fn written(path: &Path) -> Option<PathBuf> {
    let mut kept = PathBuf::new();
    for part in std::path::absolute(path).ok()?.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if fs::symlink_metadata(&kept).is_ok_and(|found| found.file_type().is_symlink()) {
                    return None;
                }
                kept.pop();
            }
            other => kept.push(other),
        }
    }
    Some(kept)
}

/// The most links one path may lead through before the walk stops, as the system's own resolution does.
const LINKS: usize = 32;

/// Every path `path` names on the way as its links are followed one at a time, as the system resolves it, with
/// whether it is a link: each entry as written, then, if it is a link, the entries of where it leads. A `..` goes
/// back from where the walk really is. A part that does not exist is taken as written.
fn steps(path: &Path) -> Vec<(PathBuf, bool)> {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut parts: VecDeque<PathBuf> = names_of(&absolute).collect();
    let mut current = PathBuf::from("/");
    let mut steps = Vec::new();
    let mut links = 0;
    while let Some(part) = parts.pop_front() {
        match part.components().next() {
            Some(Component::ParentDir) => {
                current.pop();
                continue;
            }
            Some(Component::Normal(_)) => current.push(&part),
            _ => continue,
        }
        let Ok(target) = fs::read_link(&current) else {
            steps.push((current.clone(), false));
            continue;
        };
        steps.push((current.clone(), true));
        links += 1;
        if links > LINKS {
            break;
        }
        // Where the link leads: from the root, or from the folder it sits in.
        current.pop();
        if target.is_absolute() {
            current = PathBuf::from("/");
        }
        for part in names_of(&target).collect::<Vec<_>>().into_iter().rev() {
            parts.push_front(part);
        }
    }
    // Where the walk really ends, after a last `..` or at the root, is judged as well.
    if steps.last().map(|(end, _)| end) != Some(&current) {
        steps.push((current, false));
    }
    steps
}

/// The parts of `path` after its root, each as a path of one part.
fn names_of(path: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    path.components()
        .filter(|part| !matches!(part, Component::RootDir | Component::Prefix(_)))
        .map(|part| PathBuf::from(part.as_os_str()))
}

/// Where the system's data volume shows the same folders under another path.
const DATA: &str = "/System/Volumes/Data";

/// The home folder as every path that names it: as given, its real path, and the same through the system's data
/// volume, which shows the same folders under another path.
fn homes(home: &Path) -> Vec<PathBuf> {
    let mut homes = spellings(home);
    if let Ok(real) = fs::canonicalize(home) {
        homes.extend(spellings(&real));
    }
    homes.sort();
    homes.dedup();
    homes
}

/// `path` and its other spelling through the system's data volume, which shows the same folders both with and
/// without its prefix.
fn spellings(path: &Path) -> Vec<PathBuf> {
    let other = match path.strip_prefix(DATA) {
        Ok(inside) => Path::new("/").join(inside),
        Err(_) => path.strip_prefix("/").map_or_else(
            |_| path.to_path_buf(),
            |inside| Path::new(DATA).join(inside),
        ),
    };
    vec![path.to_path_buf(), other]
}

/// Where a link that is a store folder itself, met on a walk, really leads, by every spelling, with what the folder
/// is; nothing for any other link. The walk finds such a folder even where its parent can't be listed.
fn followed_root(step: &Path, homes: &[PathBuf]) -> Vec<(PathBuf, &'static str, &'static str)> {
    let Some((folder, what)) = homes.iter().find_map(|home| {
        let inside = parts(strip(step, home)?);
        FOLDERS.iter().find(|(folder, _)| {
            let wanted: Vec<&str> = folder.split('/').collect();
            inside.len() == wanted.len() && matches(&inside, &wanted)
        })
    }) else {
        return Vec::new();
    };
    let Ok(real) = fs::canonicalize(step) else {
        return Vec::new();
    };
    spellings(&real)
        .into_iter()
        .map(|spelling| (spelling, *folder, *what))
        .collect()
}

/// The store `step` is or holds, judged against every path of the home and the store folders moved elsewhere.
fn judged(
    step: &Path,
    homes: &[PathBuf],
    moved: &[(PathBuf, &'static str, &'static str)],
) -> Option<Store> {
    if homes.is_empty() {
        return store(step, None);
    }
    homes
        .iter()
        .find_map(|home| store(step, Some(home)))
        .or_else(|| moved_store(step, moved))
}

/// Where the folders of [`FOLDERS`] under `home` really are, with what they are, for those whose real place differs
/// from where they show: one of them, or a folder above it, may be a link to another disk. A name ending in `*`
/// stands for each folder there that it matches.
fn relocated(home: &Path) -> Vec<(PathBuf, &'static str, &'static str)> {
    let mut moved = Vec::new();
    for (folder, what) in FOLDERS {
        let shown = home.join(folder.trim_end_matches('*'));
        let candidates: Vec<PathBuf> = match folder.strip_suffix('*') {
            None => vec![shown],
            Some(_) => {
                let (Some(parent), Some(start)) = (shown.parent(), shown.file_name()) else {
                    continue;
                };
                let start = start.to_string_lossy().to_ascii_lowercase();
                fs::read_dir(parent)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.file_name().is_some_and(|name| {
                            name.to_string_lossy()
                                .to_ascii_lowercase()
                                .starts_with(&start)
                        })
                    })
                    .collect()
            }
        };
        for candidate in candidates {
            if let Ok(real) = fs::canonicalize(&candidate)
                && real != candidate
            {
                moved.extend(
                    spellings(&real)
                        .into_iter()
                        .map(|spelling| (spelling, *folder, *what)),
                );
            }
        }
    }
    moved
}

/// The store `path`, already resolved, is or holds among the folders `moved` to another place: inside one, as its own
/// exceptions allow, or a folder above one.
fn moved_store(path: &Path, moved: &[(PathBuf, &'static str, &'static str)]) -> Option<Store> {
    moved.iter().find_map(|(real, folder, what)| {
        let found = |within| Store {
            what: (*what).to_owned(),
            holds: Holds::SignIns,
            within,
        };
        if let Some(inside) = strip(path, real) {
            let rest = parts(inside);
            let public = *folder == SSH && ssh_public(&rest);
            return (!public).then(|| found(false));
        }
        strip(real, path).map(|_| found(true))
    })
}

/// The store `path`, absolute and with no `.` or `..` in it, as a walk gives it, is or holds, if any.
pub(crate) fn store(path: &Path, home: Option<&Path>) -> Option<Store> {
    if let Some(found) = path
        .file_name()
        .and_then(|name| by_name(&name.to_string_lossy()))
    {
        return Some(found);
    }
    let all = parts(path);
    if let Some(found) = anywhere(&all) {
        return Some(found);
    }
    let home = home?;
    if let Some(inside) = strip(path, home) {
        let parts = parts(inside);
        if let Some((_, what)) = FOLDERS
            .iter()
            .find(|(folder, _)| folder.starts_with(IN_LIBRARY) && within(&parts, folder))
        {
            return Some(Store {
                what: (*what).to_owned(),
                holds: Holds::SignIns,
                within: false,
            });
        }
    }
    holding(path, home).map(|what| Store {
        what: what.to_owned(),
        holds: Holds::SignIns,
        within: true,
    })
}

fn anywhere(parts: &[String]) -> Option<Store> {
    let originals: Vec<String> = parts.iter().map(|part| original(part)).collect();
    anywhere_named(parts).or_else(|| anywhere_named(&originals))
}

fn anywhere_named(parts: &[String]) -> Option<Store> {
    FOLDERS
        .iter()
        .filter(|(folder, _)| !folder.starts_with(IN_LIBRARY))
        .find_map(|(folder, what)| {
            let found = (0..parts.len()).any(|from| {
                let rest = &parts[from..];
                within(rest, folder) && !(*folder == SSH && ssh_public(&rest[1..]))
            });
            found.then(|| Store {
                what: (*what).to_owned(),
                holds: Holds::SignIns,
                within: false,
            })
        })
}

fn ssh_public(inside: &[String]) -> bool {
    matches!(inside, [name] if SSH_PUBLIC.iter().any(|public| name.eq_ignore_ascii_case(public)))
}

/// What a folder at `path` holds of [`FOLDERS`], handing it over whole: all of them when it is the home folder or
/// above it, else the first one it lies above.
fn holding(path: &Path, home: &Path) -> Option<&'static str> {
    if strip(home, path).is_some() {
        return FOLDERS.first().map(|(_, what)| *what);
    }
    let inside = parts(strip(path, home)?);
    FOLDERS
        .iter()
        .find(|(folder, _)| {
            let wanted: Vec<&str> = folder.split('/').collect();
            inside.len() < wanted.len() && matches(&inside, &wanted)
        })
        .map(|(_, what)| *what)
}

fn original(name: &str) -> String {
    let mut name = name.to_ascii_lowercase();
    loop {
        if let Some(main) = STORE_SIDES.iter().find_map(|side| name.strip_suffix(side)) {
            name = main.to_owned();
            continue;
        }
        let (stem, ending) = name.split_at(name.rfind('.').unwrap_or(name.len()));
        let Some(before) = before_copy(&name)
            .map(str::to_owned)
            .or_else(|| before_copy(stem).map(|stem| format!("{stem}{ending}")))
        else {
            return name;
        };
        name = before;
    }
}

fn before_copy(name: &str) -> Option<&str> {
    let uncounted = name.trim_end_matches(|last: char| last.is_ascii_digit());
    let digits = name.len() - uncounted.len();
    before_ending(name)
        .or_else(|| before_ending(uncounted.trim_end_matches('.')))
        .or_else(|| {
            uncounted
                .strip_suffix(' ')
                .filter(|_| matches!(digits, 1 | 2))
        })
        .filter(|before| !before.is_empty())
}

fn before_ending(name: &str) -> Option<&str> {
    COPY_ENDINGS
        .iter()
        .find_map(|ending| name.strip_suffix(ending))
}

fn ends_in(name: &str, endings: &[&str]) -> bool {
    endings.iter().any(|ending| name.ends_with(ending))
}

/// The store a file named `name` is, or is a copy of, wherever it is.
fn by_name(name: &str) -> Option<Store> {
    let lower = name.to_ascii_lowercase();
    known(name, &lower).or_else(|| known(name, &original(name)))
}

fn known(name: &str, lower: &str) -> Option<Store> {
    if let Some((_, whose)) = STORE_FILES
        .iter()
        .find(|(file, _)| file.eq_ignore_ascii_case(lower))
    {
        return Some(Store {
            what: format!("{whose} {name}"),
            holds: Holds::SignIns,
            within: false,
        });
    }
    if ends_in(lower, &[".keychain", ".keychain-db"]) {
        return Some(keychain(name));
    }
    if lower.ends_with(".kdbx") {
        return Some(passwords(name));
    }
    if SSH_KEYS.contains(&lower) || ends_in(lower, KEY_STORES) {
        return Some(private_key(name));
    }
    let env = lower
        .strip_prefix(".env")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-', '_']))
        || lower.ends_with(".env");
    ((env && !ENV_EXAMPLES.contains(&lower)) || SECRET_FILES.contains(&lower))
        .then(|| secrets(name))
}

/// What is left of `path` below `base`, comparing names as the Mac's
/// disks do, ignoring case; None when `path` is not under `base`.
fn strip<'a>(path: &'a Path, base: &Path) -> Option<&'a Path> {
    let mut rest = path.components();
    for part in base.components() {
        let next = rest.next()?;
        if !same(next, part) {
            return None;
        }
    }
    Some(rest.as_path())
}

/// Whether two path parts name the same thing, ignoring case.
fn same(left: Component<'_>, right: Component<'_>) -> bool {
    left.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
}

/// The names `path` is made of.
fn parts(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

/// Whether `parts` lie in `folder`, or are it, ignoring case.
fn within(parts: &[String], folder: &str) -> bool {
    let wanted: Vec<&str> = folder.split('/').collect();
    parts.len() >= wanted.len() && matches(parts, &wanted)
}

/// Whether each of `parts` is the name `wanted` has in its place, as far as either goes: a wanted name ending in `*`
/// matches any name it starts.
fn matches(parts: &[String], wanted: &[&str]) -> bool {
    wanted
        .iter()
        .zip(parts)
        .all(|(want, part)| match want.strip_suffix('*') {
            Some(start) => part
                .to_ascii_lowercase()
                .starts_with(&start.to_ascii_lowercase()),
            None => want.eq_ignore_ascii_case(part),
        })
}

/// The refusal for `path`, which is or holds `found`.
fn refusal(path: &Path, found: &Store) -> Error {
    let name = shown_name(path);
    let message = match (found.holds, found.within) {
        (Holds::Secrets | Holds::PrivateKey | Holds::Database, _) => format!(
            "Backstage won't copy {} into the helper: it {}",
            found.what,
            found.holds.reason()
        ),
        (Holds::SignIns, true) => format!(
            "Backstage won't copy {name} into the helper: it holds {}, with your sign-ins",
            found.what
        ),
        (Holds::SignIns, false) if found.what.ends_with(&name) => format!(
            "Backstage won't copy {} into the helper: it {}",
            found.what,
            found.holds.reason()
        ),
        (Holds::SignIns, false) => format!(
            "Backstage won't copy {name} into the helper: it is part of {}, which holds your sign-ins",
            found.what
        ),
    };
    Error::new(Code::Credentials, message)
}

mod contents;

#[cfg(test)]
mod tests;
