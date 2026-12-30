# Tom Plus outside Apple's store

Tom Plus is the same optional layer everywhere: exact length, seamless loops, stems, the live mixer and 24-bit WAV. Everything else in Tom is free on every platform. No prices appear here or anywhere in this repo: the apps show what the licensing service answers.

| Edition | Tom Plus | Sold through |
|---|---|---|
| iPhone, iPad, Mac | yes, and a Shortcuts action | the App Store |
| Windows, Linux (`desktop/`) | yes | the licensing service (Stripe's own payment page) |
| Android, direct download (`direct` flavour) | yes | the same |
| Android, Google Play (`play` flavour) | no, and it never mentions it | nothing is sold |

## The release switch

`plus/release.json` has one value, `onSale`. It is **off**. Desktop and direct Android builds read it when they are built. While it is off they show nothing about Tom Plus, unlock nothing (not even with a licence) and never call the licensing service, and the Android app has no network permission. The Play edition never reads it.

Before turning it on:

1. The licensing service's live catalogue needs the product `tom`: licence prefix `TOM1`; apps `tom-windows`, `tom-linux`, `tom-android`; feature `plus`; plans `plus-monthly`, `plus-yearly`, `plus-lifetime`. The apps use exactly these names.
2. `https://wemiller.com/tools/tom/` is where Stripe's page sends people back to (its origin must be allowed by the service). The app claims the purchase by itself, so the page needs to do nothing, but it should say how to change or cancel a plan.
3. Set `onSale` to `true`, let CI pass, and release the desktop and direct Android builds. Listing text that says "no internet connection needed" stays true: only buying and renewing a key use the network.

To look at the screens earlier: a debug desktop build with `TOM_PLUS=sale` (the plans and the key box) or `TOM_PLUS=1` (unlocked), and an Android build with `-PtomPlusPreview`. Neither works in a release desktop build or together with the release signing key.

## Licences

`desktop/src/licence/` and `android/app/src/direct/.../plus/` do the same thing. A licence is checked offline against the public keys pinned in `plus/endpoints.json` (a copy of the service's `clients/endpoints.json`), refreshed in its last week, and works for a week past its date if that fails. A failed or refused call never takes it away; only the service's signed revocation list does. Someone who never bought and never started a purchase causes no call at all, except for the plans when they open the Plus screen. Both run the service's shared test vectors (`desktop/tests/data/licence-vectors.json`).

A key is for one system: a Windows key does not open the Linux or the Android app. Within a week of paying, the payment's session id (`cs_…`) can be typed on another system instead of a key.

## Android releases

`.github/workflows/android.yml` builds and checks both editions on every push. An `android-v*` tag, or a run by hand with "sign" ticked, also signs them; that fails until the owner has made the key with `android/tools/setup-signing.sh` (it stores `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD` as repository secrets and writes `android/signing-cert.sha256`, to commit). A tag makes a draft GitHub prerelease with the direct APK. The Play bundle stays on the run. `desktop-v*` tags do the same for Windows and Linux.
