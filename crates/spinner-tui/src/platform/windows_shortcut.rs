use std::path::Path;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{GUID, HSTRING, Interface};

/// Official Win32 `PKEY_AppUserModel_ID` (`{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}`, pid 5).
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C_2855_9F79_4B39_A8D0_E1D4_2DE1_D5F3),
    pid: 5,
};

pub struct ShortcutSpec<'a> {
    pub lnk_path: &'a Path,
    pub target_path: &'a Path,
    pub arguments: &'a str,
    pub working_dir: &'a Path,
    pub description: &'a str,
    pub icon_path: &'a Path,
    pub icon_index: i32,
    pub app_user_model_id: &'a str,
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            #[expect(unsafe_code, reason = "Balance CoInitializeEx on shortcut creation")]
            // SAFETY: Only called when `CoInitializeEx` succeeded on this thread.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line Win32 IShellLinkW + IPropertyStore + IPersistFile sequence"
)]
pub fn create_shortcut_with_aumid(spec: &ShortcutSpec<'_>) -> Result<(), String> {
    #[expect(
        unsafe_code,
        reason = "Win32 ShellLink COM + IPropertyStore to stamp System.AppUserModel.ID"
    )]
    // SAFETY: Standard STA COM creation of ShellLink, setting UTF-16 string properties,
    // stamping PKEY_AppUserModel_ID via IPropertyStore, and persisting to disk.
    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _guard = ComGuard(init_hr.is_ok());

        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("CoCreateInstance(ShellLink) failed: {e}"))?;

        let target_h = HSTRING::from(spec.target_path.as_os_str());
        let args_h = HSTRING::from(spec.arguments);
        let work_h = HSTRING::from(spec.working_dir.as_os_str());
        let desc_h = HSTRING::from(spec.description);
        let icon_h = HSTRING::from(spec.icon_path.as_os_str());
        let lnk_h = HSTRING::from(spec.lnk_path.as_os_str());

        link.SetPath(&target_h)
            .map_err(|e| format!("IShellLinkW::SetPath failed: {e}"))?;
        link.SetArguments(&args_h)
            .map_err(|e| format!("IShellLinkW::SetArguments failed: {e}"))?;
        link.SetWorkingDirectory(&work_h)
            .map_err(|e| format!("IShellLinkW::SetWorkingDirectory failed: {e}"))?;
        link.SetDescription(&desc_h)
            .map_err(|e| format!("IShellLinkW::SetDescription failed: {e}"))?;
        link.SetIconLocation(&icon_h, spec.icon_index)
            .map_err(|e| format!("IShellLinkW::SetIconLocation failed: {e}"))?;

        let store: IPropertyStore = link
            .cast()
            .map_err(|e| format!("QueryInterface(IPropertyStore) failed: {e}"))?;
        let prop = PROPVARIANT::from(spec.app_user_model_id);
        store
            .SetValue(&PKEY_APP_USER_MODEL_ID, &prop)
            .map_err(|e| format!("IPropertyStore::SetValue(AppUserModelID) failed: {e}"))?;
        store
            .Commit()
            .map_err(|e| format!("IPropertyStore::Commit failed: {e}"))?;

        let persist: IPersistFile = link
            .cast()
            .map_err(|e| format!("QueryInterface(IPersistFile) failed: {e}"))?;
        persist
            .Save(&lnk_h, true)
            .map_err(|e| format!("IPersistFile::Save failed: {e}"))?;
    }
    Ok(())
}
