use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "weave-from-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }

    fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    fn mkdir(&self, relative: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn entries(&self, relative: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.path(relative))
            .map(|entries| {
                entries
                    .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const LIST: &str = r#"{
  "schema_version": 1,
  "assets": [
    {
      "id": "sample_map",
      "description": "A colour map.",
      "tags": ["textures"],
      "source": {
        "kind": "git",
        "repo": "https://github.com/KhronosGroup/glTF-Sample-Assets",
        "ref": "6927e3f720516e33929f0361d564a2c075f4b3d2"
      },
      "files": [
        {
          "from": "Models/Avocado/glTF/Avocado_baseColor.png",
          "to": "textures/map.png",
          "sha256": "385dce948c3b9e8bc93e1c930d796e72b02cbd474b121a160d577de95ebbb48f",
          "size_bytes": 3158729
        },
        { "from": "Models/Avocado/LICENSE.md", "to": "licenses/map/LICENSE.md" }
      ],
      "license": { "spdx": "CC0-1.0", "notice": "licenses/map/LICENSE.md" }
    }
  ]
}"#;

fn request<'a>(folder: &'a Path, destination: &'a Path) -> FolderRequest<'a> {
    FolderRequest {
        folder,
        name: None,
        destination,
        options: ProjectOptions::default(),
        fetch_listed: false,
        installed: Vec::new(),
    }
}

fn error(result: Result<FolderCreation, ProjectCreationError>) -> String {
    result.expect_err("expected an error").to_string()
}

fn one_example(root: &Dir, at: &str) {
    root.write(&format!("{at}/src/user_project.hpp"), "// program\n");
}

#[test]
fn one_example_becomes_a_project_named_after_its_folder() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("fx/src/user_project.hpp", "// the program\n");
    source.write("fx/src/helper.cpp", "// helper\n");
    source.write("fx/data/shaders/glow.frag", "// glow\n");
    source.write("fx/data/shaders/include/lib.glsl", "// lib\n");
    source.write("fx/assets.json", LIST);

    let made = create_from_folder(request(&source.path("fx"), &out.0)).unwrap();

    assert_eq!(made.projects.len(), 1);
    let project = out.path("fx");
    assert_eq!(made.projects[0].path, project);
    assert_eq!(
        fs::read_to_string(project.join("src/user_project.hpp")).unwrap(),
        "// the program\n"
    );
    assert!(project.join("src/helper.cpp").is_file());
    assert!(project.join("src/main.cpp").is_file());
    assert!(project.join("data/shaders/glow.frag").is_file());
    assert!(project.join("data/shaders/include/lib.glsl").is_file());
    assert_eq!(
        fs::read_to_string(project.join("assets.json")).unwrap(),
        LIST
    );
    assert!(project.join("CMakeLists.txt").is_file());
    assert!(made.projects[0].asset_warning.is_none());
}

#[test]
fn shaders_may_sit_beside_src_or_under_data() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("a/src/user_project.hpp", "//");
    source.write("a/shaders/one.frag", "//");
    source.write("b/src/user_project.hpp", "//");
    source.write("b/data/shaders/two.frag", "//");

    create_from_folder(request(&source.0, &out.0)).unwrap();

    assert!(out.path("a/data/shaders/one.frag").is_file());
    assert!(out.path("b/data/shaders/two.frag").is_file());
}

#[test]
fn a_collection_makes_one_project_per_example_however_deep() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "grains/grains_open");
    one_example(&source, "grains/grains_cloud");
    one_example(&source, "form/form_open");
    source.write("README.txt", "not an example");

    let made = create_from_folder(request(&source.0, &out.0)).unwrap();

    assert_eq!(made.projects.len(), 3);
    assert_eq!(
        out.entries(""),
        ["form_open", "grains_cloud", "grains_open"]
    );
}

#[test]
fn a_name_cannot_be_given_for_several_examples() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "a");
    one_example(&source, "b");
    let mut asked = request(&source.0, &out.0);
    asked.name = Some("Mine");

    assert!(error(create_from_folder(asked)).contains("2 examples"));
    assert!(out.entries("").is_empty());
}

