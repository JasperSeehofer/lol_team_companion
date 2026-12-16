# CI check log, run 49705942346 (57180cc93790269a28890179633cb06f8f1a96b8)

Last 300 lines of the Check, lint, unit tests job.

```
=== Format check ===
=== Check SSR target ===
    Updating crates.io index
    Checking lol_team_companion v0.1.0 (/home/runner/work/lol_team_companion/lol_team_companion)
error[E0255]: the name `SoloSyncStatus` is defined multiple times
  --> src/components/solo_sync.rs:46:1
   |
11 | use crate::models::match_data::SoloSyncStatus;
   |     ----------------------------------------- previous import of the type `SoloSyncStatus` here
...
46 | #[server]
   | ^^^^^^^^^ `SoloSyncStatus` redefined here
   |
   = note: `SoloSyncStatus` must be defined only once in the type namespace of this module
   = note: this error originates in the attribute macro `server` (in Nightly builds, run with -Z macro-backtrace for more info)
help: you can use `as` to change the binding name of the import
   |
11 | use crate::models::match_data::SoloSyncStatus as OtherSoloSyncStatus;
   |                                               ++++++++++++++++++++++

For more information about this error, try `rustc --explain E0255`.
error: could not compile `lol_team_companion` (lib) due to 1 previous error
```
