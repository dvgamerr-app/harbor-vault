use harbor_vault::{
    desktop::{DesktopVault, Filter},
    vault::{Item, Kind},
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "harbor-desktop-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).expect("create isolated fixture");
        Self(path)
    }
    fn path(&self) -> PathBuf {
        self.0.join("harbor.vault")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("remove fixture owned by this test");
    }
}
fn item() -> Item {
    let mut item = Item::new(Kind::Login);
    item.name = "Account".into();
    item.secret = "disposable-test-secret".into();
    item
}

#[test]
fn create_filter_should_return_true_when_no_filter_is_applied() {
    assert!(Filter::All.matches_category(&item()));
}
#[test]
fn favorite_cipher_should_return_true_when_filtering_for_favorites() {
    let mut item = item();
    item.favorite = true;
    assert!(Filter::Favorites.matches_category(&item));
}
#[test]
fn favorite_cipher_should_return_false_when_filtering_for_trash() {
    let mut item = item();
    item.favorite = true;
    assert!(!Filter::Trash.matches_category(&item));
}
#[test]
fn deleted_cipher_should_return_true_when_filtering_for_trash() {
    let mut item = item();
    item.trash = true;
    assert!(Filter::Trash.matches_category(&item));
}
#[test]
fn deleted_cipher_should_return_false_when_type_is_not_specified() {
    let mut item = item();
    item.trash = true;
    assert!(!Filter::All.matches_category(&item));
}
#[test]
fn create_save_lock_and_reopen_preserves_items() -> anyhow::Result<()> {
    let fixture = Fixture::new();
    let mut app = DesktopVault::new(fixture.path())?;
    assert!(!app.is_open());
    app.open_local("correct horse battery", Some("correct horse battery"))?;
    let item = item();
    let id = item.id.clone();
    app.save_item(item)?;
    app.toggle_favorite(&id)?;
    app.toggle_trash(&id)?;
    assert!(app.contents().items[0].trash);
    app.toggle_trash(&id)?;
    app.lock();
    assert!(app.contents().items.is_empty());
    assert!(app.open_local("incorrect password", None).is_err());
    assert!(!app.is_open());
    app.open_local("correct horse battery", None)?;
    let contents = app.contents();
    assert_eq!(contents.items.len(), 1);
    assert_eq!(contents.items[0].secret, "disposable-test-secret");
    assert!(contents.items[0].favorite);
    assert!(!contents.items[0].trash);
    Ok(())
}
#[test]
fn failed_save_keeps_previous_data_and_invalid_draft_does_not_write() -> anyhow::Result<()> {
    let fixture = Fixture::new();
    let mut app = DesktopVault::new(fixture.path())?;
    app.open_local("correct horse battery", Some("correct horse battery"))?;
    let mut item = item();
    let id = item.id.clone();
    app.save_item(item.clone())?;
    item.name.clear();
    assert!(app.save_item(item.clone()).is_err());
    item.name = "Changed".into();
    // A folder in the way makes the write fail.
    let blocked = fixture.path().with_extension("pending");
    std::fs::create_dir(&blocked)?;
    assert!(app.save_item(item.clone()).is_err());
    assert_eq!(app.contents().items[0].name, "Account");
    assert_eq!(app.contents().items[0].id, id);
    std::fs::remove_dir(&blocked)?;
    std::fs::write(&blocked, b"interrupted-save-fixture")?;
    app.save_item(item)?;
    assert_eq!(app.contents().items[0].name, "Changed");
    assert!(!blocked.exists());
    Ok(())
}
#[test]
fn create_requires_confirmation_and_existing_vault_is_not_overwritten() -> anyhow::Result<()> {
    let fixture = Fixture::new();
    let mut app = DesktopVault::new(fixture.path())?;
    assert!(
        app.open_local("correct horse battery", Some("mismatch"))
            .is_err()
    );
    assert!(!fixture.path().exists());
    app.open_local("correct horse battery", Some("correct horse battery"))?;
    app.lock();
    let before = std::fs::read(fixture.path())?;
    assert!(
        app.open_local("different password", Some("different password"))
            .is_err()
    );
    assert_eq!(std::fs::read(fixture.path())?, before);
    assert!(DesktopVault::new(fixture.path()).is_err());
    Ok(())
}

#[test]
fn ssh_exports_only_active_keys_and_never_exposes_private_values() -> anyhow::Result<()> {
    let fixture = Fixture::new();
    let mut app = DesktopVault::new(fixture.path())?;
    assert!(app.agent_contents().is_none());
    app.open_local("correct horse battery", Some("correct horse battery"))?;
    let mut key = Item::new(Kind::Ssh);
    key.name = "Disposable SSH key".into();
    key.secret = harbor_vault::agent::generate();
    let id = key.id.clone();
    app.save_item(key)?;
    assert_eq!(app.agent_contents().unwrap().items.len(), 1);
    let public = app.ssh_public_key(&id)?;
    assert!(public.starts_with("ssh-ed25519 "));
    assert!(!public.contains("PRIVATE KEY") && !public.contains("ed25519:"));
    app.toggle_trash(&id)?;
    assert!(app.agent_contents().unwrap().items.is_empty());
    app.toggle_trash(&id)?;
    app.lock();
    assert!(app.agent_contents().is_none());
    assert!(app.ssh_public_key(&id).is_err());
    Ok(())
}

#[test]
fn structured_details_and_legacy_values_survive_encrypted_reopen() -> anyhow::Result<()> {
    let fixture = Fixture::new();
    let mut app = DesktopVault::new(fixture.path())?;
    app.open_local("correct horse battery", Some("correct horse battery"))?;
    let mut legacy = serde_json::to_value(Item::new(Kind::Card))?;
    legacy.as_object_mut().unwrap().remove("details");
    legacy["name"] = "Legacy card".into();
    legacy["secret"] = "Opaque legacy value\nkeep exactly".into();
    app.save_item(serde_json::from_value(legacy)?)?;
    let mut identity = Item::new(Kind::Identity);
    identity.name = "Structured identity".into();
    identity
        .details
        .as_mut()
        .unwrap()
        .set("address1", "First line\nSecond line".into())?;
    app.save_item(identity)?;
    app.lock();
    app.open_local("correct horse battery", None)?;
    let data = app.contents();
    assert!(data.items[0].details.is_none());
    assert_eq!(data.items[0].secret, "Opaque legacy value\nkeep exactly");
    assert_eq!(
        data.items[1].details.as_ref().unwrap().value("address1"),
        Some("First line\nSecond line")
    );
    Ok(())
}
