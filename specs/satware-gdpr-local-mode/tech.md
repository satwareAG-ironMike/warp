# Tech Spec: GDPR local-only mode (satware fork)

**Product spec:** [product.md](product.md) - issues #2, #3

## Egress inventory (2026-08-31, fork at upstream 86cfeb900)

All client egress funnels through `ChannelState::server_root_url()`:

| Destination | Purpose | Evidence |
|---|---|---|
| `app.warp.dev` | API root: GraphQL, REST auth/billing/downloads/OAuth | `crates/warp_core/src/channel/config.rs:59`, `crates/graphql/src/client.rs:107`, `crates/warp_server_client/src/public_api.rs:39` |
| `wss://rtc.app.warp.dev/graphql/v2` | Drive sync + agent event stream | `channel/config.rs:60`, `crates/http_client/src/lib.rs:828-833` |
| `wss://sessions.app.warp.dev` | Session sharing | `channel/config.rs:61` |
| `oz.warp.dev` / staging | Oz dashboard links, workload-identity audience | `channel/config.rs:82`, `app/src/ai/cloud_environments/mod.rs:26` |
| `releases.warp.dev` | Autoupdate fallback artifacts | `channel/config.rs:128`, `crates/warp_tui/src/autoupdate.rs:921` |
| `identitytoolkit/securetoken.googleapis.com` | Firebase Auth sign-in/refresh (API key in source) | `crates/warp_server_auth/src/credentials.rs:199-203`, `crates/firebase/src/lib.rs` |
| `sts/iamcredentials.googleapis.com` | GCP STS/IAP (staging, managed secrets) | `crates/warp_server_client/src/iap.rs:32-38`, `crates/managed_secrets/src/gcp.rs:262` |
| `auth.x.ai` / `accounts.x.ai` | Grok BYOK OAuth (only direct provider egress found) | `crates/ai/src/grok_subscription/oauth.rs:43-63` |
| Sentry + Rudderstack | Crash reporting + telemetry | **`None` on OSS channel** (`channel/state.rs:43-49`); DSN/keys are channel-config injected, not in repo (`app/build.rs:160-217`) |

Agent inference in the default flow is server-proxied: provider names are
labels only (`crates/ai/src/llm_provider.rs:9-18`); run APIs are
`{server_root}/api/v1/agent/tasks` + RTC WS event stream
(`app/src/ai/agent_events/driver.rs`).

Local-only already covers: terminal emulation/PTY (`crates/warp_terminal`),
GPU rendering, SQLite persistence (`crates/persistence`), completions/LSP,
secret redaction (`crates/secret_redaction`), workflows, skills discovery.

## Design

### Phase 1 - local profile + URL overrides (small, unblocks everything)

1. New runtime profile `LocalOnly`, activated by env `WARP_LOCAL_ONLY=1`
   (and a `--local-only` flag on `warp agent run`):
   - `ChannelState::allows_server_url_overrides()` honored for the OSS channel
     when the profile is active; `WARP_SERVER_ROOT_URL` /
     `WARP_WS_SERVER_URL` / `WARP_SESSION_SHARING_SERVER_URL` overrides apply
     (`crates/warp_core/src/channel/mod.rs:43-53`, `channel/state.rs:92-101`).
   - Login gates become no-ops: TUI `RootTuiView` auth gate
     (`crates/warp_tui/src/session.rs`) renders local sessions unauthenticated;
     `warp whoami/login` print a local-mode notice instead of prompting.
   - Cloud-only subcommands (agent CRUD, schedule, secret, environment,
     runner) fail fast with a typed local-mode error envelope.
   - Autoupdate disabled when profile active regardless of setting.
2. Pin the telemetry-off property with a unit test asserting OSS
   `ChannelConfig.telemetry_config == None && crash_reporting_config == None`
   (guards future channel-config changes; `channel/state.rs:43-49`).

### Phase 2 - client-direct inference

New agent harness path in the driver layer (`app/src/ai/agent_sdk/driver.rs`,
sibling to the existing per-harness drivers in `driver/harness/`):

- Config: `provider_endpoint` (base URL), `provider_api_key` (env-ref), both
  settable via the `warp agent run` config file
  (`crates/warp_cli/src/config_file.rs`) and a `--provider-endpoint` flag.
- Implementation: OpenAI-compatible `POST {endpoint}/chat/completions` with
  tool-calling; maps to the internal tool/action model
  (`crates/ai_types/src/agent.rs`). Streaming (SSE) preferred, non-streaming
  fallback. No request fields sent anywhere else; keys read from env at call
  time, never persisted to conversation YAML exports
  (`app/src/ai/agent/conversation_yaml.rs` must redact the endpoint key ref).
- Token usage rows reuse the existing persistence models
  (`crates/persistence/src/model.rs`).

### Phase 3 - egress verification (release gate)

Integration test in `crates/integration/` following existing suite patterns:

- Local HTTP sink on loopback acting as the provider + deny-all default route
  capture; run `warp agent run --local-only -p "..." --output-format json`.
- Assert: sink received the chat completion; zero DNS/TCP attempts to
  `*.warp.dev`/googleapis (assert via sink-side connection log, no packet
  capture dependency).
- CI: build the OSS channel with the existing test pipeline; document the
  capture-sink procedure in `specs/satware-gdpr-local-mode/`.

## Risks

- Driver/tool-model mapping depth: tool-calling fidelity of small local models
  is a quality risk, not a security one - acceptable for automation targets;
  documented in product.md success criteria.
- Upstream merge friction: keep changes confined to the files listed above;
  profile logic gated behind the env/flag so default paths are untouched.
- Feature-flag surface (`crates/warp_features`) may gate some cloud calls
  independently of the profile - Phase 3's egress test is the arbiter, and any
  found gate gets added to Phase 1's force-off list.

## Milestones

| Phase | Deliverable | Test gate |
|---|---|---|
| 1 | local profile, overrides, login bypass, telemetry pin test | unit + TUI smoke |
| 2 | client-direct provider path | local endpoint run, JSON envelope |
| 3 | egress capture-sink suite | zero-warp.dev assertion green |
