---
title: Wi-Fi Share to Kindle - Plan
type: feat
date: 2026-12-29
topic: wifi-share-kindle
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Wi-Fi Share to Kindle - Plan

## Goal Capsule

- **Objective:** From Calibre Lite, get a book onto a Kindle that has no USB cable and no Amazon round-trip, by serving the file on the local Wi-Fi network for the Kindle's built-in browser to download.
- **Open blockers:** None blocking. One scope fork remains (Outstanding Questions): whether to add on-the-fly EPUB→AZW3 conversion for sharing.
- **Next step:** `ce-plan` turns these requirements into implementation units.

## Product Contract

### Summary

Add a "Share to Kindle over Wi-Fi" action to Calibre Lite: the app runs a small HTTP server on the LAN, shows a one-time URL, and the user opens that URL in the Kindle's built-in browser to download a Kindle-native copy of the book. No USB, no Amazon account, no Bluetooth.

### Problem Frame

Bluetooth is not an option: Kindle firmware exposes Bluetooth only as audio output (Audible, VoiceView) — there is no file-transfer profile, so a computer cannot push a book to a Kindle over Bluetooth regardless of adapters or pairing. Without USB, the Kindle's only ingress paths are (1) Amazon's Send to Kindle over Wi-Fi, already implemented in v0.1.0, which converts EPUB/PDF/DOCX/TXT in Amazon's cloud and needs an internet connection and an Amazon account, and (2) the Kindle's built-in web browser, which can download files served on the same local network. Route (2) is read-only, account-free, offline-friendly, and currently missing from Calibre Lite.

### Key Decisions

- **No Bluetooth feature.** Kindle does not accept files over Bluetooth; nothing an app can do changes that. Governs R1.
- **Local Wi-Fi browser download is the new feature.** It serves only formats the Kindle browser can open natively: AZW3, MOBI, AZW, KFX, PRC and TXT. EPUB, PDF and DOCX are never offered here — they stay on Send to Kindle. Governs R2, R3, R7.
- **One-shot, single-book share.** The server runs only while a share is active, serves only the chosen book behind an unguessable per-session URL token, and stops on its own. No library-wide server. Governs R1, R4, R8.
- **No format conversion in this feature.** An EPUB-only book cannot use the share and says so, pointing at Send to Kindle. Governs R3, R7.

### Requirements

**Starting a share**

- R1. A book's "Share to Kindle over Wi-Fi" action starts a local HTTP server bound to the machine's LAN address, and shows a panel with the URL, a short one-time code path, the network name/address, and a Stop button.
- R2. The share serves only Kindle-native formats attached to the selected book: AZW3, MOBI, AZW, KFX, PRC, TXT. When a book has several such formats, each is listed with its own download link.
- R3. When a book has no Kindle-native format (EPUB-only, PDF-only, DOCX-only), the action is disabled with the explanation: Kindle's browser cannot open EPUB/PDF/DOCX files; use Send to Kindle instead.

**Serving and security**

- R4. The share URL contains an unguessable per-session token; requests without the token get 404. The server is read-only, serves only the shared book's index page and its Kindle-native files, and never lists the library or writes to disk.
- R5. The share ends when the user clicks Stop, closes the window, or 10 minutes pass with no completed download; after that the port stops listening and the URL returns connection refused.
- R6. The Kindle-facing page is plain HTML with no JavaScript required: book title, author, file size, a cover thumbnail when small enough, and one Download button per served file.
- R7. The panel and the Kindle page tell an EPUB-only book's user to use Send to Kindle. The existing Send to Kindle flow is unchanged.

**Status and recovery**

- R8. The app shows the share state live: Waiting for Kindle → Downloaded ✓, with the downloaded file name; a download attempt from a non-Kindle browser still counts as a download.
- R9. The panel includes troubleshooting text for the common failure — "same Wi-Fi as the Kindle; guest networks often block device-to-device traffic; turn off VPNs on the computer".
- R10. The feature works the same on macOS, Windows and Linux; on first use the OS firewall prompt covers private/local networks only.

### Key Flows

- F1. Share a book to the Kindle over Wi-Fi
  - **Trigger:** The user selects a book that has a Kindle-native format and chooses "Share to Kindle over Wi-Fi".
  - **Steps:** App starts the server and shows the panel with the URL → user opens Browser on the Kindle → types the URL → page shows the book → taps Download and confirms → app marks Downloaded ✓ → user clicks Stop (or 10 minutes idle ends it).
  - **Outcome:** The book file is in the Kindle's Documents library and appears on the Kindle Home screen.
- F2. Unguessable URL or missing format
  - **Trigger:** A request arrives without the session token, or the user tries to share an EPUB-only book.
  - **Steps:** Tokenless request gets 404 and the panel still shows Waiting; the EPUB-only action is disabled with the Send to Kindle guidance.
  - **Outcome:** Nothing is served; the user is routed to the working path.

### Acceptance Examples

- AE1. Covers R1, R2, R6. **Given** a book entry with EPUB and AZW3 attached, **when** the user starts a Wi-Fi share, **then** the page offers only the AZW3, and fetching the shown URL from another device on the LAN downloads that AZW3 byte-for-byte.
- AE2. Covers R3, R7. **Given** an EPUB-only book, **when** the user opens its actions, **then** "Share to Kindle over Wi-Fi" is disabled and the explanation names Send to Kindle.
- AE3. Covers R4, R5. **Given** an active share, **when** a request omits the token, **then** it returns 404; after Stop or 10 idle minutes, the URL refuses connections.

### Scope Boundaries

Outside this product's identity: Bluetooth transfer (impossible on Kindle), local network discovery/broadcast (mDNS, casting, AirDrop-style), a permanent library web server, uploading or syncing from the Kindle, QR codes (Kindle has no camera), and any Amazon account or cloud relay.

Deferred for later: on-the-fly EPUB→AZW3 conversion for sharing; multiple simultaneous shares; share duration setting; mDNS hostname so the user can type `calibre-lite.local` instead of an IP address.

### Dependencies / Assumptions

- The Kindle and the computer are on the same Wi-Fi network with client isolation off (home networks normally pass; guest networks and many corporate Wi-Fi networks block it).
- The Kindle browser still supports direct downloads of AZW3/MOBI/AZW/PRC/TXT into the Documents folder (verified as of current firmware; older Kindles are stricter).
- The computer has one LAN IPv4 address to show; if it has several, the panel lists them.

### Outstanding Questions

- Resolve before planning: Keep the share limited to Kindle-native formats, or add an on-the-fly EPUB→AZW3 conversion so EPUB-only books can share? (Recommendation: keep it limited in this feature; conversion is a separate, larger feature.)

### Sources / Research

- Amazon community: "file transfer over bluetooth is not supported" — amazonforum.com/s/question/0D54P00006zSpeHSAS.
- Kindle Bluetooth is audio-only (Audible, VoiceView, Assistive Reader) on models that have it.
- Fangxu Kindle Transfer (Tauri 2 + Rust, open source) documents the same split: Kindle browser downloads AZW3/MOBI/TXT/AZW/KFX/PRC; Send to Kindle handles EPUB/PDF/DOCX/RTF/HTML/images up to 200 MB; it uses the same "local Wi-Fi + Kindle browser" mechanism this feature proposes.
- Kindle steps: Home → menu → Browser (Experimental Browser on older models) → enter URL → download.
