use super::*;

const PAGE: &str = "https://mayaflux.org/foundations/index.md";
const SECOND_PAGE: &str = "https://mayaflux.org/releases/index.md";

fn write(path: &Path, content: impl AsRef<[u8]>) {
    write_parent(path).unwrap();
    fs::write(path, content).unwrap();
}

fn project_at(temporary: &Temporary) -> PathBuf {
    let project = temporary.0.join("project with spaces");
    write(&project.join("CMakeLists.txt"), "project(Docs)");
    project
}

fn site_index(pages: &[&str]) -> Vec<u8> {
    let mut index = "# MayaFlux\n\n## Docs\n".to_owned();
    for page in pages {
        index.push_str(&format!("- [Guide]({page}): Read this guide.\n"));
    }
    index.into_bytes()
}

fn site(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    match url {
        INDEX => {
            assert_eq!(limit, MAX_INDEX);
            Ok(site_index(&[PAGE]))
        }
        PAGE => {
            assert_eq!(limit, MAX_PAGE);
            Ok(b"# Foundations\n\nA guide.".to_vec())
        }
        _ => panic!("Unexpected request: {url}"),
    }
}

#[test]
fn fetches_the_configured_sdk_guides_and_curated_website() {
    let temporary = Temporary::create().unwrap();
    let project = project_at(&temporary);
    let prefix = temporary.0.join("MayaFlux SDK");
    write(
        &project.join("build/CMakeCache.txt"),
        format!(
            "MayaFlux_DIR:PATH={}/lib64/cmake/MayaFlux\n",
            prefix.display()
        ),
    );
    write(
        &prefix.join("share/MayaFlux/guides/Settings.md"),
        "# Settings",
    );
    write(
        &prefix.join("share/MayaFlux/guides/assets/figure.webp"),
        [0, 1, 2],
    );
    write(
        &prefix.join("share/MayaFlux/.version"),
        r#"{"version":"0.6.0","commit":"abcdef"}"#,
    );

    let report = fetch_project_docs_using(&project, installed_prefix, site).unwrap();
    assert!(report.complete(), "{}", report.message());
    let root = project.join(DOCS);
    assert_eq!(
        fs::read(root.join("installed/assets/figure.webp")).unwrap(),
        [0, 1, 2]
    );
    assert_eq!(
        fs::read_to_string(root.join("installed/Settings.md")).unwrap(),
        "# Settings"
    );
    assert!(root.join("website/foundations/index.md").is_file());
    assert_eq!(
        fs::read(root.join("website/llms.txt")).unwrap(),
        site_index(&[PAGE])
    );
    let manifest = fs::read(root.join("installed").join(MANIFEST)).unwrap();
    let snapshot: Snapshot = serde_json::from_slice(&manifest).unwrap();
    assert_eq!(snapshot.version.as_deref(), Some("0.6.0"));
    assert_eq!(snapshot.commit.as_deref(), Some("abcdef"));
    assert_eq!(snapshot.files, 2);
}

#[test]
fn failed_website_refresh_keeps_the_previous_corpus_and_updates_installed() {
    let temporary = Temporary::create().unwrap();
    let project = project_at(&temporary);
    let prefix = temporary.0.join("SDK");
    let guide = prefix.join("share/MayaFlux/guides/Settings.md");
    write(&guide, "# Original");
    fetch_project_docs_using(&project, |_| Ok(prefix.clone()), site).unwrap();
    write(&guide, "# Updated");

    let partial = fetch_project_docs_using(
        &project,
        |_| Ok(prefix.clone()),
        |url, _| match url {
            INDEX => Ok(site_index(&[SECOND_PAGE, PAGE])),
            SECOND_PAGE => Ok(b"# Releases".to_vec()),
            PAGE => Err("HTTP 503.".into()),
            _ => panic!("Unexpected request: {url}"),
        },
    )
    .unwrap();
    assert!(!partial.complete());
    assert!(partial.has_updates());
    assert!(
        partial
            .message()
            .contains("The previous snapshot is still available.")
    );
    let root = project.join(DOCS);
    assert_eq!(
        fs::read_to_string(root.join("installed/Settings.md")).unwrap(),
        "# Updated"
    );
    assert!(root.join("website/foundations/index.md").is_file());
    assert!(!root.join("website/releases/index.md").exists());

    let refreshed = fetch_project_docs_using(
        &project,
        |_| Ok(prefix),
        |url, _| match url {
            INDEX => Ok(site_index(&[SECOND_PAGE])),
            SECOND_PAGE => Ok(b"# Releases".to_vec()),
            _ => panic!("Unexpected request: {url}"),
        },
    )
    .unwrap();
    assert!(refreshed.complete());
    assert!(!root.join("website/foundations/index.md").exists());
    assert!(root.join("website/releases/index.md").is_file());
}

