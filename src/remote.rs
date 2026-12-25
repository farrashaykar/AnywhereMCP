use anyhow::{Result, ensure};
use std::time::Duration;

pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("AnywhereMCP")
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()?)
}
pub async fn read_json(response: &mut reqwest::Response) -> Result<serde_json::Value> {
    ensure!(response.status().is_success(), "Remote request failed");
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            data.len() + chunk.len() <= 128 * 1024,
            "Provider response too large"
        );
        data.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&data)?)
}
