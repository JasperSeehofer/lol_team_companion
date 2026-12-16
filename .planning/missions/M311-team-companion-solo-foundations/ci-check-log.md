# CI check log, run 49706426444 (4e05dbf38d8e40ce76d83dad9f5e01c7e96acd24)

Last 300 lines of the Check, lint, unit tests job.

```
=== Format check ===
=== Check SSR target ===
    Updating crates.io index
    Checking lol_team_companion v0.1.0 (/home/runner/work/lol_team_companion/lol_team_companion)
error[E0382]: use of moved value
   --> src/pages/match_detail.rs:403:25
    |
403 | / ...   view! {
404 | | ...       <Tr highlight=active current=is_user on:mouseenter=move |_| enter() on:mouseleave=move |_| leave() on:focusin=move |_| ...
405 | | ...           <Td>
406 | | ...               <Button
...   |
420 | | ...               <span class="flex h-9 min-w-0 items-center gap-2" data-player-cell=is_user.then_some("you")>
    | |                    ---- value moved into closure here
...   |
426 | | ...                           {shown_name(&p).to_string()}
    | |                                            - variable moved due to use in closure
...   |
442 | | ...       </Tr>
443 | | ...   }.into_any()
    | |_______^ value used here after move
    |
    = note: move occurs because value has type `MatchParticipant`, which does not implement the `Copy` trait
    = note: this error originates in the macro `view` (in Nightly builds, run with -Z macro-backtrace for more info)

For more information about this error, try `rustc --explain E0382`.
error: could not compile `lol_team_companion` (lib) due to 1 previous error
```
