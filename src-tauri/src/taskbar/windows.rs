//! The Windows side of the menu (`ICustomDestinationList`). Everything here runs on the taskbar
//! thread, which owns its own COM apartment: nothing touches the interface thread.
use super::entries::{self, Content, Site};
use super::icons;
use crate::error_log::{self, Level};
use crate::launch_action::{NEW_PRIVATE_WINDOW_FLAG, NEW_WINDOW_FLAG};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};
use windows::core::{Interface, HSTRING};
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
    SetCurrentProcessExplicitAppUserModelID, ShellLink,
};

const PRIVATE_ICON: &[u8] = include_bytes!("../../icons/jumplist-private.ico");
const PRIVATE_ICON_FILE: &str = "jumplist-private.ico";

pub fn set_process_app_id(id: &str) -> Result<(), String> {
    // SAFETY: the string outlives the call.
    unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) }
        .map_err(|e| e.to_string())
}

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("{what}: {error}")
}

pub struct Publisher {
    app: AppHandle,
    app_id: String,
    executable: PathBuf,
    data: PathBuf,
    /// What the menu shows now, so an unchanged menu is not rebuilt.
    published: Option<Content>,
    /// True after Windows refuses site categories with access denied (recently opened items off).
    categories_refused: bool,
}

impl Publisher {
    pub fn new(app: &AppHandle) -> Result<Self, String> {
        // SAFETY: first COM call of this thread, which lives as long as the process.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(failed("COM could not start"))?;
        Ok(Self {
            app: app.clone(),
            app_id: super::app_id(&app.config().identifier),
            executable: std::env::current_exe().map_err(|e| e.to_string())?,
            data: app.path().app_data_dir().map_err(|e| e.to_string())?,
            published: None,
            categories_refused: false,
        })
    }

    pub fn publish(&mut self, content: &Content) -> Result<(), String> {
        if self.published.as_ref() == Some(content) {
            return Ok(());
        }
        let removed = entries::load_removed(&self.app)?;
        // SAFETY: COM objects created and used on this thread only.
        let (removed_now, used) = unsafe { self.rebuild(content, &removed) }?;
        icons::keep_only(&self.data.join(icons::FOLDER), &used);
        if removed_now != removed {
            entries::store_removed(&self.app, &removed_now)?;
        }
        self.published = Some(content.clone());
        Ok(())
    }

