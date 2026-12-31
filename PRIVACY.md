# Shawn — Privacy Policy

**Last Updated:** December 2026

## 1. Zero Telemetry, Zero Accounts, Zero Tracking

**Shawn** is an open-source, local-first desktop web browser written in Rust for Windows 10/11. We do **not** operate any telemetry, analytics, crash-reporting, or user-tracking servers:

- **Zero Account Requirement:** Shawn requires no sign-up, login, or cloud account.
- **Zero Analytics or Telemetry:** Shawn does not collect browsing history, URLs, search queries, IP addresses, hardware identifiers, or usage metrics.
- **Zero Third-Party Favicon Leaks:** Shawn never queries external favicon proxy services; tab icons are fetched solely inside each tab's own isolated/proxied/incognito context without cookies.

## 2. Local On-Device Storage Only (`%LOCALAPPDATA%\Shawn\`)

All browser settings, bookmarks, history, speed dial shortcuts, custom adblock filters, and profile containers are stored strictly on your local device inside `%LOCALAPPDATA%\Shawn\`:

- **Profile Isolation:** Each Multi-Account Profile uses its own isolated WebView2 data folder under `%LOCALAPPDATA%\Shawn\containers\<profile_id>\`.
- **Encrypted Proxy Credentials:** Per-profile proxy credentials are encrypted at rest with **Windows DPAPI (`CryptProtectData`, current-user scope)** in fail-closed mode and are never exposed to webpage DOMs or Shell UI memory.
- **Private / Incognito Mode:** Private tabs use ephemeral incognito contexts and never write visits to `history.json` or `pinned_tabs.json`.
- **Full-Profile Panic Wipe:** Triggering Panic Wipe clears cookies, cache, storage across all non-incognito profiles, browsing history, download history, shield logs, and active sessions immediately.

## 3. Web Rendering Runtime (Microsoft Edge WebView2)

Shawn renders web pages using the operating system's evergreen **Microsoft Edge WebView2 Runtime** on Windows 10 and Windows 11, configured with `StrictOriginIsolation`, Private Network Access protection, native Tracking Prevention, and W3C Global Privacy Control (`navigator.globalPrivacyControl = true`). The OS WebView2 runtime component is governed by the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement).

## 4. Optional Network Features (User-Initiated or Configurable)

Shawn only initiates non-webpage network connections for explicit browser features, each restricted by strict HTTPS host allowlists:

- **Encrypted DNS (DoH):** Connects directly to literal-IP resolvers (`1.1.1.1`, `94.140.14.14`, `8.8.8.8`) over HTTPS when enabled.
- **Live Anti-Phishing Feed:** Periodically refreshes community scam domain blocklists over TLS 1.3 (`raw.githubusercontent.com`, `urlhaus.abuse.ch`).
- **Inline Translation (`EN ↔ VI`):** Sends selected text or visible paragraphs over HTTPS only when you trigger translation (routed through the active profile's proxy if configured).
- **Software Updates:** Queries GitHub Releases over HTTPS (`api.github.com` / `github.com`) with mandatory `SHA-256` and Windows Authenticode anti-downgrade verification (can be disabled via *About & Update → Auto-Check: OFF*).

## 5. Complete Uninstallation

Uninstall Shawn via *Windows Settings → Apps → Installed Apps* and delete `%LOCALAPPDATA%\Shawn` to permanently remove all local data.
