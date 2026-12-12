//! Browses one project asset manifest and keeps selections independent of the filter.

use crate::operations::assets::{Asset, load_project_assets};
use crate::{AssetChoice, AssetPickerState, MainWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

const ALL_TAGS: &str = "All tags";

#[derive(Clone, Default)]
pub(super) struct AssetPicker {
    state: Arc<Mutex<PickerState>>,
}

#[derive(Default)]
struct PickerState {
    request: u64,
    supplied: bool,
    assets: Vec<Asset>,
    selected: HashSet<String>,
    tag: String,
    status: String,
}

impl AssetPicker {
    pub fn register(&self, window: &MainWindow) {
        let view = window.global::<AssetPickerState>();
        let weak = window.as_weak();
        let picker = self.clone();
        view.on_filter(move |tag| {
            if let Some(window) = weak.upgrade() {
                let mut state = picker.state.lock().unwrap();
                state.tag = if tag == ALL_TAGS {
                    String::new()
                } else {
                    tag.to_string()
                };
                state.show_rows(&window);
            }
        });

        let weak = window.as_weak();
        let picker = self.clone();
        view.on_toggle(move |id, checked| {
            if let Some(window) = weak.upgrade() {
                let mut state = picker.state.lock().unwrap();
                if checked {
                    state.selected.insert(id.to_string());
                } else {
                    state.selected.remove(id.as_str());
                }
                state.show_selection(&window);
            }
        });

        let weak = window.as_weak();
        let picker = self.clone();
        view.on_select_entries(move |shown_only| {
            if let Some(window) = weak.upgrade() {
                let mut state = picker.state.lock().unwrap();
                state.select_entries(shown_only);
                state.show_selection(&window);
            }
        });

        let weak = window.as_weak();
        let picker = self.clone();
        view.on_clear_selection(move || {
            if let Some(window) = weak.upgrade() {
                let mut state = picker.state.lock().unwrap();
                state.selected.clear();
                state.show_selection(&window);
            }
        });
    }

    pub fn load(&self, window: &MainWindow, manifest: Option<PathBuf>) {
        let request = self.reset(window, manifest.is_some(), "Loading asset manifest…");
        let weak = window.as_weak();
        let picker = self.clone();
        std::thread::spawn(move || {
            let result = load_project_assets(manifest.as_deref());
            let _ = weak.upgrade_in_event_loop(move |window| {
                let mut state = picker.state.lock().unwrap();
                if state.request != request {
                    return;
                }
                match result {
                    Ok(assets) => {
                        state.assets = assets;
                        state.status.clear();
                    }
                    Err(error) => state.status = format!("Could not load asset manifest. {error}"),
                }
                state.show_manifest(&window);
            });
        });
    }

    pub fn manifest_edited(&self, window: &MainWindow) {
        self.reset(window, true, "Load the asset list to browse this source.");
    }

    fn reset(&self, window: &MainWindow, supplied: bool, status: &str) -> u64 {
        let mut state = self.state.lock().unwrap();
        *state = PickerState {
            request: state.request.wrapping_add(1),
            supplied,
            status: status.to_owned(),
            ..PickerState::default()
        };
        state.show_manifest(window);
        state.request
    }

    /// Captures the manifest entries used by a worker, along with their conflict policy.
    pub fn download(&self, all: bool) -> (Vec<Asset>, bool) {
        let state = self.state.lock().unwrap();
        (state.download(all), !state.supplied)
    }
}

impl PickerState {
    fn matches_tag(&self, asset: &Asset) -> bool {
        self.tag.is_empty() || asset.tags.contains(&self.tag)
    }

    fn select_entries(&mut self, shown_only: bool) {
        let choices = self
            .assets
            .iter()
            .filter(|asset| asset.available_on_host() && (!shown_only || self.matches_tag(asset)))
            .map(|asset| asset.id.clone())
            .collect::<Vec<_>>();
        self.selected.extend(choices);
    }

    fn download(&self, all: bool) -> Vec<Asset> {
        let mut seen = HashSet::new();
        self.assets
            .iter()
            .filter(|asset| asset.available_on_host())
            .filter(|asset| all || self.selected.contains(&asset.id))
            .filter(|asset| seen.insert(asset.id.as_str()))
            .cloned()
            .collect()
    }

    fn show_manifest(&self, window: &MainWindow) {
        let view = window.global::<AssetPickerState>();
        let tags = self
            .assets
            .iter()
            .flat_map(|asset| asset.tags.iter().map(String::as_str))
            .collect::<BTreeSet<_>>();
        view.set_tags(model(
            std::iter::once(ALL_TAGS)
                .chain(tags)
                .map(SharedString::from)
                .collect(),
        ));
        view.set_filter_value(ALL_TAGS.into());
        view.set_has_available(self.assets.iter().any(Asset::available_on_host));
        self.show_rows(window);
    }

    fn show_rows(&self, window: &MainWindow) {
        let view = window.global::<AssetPickerState>();
        let rows = self
            .assets
            .iter()
            .filter(|asset| self.matches_tag(asset))
            .map(|asset| AssetChoice {
                id: asset.id.as_str().into(),
                description: asset.description.as_str().into(),
                size: asset
                    .declared_size()
                    .map_or_else(
                        || "Unknown size".to_owned(),
                        |bytes| format_size(bytes.into()),
                    )
                    .into(),
                availability: if asset.available_on_host() {
                    "Available on this platform"
                } else {
                    "Unavailable on this platform"
                }
                .into(),
                available: asset.available_on_host(),
                selected: self.selected.contains(&asset.id),
            })
            .collect::<Vec<_>>();
        let status = if !self.status.is_empty() {
            self.status.as_str()
        } else if self.assets.is_empty() {
            "This manifest contains no assets."
        } else if rows.is_empty() {
            "No assets match this tag."
        } else {
            ""
        };
        view.set_status(status.into());
        view.set_has_available_shown(rows.iter().any(|row| row.available));
        view.set_rows(model(rows));
        self.show_selection(window);
    }

    fn show_selection(&self, window: &MainWindow) {
        let view = window.global::<AssetPickerState>();
        let rows = view.get_rows();
        for index in 0..rows.row_count() {
            if let Some(mut row) = rows.row_data(index) {
                let selected = self.selected.contains(row.id.as_str());
                if row.selected != selected {
                    row.selected = selected;
                    rows.set_row_data(index, row);
                }
            }
        }

        let mut seen = HashSet::new();
        let mut known_bytes = 0;
        let mut unknown = 0;
        for asset in self
            .assets
            .iter()
            .filter(|asset| self.selected.contains(&asset.id))
        {
            if seen.insert(&asset.id) {
                match asset.declared_size() {
                    Some(bytes) => known_bytes += u128::from(bytes),
                    None => unknown += 1,
                }
            }
        }

        let count = seen.len();
        let summary = match unknown {
            _ if count == 0 => "0 selected".to_owned(),
            0 => format!("{count} selected · {} declared", format_size(known_bytes)),
            _ if count == unknown => format!("{count} selected · Unknown size"),
            _ => format!(
                "{count} selected · {} declared + {unknown} with unknown size",
                format_size(known_bytes)
            ),
        };
        view.set_summary(summary.into());
        view.set_has_selection(count > 0);
    }
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(rows)).into()
}

