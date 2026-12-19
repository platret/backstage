use super::*;
use serde_json::json;

#[test]
fn pi_resolves_local_sources_without_confusing_remote_packages() {
    let home = Path::new("/Users/person/.pi/agent");
    let person = Some(Path::new("/Users/person"));
    for (source, path) in [
        (
            "../../../Applications/Backstage.app/Contents/Resources/agents/backstage",
            "/Users/Applications/Backstage.app/Contents/Resources/agents/backstage",
        ),
        (
            "~/Applications/backstage",
            "/Users/person/Applications/backstage",
        ),
        (
            "file:///Applications/Backstage%20Test.app/Contents/Resources/agents/backstage",
            "/Applications/Backstage Test.app/Contents/Resources/agents/backstage",
        ),
        (
            "file://localhost/Applications/backstage",
            "/Applications/backstage",
        ),
    ] {
        assert_eq!(
            local_path(source, home, person),
            Some(PathBuf::from(path)),
            "{source}"
        );
    }
    for source in [
        "npm:backstage",
        "git:backstage",
        "github:a/backstage",
        "https://host/backstage",
        "ssh://host/backstage",
        "builtin:backstage",
        "git@host:backstage",
        "file://host/backstage",
    ] {
        assert_eq!(local_path(source, home, person), None, "{source}");
    }
}

#[test]
fn pi_reads_object_packages_and_preserves_their_exact_removal_source() {
    let home = Path::new("/config");
    let value = json!({"packages": ["npm:elsewhere", {"source": "../old/backstage", "extensions": []}, "../other"]});
    let entries = packages_in(&value.to_string(), home).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].stored, "../old/backstage");
    assert_eq!(entries[0].folder, Path::new("/old/backstage"));
    assert_eq!(
        source_of(&entries),
        Source::Elsewhere("/old/backstage".into())
    );
}

#[test]
fn pi_distinguishes_backstage_bundles_from_unrelated_packages() {
    let temp = tempfile::tempdir().unwrap();
    let agents = temp.path().join("Backstage.app/Contents/Resources/agents");
    fs::create_dir_all(agents.join("backstage/.claude-plugin")).unwrap();
    fs::write(
        agents.join("backstage/.claude-plugin/plugin.json"),
        json!({"name": "backstage", "homepage": super::super::HOMEPAGE}).to_string(),
    )
    .unwrap();
    let bundled = agents.join("backstage");
    let value = json!({"packages": [
        bundled,
        "/missing/Backstage.app/Contents/Resources/agents/backstage",
        "/someone/backstage",
    ]});
    let entries = packages_in(&value.to_string(), Path::new("/config")).unwrap();
    assert!(owned(&entries[0]));
    assert!(!owned(&entries[1]), "a removed app's has no manifest");
    assert!(!owned(&entries[2]));
    assert_eq!(
        source_of(&entries),
        Source::Elsewhere("/missing/Backstage.app/Contents/Resources/agents/backstage".into())
    );
    assert_eq!(source_of(&entries[..1]), Source::Folder(agents));
}

#[test]
fn pi_refuses_malformed_settings_and_treats_absence_as_empty() {
    for text in [
        "not json",
        "[]",
        r#"{"packages":false}"#,
        r#"{"packages":[{}]}"#,
    ] {
        assert!(packages_in(text, Path::new("/config")).is_err(), "{text}");
    }
    assert!(
        packages_in("\u{feff}{}", Path::new("/config"))
            .unwrap()
            .is_empty()
    );
    let temp = tempfile::tempdir().unwrap();
    assert!(packages(temp.path()).unwrap().is_empty());
    fs::write(temp.path().join("settings.json"), "{").unwrap();
    assert!(
        packages(temp.path())
            .unwrap_err()
            .error
            .contains("settings.json")
    );
}