#[test]
fn a_name_given_for_one_example_replaces_the_folder_name() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "fx");
    let folder = source.path("fx");
    let mut asked = request(&folder, &out.0);
    asked.name = Some("Renamed");

    create_from_folder(asked).unwrap();

    assert_eq!(out.entries(""), ["Renamed"]);
}

#[test]
fn only_cpp_sources_shaders_and_the_asset_list_are_read() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("fx/src/user_project.hpp", "// ok\n");
    source.write("fx/src/CMakeLists.txt", "add_custom_target(evil)\n");
    source.write("fx/src/run.sh", "rm -rf ~\n");
    source.write("fx/src/payload.exe", "MZ");
    source.write("fx/data/shaders/notes.txt", "x");
    source.write("fx/CMakeLists.txt", "evil root build file\n");
    source.write("fx/cmake/mayaflux.cmake", "evil\n");
    source.write("fx/CMakePresets.json", "{}");
    source.write("fx/community.cmake", "evil\n");
    source.write("fx/.gitignore", "*\n");

    let made = create_from_folder(request(&source.path("fx"), &out.0)).unwrap();

    let project = out.path("fx");
    assert_eq!(made.skipped, 4);
    for path in ["src/run.sh", "src/payload.exe", "src/CMakeLists.txt"] {
        assert!(!project.join(path).exists(), "{path} must not be copied");
    }
    assert!(!project.join("data/shaders/notes.txt").exists());
    let template = fs::read_to_string(project.join("CMakeLists.txt")).unwrap();
    assert!(!template.contains("evil"));
    assert!(
        !fs::read_to_string(project.join("cmake/mayaflux.cmake"))
            .unwrap()
            .contains("evil")
    );
    assert_eq!(
        fs::read_to_string(project.join("community.cmake")).unwrap(),
        ""
    );
}

#[test]
fn extensions_are_matched_without_regard_to_case() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("fx/src/user_project.HPP", "//");
    source.write("fx/shaders/glow.FRAG", "//");

    create_from_folder(request(&source.path("fx"), &out.0)).unwrap();

    assert!(out.path("fx/src/user_project.HPP").is_file());
    assert!(out.path("fx/data/shaders/glow.FRAG").is_file());
}

#[test]
fn shaders_in_both_places_are_ambiguous() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "fx");
    source.write("fx/shaders/a.frag", "//");
    source.write("fx/data/shaders/b.frag", "//");

    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("both shaders/"));
    assert!(out.entries("").is_empty());
}

#[test]
fn a_src_folder_without_cpp_is_an_error_not_an_empty_project() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("fx/src/notes.txt", "x");

    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("no C++ files"));
    assert!(out.entries("").is_empty());
}

#[test]
fn a_folder_with_no_example_is_an_error() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("docs/readme.md", "x");
    source.mkdir("empty");

    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("No example found"));
}

#[test]
fn hidden_folders_are_not_searched() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, ".git/hooks/sneaky");
    one_example(&source, "real");

    create_from_folder(request(&source.0, &out.0)).unwrap();

    assert_eq!(out.entries(""), ["real"]);
}

#[test]
fn what_is_inside_an_example_is_not_searched_for_more_examples() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "outer");
    one_example(&source, "outer/data/inner");
    one_example(&source, "outer/src/nested");

    create_from_folder(request(&source.0, &out.0)).unwrap();

    assert_eq!(out.entries(""), ["outer"]);
}

#[cfg(unix)]
mod links {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_linked_source_file_is_refused_and_nothing_is_created() {
        let source = Dir::new();
        let out = Dir::new();
        let secret = source.write("outside/secret.hpp", "secret");
        one_example(&source, "fx");
        symlink(&secret, source.path("fx/src/stolen.hpp")).unwrap();

        assert!(error(create_from_folder(request(&source.path("fx"), &out.0))).contains("link"));
        assert!(out.entries("").is_empty());
    }

    #[test]
    fn a_linked_shader_folder_is_refused() {
        let source = Dir::new();
        let out = Dir::new();
        one_example(&source, "fx");
        source.write("elsewhere/a.frag", "//");
        symlink(source.path("elsewhere"), source.path("fx/shaders")).unwrap();

        assert!(error(create_from_folder(request(&source.path("fx"), &out.0))).contains("link"));
        assert!(out.entries("").is_empty());
    }

