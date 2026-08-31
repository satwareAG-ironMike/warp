use super::{ChannelState, derive_http_origin_from_ws_url};

#[test]
fn wss_becomes_https_and_strips_path() {
    let got = derive_http_origin_from_ws_url("wss://rtc.app.warp.dev/graphql/v2");
    assert_eq!(got.as_deref(), Some("https://rtc.app.warp.dev"));
}

#[test]
fn ws_becomes_http_and_preserves_port() {
    let got = derive_http_origin_from_ws_url("ws://localhost:8080/graphql/v2");
    assert_eq!(got.as_deref(), Some("http://localhost:8080"));
}

#[test]
fn unparseable_input_returns_none() {
    assert!(derive_http_origin_from_ws_url("not a url").is_none());
    assert!(derive_http_origin_from_ws_url("https://app.warp.dev").is_none());
}

/// Pins the OSS channel's telemetry-off property: the config ships with no
/// telemetry and no crash-reporting config, so no event or report can egress
/// even if calling code is wired up. Guards future channel-config changes.
#[test]
fn oss_channel_config_pins_telemetry_and_crash_reporting_off() {
    let state = ChannelState::init();
    assert!(state.config.telemetry_config.is_none());
    assert!(state.config.crash_reporting_config.is_none());
    assert!(!ChannelState::is_telemetry_available());
    assert!(!ChannelState::is_crash_reporting_available());
}

/// Single test (not parallel cases) because the local-only flag is process
/// global; it must end with the flag off so sibling tests see the default.
#[test]
fn local_only_profile_enables_server_url_overrides_on_oss() {
    ChannelState::set_local_only(false);
    assert!(!ChannelState::allows_server_url_overrides());

    ChannelState::set_local_only(true);
    assert!(ChannelState::is_local_only());
    assert!(ChannelState::allows_server_url_overrides());

    ChannelState::set_local_only(false);
    assert!(!ChannelState::is_local_only());
    assert!(!ChannelState::allows_server_url_overrides());
}
