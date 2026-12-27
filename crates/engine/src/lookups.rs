use serde_json::Value;
use std::sync::LazyLock;
pub static LOOKUPS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("lookups.json")).expect("checked-in catalog")
});
pub fn lookup_estimate(endpoint: &str) -> f64 {
    LOOKUPS
        .iter()
        .find(|l| l["endpoint"] == endpoint)
        .and_then(|l| l["usd"].as_f64())
        .unwrap_or(0.01)
}