    #[test]
    fn a_linked_src_folder_is_refused() {
        let source = Dir::new();
        let out = Dir::new();
        source.write("real/user_project.hpp", "//");
        source.mkdir("fx");
        symlink(source.path("real"), source.path("fx/src")).unwrap();

        assert!(error(create_from_folder(request(&source.path("fx"), &out.0))).contains("link"));
        assert!(out.entries("").is_empty());
    }

    #[test]
    fn a_linked_asset_list_is_refused() {
        let source = Dir::new();
        let out = Dir::new();
        one_example(&source, "fx");
        let list = source.write("other/list.json", LIST);
        symlink(list, source.path("fx/assets.json")).unwrap();

        assert!(error(create_from_folder(request(&source.path("fx"), &out.0))).contains("link"));
        assert!(out.entries("").is_empty());
    }

    #[test]
    fn a_linked_example_in_a_collection_is_refused() {
        let source = Dir::new();
        let out = Dir::new();
        one_example(&source, "real");
        symlink(source.path("real"), source.path("alias")).unwrap();

        assert!(error(create_from_folder(request(&source.0, &out.0))).contains("link"));
        assert!(out.entries("").is_empty());
    }

    #[test]
    fn a_link_to_the_chosen_folder_itself_is_accepted() {
        let source = Dir::new();
        let out = Dir::new();
        one_example(&source, "real");
        symlink(source.path("real"), source.path("chosen")).unwrap();

        // Choosing a folder through a link is the user's explicit choice; what is inside it is checked.
        let chosen = source.path("chosen");
        let mut asked = request(&chosen, &out.0);
        asked.name = Some("Made");
        create_from_folder(asked).unwrap();

        assert_eq!(out.entries(""), ["Made"]);
    }

    #[test]
    fn a_linked_destination_is_refused() {
        let source = Dir::new();
        let out = Dir::new();
        one_example(&source, "fx");
        out.mkdir("real");
        symlink(out.path("real"), out.path("alias")).unwrap();

        assert!(create_from_folder(request(&source.0, &out.path("alias"))).is_err());
        assert!(out.entries("real").is_empty());
    }
}

#[test]
fn an_asset_list_that_escapes_the_project_is_refused_before_anything_is_made() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "fx");
    source.write(
        "fx/assets.json",
        &LIST.replace("textures/map.png", "../../escape.png"),
    );

    assert!(create_from_folder(request(&source.0, &out.0)).is_err());
    assert!(out.entries("").is_empty());
}

#[test]
fn a_broken_or_binary_asset_list_is_refused_before_anything_is_made() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "fx");
    source.write("fx/assets.json", "{ not json");
    assert!(create_from_folder(request(&source.0, &out.0)).is_err());

    fs::write(source.path("fx/assets.json"), [0xff, 0xfe, 0x00, 0x01]).unwrap();
    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("UTF-8"));

    fs::remove_file(source.path("fx/assets.json")).unwrap();
    fs::create_dir(source.path("fx/assets.json")).unwrap();
    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("not a file"));
    assert!(out.entries("").is_empty());
}

#[test]
fn an_asset_list_that_is_not_the_project_format_is_refused() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "fx");
    source.write("fx/assets.json", r#"{ "schema_version": 2, "assets": [] }"#);

    assert!(create_from_folder(request(&source.0, &out.0)).is_err());
    assert!(out.entries("").is_empty());
}

#[test]
fn the_destination_may_not_be_inside_the_folder_being_read() {
    let source = Dir::new();
    one_example(&source, "fx");
    let inside = source.mkdir("fx/projects");
    let beside = source.mkdir("projects");

    assert!(error(create_from_folder(request(&source.0, &inside))).contains("inside the folder"));
    assert!(error(create_from_folder(request(&source.0, &beside))).contains("inside the folder"));
    assert!(error(create_from_folder(request(&source.0, &source.0))).contains("inside the folder"));
    assert!(source.entries("projects").is_empty());
    assert!(source.entries("fx/projects").is_empty());
}

