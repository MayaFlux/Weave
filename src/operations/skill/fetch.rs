//! Downloading the newest MayaFlux guide.

use super::{Bundle, Source};
use crate::filesystem::validate_relative;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const COMMITS: &str = "https://api.github.com/repos/MayaFlux/autonomous-guide/commits/main";
const ARCHIVES: &str = "https://codeload.github.com/MayaFlux/autonomous-guide/zip/";
const ANSWER_LIMIT: u64 = 1024 * 1024;
const ARCHIVE_LIMIT: u64 = 8 * 1024 * 1024;
const UNPACKED_LIMIT: u64 = 4 * 1024 * 1024;
const FILE_LIMIT: usize = 200;

/// Returns the body of an address, refusing one larger than the limit.
pub type Get<'a> = &'a dyn Fn(&str, u64) -> Result<Vec<u8>, String>;

/// Downloads with the host's curl, briefly: this runs beside other work.
pub fn curl(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "windows")]
    let curl = crate::platform::windows::process::system_directory().join("curl.exe");
    #[cfg(not(target_os = "windows"))]
    let curl = PathBuf::from("curl");
    let mut command = Command::new(curl);
    command
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "60",
            "--max-filesize",
            &limit.to_string(),
        ])
        .arg(url)
        .stdin(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .map_err(|error| format!("Could not start curl: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    if output.stdout.len() as u64 > limit {
        return Err(format!("{url} is larger than {limit} bytes"));
    }
    Ok(output.stdout)
}

/// The guide at the newest commit of its repository.
pub fn guide(get: Get) -> Result<Bundle, String> {
    let answer: serde_json::Value = serde_json::from_slice(&get(COMMITS, ANSWER_LIMIT)?)
        .map_err(|error| format!("Unreadable answer from GitHub: {error}"))?;
    let sha = answer["sha"]
        .as_str()
        .filter(|sha| sha.len() == 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("GitHub named no commit")?;
    let date = answer["commit"]["committer"]["date"]
        .as_str()
        .filter(|date| date.len() == 20 && date.ends_with('Z'))
        .ok_or("GitHub gave no commit date")?;
    let bytes = get(&format!("{ARCHIVES}{sha}"), ARCHIVE_LIMIT)?;
    Ok(Bundle {
        name: "mayaflux",
        source: Source::Fetched,
        revision: Some(sha.to_owned()),
        date: date.to_owned(),
        files: unpack(bytes, &format!("autonomous-guide-{sha}/"))?,
    })
}

fn unpack(bytes: Vec<u8>, root: &str) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let fail = |error: &dyn std::fmt::Display| format!("Unreadable guide archive: {error}");
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| fail(&error))?;
    let mut files = Vec::new();
    let mut total = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| fail(&error))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|error| fail(&error))?.into_owned();
        let Some(inside) = name.strip_prefix(root) else {
            continue;
        };
        let relative = match inside.strip_prefix("mayaflux/") {
            Some(relative) => PathBuf::from(relative),
            None if inside == "LICENSE-CODE" || inside == "LICENSE-TEXT" => PathBuf::from(inside),
            None => continue,
        };
        validate_relative(&relative)?;
        if files.len() == FILE_LIMIT {
            return Err("The guide archive has too many files".into());
        }
        let mut contents = Vec::new();
        (&mut entry)
            .take(UNPACKED_LIMIT - total + 1)
            .read_to_end(&mut contents)
            .map_err(|error| fail(&error))?;
        total += contents.len() as u64;
        if total > UNPACKED_LIMIT {
            return Err("The guide archive is too large".into());
        }
        files.push((relative, contents));
    }
    if !files.iter().any(|(path, _)| path.as_os_str() == "SKILL.md") {
        return Err("The guide archive has no mayaflux/SKILL.md".into());
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operations::skill::Source;
    use std::io::Write;
    use std::path::Path;

    const SHA: &str = "0123456789012345678901234567890123456789";

    pub(crate) fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, text) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn commit(sha: &str) -> Vec<u8> {
        format!(r#"{{"sha":"{sha}","commit":{{"committer":{{"date":"2026-05-01T10:00:00Z"}}}}}}"#)
            .into_bytes()
    }

    fn serve(sha: &str, zip: Vec<u8>) -> impl Fn(&str, u64) -> Result<Vec<u8>, String> {
        let sha = sha.to_owned();
        move |url: &str, limit: u64| {
            let body = if url.contains("api.github.com") {
                commit(&sha)
            } else {
                assert!(url.ends_with(&sha), "{url}");
                zip.clone()
            };
            if body.len() as u64 > limit {
                return Err("too large".into());
            }
            Ok(body)
        }
    }

    fn entry(path: &str) -> String {
        format!("autonomous-guide-{SHA}/{path}")
    }

    #[test]
    fn fetch_takes_only_the_guide_and_licences() {
        let names = [
            entry("mayaflux/SKILL.md"),
            entry("mayaflux/references/a.md"),
            entry("LICENSE-CODE"),
            entry("LICENSE-TEXT"),
            entry("README.md"),
        ];
        let files: Vec<_> = names.iter().map(|name| (name.as_str(), "text")).collect();
        let bundle = guide(&serve(SHA, archive(&files))).unwrap();
        assert_eq!(bundle.name, "mayaflux");
        assert_eq!(bundle.source, Source::Fetched);
        assert_eq!(bundle.revision.as_deref(), Some(SHA));
        assert_eq!(bundle.date, "2026-05-01T10:00:00Z");
        let mut paths: Vec<_> = bundle.files.iter().map(|(path, _)| path.clone()).collect();
        paths.sort();
        let expected = [
            "LICENSE-CODE",
            "LICENSE-TEXT",
            "SKILL.md",
            "references/a.md",
        ];
        assert_eq!(paths, expected.map(|path| Path::new(path).to_path_buf()));
    }

    #[test]
    fn fetch_rejects_what_it_should_not_write() {
        let skill = entry("mayaflux/SKILL.md");
        let climbing = entry("mayaflux/../../escape.md");
        let other = entry("mayaflux/other.md");
        let good = archive(&[(&skill, "text")]);
        assert!(guide(&serve("not-a-sha", good.clone())).is_err(), "sha");
        assert!(
            guide(&serve(SHA, archive(&[(&skill, "a"), (&climbing, "b")]))).is_err(),
            "climbing path"
        );
        assert!(
            guide(&serve(SHA, archive(&[(&other, "a")]))).is_err(),
            "no SKILL.md"
        );
        let large = "x".repeat(5 * 1024 * 1024);
        assert!(
            guide(&serve(SHA, archive(&[(&skill, "a"), (&other, &large)]))).is_err(),
            "oversize"
        );
        let many: Vec<_> = (0..201)
            .map(|n| entry(&format!("mayaflux/{n}.md")))
            .collect();
        let mut files: Vec<_> = many.iter().map(|name| (name.as_str(), "a")).collect();
        files.push((&skill, "a"));
        assert!(
            guide(&serve(SHA, archive(&files))).is_err(),
            "too many files"
        );
        assert!(guide(&|_, _| Err("offline".into())).is_err());
    }
}
