# Google Play and Microsoft Store plan for Tom

Status 2026-12-16: prepared locally. Nothing has been entered into Play Console or Partner Center, nothing uploaded, nothing submitted. Every console step waits for the owner's go typed in the session doing it. No prices appear here or in any listing.

## What is prepared in the repo

| Item | Where |
|---|---|
| Play listing text, 9 locales (title, short <= 80, full) | `android/play/listings/<locale>/` (same layout as Blip) |
| Microsoft Store listing text, 9 locales | `desktop/store/listings/<lang>.json` (MS codes en-us, de, es, fr, it, ja, ko, pt-br, zh-cn) |
| Store name | **Tom Music Machine** on both (App Store name, Play app, and the reserved Partner Center name) |
| Product-id mismatch | fixed in `docs/NATIVE.md`: code and App Store Connect use `com.blainemiller.Tom.pro.monthly`, `.pro.yearly` and `com.blainemiller.Tom.lifetime`. The old `.plus.*` text was only ever in that doc |

Listing copy deliberately says nothing about paid extras: the Play build has no paid unlock (no Play Billing, owner rule) and Windows v1 ships every paid extra locked (`desktop/src/plus.rs`), so advertising Tom Plus there would be advertising something the buyer cannot get. When direct-Android or Windows purchase ships, add the optional-paid paragraph from `docs/STORE.md` (optional, funds features and OS fixes, one person maintains 24+ apps) and no price.

Copy avoids the word "Free" in the Play short description (Play flagged that for Blip's promotion eligibility); "open source" is there instead. Translations are mine; nothing says they were reviewed by a native speaker.

## Play Console declarations (proposed answers, all derived from the manifest)

- App: `com.blainemiller.tom`, free, app already created. Category Music & Audio. Contact email and privacy URL `https://wemiller.com/privacy/` (the page needs a Tom paragraph in 9 languages, as Blip got; not written yet).
- Data safety: **no data collected, none shared.** There is no `INTERNET` permission (manifest comment says so), no analytics, no ads, no account. Songs and saved links stay on the device. `allowBackup="true"` means Android's device backup may copy the saved-songs file to the user's own Google backup; Play does not count that as collection, but say if you want it switched off.
- Ads: No. Advertising ID: No. Content rating questionnaire: all No, expected Everyone / PEGI 3. Target audience: 13+ (not designed for children). News, health, financial, government, COVID, gambling: No. App access: no login, nothing restricted.
- Foreground service: type `mediaPlayback` is declared (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`); Play needs the usual one-line "user-initiated music playback" justification and a short demo video link. `POST_NOTIFICATIONS` is for the playback notification only; `WAKE_LOCK` keeps playback running with the screen off.
- targetSdk 36 already.

## Build and CI plan

Same path as Blip and the owner's tag rule (store publishes come from a GitHub release tag through CI and the store APIs, with portal-only first-time forms done by hand):

1. **Play signing.** Android has no release signing config yet. Create `~/.android-keys/tom` (alias `tom`), enable Play App Signing with this as the upload key, and set repo secrets for the key and `PLAY_SERVICE_ACCOUNT_JSON`. Reuse the per-app `blip-play-publisher` pattern: a Tom-only service account with "Edit and delete draft apps" (without it `:validate` returns 403).
2. **Workflows.** Port Blip's `play.yml` and `play.mjs` (listings, images, AAB to the internal/closed track; manual or on a tag `android-v*`). Add `android.yml` with the signed AAB build (`tomVersionCode`/`tomVersionName` Gradle properties already exist), pinned to full SHAs per repo policy.
3. **First AAB is manual** for a new Play app (Play wants it in the console once); after that CI uploads.
4. **Closed test:** Play requires 12 testers for 14 days before production. Use the existing open group `appsbyblaine-testers@googlegroups.com`; testers still opt in per app.
5. **Microsoft Store.** Partner Center name is reserved (submit within 3 months of reservation). Needs repo vars `TOM_MSIX_IDENTITY_NAME`, `TOM_MSIX_PUBLISHER`, `TOM_MSIX_PUBLISHER_DISPLAY` (the manifest template uses `@IDENTITY_NAME@`, `@PUBLISHER@`, `@PUBLISHER_DISPLAY@`; take the values from Partner Center > Product identity). Then Blip's flow: `msstore publish --noCommit`, a `ms-submit.mjs` port builds the API draft, portal-only pages by hand (Properties with privacy URL, Age ratings, Pricing with the free option and USD picked explicitly), then portal "Submit for certification". The CLI commit fails for the age rating and a recreated draft loses portal fields; both are known.
6. The desktop CI also needs a signed MSIX step (today `desktop.yml` only checks an unsigned pack); the Store signs it on ingestion.

## Screenshots

None can be made yet without breaking the QA rules:

- **Android:** only in the Hank guest or CI emulator (no emulator on the host). Capture phone and 10-inch tablet, 9 locales as for Blip (Monkr frames, feature graphic 1024x500).
- **Windows:** the app has a fixed-scene mode (`desktop/src/scene.rs`) and CI already uploads screenshots; a `store-screens.yml` like Blip's (compose to 1920x1080 PNG) is the port. Real Windows rendering was only seen through CI so far.
- Headlines must follow the owner bars: no yellow/gold/amber, gecko green accent only, realistic staged songs, no pancakes.

## Needs from the owner

1. Go (typed in the session that does it) to start each console: Play Console (declarations, closed test) and Partner Center (Properties, age rating, pricing).
2. Create or approve a Tom-only Play service account and the upload key; set `PLAY_SERVICE_ACCOUNT_JSON` and the MSIX identity vars (or say which session may do it).
3. Approve the IARC terms for the content rating (Play and Microsoft), all-No answers.
4. Approve the Tom privacy paragraph on wemiller.com/privacy/ in 9 languages.
5. Confirm Android `allowBackup` stays on.
6. Still unanswered from earlier: whether Tom Plus should ever gate the plain WAV save (it is free today).
