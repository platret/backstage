use std::{
    fs,
    io::{self, Read},
    path::Path,
};

pub(super) const SMALL: u64 = 256 * 1024;
const SQLITE: &[u8] = b"SQLite format 3\0";
const KEYCHAIN: &[u8] = b"kych";
const KEEPASS: &[u8] = b"\x03\xd9\xa2\x9a";
const KEEPASS_KIND: &[u8] = b"\xfb\x4b\xb5";
const ZIP: &[u8] = b"PK\x03\x04";
const BEGIN: &str = "-----BEGIN ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Contents {
    PrivateKey,
    SignInDatabase,
    Keychain,
    Passwords,
    Keynote,
    Nothing,
    TooLarge,
}

pub(super) fn look(path: &Path) -> io::Result<Contents> {
    let file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    let mut file = file.take(SQLITE.len() as u64);
    let mut head = Vec::new();
    file.read_to_end(&mut head)?;
    if size <= SMALL || head == SQLITE {
        file.set_limit(SMALL - head.len() as u64);
        file.read_to_end(&mut head)?;
    }
    Ok(judge(&head, size))
}

pub(super) fn judge(bytes: &[u8], size: u64) -> Contents {
    let head = &bytes[..bytes.len().min(SMALL as usize)];
    if head.starts_with(SQLITE) {
        return if signs_in(head) {
            Contents::SignInDatabase
        } else {
            Contents::Nothing
        };
    }
    if head.starts_with(KEYCHAIN) {
        return Contents::Keychain;
    }
    if head.starts_with(KEEPASS) && head.get(5..8) == Some(KEEPASS_KIND) {
        return Contents::Passwords;
    }
    if head.starts_with(ZIP) {
        return Contents::Keynote;
    }
    if size > SMALL {
        return Contents::TooLarge;
    }
    if !head.contains(&0) && private_key(&String::from_utf8_lossy(head)) {
        return Contents::PrivateKey;
    }
    Contents::Nothing
}

fn private_key(text: &str) -> bool {
    text.split(BEGIN).skip(1).any(|block| {
        let Some((label, body)) = block.split_once("-----") else {
            return false;
        };
        let body = body
            .trim_start_matches(|c: char| c.is_whitespace())
            .trim_start_matches("\\r")
            .trim_start_matches("\\n");
        let encoded = body
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(byte))
            .count();
        let headed = ["Proc-Type:", "Version:", "Comment:"]
            .iter()
            .any(|header| body.starts_with(header));
        label.contains("PRIVATE KEY") && label.len() < 64 && (encoded >= 16 || headed)
    })
}

fn signs_in(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    text.split("create table ").skip(1).any(|table| {
        let name = table
            .split(['(', ' ', '\n'])
            .find(|name| !name.is_empty())
            .unwrap_or_default();
        name.contains("cookies") || name.contains("logins")
    })
}