    /// Returns the entries the person has removed and the icon files in use.
    unsafe fn rebuild(
        &mut self,
        content: &Content,
        removed: &[String],
    ) -> Result<(Vec<String>, HashSet<PathBuf>), String> {
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)
                .map_err(failed("the jump list could not be created"))?;
        list.SetAppID(&HSTRING::from(self.app_id.as_str()))
            .map_err(failed("the jump list identity was refused"))?;
        let mut slots = 0u32;
        let taken: IObjectArray = list
            .BeginList(&mut slots)
            .map_err(failed("the jump list could not be opened"))?;
        let filled = self.fill(&list, content, slots as usize, removed, &taken);
        match filled {
            Ok(result) => {
                list.CommitList()
                    .map_err(failed("the jump list could not be saved"))?;
                Ok(result)
            }
            Err(error) => {
                error_log::ignored(list.AbortList());
                Err(error)
            }
        }
    }

    unsafe fn fill(
        &mut self,
        list: &ICustomDestinationList,
        content: &Content,
        slots: usize,
        removed: &[String],
        taken: &IObjectArray,
    ) -> Result<(Vec<String>, HashSet<PathBuf>), String> {
        let removed = entries::remember_removed(removed, removed_keys(taken));
        let labels = entries::labels(content.portuguese);
        let (visited, closed) = entries::choose(content, slots, &removed);
        let mut used = HashSet::new();
        for (name, sites) in [(labels.visited, visited), (labels.closed, closed)] {
            if sites.is_empty() {
                continue;
            }
            let links = sites
                .into_iter()
                .map(|site| self.site_link(site, &mut used))
                .collect::<Result<Vec<_>, _>>()?;
            // Windows refuses categories when the person turned off recently opened items. The
            // tasks are still published; report access-denied once per session instead of repeating.
            match list.AppendCategory(&HSTRING::from(name), &collection(&links)?) {
                Ok(()) => self.categories_refused = false,
                Err(error) => {
                    let access_denied = error.code() == windows::Win32::Foundation::E_ACCESSDENIED;
                    if !access_denied || !self.categories_refused {
                        if access_denied {
                            self.categories_refused = true;
                        }
                        error_log::report(
                            Level::Info,
                            "taskbar",
                            "Windows did not accept a list of sites in the taskbar menu",
                            &error.to_string(),
                        );
                    }
                }
            }
        }
        let private_icon = self.private_icon(&mut used);
        let tasks = [
            self.link(
                labels.new_window,
                &entries::task_arguments(NEW_WINDOW_FLAG),
                &self.executable,
            )?,
            self.link(
                labels.new_private_window,
                &entries::task_arguments(NEW_PRIVATE_WINDOW_FLAG),
                &private_icon,
            )?,
        ];
        list.AddUserTasks(&collection(&tasks)?)
            .map_err(failed("the jump list tasks were refused"))?;
        Ok((removed, used))
    }

    unsafe fn site_link(
        &self,
        site: &Site,
        used: &mut HashSet<PathBuf>,
    ) -> Result<IShellLinkW, String> {
        let folder = self.data.join(icons::FOLDER);
        let icon = site
            .icon
            .as_deref()
            .and_then(|png| match icons::write(&folder, png) {
                Ok(path) => {
                    used.insert(path.clone());
                    Some(path)
                }
                Err(details) => {
                    error_log::report(
                        Level::Info,
                        "taskbar",
                        "A site icon could not be used in the taskbar menu",
                        &details,
                    );
                    None
                }
            });
        self.link(
            &site.title,
            &entries::site_arguments(&site.url),
            icon.as_deref().unwrap_or(&self.executable),
        )
    }

    /// The icon of the private window task; Spark's own icon if it cannot be written.
    fn private_icon(&self, used: &mut HashSet<PathBuf>) -> PathBuf {
        let folder = self.data.join(icons::FOLDER);
        let path = folder.join(PRIVATE_ICON_FILE);
        let written =
            std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, PRIVATE_ICON));
        match written {
            Ok(()) => {
                used.insert(path.clone());
                path
            }
            Err(error) => {
                error_log::ignored::<(), _>(Err(error));
                self.executable.clone()
            }
        }
    }

    /// A shortcut that starts Spark with `arguments`.
    unsafe fn link(
        &self,
        title: &str,
        arguments: &str,
        icon: &Path,
    ) -> Result<IShellLinkW, String> {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(failed("a shortcut could not be created"))?;
        link.SetPath(&HSTRING::from(self.executable.as_path()))
            .and_then(|()| link.SetArguments(&HSTRING::from(arguments)))
            .and_then(|()| link.SetIconLocation(&HSTRING::from(icon), 0))
            .map_err(failed("a shortcut could not be filled"))?;
        let properties: IPropertyStore = link
            .cast()
            .map_err(failed("a shortcut has no properties"))?;
        properties
            .SetValue(&PKEY_Title, &PROPVARIANT::from(title))
            .and_then(|()| properties.Commit())
            .map_err(failed("a shortcut could not be named"))?;
        Ok(link)
    }
}

unsafe fn collection(links: &[IShellLinkW]) -> Result<IObjectArray, String> {
    let collection: IObjectCollection =
        CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)
            .map_err(failed("a list of shortcuts could not be created"))?;
    for link in links {
        collection
            .AddObject(link)
            .map_err(failed("a shortcut could not be listed"))?;
    }
    collection
        .cast()
        .map_err(failed("a list of shortcuts could not be read"))
}

/// The entries the person removed from the menu since it was last saved. Windows refuses a list that
/// brings one of them back.
unsafe fn removed_keys(taken: &IObjectArray) -> Vec<String> {
    let count = match taken.GetCount() {
        Ok(count) => count,
        Err(error) => {
            error_log::ignored::<(), _>(Err(error));
            return Vec::new();
        }
    };
    (0..count)
        .filter_map(|index| {
            // Other kinds of items are not ours.
            let link: IShellLinkW = taken.GetAt(index).ok()?;
            let mut buffer = [0u16; 2048];
            link.GetArguments(&mut buffer).ok()?;
            let length = buffer.iter().position(|unit| *unit == 0)?;
            Some(entries::removal_key(&String::from_utf16_lossy(
                &buffer[..length],
            )))
        })
        .collect()
}
