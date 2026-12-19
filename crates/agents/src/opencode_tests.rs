use super::*;
use std::os::unix::fs::symlink;

#[test]
fn opencode_preserves_regular_files_and_unrelated_links() {
    let temp = tempfile::tempdir().unwrap();
    let link = temp.path().join("backstage.js");
    fs::write(&link, "personal").unwrap();
    assert!(change_at(&link, Some(temp.path())).is_err());
    assert!(matches!(change_at(&link, None).unwrap(), Removal::Kept(_)));
    assert_eq!(fs::read_to_string(&link).unwrap(), "personal");
    fs::remove_file(&link).unwrap();
    symlink("elsewhere.js", &link).unwrap();
    assert!(change_at(&link, Some(temp.path())).is_err());
    assert!(matches!(change_at(&link, None).unwrap(), Removal::Kept(_)));
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("elsewhere.js"));
}

/// A Backstage marketplace at `root`, its plugin's manifest naming Backstage's
/// homepage.
fn backstage_marketplace(root: &Path) {
    fs::create_dir_all(root.join("backstage/.codex-plugin")).unwrap();
    fs::write(
        root.join("backstage/.codex-plugin/plugin.json"),
        serde_json::json!({"name":"backstage", "homepage":super::super::HOMEPAGE}).to_string(),
    )
    .unwrap();
}

#[test]
fn opencode_resolves_relative_links_and_removes_only_backstage_own() {
    let temp = tempfile::tempdir().unwrap();
    let link = temp.path().join("backstage.js");
    let old = "old/Backstage.app/Contents/Resources/agents/backstage/opencode/backstage.js";
    symlink(old, &link).unwrap();
    let agents = temp
        .path()
        .join("old/Backstage.app/Contents/Resources/agents");
    assert_eq!(source_at(&link).unwrap(), Source::Folder(agents.clone()));
    assert!(
        matches!(change_at(&link, None).unwrap(), Removal::Kept(_)),
        "a removed app's link has no manifest to show it is Backstage's"
    );
    assert_eq!(fs::read_link(&link).unwrap(), Path::new(old));

    backstage_marketplace(&agents);
    assert_eq!(change_at(&link, None).unwrap(), Removal::Changed);
    assert_eq!(change_at(&link, None).unwrap(), Removal::Nothing);
}

#[test]
fn opencode_installs_atomically_and_replaces_only_its_own_old_link() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("agents");
    let plugin = root.join("backstage/opencode/backstage.js");
    fs::create_dir_all(plugin.parent().unwrap()).unwrap();
    fs::write(&plugin, "export default {}").unwrap();
    backstage_marketplace(&root);
    let link = temp.path().join("config/plugins/backstage.js");
    assert_eq!(change_at(&link, Some(&root)).unwrap(), Removal::Changed);
    assert!(same_place(&fs::read_link(&link).unwrap(), &plugin));
    assert_eq!(change_at(&link, Some(&root)).unwrap(), Removal::Nothing);
    fs::remove_file(&link).unwrap();
    let old = temp
        .path()
        .join("Old/Backstage.app/Contents/Resources/agents");
    backstage_marketplace(&old);
    symlink(old.join("backstage/opencode/backstage.js"), &link).unwrap();
    assert_eq!(change_at(&link, Some(&root)).unwrap(), Removal::Changed);
    assert!(same_place(&fs::read_link(&link).unwrap(), &plugin));
    assert_eq!(fs::read_dir(link.parent().unwrap()).unwrap().count(), 1);

    fs::remove_file(&link).unwrap();
    symlink(
        "/missing/Backstage.app/Contents/Resources/agents/backstage/opencode/backstage.js",
        &link,
    )
    .unwrap();
    assert!(
        change_at(&link, Some(&root)).is_err(),
        "a removed app's link is not replaced"
    );
}