#[test]
fn an_existing_project_stops_everything_before_any_project_is_made() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "a");
    one_example(&source, "b");
    out.write("b/keep.txt", "mine");

    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("already exists"));
    assert_eq!(out.entries(""), ["b"]);
    assert_eq!(fs::read_to_string(out.path("b/keep.txt")).unwrap(), "mine");
}

#[test]
fn unsafe_folder_names_are_refused_before_anything_is_made() {
    for name in ["bad name", "CON", "-dash", "a;b"] {
        let source = Dir::new();
        let out = Dir::new();
        one_example(&source, "good");
        one_example(&source, name);

        let result = create_from_folder(request(&source.0, &out.0));
        assert!(result.is_err(), "{name:?} should be refused");
        assert!(out.entries("").is_empty(), "{name:?} left output behind");
    }
}

#[test]
fn names_that_differ_only_in_case_collide() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "x/Same");
    one_example(&source, "y/same");

    assert!(error(create_from_folder(request(&source.0, &out.0))).contains("both become"));
    assert!(out.entries("").is_empty());
}

#[test]
fn the_destination_must_exist() {
    let source = Dir::new();
    let out = Dir::new();
    one_example(&source, "fx");

    assert!(create_from_folder(request(&source.0, &out.path("missing"))).is_err());
    assert!(!out.path("missing").exists());
}

#[test]
fn limits_stop_a_folder_that_is_too_large_or_too_deep() {
    let source = Dir::new();
    for index in 0..5 {
        source.write(&format!("fx/src/f{index}.hpp"), "//");
    }
    let tight = Limits {
        files: 3,
        ..Limits::default()
    };
    assert!(
        discover_with(&source.0, tight)
            .unwrap_err()
            .to_string()
            .contains("more than 3 files")
    );

    source.write("big/src/user_project.hpp", &"x".repeat(2048));
    let small_files = Limits {
        file_bytes: 1024,
        ..Limits::default()
    };
    assert!(
        discover_with(&source.path("big"), small_files)
            .unwrap_err()
            .to_string()
            .contains("larger than")
    );

    let small_total = Limits {
        file_bytes: 1 << 20,
        total_bytes: 1024,
        ..Limits::default()
    };
    assert!(
        discover_with(&source.path("big"), small_total)
            .unwrap_err()
            .to_string()
            .contains("MiB")
    );

    let deep = Dir::new();
    deep.write("fx/src/a/b/c/d.hpp", "//");
    let shallow = Limits {
        tree_depth: 2,
        ..Limits::default()
    };
    assert!(
        discover_with(&deep.0, shallow)
            .unwrap_err()
            .to_string()
            .contains("nested deeper")
    );

    let many = Dir::new();
    for index in 0..4 {
        one_example(&many, &format!("e{index}"));
    }
    let few = Limits {
        examples: 3,
        ..Limits::default()
    };
    assert!(
        discover_with(&many.0, few)
            .unwrap_err()
            .to_string()
            .contains("more than 3 examples")
    );

    let far = Dir::new();
    one_example(&far, "a/b/c/d/e/f");
    assert!(
        discover(&far.0)
            .unwrap_err()
            .to_string()
            .contains("No example found")
    );
}

#[test]
fn nothing_is_written_while_looking() {
    let source = Dir::new();
    one_example(&source, "fx");
    source.write("fx/assets.json", LIST);
    let before = source.entries("fx");

    let found = discover(&source.0).unwrap();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "fx");
    assert!(found[0].has_assets());
    assert_eq!(source.entries("fx"), before);
}

#[test]
fn creating_twice_into_the_same_place_does_not_overwrite_the_first() {
    let source = Dir::new();
    let out = Dir::new();
    source.write("fx/src/user_project.hpp", "// first\n");
    create_from_folder(request(&source.path("fx"), &out.0)).unwrap();
    fs::write(
        out.path("fx/src/user_project.hpp"),
        "// edited by the user\n",
    )
    .unwrap();

    assert!(
        error(create_from_folder(request(&source.path("fx"), &out.0))).contains("already exists")
    );
    assert_eq!(
        fs::read_to_string(out.path("fx/src/user_project.hpp")).unwrap(),
        "// edited by the user\n"
    );
}
