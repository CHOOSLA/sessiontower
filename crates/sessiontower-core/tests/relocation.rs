use sessiontower_core::adapters::claude::{Relocation, RelocationError, relocate};
use sessiontower_core::model::{AgentId, Session};
use std::fs;

#[test]
fn creates_reuses_and_updates_only_byte_prefixes() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let store = temp.path().join("claude");
    let source = temp.path().join("source.jsonl");
    let cache = temp.path().join("cache");
    fs::create_dir(&home).unwrap();
    fs::write(&source, b"one\ntwo\n").unwrap();
    let session = Session::new(AgentId::Claude, "test-id", &source).unwrap();

    let Relocation::Copied(destination) = relocate(&session, &store, &home, &cache).unwrap() else {
        panic!("expected a new copy");
    };
    assert_eq!(destination.file_name().unwrap(), "test-id.jsonl");
    assert!(destination.starts_with(store.join("projects")));
    assert_eq!(fs::read(&destination).unwrap(), b"one\ntwo\n");
    assert_eq!(
        relocate(&session, &store, &home, &cache).unwrap(),
        Relocation::InPlace
    );

    fs::write(&destination, b"one\n").unwrap();
    let writer = fs::OpenOptions::new()
        .read(true)
        .append(true)
        .open(&destination)
        .unwrap();
    writer.try_lock().unwrap();
    assert!(matches!(
        relocate(&session, &store, &home, &cache),
        Err(RelocationError::Io(_))
    ));
    assert_eq!(fs::metadata(&destination).unwrap().len(), 4);
    drop(writer);
    assert_eq!(
        relocate(&session, &store, &home, &cache).unwrap(),
        Relocation::Updated(destination.clone())
    );
    assert_eq!(fs::read(&destination).unwrap(), b"one\ntwo\n");

    fs::write(&destination, b"one\ntwo\nthree\n").unwrap();
    assert_eq!(
        relocate(&session, &store, &home, &cache).unwrap(),
        Relocation::InPlace
    );
    assert_eq!(fs::read(&destination).unwrap(), b"one\ntwo\nthree\n");

    for content in [b"unrelated\n".as_slice(), b"one\ndifferent\n"] {
        fs::write(&destination, content).unwrap();
        assert!(matches!(
            relocate(&session, &store, &home, &cache),
            Err(RelocationError::Diverged)
        ));
        assert_eq!(fs::read(&destination).unwrap(), content);
    }
    assert_eq!(fs::read(source).unwrap(), b"one\ntwo\n");
}

#[test]
fn index_divergence_refuses_before_creating_directories() {
    let temp = tempfile::tempdir().unwrap();
    let store = temp.path().join("claude");
    let mut session = Session::new(AgentId::Claude, "test-id", "source.jsonl").unwrap();
    session.diverged = true;
    assert!(matches!(
        relocate(&session, &store, temp.path(), &temp.path().join("cache")),
        Err(RelocationError::Diverged)
    ));
    assert!(!store.exists());
}