fn format_size(bytes: u128) -> String {
    const KIB: u128 = 1024;
    const MIB: u128 = KIB * KIB;
    const GIB: u128 = MIB * KIB;
    match bytes {
        ..KIB => format!("{bytes} B"),
        KIB..MIB => format!("{:.1} KiB", bytes as f64 / KIB as f64),
        MIB..GIB => format!("{:.1} MiB", bytes as f64 / MIB as f64),
        _ => format!("{:.1} GiB", bytes as f64 / GIB as f64),
    }
}

#[cfg(test)]
mod tests {
    use super::{AssetPicker, AssetPickerState, MainWindow};
    use crate::gui::tests::HeadlessPlatform;
    use crate::operations::assets::{AssetContext, parse_asset_list};
    use slint::{ComponentHandle, Model};

    #[test]
    fn selecting_shown_keeps_hidden_selections_and_skips_unavailable_assets() {
        let foreign_platform = if cfg!(target_os = "windows") {
            "linux"
        } else {
            "windows"
        };
        let manifest = serde_json::json!({
            "schema_version": 1,
            "assets": [
                {
                    "id": "speech_model",
                    "description": "Speech model",
                    "tags": ["speech"],
                    "source": {
                        "kind": "git",
                        "repo": "https://example.com/assets.git",
                        "ref": "0123456789012345678901234567890123456789"
                    },
                    "files": [{"from": "speech.dat", "to": "speech.dat"}],
                    "license": {"spdx": "MIT", "notice": "speech.dat"}
                },
                {
                    "id": "untagged",
                    "description": "Untagged asset",
                    "source": {
                        "kind": "git",
                        "repo": "https://example.com/assets.git",
                        "ref": "0123456789012345678901234567890123456789"
                    },
                    "files": [{"from": "untagged.dat", "to": "untagged.dat"}],
                    "license": {"spdx": "MIT", "notice": "untagged.dat"}
                },
                {
                    "id": "platform_model",
                    "description": "Platform-specific model",
                    "tags": ["speech"],
                    "platforms": [foreign_platform],
                    "source": {
                        "kind": "git",
                        "repo": "https://example.com/assets.git",
                        "ref": "0123456789012345678901234567890123456789"
                    },
                    "files": [{"from": "platform.dat", "to": "platform.dat"}],
                    "license": {"spdx": "MIT", "notice": "platform.dat"}
                }
            ]
        });
        let assets = parse_asset_list(&manifest.to_string(), AssetContext::Shipped).unwrap();
        slint::platform::set_platform(Box::new(HeadlessPlatform)).unwrap();
        let window = MainWindow::new().unwrap();
        let picker = AssetPicker::default();
        picker.register(&window);
        {
            let mut state = picker.state.lock().unwrap();
            state.assets = assets;
            state.show_manifest(&window);
        }
        let view = window.global::<AssetPickerState>();
        assert_eq!(view.get_rows().row_count(), 3);
        view.invoke_toggle("untagged".into(), true);
        view.invoke_filter("speech".into());
        assert_eq!(view.get_rows().row_count(), 2);
        view.invoke_select_entries(true);
        let selected: Vec<_> = picker
            .download(false)
            .0
            .into_iter()
            .map(|asset| asset.id)
            .collect();
        assert_eq!(selected, ["speech_model", "untagged"]);

        view.invoke_filter("spe".into());
        assert_eq!(view.get_rows().row_count(), 0);
        assert_eq!(picker.download(false).0.len(), 2);
        view.invoke_clear_selection();
        assert!(picker.download(false).0.is_empty());
        view.invoke_filter("All tags".into());
        assert!(view.get_rows().iter().all(|row| !row.selected));
        view.invoke_select_entries(false);
        assert_eq!(picker.download(false).0.len(), 2);
        assert_eq!(picker.download(true).0.len(), 2);
    }
}
