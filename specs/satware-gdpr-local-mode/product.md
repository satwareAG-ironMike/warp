# Product Spec: GDPR local-only mode (satware fork)

**Issues:** satwareAG-ironMike/warp#2 (client-direct inference), satwareAG-ironMike/warp#3 (headless without account)
**Fork:** satwareAG-ironMike/warp (upstream: warpdotdev/warp)

## Summary

Add a GDPR-adapted operating mode in which the Warp client performs agent runs
with **zero warp.dev network traffic**: inference goes client-direct to a
user-supplied OpenAI-compatible endpoint, login is not required, and telemetry
stays off. The existing OSS channel already ships with telemetry, crash
reporting, autoupdate, and managed-MCP configs set to `None`; this spec makes
the remaining server coupling optional.

## Problem

satware AG evaluates Warp as an agent runtime (harness evaluation, 2026-08-31).
GDPR / Zero-Trust / AI-Act compliance-by-design are mandatory constraints with
EU-hosted infrastructure. Today every agent run transits `app.warp.dev`
(GraphQL, RTC event stream, REST task APIs), BYOK provider keys attach to
requests server-side, and the TUI is login-gated before any agent use. Client
code with repo content and prompts must not egress to a third-party cloud, and
automation targets must run without interactive account bootstrap.

## Goals

- `warp agent run` completes a full agent run against a local OpenAI-compatible
  endpoint (e.g. llama.cpp / lemonade / vLLM) with no packet to any warp.dev
  host, verifiable by a capture sink.
- Local-only profile for TUI and CLI: no login gate, no cloud-only features
  surfaced, clear errors instead of login prompts when cloud features are
  invoked.
- Server-URL overrides honored on the OSS channel when a local profile is
  active (today: `allows_server_url_overrides()` returns `false` for Oss).
- Telemetry/crash/autoupdate remain structurally off in the fork (OSS defaults)
  and a test pins that these configs stay `None`.

## Non-goals

- Hook/plugin interface (tracked separately, issue #4).
- Re-implementing Oz cloud features (schedules, environments, secrets) locally.
- Provider integrations beyond OpenAI-compatible chat completions (no native
  Anthropic/Google client-direct paths in v1).
- Changing behavior of Stable/Preview channels or upstream default builds.

## Success criteria

1. Capture-sink test: fresh profile, local-only mode, `warp agent run -p "list
   files" --output-format json` against a local endpoint - zero connections to
   `*.warp.dev` (asserted in an integration test with a deny-all proxy).
2. BYOK keys configured for the local endpoint never appear in any request to
   warp.dev (by construction: no such request exists).
3. TUI starts to a usable local session list with no account.
4. Upstream sync stays clean: changes confined to the listed files plus new
   tests; no upstream behavior changes without the local profile active.
