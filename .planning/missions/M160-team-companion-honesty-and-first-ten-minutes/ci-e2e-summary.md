# CI e2e summary

- run: 47949304304
- sha: 476834c02dce93ca689c0588674bf90ef1136e48

## Playwright

expected 228, unexpected 1, flaky 0, skipped 0

### [unexpected] tree-meta.spec.ts:17 tree meta: pick a dossier when creating, rename via Edit, title shows vs {dossier}
attempt 1: failed (12036 ms)
```
Error: expect(locator).toHaveText(expected) failed

Locator: getByTestId('tree-title')
Expected: "MetaTree_1796691266297"
Timeout: 5000ms
Error: element(s) not found

Call log:
  - Expect "toHaveText" with timeout 5000ms
  - waiting for getByTestId('tree-title')
```
attempt 2: failed (12566 ms)
```
Error: expect(locator).toHaveText(expected) failed

Locator: getByTestId('tree-title')
Expected: "MetaTree_1796691279839"
Timeout: 5000ms
Error: element(s) not found

Call log:
  - Expect "toHaveText" with timeout 5000ms
  - waiting for getByTestId('tree-title')
```

## Server log (slow request, inflight, panicked, ERROR)

0 matching lines
```
```
