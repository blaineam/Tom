# Security

Tom is a music maker that runs in your browser and on the command line. It does not upload anything, and we would like to keep it that way.

## How to report a problem

Please report it privately, so it can be fixed before anyone can misuse it:

1. Open this repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Tell us what you found, how to reproduce it, and which version or commit you tested.

Please do not open a public issue or share details elsewhere until a fix is out. Please leave real
personal data, passwords and keys out of the report; made-up examples are plenty.

## What to expect

- A reply within a few days.
- A fix as quickly as we can make a safe one.
- Credit in the release notes, unless you would rather stay unnamed.

## What is in scope

- **Share links:** the hashtag and link formats that carry a seed or a song. Look for script injection, crashes or huge work from a hostile link.
- **The web app:** cross-site scripting, the offline cache (service worker), and anything that sends your music or settings off the device.
- **The command-line tool:** unsafe handling of the files it reads and the files it writes (WAV and MIDI).
- **Radio and workers:** anything that lets a station or a worker run code it should not.

## What is not in scope

- Someone who already has full control of your computer or browser.
- Music you simply do not like; the dials are there for that.

## Supported versions

Only the latest release gets security fixes. Please update before reporting, if you can.

Thank you for helping keep your music private.
