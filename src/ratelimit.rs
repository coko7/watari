use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use governor::middleware::NoOpMiddleware;
use tower_governor::GovernorLayer;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::SmartIpKeyExtractor;

/// Per-client limit: a burst of 10, then one request per second. Each call
/// returns a layer with its own counters. watari.md §12 names the routes that
/// need limiting but no exact quotas.
///
/// Keyed on the client IP from `X-Forwarded-For`, since behind the reverse
/// proxy every peer IP is the proxy's. Clients can spoof that header if Watari
/// is reachable without going through the proxy.
pub fn governor_layer() -> GovernorLayer<SmartIpKeyExtractor, NoOpMiddleware, Body> {
    let config = Arc::new(
        GovernorConfigBuilder::default()
            // Seconds per replenished request, not requests per second.
            .per_second(1)
            .burst_size(10)
            .key_extractor(SmartIpKeyExtractor)
            .finish()
            .expect("static governor config is always valid"),
    );

    // Drop idle IPs, or the counters would grow forever.
    let limiter = config.limiter().clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            limiter.retain_recent();
        }
    });

    GovernorLayer::new(config)
}
