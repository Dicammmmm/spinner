use std::sync::Arc;

use spinner_core::model::ApiError;

use crate::commands::doctor_checks::{
    CheckResult, CheckStatus, check_client_id, check_keyring, check_oauth, check_web_api,
};
use crate::commands::doctor_env::{check_soloist, check_terminal};
use crate::spotify::client::WebApiClient;
use crate::store::config::AppConfig;

pub use crate::commands::doctor_checks::{
    evaluate_token_age, format_hh_mm_ss, format_keyring_failure,
};

async fn check_connect_devices(client: Option<&Arc<WebApiClient>>) -> CheckResult {
    let Some(client) = client else {
        return CheckResult {
            name: "5. Connect Devices",
            status: CheckStatus::Fail,
            detail: "Skipped (not authenticated).".to_string(),
            remediation: None,
        };
    };
    match client.connect_devices().await {
        Ok(devs) if devs.is_empty() => CheckResult {
            name: "5. Connect Devices",
            status: CheckStatus::Warn,
            detail: "No active Spotify Connect device detected.".to_string(),
            remediation: Some(
                "Launch `spinner` to start managed Soloist playback automatically.".to_string(),
            ),
        },
        Ok(devs) => CheckResult {
            name: "5. Connect Devices",
            status: CheckStatus::Pass,
            detail: format!("{} device(s) visible", devs.len()),
            remediation: None,
        },
        Err(ApiError::PremiumRequired | ApiError::Forbidden(_)) => CheckResult {
            name: "5. Connect Devices",
            status: CheckStatus::Fail,
            detail: "Playback permission denied or Premium lapsed.".to_string(),
            remediation: Some(
                "Run `spinner setup --reauth` or verify Spotify Premium.".to_string(),
            ),
        },
        Err(err) => CheckResult {
            name: "5. Connect Devices",
            status: CheckStatus::Warn,
            detail: err.to_string(),
            remediation: None,
        },
    }
}

pub async fn run_doctor(config: &AppConfig) -> Result<bool, ApiError> {
    let mut results = Vec::with_capacity(7);

    let (keyring_res, keyring_opt) = check_keyring();
    results.push(keyring_res);

    let (client_res, client_id_opt) = check_client_id(config);
    results.push(client_res);

    let (oauth_res, auth_opt) = check_oauth(config, client_id_opt, keyring_opt).await;
    results.push(oauth_res);

    let client_opt = match auth_opt {
        Some(a) => Some(Arc::new(WebApiClient::try_new(a)?)),
        None => None,
    };
    results.push(check_web_api(client_opt.as_ref()).await);
    results.push(check_connect_devices(client_opt.as_ref()).await);
    results.push(check_terminal(config));
    results.push(check_soloist(config).await);

    let mut all_ok = true;
    for r in &results {
        println!("{} {} — {}", r.status.tag(), r.name, r.detail);
        if let Some(rem) = &r.remediation {
            println!("       -> {rem}");
        }
        if r.status == CheckStatus::Fail {
            all_ok = false;
        }
    }
    Ok(all_ok)
}
