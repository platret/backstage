use super::*;

#[test]
fn process_existence_ignores_ownership() {
    assert!(process_exists(std::process::id()));
    assert!(process_exists(1), "launchd exists though owned by root");
    assert!(!process_exists(u32::MAX));
}

async fn started(launched: u32) -> Option<Result<u32>> {
    let directory = tempfile::tempdir().unwrap();
    let (client, helper) =
        crate::test_support::Helper::client(directory.path(), backstage_core::test_support::UID);
    let helper = helper.serving_input(&client, &[]);
    let login = *client.desktop().user();
    helper
        .serve(
            tokio::time::timeout(Duration::from_secs(1), spawn_input_in(&client, &login)),
            |_| Some(crate::test_support::completed(&launched.to_string())),
        )
        .await
        .ok()
}

#[tokio::test]
async fn a_start_that_lost_to_another_is_done_once_that_service_is_ready() {
    assert_eq!(started(u32::MAX).await.unwrap().unwrap(), 456);
    assert!(started(std::process::id()).await.is_none());
}