#[test]
fn missing_sdk_still_fetches_website_and_unmanaged_docs_are_preserved() {
    let temporary = Temporary::create().unwrap();
    let project = project_at(&temporary);
    let root = project.join(DOCS);
    let project_notes = root.join("architecture.md");
    write(&project_notes, "Project architecture");
    let report = fetch_project_docs_using(&project, |_| Err("SDK missing.".into()), site).unwrap();
    assert_eq!(
        fs::read_to_string(project_notes).unwrap(),
        "Project architecture"
    );
    assert!(!report.complete());
    assert!(report.has_updates());
    assert!(!root.join("installed").exists());
    assert!(root.join("website/foundations/index.md").is_file());

    let personal = root.join("installed/my-notes.md");
    write(&personal, "Keep this file.");
    let report =
        fetch_project_docs_using(&project, |_| panic!("Unmanaged directory"), site).unwrap();
    assert!(report.message().contains("Move it before refreshing"));
    assert_eq!(fs::read_to_string(personal).unwrap(), "Keep this file.");
}

#[test]
fn rejects_unsafe_links_and_invalid_site_responses() {
    for url in [
        "https://elsewhere.org/foundations/index.md",
        "https://mayaflux.org/../index.md",
        "https://mayaflux.org/%2e%2e/index.md",
        "https://mayaflux.org/nul/index.md",
        "https://mayaflux.org/foundations/index.md?draft=1",
        "https://mayaflux.org/foundations/",
    ] {
        assert!(
            parse_index(std::str::from_utf8(&site_index(&[url])).unwrap()).is_err(),
            "{url}"
        );
    }
    assert!(parse_index(std::str::from_utf8(&site_index(&[PAGE, PAGE])).unwrap()).is_err());
    assert!(parse_index("# MayaFlux\n").is_err());
    assert!(parse_index("<!DOCTYPE html>").is_err());

    let temporary = Temporary::create().unwrap();
    let project = project_at(&temporary);
    let report = fetch_project_docs_using(
        &project,
        |_| Err("SDK missing.".into()),
        |url, _| {
            if url == INDEX {
                Ok(site_index(&[PAGE]))
            } else {
                Ok(b"<html>Fallback</html>".to_vec())
            }
        },
    )
    .unwrap();
    assert!(!report.has_updates());
    assert!(report.message().contains("Expected MayaFlux Markdown"));
    assert!(!project.join(DOCS).join("website").exists());
}

#[test]
fn concurrent_fetch_cannot_enter_an_active_refresh() {
    let temporary = Temporary::create().unwrap();
    let project = project_at(&temporary);
    let report = fetch_project_docs_using(
        &project,
        |_| {
            let concurrent = fetch_project_docs_using(
                &project,
                |_| panic!("Concurrent prefix lookup"),
                |_, _| panic!("Concurrent download"),
            );
            assert!(
                concurrent
                    .unwrap_err()
                    .contains("documentation for refresh")
            );
            Err("SDK missing.".into())
        },
        site,
    )
    .unwrap();
    assert!(report.has_updates());
}

#[cfg(unix)]
#[test]
fn rejects_linked_destinations_before_copying_or_downloading() {
    let temporary = Temporary::create().unwrap();
    let project = project_at(&temporary);
    let outside = temporary.0.join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, project.join(DOCS)).unwrap();
    let report = fetch_project_docs_using(
        &project,
        |_| panic!("Linked destination"),
        |_, _| panic!("Linked destination"),
    );
    assert!(report.unwrap_err().contains("symbolic link"));
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}
