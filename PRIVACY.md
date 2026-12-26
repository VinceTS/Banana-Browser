# Banana Browser — Privacy Policy

**Effective Date:** December 26, 2026  
**Canonical Web URL:** [https://duongbirken.deta.vn/banana-browser/privacy](https://duongbirken.deta.vn/banana-browser/privacy)  
**Publisher:** Duong Birken (Le Thai Binh Duong — StepWell Co., Ltd.)

---

## 1. Zero Personal Data Collection & Zero Telemetry

**Banana Browser** is an open-source, local-first desktop web browser written in Rust. We do **not** operate any telemetry, analytics, crash-reporting, or user-tracking servers:

- **Zero Account Requirement:** Banana Browser requires no sign-up, login, or cloud account.
- **Zero Browsing History Collection:** We never collect, transmit, store, sell, or share your browsing history, visited URLs, search queries, cookies, passwords, IP addresses, hardware identifiers, or downloaded files.

## 2. Local On-Device Storage Only (`%LOCALAPPDATA%\BananaBrowser\`)

All user configuration and multi-account profile data remain strictly on your local Windows 10/11 device:

1. **Preferences (`settings.json`):** Stores your chosen interface language (`EN` / `VI`), optional Memory Saver RAM cap, and default profile selection.
2. **Isolated Multi-Account Profiles (`profiles.json` & `containers/<profile_id>/`):** Stores custom profile names, avatar ring colors, and strictly separated website cookies, `localStorage`, and `IndexedDB` partitions. Private (Incognito) sessions run purely in ephemeral RAM and are wiped upon exit.
3. **Offline Network Shield (`custom_filters.txt`):** Ad blocking (`adblock-rust`) and anti-phishing heuristics run 100% locally in memory without sending visited URLs to external cloud lookup APIs.

## 3. Microsoft Edge WebView2 Runtime Disclosure

Banana Browser renders web content using the operating system's evergreen **Microsoft Edge WebView2 Runtime** provided by Microsoft Corporation on Windows 10 and Windows 11, initialized with background sync and telemetry flags disabled. The Windows WebView2 runtime component is governed by the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement).

## 4. User-Initiated External Network Connections

External network requests occur only when initiated or configured by the user:

- **Visited Websites & Search Engines:** Direct connections to websites you navigate to or search queries submitted to DuckDuckGo (default search bar provider).
- **Optional Inline Bilingual Translation (`Alt + A`):** Only when explicitly triggered by the user, visible paragraph text on the active tab is sent over HTTPS to Google Translate's public endpoint to display inline translations.
- **Software Updates:** Microsoft Store installations receive updates exclusively through the Microsoft Store client. Standalone GitHub installations query `api.github.com/repos/duongbirken2510/Banana-Browser/releases/latest` over Windows TLS 1.3 (toggleable anytime via *About & Update → Auto-Check: OFF*).

## 5. Local Data Deletion Controls

- **Per-Profile Wipe:** Open *Profiles & Containers* (top-right Profile Ring) and click **Clear Session (`↺`)** to erase all cookies/logins for a profile, or **Delete (`🗑️`)** to permanently remove a custom profile and its local folder.
- **Complete Uninstallation:** Uninstall Banana Browser via *Windows Settings → Apps → Installed Apps* and remove `%LOCALAPPDATA%\BananaBrowser` to erase all local files.

## 6. Contact

- **Email:** [duongbirken@gmail.com](mailto:duongbirken@gmail.com)
- **Support Page:** [https://duongbirken.deta.vn/banana-browser/support](https://duongbirken.deta.vn/banana-browser/support)
- **Open-Source Repository:** [https://github.com/duongbirken2510/Banana-Browser](https://github.com/duongbirken2510/Banana-Browser)
