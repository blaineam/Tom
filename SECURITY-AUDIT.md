# Security Audit

- **Last audit:** 2026-12-09 (AI-assisted, Claude, iterative loop)
- **Audited commit:** 6120e7affa2ce687e8cb8f0181e31b9defb8ec33
- **Result:** clean after 2 passes
- **Method:** see AUDIT-PROMPT.md template (checklist + fix-until-clean loop)

Secrets history (gitleaks, 33 commits): clean. Web app uses no innerHTML or eval. CI: read-only permissions, auto-merge workflow is gated and uses env vars.

## Findings fixed
| # | Severity | Area | Summary | Fix commit |
|---|----------|------|---------|------------|
| 1 | Medium | Path traversal / DNS rebinding | tom compose served files with join(ROOT,'web',p) checked only by startsWith(ROOT), so /../ paths reached .git/, package.json and anything inside the repo or a sibling directory sharing the prefix, and a malformed %-escape crashed the process; it now resolves, confines to web/ and lib/, answers only to loopback Host headers, and returns 400 on bad input (regression test added) | e89d682 |

## Accepted risks (do not re-raise)
- The tom.wemiller.com redirect page forwards saved songs and settings to the new origin in the URL fragment (never sent to a server). The importing side lives in the portfolio repo and was not audited here.

## Owner action required
- Confirm the importer for #tom-import in the portfolio repo (blaineam.github.io) only accepts tom:* keys and validates the JSON; it is outside this repo.

## History
| Date | Commit | Passes | Result |
|------|--------|--------|--------|
| 2026-12-09 | 6120e7a | 2 | clean after 2 passes |
