# CI e2e summary

- run: 49708835917
- sha: ec97a67db8844bfa0734128e1f92d4235bb640fc

## Playwright

expected 233, unexpected 1, flaky 0, skipped 0

### [unexpected] solo-sync.spec.ts:65 solo sync on visit > the start page and Learnings sync too; a core champion joins the pool on a click
attempt 1: failed (23907 ms)
```
Error: expect(locator).toBeVisible() failed

Locator:  getByText('Ahri').first()
Expected: visible
Received: hidden
Timeout:  15000ms

Call log:
  - Expect "toBeVisible" with timeout 15000ms
  - waiting for getByText('Ahri').first()
    19 × locator resolved to <span>…</span>
       - unexpected value "hidden"
```
attempt 2: failed (24573 ms)
```
Error: expect(locator).toBeVisible() failed

Locator:  getByText('Ahri').first()
Expected: visible
Received: hidden
Timeout:  15000ms

Call log:
  - Expect "toBeVisible" with timeout 15000ms
  - waiting for getByText('Ahri').first()
    19 × locator resolved to <span>…</span>
       - unexpected value "hidden"
```

## Server log (slow request, inflight, panicked, ERROR)

0 matching lines
```
```
