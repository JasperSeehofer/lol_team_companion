# CI e2e summary

- run: 47949308812
- sha: 94b63b38134415d4c7b2f788ba49a9f8d5b531a0

## Playwright

expected 10, unexpected 1, flaky 0, skipped 0

### [unexpected] frames-m160.spec.ts:345 M160 frames > tree-meta: /tree-drafter with tree open and Edit form open
attempt 1: failed (6860 ms)
```
Error: locator.selectOption: Error: Element is not a <select> element
Call log:
  - waiting for locator('#tree-opponent')
    - locator resolved to <input type="text" id="tree-opponent" placeholder="Riverside Rooks" class="w-full rounded-ctl border border-outline bg-ink-2 px-3 text-primary placeholder:text-muted transition-colors hover:border-secondary data-[force=hover]:border-secondary disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-danger h-9 text-body"/>
  - attempting select option action
    - waiting for element to be visible and enabled
```
attempt 2: failed (7254 ms)
```
Error: locator.selectOption: Error: Element is not a <select> element
Call log:
  - waiting for locator('#tree-opponent')
    - locator resolved to <input type="text" id="tree-opponent" placeholder="Riverside Rooks" class="w-full rounded-ctl border border-outline bg-ink-2 px-3 text-primary placeholder:text-muted transition-colors hover:border-secondary data-[force=hover]:border-secondary disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-danger h-9 text-body"/>
  - attempting select option action
    - waiting for element to be visible and enabled
```

## Server log (slow request, inflight, panicked, ERROR)

0 matching lines
```
```
