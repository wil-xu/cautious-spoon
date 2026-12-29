# workedin — a LinkedIn-style TUI with fictional coworkers

A terminal app that copies the linkedin.com experience: a feed of posts from
coworkers, invitations and suggested connections, a job board with Easy Apply,
messaging, and notifications. Every person, company, post and job is invented.

**Status:** implemented. This file describes the code as built. When the two
disagree, fix whichever one is wrong. Don't let them drift apart.

## Goals

- At a glance it looks like LinkedIn: a top bar with the `in` logo, a search
  box and five tabs with red count badges, a three-column Home (profile card,
  feed, news), and the familiar My Network, Jobs, Messaging and Notifications
  pages.
- It responds the way LinkedIn does: liking posts or picking another
  reaction for them (Celebrate, Support, Love, Insightful or Funny, from a
  reaction bar on `L`), opening a post with its
  comments, commenting on it and deleting your own comments, sending a post
  to a conversation, reposting it to the top of your feed, writing a post, accepting or ignoring invitations,
  sending connection requests, removing a connection from their profile
  (`x`, after a `y`/`n` confirm: they become a suggestion again and your
  count drops), saving jobs and applying, narrowing the jobs
  to Remote, Hybrid, On-site or saved ones with a row of filter pills,
  reading and replying to messages, starting a conversation with any of
  your connections (`n` on Messaging, or `m` on their profile), marking a
  conversation unread again to answer later, or read without opening it
  (`u`), starring conversations (`s`) and narrowing the list to unread or
  starred ones with the same row of pills (`f`), so answering the unread
  ones one by one empties the list, deleting a conversation (`x`, after a
  `y`/`n` confirm),
  clearing notifications, opening what a notification is about (a
  profile, or a message to someone with the congratulations already
  written) and deleting the ones you don't want. Each of those four
  deletions (a notification, your comment, a conversation, a connection)
  can be taken back with `z` while its toast shows (the footer adds
  `z undo`, as LinkedIn's snackbar offers Undo): it comes back exactly
  where it was, selected, as if it had never gone. `/` searches people,
  jobs, posts, comments and messages and jumps to the result. `v` opens the profile of
  the person under the selection: who they are, what they've done and what
  they've posted, in one place. Every text box (the composer, the comment
  and reply boxes, search, the Send picker and the New message picker) has
  a cursor you move with
  `←`/`→`, `Home` and `End`, so a typo is fixed where it is, not by deleting
  back to it.
- One self-contained binary. No network, no files written at runtime and no
  real data: all content is hard-coded, fictional and safe for work.

## Non-goals

- Real LinkedIn data or accounts (would need auth and APIs, and raises privacy
  concerns).
- Persisting state between runs. Reactions, reposts, posts, comments,
  connections, saved jobs and messages reset on restart.
- Mouse support.

## Build & run

A plain Cargo crate. The devserver had no Rust toolchain, so one was installed
with the official `rustup-init` (stable 1.99.0, `minimal` profile plus
`rustfmt` and `clippy`) into the default `~/.rustup` and `~/.cargo`, with
`--no-modify-path`. Put `~/.cargo/bin` on `PATH` first:

```
export PATH="$HOME/.cargo/bin:$PATH"
cargo run
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

- **Dependencies:** just `ratatui` (0.30, locked to 0.30.2 in `Cargo.lock`). It
  re-exports `crossterm` as `ratatui::crossterm`, which keeps the backend and
  the event types on the same version.
- **Edition:** 2024, which the event loop and two handlers need for
  let-chains.
- **Profile:** `[profile.dev.package."*"] opt-level = 2` optimizes ratatui in
  dev and test builds. Without it the every-size render test takes minutes.

## Layout

Captured from the real binary in a 120×30 tmux pane (re-captured after the
narrow-header, wide-text and notification changes, and unchanged by them;
re-captured again after the Send picker, which only added `s send` to the
footer, after Repost, which only changed the footer again, after
profile pages, which swapped `1-5 tabs` for `v profile` in it, and after
reactions, which swapped `p post` for `L react`; the rest was identical):

```
╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ You ─────────────────╮╭────────────────────────────────────────────────────────────────╮╭ WorkedIn News ─────────────╮
│ Jordan Vale          ││ ✎ Start a post  (press p)                                      ││ Top stories                │
│ Software Engineer at │╰────────────────────────────────────────────────────────────────╯│ · Tabs-versus-spaces truce │
│ Quillfeather Systems │╭────────────────────────────────────────────────────────────────╮│   enters its third week    │
│                      ││ Maren Holt · 2h                                                ││   2h ago · 4,812 readers   │
│ Connections      312 ││ Staff Engineer at Quillfeather Systems                         ││ · Offices report record    │
│ Saved jobs         1 ││ I'm happy to share that our team cut the CI queue from 40      ││   demand for standing      │
╰──────────────────────╯│ minutes to 6.                                                  ││   desks                    │
                        │ No heroics: we cached the dependency build, split the sl …more ││   5h ago · 2,960 readers   │
                        │ 342 reactions · 3 comments                                     ││ · Study: stand-ups shorter │
                        │ Like  Comment  Repost  Send                                    ││   when chairs are removed  │
                        ╰────────────────────────────────────────────────────────────────╯│   9h ago · 1,745 readers   │
                        ╭────────────────────────────────────────────────────────────────╮│ · Terminal apps make a     │
                        │ Tobias Ferreira-Lund · 4h                                      ││   quiet comeback           │
                        │ Product Manager at Brightkettle                                ││   20h ago · 1,203 readers  │
                        │ Unpopular opinion: the best meeting is the one that turns into ││ · Four-day sprints win     │
                        │ a doc.                                                         ││   fans among small teams   │
                        │ Write the decision down, share it, and give people a day …more ││   1d ago · 986 readers     │
                        │ 1,204 reactions · 2 comments                                   │╰────────────────────────────╯
                        │ Like  Comment  Repost  Send                                    │
                        ╰────────────────────────────────────────────────────────────────╯
                        ╭────────────────────────────────────────────────────────────────╮
                        │ Ines Okonkwo · 6h                                              │
                        │ Technical Recruiter at Harborline Talent                       │
                        │ We're hiring! Harborline Logistics is looking for a Site       │
                        ╰────────────────────────────────────────────────────────────────╯
 j/k move  l like  L react  enter open  r repost  s send  v profile  q quit
```

**No emoji, on purpose.** Every glyph is a single-width character:
`⌕ ✎ · … ● ▌ ┃ ▏ ◷ ★ ☆ ✔ ─`. Emoji such as 👍 or 💬 render two cells wide in
most terminals, and in tmux, so a line holding one is a column longer than
ratatui thinks it is. That pushes the right border of every bordered card out
of line. Don't add them. A unit test checks every seed string, every hint and
every rendered cell.

**Typed text is the exception.** You can type `日本語` or an emoji into the
composer, the reply box, the comment box, the search box, the Send
picker's filter or the New message picker's, so everything in `ui.rs` that
wraps, truncates or measures text uses display width (`width_of`, which is
ratatui's `Span::width`), never the `char` count. `head` and `tail` keep the longest
start or end of a string that fits in N columns. `around_cursor` picks the
part of a one-line box's text to show around the cursor (see "Text boxes"
below). `hard_wrap` splits typed text
into rows of at most N columns, giving a character wider than the row a row of
its own. `wrap` and `truncate` are built on them. Seed text is single width,
so for it the two measures agree.

The screen is a header (3 rows), a body, and a footer (1 row).

- **Header:** the `in` logo in white on LinkedIn blue, a dimmed `⌕ Search`
  box (it shows the query, `⌕ bright▏`, while search is open), and the tabs
  `1 Home  2 My Network  3 Jobs  4 Messaging  5 Notifications`. The active tab
  is white, bold and underlined.
  - **Narrow terminals:** the logo, all five tab numbers and every non-zero
    badge always show. `header_fit` picks the first layout that fits:
    1. full labels plus a search box of at least 10 columns (from 90 columns
       with the seed badges),
    2. full labels without the search box, right-aligned (from 78),
    3. short labels: `1 Home  2 Network (3)  3 Jobs  4 Msgs (2)  5 Notifs (3)`
       (from 63),
    4. numbers only, except the active tab, which keeps its short label:
       `1 Home  2 (3)  3  4 (2)  5 (3)` (from 38 on Home, a little less or
       more on other tabs),
    5. bare numbers one space apart: `1 2 (3) 3 4 (2) 5 (3)` (from 29).

    Below 29 columns even that doesn't fit, so the tabs are clipped on the
    right and the logo and first tabs stay.
  - **Badges:** My Network shows the number of pending invitations, Messaging
    the number of unread conversations, Notifications the number of unread
    notifications, in red: `4 Messaging (2)`. A zero count shows no badge.
    `App::badge` computes them from the data on every frame, so they are never
    stale.
- **Footer:** key hints for the current tab and mode. A toast replaces them
  (white on blue) until the next key press; a deletion's toast is followed
  by `z undo` (below). Every hint set fits on one line at
  80 columns. **A hint names only a key that does something right now.**
  Most sets are fixed: Home, My Network, the
  reaction bar's, `←/→ choose  enter react  esc cancel` (37), and the
  two confirms' (below). Jobs'
  (`jobs_hints`, below), the Messaging list's (`messaging_hints`, below),
  Notifications' (`notifications_hints`, below),
  the post view's (`post_view_hints`), a profile's (`profile_hints`,
  below) and the six text boxes' (`text_box_hints`) are built from the
  current state. Jobs,
  with details too long for the card, reads
  `j/k move  s save  e easy apply  f filter  1-5 tabs  q quit  J/K scroll`
  (72 columns with the padding). Home reads
  `j/k move  l like  L react  enter open  r repost  s send  v profile  q quit`
  (76), the post view
  `j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit`
  (78) with someone else's comment selected, My Network
  `j/k move  a accept  x ignore  c connect  v profile  tab next  1-5 tabs  q quit`
  (80) and Messaging, on the seed's Maren Holt,
  `j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`
  (73). `n new` goes right after `enter open`, the two ways to open a
  thread. `n new`, `u`, `s`, `x delete` and `f filter` show only on the
  list: in the reply box those keys are typed. Messaging dropped `tab next`
  for `u` and `x`, then `1-5 tabs` and `v profile` for `s` and `f` (see
  "The Messaging footer" below). To make room for
  `r repost`, Home dropped `tab next` and the post
  view `1-5 tabs`. To make room for `v profile` (11 columns), Home dropped
  `1-5 tabs` too (74 + 11 would be 85). Both keys still work there. My
  Network had exactly 11 columns to spare, so it gives nothing up.
  - **`L react`** (9 columns) goes right after `l like`, the two ways to
    react, in the feed's and the post view's footers. Neither had room:
    Home would have been 84 and the post view 89. Each dropped the hint
    whose key the screen already spells out in a "press" prompt: Home
    dropped `p post` (the box at the top of the feed reads
    `✎ Start a post  (press p)`), and the post view dropped `c comment`
    (the "Add a comment" box under the comments reads
    `Press c to comment`). Both keys still work. The alternatives were
    worse: `q quit` or `s send` alone saves too little, `esc back` is the
    way out of the post view, `x delete` has no other cue, and
    `j/k comments` and `x delete` already show only when they work. While
    the bar is open the footer is its own set (above), since the bar
    takes every key.
  - **The Jobs footer** follows the filtered list. To make room for
    `f filter` (10 columns; with it the old set would be 82), Jobs dropped
    `tab next`, as Home did first. `Tab` still works, `1-5 tabs` names the
    numbers the header shows, and every other tab's footer still says
    `tab next`. Dropping `q quit` or cutting `e easy apply` short would have
    saved too little, and `J/K scroll` is the only cue that the details
    scroll. `f filter` goes right after `e easy apply`, so `J/K scroll`
    stays last. `j/k move` shows only with two shown jobs or more, as
    `j/k comments` needs two comments. `J/K scroll` shows only when the
    selected job's details overflow the card on the current screen
    (`job_scroll_max > 0`, which the event loop sets before every frame), so
    it is there whenever `J` or `K` would move the text and never otherwise.
    At 80×24 every seed job fits, so the seed reads
    `j/k move  s save  e easy apply  f filter  1-5 tabs  q quit` there, its
    `Saved` list `s save  e easy apply  f filter  1-5 tabs  q quit`, and at
    80×20 each gets `J/K scroll` back. An empty list, where `s`, `e`, `j`,
    `k`, `J` and `K` do nothing, reads `f filter  1-5 tabs  q quit`. (Before
    the filters, `J/K scroll` showed even where everything fit.)
  - **The post view's footer** follows the selected comment and the post:
    - `x delete` shows exactly when the selected comment is yours
      (`App::is_yours`, the same check `x` makes before deleting), so the
      hint is there whenever `x` would delete and never otherwise. With
      `v profile` there is room for only one of `x delete` and `r repost`
      (each 10 columns; with `L react`, both would be 88), so `x delete`
      takes `r repost`'s place:
      `j/k comments  l like  L react  x delete  s send  v profile  esc back  q quit`
      (78). `r` still reposts, and Repost is still spelled out on the card's
      action row just above. `x delete` wins because deleting has no other
      cue on screen, and you only see it with your own comment selected.
      Dropping `q quit` or shortening `j/k comments` would not have been
      enough on its own, and `esc back` is how you leave the post view.
    - `j/k comments` shows only when the post has two comments or more, since
      with one or none `j` and `k` don't move anything: Lucia Brandt's post
      reads `l like  L react  r repost  s send  v profile  esc back  q quit`.
  - **The Messaging footer** follows the filtered list and the
    conversation under the cursor, in the order
    `j/k move  enter open  n new  u <verb>  s <verb>  x delete  f filter  q quit`.
    `u read` on an unread conversation and `u unread` on a read one, and
    `s star` on an unstarred one and `s unstar` on a starred one: each
    says what the key will do, and changes as the cursor moves or the key
    is pressed. `u`, `s` and `x`, which act on the row, follow `n new`;
    `f filter`, which acts on the list, comes after them. To make room
    for `u` and `x delete` (10 columns each), the list first dropped
    `tab next`, as Home and Jobs did: with it, Ines Okonkwo's set would
    have been 88. To make room for `s unstar` and `f filter` (10 each;
    with them the old set would be 98), it then dropped `1-5 tabs` and
    `v profile` (21 together), as Home dropped `1-5 tabs` for `v profile`.
    All three keys still work: the header shows the tab numbers, and `v`
    is the profile key everywhere, named on Home, the post view and My
    Network. The alternatives were worse: `enter open`, `n new`, `u`,
    `x`, `s` and `f` must stay, `q quit` is in every footer, and dropping
    `j/k move` instead of `v profile` would leave 78 columns and hide
    how to move in the one list that changes under you. `j/k move`
    shows only with two shown conversations or more, as on
    Notifications. So the seed reads
    `j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`
    (73 columns), Maren Holt starred
    `j/k move  enter open  n new  u read  s unstar  x delete  f filter  q quit`
    (75), a read row
    `j/k move  enter open  n new  u unread  s star  x delete  f filter  q quit`
    (75), a read starred row
    `j/k move  enter open  n new  u unread  s unstar  x delete  f filter  q quit`
    (77, the longest), one conversation shown
    `enter open  n new  u read  s star  x delete  f filter  q quit`
    (63, up to 67 on a read starred one), and with none shown, under any
    filter, where `Enter`, `j`, `k`, `u`, `s`, `x` and `v` do nothing,
    `n new  f filter  1-5 tabs  q quit` (35), which has room for
    `1-5 tabs` again. (Before conversation actions it was always
    `j/k move  enter open  n new  v profile  tab next  1-5 tabs  q quit`,
    68, and before the filters the seed's was
    `j/k move  enter open  n new  u read  x delete  v profile  1-5 tabs  q quit`,
    76.)
  - **The Notifications footer** follows the list and the selected
    notification, in the order
    `j/k move  enter <verb>  x delete  tab next  1-5 tabs  q quit`:
    `j/k move` only with two notifications or more, `enter view` when the
    selected one is about a profile, `enter message` when it is a message
    and no `enter` hint when it is about nothing, and `x delete` with at
    least one. So the seed reads
    `j/k move  enter view  x delete  tab next  1-5 tabs  q quit` (60
    columns), Casey Lindqvist's row
    `j/k move  enter message  x delete  tab next  1-5 tabs  q quit` (63,
    the longest), the searches row
    `j/k move  x delete  tab next  1-5 tabs  q quit`, and with none left
    it is `tab next  1-5 tabs  q quit`. There was room for everything, so
    nothing was dropped. (Before targets it was always
    `j/k move  tab next  1-5 tabs  q quit`.) Once Casey Lindqvist is no
    longer a connection his row reads `enter view`, since `Enter` opens
    his profile (see "Notifications").
  - **The remove confirm's footer** is a question, then its hints:
    `Remove Maren Holt as a connection?` (with their name) in the toast
    style, white on blue and bold with a space each side, as
    `render_footer` draws a toast, followed by `y remove  n cancel` drawn
    like any hints (`Confirm::question`, then `hints`). The longest, for
    Tobias Ferreira-Lund, is
    `Remove Tobias Ferreira-Lund as a connection?  y remove  n cancel` (66
    columns with the padding). A toast still replaces the whole line, but
    the confirm never has one: the key that opened it cleared it.
  - **The delete confirm's footer** is drawn the same way, by the same
    code (`render_footer` draws `app.confirm`'s `question()`, and `hints`
    gives `y` the variant's label, `yes()`, then `n cancel`):
    `Delete conversation with Maren Holt?` in the toast style, then
    `y delete  n cancel`. The longest, for a
    conversation started with Tobias Ferreira-Lund, is
    `Delete conversation with Tobias Ferreira-Lund?  y delete  n cancel`
    (68 columns with the padding); the seed's four are at most 63.
  - **The undo offer** follows each of the four deletions' toasts, drawn
    the way a confirm's question is followed by its hints: the toast as
    always, white on blue and bold with a space each side, then `z undo`
    drawn like any hint (`render_footer` adds `undo_hints`, which is
    `z undo` exactly while `App::undo` is set, and nothing otherwise). So
    the footer reads `Notification deleted  z undo` (30 columns with the
    padding, the longest), `Comment deleted  z undo`,
    `Conversation deleted  z undo` or `Connection removed  z undo`. The
    toast text (`app.status`) is unchanged, and no other toast gets
    `z undo`. The offer lasts exactly as long as the toast: until the next
    key press. `z` then undoes the deletion and toasts
    `Notification restored`, `Comment restored`, `Conversation restored`
    or `Connection restored`, with no `z undo`, since only the most recent
    deletion can be undone, once. Any other key, even one that does
    nothing, ends the offer and does what it always does, and the footer
    is that key's toast or the hints again. A terminal has no snackbar
    timer to wait out, so the next key is the window, and the footer
    names `z` only while it would undo.
  - **The text boxes' footers** are fixed sets plus `←/→ cursor`, last,
    once the box holds text: in an empty box the arrows have nowhere to go,
    as `j/k comments` needs two comments. It says `cursor`, not `move`,
    because search and the two pickers already say `↑/↓ move` for their
    results. Going last, it is the first thing a narrow footer cuts, so a
    footer too narrow for it reads as it did before the cursor could move
    (the reason `J/K scroll` is last on Jobs). With text the composer reads
    `type write  backspace delete  enter publish  esc discard  ←/→ cursor`
    (70), the comment box
    `type write  backspace delete  enter post  esc cancel  ←/→ cursor` (66),
    the reply box
    `type write  backspace delete  enter send  esc back to list  ←/→ cursor`
    (72), search `type search  ↑/↓ move  enter open  esc close  ←/→ cursor`
    (58), the Send picker
    `type filter  ↑/↓ move  enter send  esc cancel  ←/→ cursor` (59) and
    the New message picker, which follows it,
    `type filter  ↑/↓ move  enter open  esc cancel  ←/→ cursor` (59). An
    empty thread's reply box reads like any reply box.
    `Home`, `End` and `Delete` aren't hinted: `home/end jump` would take 15
    columns more, which pushes the composer (85), the comment box (81) and
    the reply box (87) past 80, and the six boxes read alike this way.
  - A narrower terminal cuts every set on the
  right. `J/K scroll` comes last so that a Jobs footer narrower than 72
  columns shows the set without it: everything up to `q quit` from 60
  columns, cut in the same place below that.
- **Selection:** the selected list row has a blue `▌` bar and a highlighted
  background. The selected feed card and the focused box have a light blue
  border. Lists scroll only once the selection would fall off the bottom.
- **Overlays** (the composer, search, the Send picker and the New message
  picker) clear their box
  with `clear_overlay`, which also blanks a double-width character just left
  of the box. The terminal draws both halves of such a character, and
  ratatui's buffer diff skips the cell after it, so the box's left border
  cell was never sent: with a published post of wide text under the left
  edge, the border went missing in about 300 rows across sizes, first at
  134×13.
- **Text boxes** (the composer, the comment box, the reply box, search, the
  Send picker and the New message picker, and the top bar's search box
  while search is open) draw
  a light blue `▏` at the cursor (`TextField::cursor`, see "App state"). It
  goes between two characters, never over one, so it takes a column of its
  own, the column each box always kept for it. An empty box shows the
  cursor and its placeholder as it always did.
  - **One-line boxes** (the top bar, search's input row, the Send and New
    message filters, the comment box and the reply box) show the part of
    the text that
    `around_cursor` picks from the text, the cursor and the width, storing
    nothing: the end of the text (`tail`) while that keeps at least a third
    of the width before the cursor, or when the whole text fits; otherwise
    the cursor sits a third of the way in (nearer the left edge close to the
    start of the text, so with the cursor at the start the start shows), and
    the text after it fills the rest. So with the cursor at the end, where
    typing leaves it, every box shows exactly what it showed before the
    cursor could move. Going left from the end the cursor walks to a third
    of the way in, then the text scrolls under it; going right from the
    start, the reverse. The window never moves against the cursor.
  - **The composer** inserts the `▏` into the draft at the cursor and
    splits the result into rows with `hard_wrap` (`wrap_with_cursor`, which
    also finds the row holding the cursor). It shows the last rows that
    still include the cursor's row: the end of the draft while the cursor is
    in it, as before, otherwise the cursor's row at the top.
  - **The cursor always shows.** Wherever a box is drawn with at least one
    row and one column inside its border and padding, its `▏` is on
    screen, however small the terminal. Everything else in the box gives
    way first:
    - search and the two pickers split their input row off first
      (`input_first`), so when the overlay has room inside for only one row
      (on a 9-row terminal), that row is the query or the filter, not the
      rule or the post line;
    - in a row too narrow for `⌕ ` (under 3 columns) or `To ` (under 4),
      the label is cut (`head`) to leave the cursor its column;
    - the composer drops its blank line, then its `Jordan Vale · Post to
      Anyone` line, when its inside is too short for them and a draft row;
    - an open thread, empty or not, splits its 3-row reply box off first
      (`thread_areas`), so on a short thread the reply box stays whole and
      the name, rule and messages give way.

    At normal sizes (an overlay with 3 rows inside, a composer with 3, a
    thread with 6) every box is laid out exactly as before.

### Home

- **Left, profile card** (`PROFILE_WIDTH = 24`), titled "You": your name,
  wrapped headline, `Connections` and `Saved jobs`. Saved jobs is counted from
  the jobs on every frame, and Connections goes up when you accept an
  invitation and down when you remove a connection.
- **Center:** a "Start a post (press p)" box above the feed. Each card shows:
  - `Author · 2h` (ages read `now`, `Nh`, `Nd` or `Nw`),
  - the author's headline, truncated with `…`,
  - the body, word-wrapped and cut to 3 rows, the last ending in `…more`,
  - `N reactions · M comments` (singular for 1, thousands with commas),
  - `Like  Comment  Repost  Send`, where Like becomes your reaction, bold
    in its color (`reaction_color`): a light blue `Liked`, a green
    `Celebrate`, a magenta `Support`, a red `Love`, a yellow `Insightful` or
    a cyan `Funny`. Once you've reposted the post, Repost becomes a blue
    `Reposted`, also bold. Like (`l`, or `L` for the reaction bar), Comment
    (`c` in the post view), Repost (`r`) and Send (`s`) all work. The
    counts line above it reads `N reactions · M comments` whatever your
    reaction.
- **Reposts:** `r` puts a repost card at the top of the feed. It is the same
  post shown a second time, not a copy: one dim line,
  `Jordan Vale reposted this · now` (your profile name; `reposted_line`),
  then exactly the lines the original's card shows, as the post is now.
  When the line doesn't fit, your name is cut with `…` like the author
  line's (`Jorda… reposted this · now`), as long as at least one column of
  the name shows next to the whole ` reposted this · now`. Narrower than
  that, the line keeps the whole words that fit and ends in `…`
  (`Jordan Vale reposted…`, `Jordan Vale…`), never stopping on the lone `·`
  or partway through a word; only when not even `Jordan…` fits is the first
  word cut (`Jor…`). A reaction or a comment on
  either shows on both, and both say `Reposted`. A post you haven't reposted
  looks as it always did.

  Captured from the real binary in a 120×30 tmux pane, after `r` on Maren
  Holt's post (the selection stays on her own card, the second):

  ```
  ╭────────────────────────────────────────────────────────────────╮
  │ Jordan Vale reposted this · now                                │
  │ Maren Holt · 2h                                                │
  │ Staff Engineer at Quillfeather Systems                         │
  │ I'm happy to share that our team cut the CI queue from 40      │
  │ minutes to 6.                                                  │
  │ No heroics: we cached the dependency build, split the sl …more │
  │ 342 reactions · 3 comments                                     │
  │ Like  Comment  Reposted  Send                                  │
  ╰────────────────────────────────────────────────────────────────╯
  ╭────────────────────────────────────────────────────────────────╮
  │ Maren Holt · 2h                                                │
  │ Staff Engineer at Quillfeather Systems                         │
  │ I'm happy to share that our team cut the CI queue from 40      │
  │ minutes to 6.                                                  │
  │ No heroics: we cached the dependency build, split the sl …more │
  │ 342 reactions · 3 comments                                     │
  │ Like  Comment  Reposted  Send                                  │
  ╰────────────────────────────────────────────────────────────────╯
  ```
- **Reaction bar (L):** `L` in the feed or the post view opens a bar of
  the six reactions for the selected post (on a repost card, the
  original), focused on your reaction, or on Like when you have none. It
  replaces the action row of the selected card (in the post view, the
  post's action row) and nothing else, so no card changes height and
  nothing moves. It reads `Like  Celebrate  Support  Love  Insightful
  Funny` (49 columns, two spaces between names, no padding). The focused
  name is white on blue and bold, like the ` Message ` button but without
  its padding, so the row never shifts as the focus moves. Your reaction,
  when it isn't focused, is bold in its color from the action row (`Like`
  in light blue). The other names are gray.
  - **Narrow bars** (`reaction_bar_line`): the whole bar shows whenever
    it fits, as on the 52-column card at 80×24 and the 62-column one at
    120×30. Otherwise it shows whole names only, with a dim `…` for the
    hidden names on each side that has any, spaced like a name (one
    column, two spaces from its neighbor). The run starts at the earliest
    name from which, extended to the right as far as fits, it still
    reaches the focused name, and it extends as far right as fits. Every
    name added widens the run, so that start is simply the earliest name
    from which the names up to the focused one fit with their `…`
    markers. At 36 columns that gives `Like  Celebrate  Support  Love  …`
    focused on Like, and `…  Support  Love  Insightful  Funny` focused on
    Insightful or Funny; at 26, focused on Insightful,
    `…  Love  Insightful  Funny`, exactly 26 columns, with no `…` on the
    right since nothing is hidden there (at 25 it is
    `…  Love  Insightful  …`). When not even the focused name
    with its markers fits, it shows alone, cut with `…` by display width
    (`truncate`), and at 0 columns nothing shows. The line is never wider
    than the row, so it never reaches the card's border.
  - **In the post view the bar never opens out of sight.** The view
    normally scrolls just far enough to show the end of the selected
    comment, which with a comment far enough down puts the action row
    above the top. While the bar is open, `render_post_detail` scrolls
    just far enough that the bar's row shows too: up to it, so it is the
    top row, when the selected comment has pushed it off; down to it when
    a long post leaves it below the rows shown. On a card whose inside is
    exactly the comment box's 3 rows, which would leave the post none,
    the (unfocused) box gives way while the bar is open. Nothing is
    stored, so when the bar closes the view is exactly as before `L`: the
    same comment selected, the same scroll, the box back. Whenever the
    Post card has a row inside, the bar is on it.
  - **In the feed** the bar is the selected card's last row. The feed
    scrolls to keep the selected card whole when it fits, so the bar shows
    at every normal size; on a screen too short for the whole card (under
    16 rows at 80 columns, where Maren Holt's 9-row card is cut at the
    bottom) the action row, and so the bar, is cut off with it.

  Captured from the real binary in an 80×24 tmux pane, after `j`, `l`,
  `L` and `→` three times (Tobias Ferreira-Lund's post, liked, the focus
  on Love; plain text doesn't show that `Love` is white on blue and
  `Like` bold light blue):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────╮
  │ in     1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────╯
  ╭ You ─────────────────╮╭──────────────────────────────────────────────────────╮
  │ Jordan Vale          ││ ✎ Start a post  (press p)                            │
  │ Software Engineer at │╰──────────────────────────────────────────────────────╯
  │ Quillfeather Systems │╭──────────────────────────────────────────────────────╮
  │                      ││ Tobias Ferreira-Lund · 4h                            │
  │ Connections      312 ││ Product Manager at Brightkettle                      │
  │ Saved jobs         1 ││ Unpopular opinion: the best meeting is the one that  │
  ╰──────────────────────╯│ turns into a doc.                                    │
                          │ Write the decision down, share it, and give pe …more │
                          │ 1,205 reactions · 2 comments                         │
                          │ Like  Celebrate  Support  Love  Insightful  Funny    │
                          ╰──────────────────────────────────────────────────────╯
                          ╭──────────────────────────────────────────────────────╮
                          │ Ines Okonkwo · 6h                                    │
                          │ Technical Recruiter at Harborline Talent             │
                          │ We're hiring! Harborline Logistics is looking for a  │
                          │ Site Reliability Engineer to keep our shipping       │
                          │ dashboards green. On-site in Rotterdam, great …more  │
                          │ 87 reactions · 1 comment                             │
                          ╰──────────────────────────────────────────────────────╯
   ←/→ choose  enter react  esc cancel
  ```

  `Enter` then made the row `Love  Comment  Repost  Send`, still with
  1,205 reactions, and the footer Home's again. Resized to 40×24, `L` and
  `→` five times showed `│ …  Support  Love  Insightful  Funny  │`.

  Captured the same way, Maren Holt's post view after `Enter`, `j`, `j`
  (her third comment selected, the action row scrolled off) and `L`: the
  bar is the top row inside the card, and `Esc` gave back the screen from
  before `L` exactly.

  ```
  ╭──────────────────────────────────────────────────────────────────────────────╮
  │ in     1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────╯
  ╭ You ─────────────────╮╭ Post ────────────────────────────────────────────────╮
  │ Jordan Vale          ││ Like  Celebrate  Support  Love  Insightful  Funny    │
  │ Software Engineer at ││ ──────────────────────────────────────────────────── │
  │ Quillfeather Systems ││ Comments                                             │
  │                      ││                                                      │
  │ Connections      312 ││   Felix Abernathy · 1h                               │
  │ Saved jobs         1 ││   Software Engineering Intern at Quillfeather Syste… │
  ╰──────────────────────╯│   Can confirm. I pushed twice before lunch today and │
                          │   both runs finished.                                │
                          │                                                      │
                          │   Ravi Tenorio · 1h                                  │
                          │   Engineering Manager at Quillfeather Systems        │
                          │   The deleted suite is my favorite part. Nobody      │
                          │   missed it.                                         │
                          │                                                      │
                          │ ┃ Hana Sorensen · now                                │
                          │ ╭ Add a comment ───────────────────────────────────╮ │
                          │ │ Press c to comment                               │ │
                          │ ╰──────────────────────────────────────────────────╯ │
                          ╰──────────────────────────────────────────────────────╯
   ←/→ choose  enter react  esc cancel
  ```
- **Right, "WorkedIn News"** (`SIDEBAR_WIDTH = 30`): "Top stories", each with
  its age and reader count.
- **Responsive:** the right sidebar shows only at 100 columns or more, and the
  profile card only at 80 or more. Below 80 only the feed is left.
- **Post view (Enter):** the post replaces the feed column. It shows the full
  body with newlines kept, the counts and action row, a rule, then the
  comments, oldest first. `j`/`k` select a comment (marked with a blue `┃`).
  A post with no comments says "No comments yet" instead of the `Comments`
  heading. `Enter` on a repost card opens its original's post view, the same
  screen as from the original's own card, with no `reposted this` line.
  - **"Add a comment" box:** always at the bottom of the Post card, inside its
    border (`post_detail_areas` splits the card's inside into the comments and
    a 3-row box). It is drawn like the Messaging reply box
    (`render_comment_box`): a dim `Press c to comment` until `c` focuses it,
    then the draft with a `▏` at the cursor, or the dim placeholder
    `Add a comment…` followed by the cursor when the draft is empty. A draft
    too wide for the box shows the part around the cursor (`around_cursor`,
    by display width; see "Text boxes" above), so the cursor stays in view:
    its end, and what you just typed, while you type at the end. Its border is light blue
    while it has focus. In a box too narrow for the whole placeholder, the
    placeholder is cut (`head`) so the cursor still shows.
  - **Scrolling:** the comments scroll in the rows above the box, never under
    it: the view scrolls just far enough to show the end of the selected
    comment above the box. A comment you post is selected, so it ends right
    above the box.
  - **Short cards:** the box shows only when it fits whole: the card's inside
    needs 3 rows and 5 columns. The post and comments get whatever rows are
    left, possibly none, so a focused box stays visible as long as possible.
    On a smaller card only the post and comments show. At 120×30, 80×24 and
    60×20 the box always shows in full.
  - **Deleting your comments:** `x` removes the selected comment if you wrote
    it and toasts "Comment deleted". The count, on the card too, follows, and
    deleting a post's only comment brings back "No comments yet". `x` on
    someone else's comment does nothing, and every seed comment is someone
    else's. While the toast shows, followed by `z undo` (see "Layout"),
    `z` puts the same comment back at its old place in the same post,
    selected, and toasts "Comment restored": the count, in the post view
    and on the feed card, goes back up, and "No comments yet" goes away if
    it was the only one. From a repost card it goes back to the original,
    as everything there does. `x` that deletes nothing offers no undo.

  Captured from the real binary in a 120×30 tmux pane, after posting
  `Agreed: q1 caching / split shards is the way` on Maren Holt's post and
  pressing `c` again to start another comment (re-captured after the cursor
  could move, which only added `←/→ cursor` to the footer):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
  │ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
  ╭ You ─────────────────╮╭ Post ──────────────────────────────────────────────────────────╮╭ WorkedIn News ─────────────╮
  │ Jordan Vale          ││ 342 reactions · 4 comments                                     ││ Top stories                │
  │ Software Engineer at ││ Like  Comment  Repost  Send                                    ││ · Tabs-versus-spaces truce │
  │ Quillfeather Systems ││ ────────────────────────────────────────────────────────────── ││   enters its third week    │
  │                      ││ Comments                                                       ││   2h ago · 4,812 readers   │
  │ Connections      312 ││                                                                ││ · Offices report record    │
  │ Saved jobs         1 ││   Felix Abernathy · 1h                                         ││   demand for standing      │
  ╰──────────────────────╯│   Software Engineering Intern at Quillfeather Systems          ││   desks                    │
                          │   Can confirm. I pushed twice before lunch today and both runs ││   5h ago · 2,960 readers   │
                          │   finished.                                                    ││ · Study: stand-ups shorter │
                          │                                                                ││   when chairs are removed  │
                          │   Ravi Tenorio · 1h                                            ││   9h ago · 1,745 readers   │
                          │   Engineering Manager at Quillfeather Systems                  ││ · Terminal apps make a     │
                          │   The deleted suite is my favorite part. Nobody missed it.     ││   quiet comeback           │
                          │                                                                ││   20h ago · 1,203 readers  │
                          │   Hana Sorensen · now                                          ││ · Four-day sprints win     │
                          │   Data Scientist at Brightkettle                               ││   fans among small teams   │
                          │   Would love a write-up of the caching setup.                  ││   1d ago · 986 readers     │
                          │                                                                │╰────────────────────────────╯
                          │ ┃ Jordan Vale · now                                            │
                          │ ┃ Software Engineer at Quillfeather Systems                    │
                          │ ┃ Agreed: q1 caching / split shards is the way                 │
                          │ ╭ Add a comment ─────────────────────────────────────────────╮ │
                          │ │ Happy to pair on the write-up▏                             │ │
                          │ ╰────────────────────────────────────────────────────────────╯ │
                          ╰────────────────────────────────────────────────────────────────╯
   type write  backspace delete  enter post  esc cancel  ←/→ cursor
  ```

  Then `←` thirteen times moves only the cursor, and the box reads
  `│ Happy to pair on▏ the write-up                             │`.
- **Composer (p):** a "Create a post" box centered over the body. It shows
  `Jordan Vale · Post to Anyone`, then the draft with a `▏` at the cursor,
  or the cursor and the placeholder "What do you want to talk about?". The
  draft is split into rows by display width (`hard_wrap`) rather than
  word-wrapped, so every typed space shows. A draft taller than the box
  shows the last rows that still hold the cursor's row (see "Text boxes"
  above): its end while you type at the end. In a box too short for the
  name line, a blank line and a draft row, the blank line goes, then the
  name line, so the cursor stays on screen.
- **Send picker (s):** `s` in the feed or the post view opens a "Send" box
  over the body for the selected post, sized and placed like the search
  overlay (`search_area`). From the top (`render_send`):
  - **Filter row** (`send_input`): `To ` and the filter with a `▏` at the
    cursor, or the dim placeholder `Type a name` and the cursor when the
    filter is empty. A filter too wide for the row shows the part around the
    cursor (`around_cursor`, by display width), so the cursor stays visible. In a row too narrow for the placeholder, the
    placeholder is cut (`head`), and in a row under 4 columns so is `To `.
    The filter row is split off first (`input_first`), so when the box has
    room inside for only one row, it is this one.
  - **Post row:** `author · ` and the first line of the body (`first_line`),
    cut with `…` to fit (`hit_line` with no query, so nothing is bold).
  - A rule.
  - **Recipients:** the conversations whose name matches the filter, in
    Messaging list order, two lines each: the name, then the headline cut with
    `…`. Names are regular weight, and the first match of the filter in each
    name is bold, using search's `hit_line` and `match_ranges`, so bold means
    "match" here too and an empty filter bolds nothing. The selected one gets the usual `▌` bar and background, and the list
    scrolls with `render_list` to keep it in view. An empty filter lists every
    conversation, and a filter matching nothing shows `No matches`.

  Like the other overlays, it clears its box with `clear_overlay` (see
  "Overlays" above).

  Captured from the real binary in a 120×30 tmux pane, opened from the feed
  with Maren Holt's post selected, after typing `o` (re-captured after the
  bold change, which plain text doesn't show; the text is unchanged; and
  again after the cursor could move, which only added `←/→ cursor` to the
  footer):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
  │ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
  ╭ You ─────────────────╮╭────────────────────────────────────────────────────────────────╮╭ WorkedIn News ─────────────╮
  │ Jordan Vale       ╭ Send ────────────────────────────────────────────────────────────────────────╮ies                │
  │ Software Engineer │ To o▏                                                                        │ersus-spaces truce │
  │ Quillfeather Syste│ Maren Holt · I'm happy to share that our team cut the CI queue from 40 minu… │ its third week    │
  │                   │ ──────────────────────────────────────────────────────────────────────────── │ · 4,812 readers   │
  │ Connections      3│ ▌Maren Holt                                                                  │s report record    │
  │ Saved jobs        │ ▌Staff Engineer at Quillfeather Systems                                      │ for standing      │
  ╰───────────────────│  Ravi Tenorio                                                                │                   │
                      │  Engineering Manager at Quillfeather Systems                                 │ · 2,960 readers   │
                      │  Ines Okonkwo                                                                │ stand-ups shorter │
                      │  Technical Recruiter at Harborline Talent                                    │hairs are removed  │
                      │                                                                              │ · 1,745 readers   │
                      │                                                                              │al apps make a     │
                      │                                                                              │comeback           │
                      │                                                                              │o · 1,203 readers  │
                      │                                                                              │ay sprints win     │
                      │                                                                              │mong small teams   │
                      │                                                                              │ · 986 readers     │
                      │                                                                              │───────────────────╯
                      │                                                                              │
                      │                                                                              │
                      │                                                                              │
                      │                                                                              │
                      │                                                                              │
                      ╰──────────────────────────────────────────────────────────────────────────────╯
                          ╰────────────────────────────────────────────────────────────────╯
   type filter  ↑/↓ move  enter send  esc cancel  ←/→ cursor
  ```

### My Network

- A left "Manage my network" card (at 80 columns or more): Connections,
  Invitations and Sent (pending requests). Connections is
  `Profile::connections`, so it follows accepting (+1) and removing (−1).
- **"Invitations (N)"**: name with `Ignore` / `Accept` on the right, then
  `headline · N mutual`. With none left it reads "No pending invitations" and
  the title drops the count.
- **"People you may know"**: name with `+ Connect` or `◷ Pending`, then the
  headline and mutual count. **A connection you remove joins it, last**, as
  `+ Connect` (not pending), with their member headline and mutual count,
  as LinkedIn suggests someone you've just disconnected from. Every row
  above stays where it was, so the selection (`network_sel`) stays on the
  same row. Removing a connection is the only thing that adds a suggestion,
  and undoing the removal (`z`, see "Profile") the only thing that takes one
  away: the last row goes again, so the selection is still on its row.
- The selection is one index over invitations followed by suggestions, so `j`
  walks off the last invitation into the first suggestion. The box holding the
  selection gets the light blue border. The invitations box gets at most half
  the height, so both sections always show.

### Jobs

A "Jobs for you" list (40%) and "Job details" (60%). Captured from the real
binary in a 120×30 tmux pane after `3` and `f`:

```
╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ Jobs for you · Remote (2) ───────────────────╮╭ Job details ─────────────────────────────────────────────────────────╮
│  All  Remote  Hybrid  On-site  Saved         ││ Senior Rust Engineer                                                 │
│ ▌Senior Rust Engineer ★                      ││ Quillfeather Systems                                                 │
│ ▌Quillfeather Systems                        ││ Lisbon, Portugal · Remote                                            │
│ ▌Lisbon, Portugal · Remote                   ││ Posted 1d ago · 48 applicants                                        │
│  Developer Advocate                          ││                                                                      │
│  Brightkettle                                ││  Easy Apply    ★ Saved                                               │
│  Anywhere in Europe · Remote                 ││                                                                      │
│                                              ││ About the job                                                        │
│                                              ││ Join the platform team building the services behind Quillfeather's   │
│                                              ││ document editor. You'll own a Rust storage layer, review designs,    │
│                                              ││ and mentor two junior engineers.                                     │
│                                              ││                                                                      │
│                                              ││ You have shipped Rust in production, enjoy writing tests, and can    │
│                                              ││ explain a tricky bug to a non-engineer.                              │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
│                                              ││                                                                      │
╰──────────────────────────────────────────────╯╰──────────────────────────────────────────────────────────────────────╯
 j/k move  s save  e easy apply  f filter  1-5 tabs  q quit
```

(`Remote` is bold, light blue and underlined on the real screen.)

- **Filters:** one at a time, `All` (the default), `Remote`, `Hybrid`,
  `On-site` or `Saved` (`JobFilter`). `f` steps to the next, wrapping from
  `Saved` to `All`. The list shows the jobs that match, in seed order
  (`App::shown_jobs`): by `workplace`, or for `Saved` by `saved` as it is
  now. In the seed each workplace has two jobs and `Saved` one.
- **Filter row** (`filter_row`): the first row inside the list card,
  `All  Remote  Hybrid  On-site  Saved`, starting after the selection bar's
  column like a list row. The active pill is bold, light blue and
  underlined, the others dim. The job rows start below it
  (`filtered_list_areas`), and selection, scrolling and the `▌` bar work as
  before in the rows left.
  - **Narrow cards:** the whole row needs 36 columns inside the card's
    padding (a 40-column card, from a 99-column terminal). On a narrower
    card the row shows the run of whole pills that holds the active one and
    starts as early as possible, with a dim `…` on each side that leaves
    pills out. At 80 columns that is `All  Remote  Hybrid …` for the first
    three, `… Remote  Hybrid  On-site …` and `… Hybrid  On-site  Saved`.
    When not even the active pill fits with a `…`, it shows alone, then
    without the bar's column, so its label is whole whenever the inside of
    the card is as wide as it; only a card narrower than its label cuts it
    with `…`. Nothing runs past the border.
- **Title** (`jobs_title`): ` Jobs for you ` with `All`, otherwise also the
  filter and how many jobs it shows, ` Jobs for you · Remote (2) `. A card
  too narrow for that (under 30 columns for `On-site`) drops `Jobs for you`,
  ` Remote (2) `, and a card too narrow for that cuts it with `…`, so it
  never runs into the corners.
- **Empty list:** when nothing matches (the seed's `Saved` after unsaving
  the Senior Rust Engineer), the list says `No saved jobs`, or `No jobs
  match` for any other filter, no row is selected, and the details card
  says `Select a job`, centered, with no indicators.
- **List rows:** title in blue with `★` when saved, company, then
  `location · Remote/Hybrid/On-site`, plus a green `Applied` once applied.
- **Details:** title, company, `location · workplace`, `Posted Nd ago · N
  applicants`, then `Easy Apply` (or a green `✔ Applied`) and `☆ Save` (or
  `★ Saved`), then "About the job" and the description.
- **Scrolling the details:** on a short terminal the card doesn't hold the
  whole description (at 80×20, 4 of the 6 seed jobs; at 60×20, all 6). `J`
  and `K` scroll the whole card, header lines included, one line at a time,
  without moving the list. It stops at the top, and at the bottom once the
  last line of the description is on the card's last row, so it never shows
  blank rows below the end while lines above are hidden. When everything
  fits it shows from the top, `J`/`K` change nothing visible and the footer
  leaves `J/K scroll` out.
  - **Indicators:** while lines are hidden below, the bottom border ends in
    a light blue ` ↓ more ` just left of the `╯`. While lines are hidden
    above, the top border ends in ` ↑ more ` just left of the `╮`, with
    ` Job details ` still on the left. Each goes in only when it fits whole
    between the corners, and ` ↑ more ` only with at least one `─` between
    it and the whole title (from a 24-column card, a 40-column terminal;
    ` ↓ more ` needs a 10-column card, a 16-column terminal), so a narrow
    card drops it rather than cutting it or the title. A card
    one row high has its top and bottom border on the same row and gets
    neither.
  - **Reset:** the card goes back to the top whenever the selected job
    changes: `j`/`k`/`↓`/`↑` to another job, `f` to a filter that hides the
    selected job, and `s` that unsaves it out of the `Saved` list. It also
    goes back on every search jump to a job, even to the one already
    selected. `j` on the last shown job and `k` on the first, and `f` to a
    filter that still shows the selected job, keep it. Switching tabs and
    coming back, `/` then Esc, and `s` and `e` otherwise keep it, like every
    other selection.
- **Selection follows the job:** `f` keeps the selected job if the new
  filter shows it, and otherwise selects its first job. `j`/`k` move through
  the shown jobs only, stopping at both ends. `s` under `Saved` unsaves the
  job ("Job unsaved") and it leaves the list at once; the selection keeps
  its row, clamped to the list, as removing an invitation does on My
  Network: the next job slides under the cursor, or the cursor moves up when
  the last one goes. Saving or unsaving under any other filter changes no
  list, so the selection stays. The profile card's `Saved jobs` follows as
  always.

### Messaging

A conversation list (34 columns, at most half the width), headed by a row of
filter pills, and the open thread.

- **List rows:** a blue `●` and bold name for unread, the age of the last
  message, and a preview of it (`You: …` when it's yours). A starred
  conversation has a light blue `★` just before the age,
  `● Maren Holt             ★ 1h`, and its name is cut with `…` two
  columns sooner so the star always shows next to the age:
  `Tobias Ferreira-… ★ now` in the 30-column card of a 60-column terminal,
  where an unstarred name gets two more columns.
- **Thread:** blank until you open one ("Select a conversation and press enter
  to open it"). Then: name and headline, a rule, the messages (`Name · age`,
  then the indented body, newest at the bottom), and a 3-row "Reply" box
  (`messaging_areas` and `thread_areas` lay these out; the reply box is
  split off first, so on a thread under 6 rows inside it stays whole and the
  rows above give way). The reply
  box shows "Press enter to reply" when the list has focus, and the draft with
  a `▏` at the cursor (or the cursor and `Write a message…` when empty) when
  it has focus. A long reply shows the part around the cursor
  (`around_cursor`, by display width), so the cursor never runs off the box:
  as much of its end as fits while you type at the end.
- The thread on the right is the conversation you opened with Enter, not the
  one under the cursor. Moving the cursor doesn't open, and so doesn't mark
  read, anything (only `u` marks one read without opening it, below).
  Nor does changing the filter: the open thread stays on the right even
  when the filter hides it.
- **Starring (s):** as LinkedIn's conversation menu does, `s` with the list
  focused stars the conversation under the cursor (`chat_sel`), like `u`
  and `v`, not the open thread, and toasts `Starred`; on a starred one it
  unstars it and toasts `Unstarred`. The row gets its `★`, or loses it.
  Nothing else changes: not the order, the cursor, the open thread, the
  messages, `unread` (so not the badge) or the reply draft. No seed
  conversation is starred, a started one isn't, and stars aren't kept
  between runs. Under `Starred` an unstarred row leaves the list (below).
- **Filters (f):** `f` with the list focused steps through `All` (the
  default), `Unread` and `Starred` (`ChatFilter`), wrapping back to `All`,
  as on Jobs. The list shows the matching conversations in their usual
  order (`App::shown_chats`): `Unread` by `unread`, `Starred` by `starred`,
  both as they are now. The Messaging badge still counts every unread
  conversation, whatever the filter. Captured from the real binary in an
  80×24 tmux pane after `4`, `f` and `Enter` (the inbox-zero example
  below, one conversation in):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────╮
  │ in     1 Home  2 My Network (3)  3 Jobs  4 Messaging (1)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────╯
  ╭ Messaging · Unread (1) ────────╮╭ Maren Holt ────────────────────────────────╮
  │  All  Unread  Starred          ││ Maren Holt                                 │
  │ ▌● Ravi Tenorio             5h ││ Staff Engineer at Quillfeather Systems     │
  │ ▌  No agenda, just catching u… ││ ────────────────────────────────────────── │
  │                                ││ Maren Holt · 3h                            │
  │                                ││   Did you see the new CI numbers?          │
  │                                ││                                            │
  │                                ││ Jordan Vale · 3h                           │
  │                                ││   Six minutes! I thought the dashboard was │
  │                                ││   broken.                                  │
  │                                ││                                            │
  │                                ││ Maren Holt · 1h                            │
  │                                ││   Ha. Want to pair on the caching write-up │
  │                                ││   this week?                               │
  │                                ││                                            │
  │                                ││                                            │
  │                                ││ ╭ Reply ─────────────────────────────────╮ │
  │                                ││ │ ▏Write a message…                      │ │
  │                                ││ ╰────────────────────────────────────────╯ │
  ╰────────────────────────────────╯╰────────────────────────────────────────────╯
   type write  backspace delete  enter send  esc back to list
  ```

  (`Unread` is bold, light blue and underlined on the real screen.)
  - **Filter row:** the first row inside the list card,
    `All  Unread  Starred`, drawn by the same `filter_row` as Jobs' (both
    filters are a `ListFilter`): the active pill bold, light blue and
    underlined, the others dim, starting after the selection bar's
    column. The conversations start below it (`filtered_list_areas`, which
    lays out both filtered lists, Jobs' and Messaging's). The row needs 21
    columns inside the card's padding, so at the usual 34 columns it is
    always whole; a narrower card (from a terminal
    under 52 columns) follows Jobs' rules: the run of whole pills holding
    the active one, a dim `…` where pills are left out
    (`All  Unread …`, `… Starred`), then the active pill alone, then
    without the bar's column, and only on a card narrower than its label
    cut with `…`. Nothing runs past the border.
  - **Title** (`messaging_title`, built on `filtered_title`, which
    `jobs_title` now uses too): ` Messaging ` with `All`, otherwise also
    the filter and how many conversations it shows,
    ` Messaging · Unread (2) `. A card too narrow for that drops
    `Messaging`, ` Unread (2) `, and narrower still that is cut with `…`.
  - **Selection follows the conversation:** `f` keeps the conversation
    under the cursor if the new filter shows it, and otherwise puts the
    cursor on the first one it shows. `j`/`k` move through the shown
    conversations only, stopping at both ends.
  - **Kept, not saved:** the filter stays when you leave the tab and come
    back (and across search, a profile and the pickers), like a
    selection, but every run starts on `All`.
- **Empty filtered list:** when nothing matches, the list says
  `No unread conversations` or `No starred conversations`, dim, under the
  pill row where a row's text starts, and nothing is selected. With no
  conversations at all `All` still says `No conversations`, and the other
  two their own message. `Enter`, `j`/`k`, `v`, `u`, `x` and `s` do
  nothing there, not even a toast; `f` and `n` still work, and the footer
  is `n new  f filter  1-5 tabs  q quit`. The right side keeps showing
  the open thread, if any.
- **Acting inside a filter:** under a filter the list always shows exactly
  what matches, so a row whose conversation stops matching leaves at once,
  and the cursor keeps its row in the shown list: the next one slides
  under it, or it moves up when that was the last row, as an unsaved job
  does under Jobs' `Saved` (`keeping_chat_row`).
  - **`Enter` under `Unread`** opens the conversation (marked read, reply
    draft cleared, reply box focused) as always. Being read now, it leaves
    the list but stays the open thread on the right. This is the
    inbox-zero flow. In the seed, `4` and `f` show Maren Holt and Ravi
    Tenorio under ` Messaging · Unread (2) `, badge 2. `Enter` opens
    Maren's thread, and the list is Ravi alone with the cursor on him,
    `Unread (1)`, badge 1 (the capture above). `Esc` and `Enter` open
    Ravi's thread, and the list says `No unread conversations`, badge 0.
    `f` gives `Starred` (`No starred conversations`), and `f` again `All`,
    all four rows, with the cursor on Maren Holt (the first, since nothing
    was selected) and Ravi's thread still open.
  - **`u` under `Unread`** marks the row read (`Marked as read`), so it
    leaves the list the same way. Under `All` and `Starred`, `u` behaves
    as before and the row stays.
  - **`s` under `Starred`** unstars the row (`Unstarred`), so it leaves
    the list the same way. Under `All` and `Unread` it stays.
  - **`x` then `y`** deletes under any filter as under `All`: the cursor
    keeps its row in the shown list, clamped, and the open thread keeps
    naming the same conversation, or none if it was the one deleted. `z`
    right after puts it back under the cursor under the same filter: it
    matched the filter when it went, and comes back unchanged.
  - **Sending a reply or sharing a post** never changes the filter and
    never moves a conversation in or out of the list: neither touches
    `unread` or `starred`.
- **Arriving at a conversation from elsewhere:** a search jump, picking
  someone you already talk to in the New message picker, `m` on a
  profile, and `Enter` on the Casey Lindqvist notification once you have
  a conversation with him all open a conversation and put it under the
  cursor. If the filter wouldn't show it once it is open, the filter goes
  back to `All` first: under `Unread` always, since opening marks it read,
  and under `Starred` when it isn't starred (a starred one keeps
  `Starred`). An empty thread (a connection you've never messaged, or
  Casey before you've written to him) changes neither the filter nor the
  selection; its first message creates the conversation at the top, read
  and unstarred, as always, and under `Unread` or `Starred` the filter
  then goes back to `All` with the new conversation under the cursor and
  open. `Esc` from the empty thread leaves the filter as it was.
- **Shared posts:** a post sent from Home is a message from you like any
  reply: the list preview reads `You: Shared a post by …` with age `now`, and
  if that conversation is the open thread it shows at the bottom, wrapped in
  full. Sending doesn't mark the conversation read or unread, reorder the
  list, move the cursor, open a thread or touch the reply draft, so it
  never moves a conversation in or out of a filtered list.
- **New message (n):** `n` with the list focused opens a "New message" box
  over the body, as LinkedIn's pencil button does, to write to any of your
  connections, not just the four you already talk to. Captured from the
  real binary in a 120×30 tmux pane after `4` and `n` (re-captured after
  the filters, which only added the list's pill row under the picker):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
  │ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
  ╭ Messaging ─────────────────────╮╭ Conversation ──────────────────────────────────────────────────────────────────────╮
  │  All  Unread  Star╭ New message ─────────────────────────────────────────────────────────────────╮                   │
  │ ▌● Maren Holt     │ To Type a name▏                                                              │                   │
  │ ▌  Ha. Want to pai│ ──────────────────────────────────────────────────────────────────────────── │                   │
  │  ● Ravi Tenorio   │ ▌Maren Holt                                                                  │                   │
  │    No agenda, just│ ▌Staff Engineer at Quillfeather Systems                                      │                   │
  │    Ines Okonkwo   │  Tobias Ferreira-Lund                                                        │                   │
  │    You: Thanks Ine│  Product Manager at Brightkettle                                             │                   │
  │    Felix Abernathy│  Ines Okonkwo                                                                │                   │
  │    On to the next │  Technical Recruiter at Harborline Talent                                    │                   │
  │                   │  Casey Lindqvist                                                             │                   │
  │                   │  Design Lead at Pinecrest Studio                                             │                   │
  │                   │  Ravi Tenorio                                                                │                   │
  │                   │  Engineering Manager at Quillfeather Systems                                 │                   │
  │                   │  Hana Sorensen                                                               │                   │
  │                   │  Data Scientist at Brightkettle                                              │                   │
  │                   │  Felix Abernathy                                                             │                   │
  │                   │  Software Engineering Intern at Quillfeather Systems                         │                   │
  │                   │  Lucia Brandt                                                                │                   │
  │                   │  Workplace Experience Manager at Quillfeather Systems                        │                   │
  │                   │  Wendell Achterberg                                                          │                   │
  │                   │  Founder at Tinderbox Robotics                                               │                   │
  │                   │                                                                              │                   │
  │                   │                                                                              │                   │
  │                   ╰──────────────────────────────────────────────────────────────────────────────╯                   │
  ╰────────────────────────────────╯╰────────────────────────────────────────────────────────────────────────────────────╯
   type filter  ↑/↓ move  enter open  esc cancel
  ```

  It is drawn like the Send picker (`render_new_message`): sized and placed
  like the search overlay (`search_area`), cleared with `clear_overlay`,
  then the same filter row (`send_input`: `To `, the filter around the
  cursor, or the dim `Type a name` and the cursor), a rule, and the list.
  The list is your connections now (`App::connections`): every member with
  `connected` set, in `members()` order, so an invitation accepted a moment
  ago is there, last. You are never listed, and neither are pending
  invitations, ignored ones, suggestions or connections you've removed.
  Each row is the name, with the
  filter's first match bold as in the Send picker, then the headline cut
  with `…`. `No matches` when nothing matches. The selected row gets the
  usual `▌` bar and background, and the list scrolls to it (`render_list`):
  at 80×24 seven of the nine fit.
- **Picking someone:** `Enter` closes the picker. Someone you already talk
  to gets their conversation opened exactly as `Enter` on its row opens it:
  selected, marked read, reply draft cleared, reply box focused, with the
  filter back to `All` if it wouldn't show it (see "Arriving at a
  conversation from elsewhere" above). Nothing is added. Anyone else gets
  an **empty thread** on the right: their name and headline, the rule, a
  dim `Start a conversation with <name>` (wrapped to the thread) where the
  messages go, and the reply box, focused. Captured after `tob` and
  `Enter` (re-captured after the filters, which only added the pill row):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
  │ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
  ╭ Messaging ─────────────────────╮╭ Tobias Ferreira-Lund ──────────────────────────────────────────────────────────────╮
  │  All  Unread  Starred          ││ Tobias Ferreira-Lund                                                               │
  │ ▌● Maren Holt               1h ││ Product Manager at Brightkettle                                                    │
  │ ▌  Ha. Want to pair on the ca… ││ ────────────────────────────────────────────────────────────────────────────────── │
  │  ● Ravi Tenorio             5h ││ Start a conversation with Tobias Ferreira-Lund                                     │
  │    No agenda, just catching u… ││                                                                                    │
  │    Ines Okonkwo             1d ││                                                                                    │
  │    You: Thanks Ines, I'll kee… ││                                                                                    │
  │    Felix Abernathy          2d ││                                                                                    │
  │    On to the next typo.        ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││                                                                                    │
  │                                ││ ╭ Reply ─────────────────────────────────────────────────────────────────────────╮ │
  │                                ││ │ ▏Write a message…                                                              │ │
  │                                ││ ╰────────────────────────────────────────────────────────────────────────────────╯ │
  ╰────────────────────────────────╯╰────────────────────────────────────────────────────────────────────────────────────╯
   type write  backspace delete  enter send  esc back to list
  ```

  The empty thread is not a conversation yet: the list, its filter, its
  selection, the Messaging badge, search and the Send picker's recipients
  are as they were, and the thread it covers (the one that was open, or
  none) is still `open_chat` underneath.
- **The first message** (`Enter` with a reply that isn't blank) creates the
  conversation at the **top** of the list, holding that message from you,
  read, with their name and headline from their profile, as LinkedIn puts
  the newest conversation first. It becomes the selected and open thread,
  and the reply box clears and keeps focus. Every other conversation moves
  down one row. Under `Unread` or `Starred`, which can't show a read,
  unstarred conversation, the filter goes back to `All`. From then on it
  is an ordinary conversation: replies
  append, search finds its messages and jumps to it, the Send picker offers
  it (first, being first in the list), and `m` on their profile opens it.
  A blank reply does nothing, as in any thread.
- **Leaving without sending:** `Esc` in the empty thread discards the draft
  and the thread. Focus goes back to the list, with the filter and the
  cursor as they were, and the right side shows
  what it showed before `n`: the thread that was open, or "Select a
  conversation". No empty conversation is ever added. Switching tabs drops
  it too, though from the reply box only `Esc` gets you out.
- **A prefilled draft:** `Enter` on the "Congratulate Casey Lindqvist on
  5 years at Pinecrest Studio" notification messages him as the picker
  and `m` do (see "Notifications"), then puts
  `Congratulations on 5 years, Casey!` in the reply box with the cursor at
  its end, replacing whatever the box held. With no conversation with him
  (the seed) that is his empty thread; once there is one, it is that
  conversation, opened and marked read. The draft is an ordinary reply:
  it edits as any does, `Enter` sends it (the first message creates his
  conversation at the top of the list), and `Esc` discards it, with the
  empty thread if that is what is open.
- **Removing a connection keeps the conversation.** As on LinkedIn, only
  starting a new one is gone: the New message picker no longer lists them
  and `m` on their profile does nothing (it offers `c connect` instead).
  A conversation you already have stays in the list, where it was, and
  `Enter` opens it and you can reply, as before; search still finds it
  and the Send picker still offers it, since both go by the conversations.
  Deleting that conversation (below) then leaves no way to message them,
  which is right: they aren't a connection.
- **Mark as unread / read (u):** as LinkedIn's conversation menu does,
  `u` with the list focused marks the conversation under the cursor
  unread, so you remember to answer later, or, on an unread one, read
  without opening it. It acts on the row under the cursor (`chat_sel`),
  like `v`, not on the open thread. A read one gets its blue `●` and bold
  name back, the Messaging badge goes up by 1 and the toast is
  `Marked as unread`; an unread one loses them, the badge goes down by 1
  and the toast is `Marked as read`. Nothing else changes: not the order,
  the cursor (except that under `Unread` a row marked read leaves the
  list, above), the open thread (`open_chat`) or what the right side shows,
  the messages or the reply draft. Marking the open thread unread leaves
  it open; `Enter` on it marks it read again, as opening always does. The
  footer says which it will be: `u unread` or `u read`.
- **Delete conversation (x):** `x` with the list focused asks first, as
  LinkedIn's "Delete conversation" does. Nothing changes yet: the footer
  becomes the question in the toast style, then `y delete  n cancel` (see
  "Layout"), and the rest of the screen is as it was. Captured from the
  real binary in an 80×24 tmux pane after `4`, `jj`, `Enter`, `Esc`, `kk`
  and `x`, with Ines Okonkwo's thread open and Maren Holt under the cursor
  (plain text doesn't show that the question is white on blue and bold;
  re-captured after the filters, which only added the pill row):

  ```
  ╭──────────────────────────────────────────────────────────────────────────────╮
  │ in     1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
  ╰──────────────────────────────────────────────────────────────────────────────╯
  ╭ Messaging ─────────────────────╮╭ Ines Okonkwo ──────────────────────────────╮
  │  All  Unread  Starred          ││ Ines Okonkwo                               │
  │ ▌● Maren Holt               1h ││ Technical Recruiter at Harborline Talent   │
  │ ▌  Ha. Want to pair on the ca… ││ ────────────────────────────────────────── │
  │  ● Ravi Tenorio             5h ││ Ines Okonkwo · 1d                          │
  │    No agenda, just catching u… ││   Hi Jordan, thanks for connecting! Let me │
  │    Ines Okonkwo             1d ││   know if you ever want to hear about      │
  │    You: Thanks Ines, I'll kee… ││   roles at Harborline.                     │
  │    Felix Abernathy          2d ││                                            │
  │    On to the next typo.        ││ Jordan Vale · 1d                           │
  │                                ││   Thanks Ines, I'll keep it in mind.       │
  │                                ││                                            │
  │                                ││                                            │
  │                                ││                                            │
  │                                ││                                            │
  │                                ││                                            │
  │                                ││ ╭ Reply ─────────────────────────────────╮ │
  │                                ││ │ Press enter to reply                   │ │
  │                                ││ ╰────────────────────────────────────────╯ │
  ╰────────────────────────────────╯╰────────────────────────────────────────────╯
   Delete conversation with Maren Holt?  y delete  n cancel
  ```

  `q`, `j` and `2` then left that screen exactly as it was. `y` deleted
  it: the list read Ravi Tenorio (under the cursor), Ines Okonkwo, Felix
  Abernathy, her thread still on the right, the badge `(1)` and the
  footer the toast `Conversation deleted`.

  - **`y`** removes the conversation from the list for good and toasts
    `Conversation deleted`. The cursor keeps its row in the shown list,
    whatever the filter, so the next
    conversation slides under it, or it moves up when the last row goes,
    as deleting a notification does. The open thread stays open: it is
    still the same conversation on the right, whichever rows moved. If
    the deleted one was the open thread, the right side shows "Select a
    conversation" again. The badge drops by 1 if it was unread. The
    footer is `Conversation deleted  z undo` (see "Layout"). Captured from
    the real binary in an 80×24 pane on a private tmux server
    (`tmux -L wundo`) after the confirm capture's keys and `y` (plain text doesn't show that the toast is white on blue and
    bold and `z undo` drawn as hints):

    ```
    ╭──────────────────────────────────────────────────────────────────────────────╮
    │ in     1 Home  2 My Network (3)  3 Jobs  4 Messaging (1)  5 Notifications (3)│
    ╰──────────────────────────────────────────────────────────────────────────────╯
    ╭ Messaging ─────────────────────╮╭ Ines Okonkwo ──────────────────────────────╮
    │  All  Unread  Starred          ││ Ines Okonkwo                               │
    │ ▌● Ravi Tenorio             5h ││ Technical Recruiter at Harborline Talent   │
    │ ▌  No agenda, just catching u… ││ ────────────────────────────────────────── │
    │    Ines Okonkwo             1d ││ Ines Okonkwo · 1d                          │
    │    You: Thanks Ines, I'll kee… ││   Hi Jordan, thanks for connecting! Let me │
    │    Felix Abernathy          2d ││   know if you ever want to hear about      │
    │    On to the next typo.        ││   roles at Harborline.                     │
    │                                ││                                            │
    │                                ││ Jordan Vale · 1d                           │
    │                                ││   Thanks Ines, I'll keep it in mind.       │
    │                                ││                                            │
    │                                ││                                            │
    │                                ││                                            │
    │                                ││                                            │
    │                                ││                                            │
    │                                ││ ╭ Reply ─────────────────────────────────╮ │
    │                                ││ │ Press enter to reply                   │ │
    │                                ││ ╰────────────────────────────────────────╯ │
    ╰────────────────────────────────╯╰────────────────────────────────────────────╯
     Conversation deleted  z undo
    ```

    `z` then gave back the confirm capture's screen exactly, Maren Holt
    under the cursor, `4 Messaging (2)`, Ines Okonkwo's thread still on
    the right, with the footer the toast `Conversation restored`; the
    next key brought back
    `j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`.
  - **`z`**, while that toast shows, undoes the deletion and toasts
    `Conversation restored`. The same conversation (its messages,
    `unread` and `starred`) goes back to its old place in the list, under
    the cursor, whatever the filter, and the open thread names the
    conversation it named before: the restored one again if it was the
    open thread (its thread is back on the right), or the same other one,
    a row further down again when it was below. The badge goes back up if
    it was unread, and search and the Send picker find it again. The
    confirm stays closed. Any other key ends the offer (see "Layout").
  - **`n` and `Esc`** close the confirm and change nothing, with no toast
    and no undo.
  - **Every other key does nothing** while the confirm is open (see
    "Confirms" in "Key bindings").
  - **What follows** once the offer has gone. Search no longer finds its messages or it by name,
    and the Send picker no longer offers it. The person is still your
    connection: their profile shows ` Message `, and `m` there, picking
    them in the New message picker, or, for Casey Lindqvist, `Enter` on
    the congratulations notification opens their empty thread, as for any
    connection you've never messaged. The first message creates a new
    conversation at the top, as always. Nothing else changes: not your
    connections, posts, notifications or the other conversations.
- **No conversations:** deleting the last one leaves the list card with
  its title, the pill row and a dim `No conversations` where the first
  row's text would start, as `No notifications` does, and the right side
  "Select a conversation". `Enter`, `j`/`k`, `v`, `u`, `x` and `s` do
  nothing there, not even a toast, and the footer is
  `n new  f filter  1-5 tabs  q quit`. `n` still opens the New message
  picker, and the first message sent from it fills the list again. `f`
  still steps the filter, to `No unread conversations` and
  `No starred conversations`.

### Notifications

One list: the text and its age. Opening the tab marks every notification read,
so the badge clears at once, as LinkedIn's bell does. The ones that were
unread when you opened the tab stay marked as new, with a blue `●` and bold
text, for the rest of that visit. `j`/`k`, or pressing `5` again, don't end
the visit. Leaving the tab, by any route, clears the markers, so the next
visit shows none until something new arrives (in this seeded app, nothing
does).

- **Targets:** as on LinkedIn, a notification is a link. Each one's
  target is set in the seed (`Notification::target`), never worked out
  from its text:

  | Notification | Target |
  |---|---|
  | Maren Holt and 41 others reacted to your post | your own profile |
  | Your post on terminal layouts passed 1,000 impressions | your own profile |
  | Ines Okonkwo viewed your profile | Ines Okonkwo's profile |
  | You appeared in 12 searches this week | none |
  | Congratulate Casey Lindqvist on 5 years at Pinecrest Studio | a message to Casey Lindqvist, prefilled `Congratulations on 5 years, Casey!` |

  Nothing on the row shows the target; the footer names it (`enter view`
  or `enter message`, see "Layout").
- **A message target needs a connection.** Once Casey Lindqvist is no
  longer a connection (you removed him), his notification opens his
  profile instead, exactly as a profile target does, and its footer reads
  `enter view`. The seed keeps the `Target::Message`: what it opens is
  decided where it is used (`App::notification_target`), from whether he
  is a connection now, so connecting again would bring the message back
  (in this app that only reaches `◷ Pending`).
- **`Enter` on a profile target** opens that profile page over the tab,
  exactly as `v` opens one elsewhere: first Activity post selected, the
  same keys and footer. Opening it doesn't leave the tab, so the visit goes
  on and the `●` markers stay, under the profile and after `Esc`, which
  returns to the list with the same selection. Leaving from the profile
  ends the visit, as leaving the tab by any route does: `1`-`4`,
  `Tab`/`Shift-Tab`, `m` on Ines Okonkwo's profile (her conversation
  opens), `Enter` on an Activity post, or a search jump. `5` closes the
  profile and the visit goes on, as `5` on the tab does.
- **`Enter` on a message target**, while he is a connection, messages
  Casey Lindqvist (`message`, as
  the New message picker and profile `m` do), which leaves the tab and so
  ends the visit, and prefills the reply box (see "Messaging"). The
  notification stays.
- **`Enter` on no target** (the searches one), or with no notifications,
  does nothing, not even a toast.
- **Delete (x):** `x` deletes the selected notification and toasts
  "Notification deleted". The selection keeps its index, so the next one
  slides under it, or it moves to the new last one when the last goes, as
  removing an invitation does on My Network. Deleting doesn't end the
  visit: the rest keep their `●`. The badge doesn't change (the visit
  already cleared it). While the toast shows, followed by `z undo` (see
  "Layout"), `z` puts the same notification (its text, age, `unread`,
  `is_new` and so its `●`, and its target) back at its old place,
  selected, and toasts "Notification restored". The visit goes on, and the
  badge is as before. Otherwise a deleted notification is gone for the rest of the
  run, after leaving and coming back too. With none left the card keeps
  its title and shows a dim `No notifications` where the first row's text
  would start, and `x`, `Enter`, `j` and `k` do nothing, not even a toast.

### Search

`/` opens a "Search" box centered over the body (at most 80×24, and 4
columns and 2 rows smaller than the body), over whatever tab and mode were
showing. Captured from the real binary in a 120×30 tmux pane after typing
`typo` (re-captured after the cursor could move, which only added
`←/→ cursor` to the footer):

```
╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ in    ⌕ typo▏                                  1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ You ─────────────────╮╭────────────────────────────────────────────────────────────────╮╭ WorkedIn News ─────────────╮
│ Jordan Vale       ╭ Search ──────────────────────────────────────────────────────────────────────╮ies                │
│ Software Engineer │ ⌕ typo▏                                                            3 results │ersus-spaces truce │
│ Quillfeather Syste│ ──────────────────────────────────────────────────────────────────────────── │ its third week    │
│                   │  Posts                                                                       │ · 4,812 readers   │
│ Connections      3│ ▌Felix Abernathy · Software Engineering Intern at Quillfeather Systems       │s report record    │
│ Saved jobs        │ ▌Today I merged my first pull request! It fixes a typo in an error message … │ for standing      │
╰───────────────────│                                                                              │                   │
                    │  Comments                                                                    │ · 2,960 readers   │
                    │  Maren Holt · on Felix Abernathy's post                                      │ stand-ups shorter │
                    │  Welcome aboard. The typo had it coming.                                     │hairs are removed  │
                    │                                                                              │ · 1,745 readers   │
                    │  Messages                                                                    │al apps make a     │
                    │  Felix Abernathy                                                             │comeback           │
                    │  On to the next typo.                                                        │o · 1,203 readers  │
                    │                                                                              │ay sprints win     │
                    │                                                                              │mong small teams   │
                    │                                                                              │ · 986 readers     │
                    │                                                                              │───────────────────╯
                    │                                                                              │
                    │                                                                              │
                    │                                                                              │
                    │                                                                              │
                    │                                                                              │
                    ╰──────────────────────────────────────────────────────────────────────────────╯
                        ╰────────────────────────────────────────────────────────────────╯
 type search  ↑/↓ move  enter open  esc close  ←/→ cursor
```

With a query longer than the box and the cursor moved to its start with
`Home`, both boxes show the start (same pane):

```
│ in    ⌕ ▏Unpopular opinion: the best meeting   1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
│ Software Engineer │ ⌕ ▏Unpopular opinion: the best meeting is the one that turns into a doc, and │ersus-spaces truce │
```

- **Input row** (`search_input`): `⌕ `, the query with a `▏` at the cursor,
  and on the right the result count, `5 results` or `1 result`. There is no
  count for an empty query, and none next to `No results`. A query too wide
  for the box shows the part around the cursor (`around_cursor`, by display
  width), its end while you type at the end. The count goes first: it only
  shows while the query keeps at least `QUERY_MIN_WIDTH` (10) columns, or all
  of a shorter one, so `⌕ bright▏  5 results` needs 20 columns and at 19 it
  is just `⌕ bright▏`. In a row under 3 columns the icon is cut so the cursor
  keeps its column. Under the input row, a rule. The input row is split off
  first (`input_first`), so a box with room inside for one row shows it.
- **Results:** the empty prompt `Type to search people, jobs, posts,
  comments and messages`, or `No results`, or the results grouped under
  `People`, `Jobs`, `Posts`, `Comments` and `Messages` headings, in that
  order. A group with no results has no heading. Each result is two lines:
  - person: the name, then `headline · Invitation` (or `· Connect` /
    `· Pending` for a suggestion). The label always shows; the headline is cut
    with `…` to make room. People come from invitations and suggestions
    only, so a connection is found by their posts, comments and messages,
    and a connection you've removed is found as the suggestion they've
    become, the jump landing on their My Network row,
  - job: the title, then `company · location · Remote/Hybrid/On-site`.
    Search ignores the Jobs filter: every matching job is found,
  - post: `author · headline`, then the body on one line, newlines shown as
    spaces, cut with `…`. When that line would hide the body's first match
    (`body_line`), it shows an excerpt instead: `…`, a few words before the
    match, the match, then as much as fits, cut with `…`. `skipped` shows
    `…a suite that had been skipped since before most of us joined. Small
    borin…` rather than the start of Maren Holt's post. The context gets up to
    a third of the row; when the rest of the body fits after the match and
    leaves more than that, the context takes all of it and the end shows
    uncut. `excerpt_start` starts the context on a word, so no word is cut at
    the start, except when the nearest word start doesn't fit (a long word,
    or CJK text, which has no spaces): then it keeps as much of the end as
    fits, by display width. A match already visible from the start keeps the
    plain line,
  - comment: `commenter · on <post author>'s post`, then the comment body on
    one line by the same `body_line` rule as a post body (plain, or an
    excerpt around a hidden first match),
  - conversation: the name, then the message the hit carries
    (`SearchHit::Conversation { chat, message }`, chosen by
    `App::search_hits`; `hit_lines` only draws it). Your own message gets a
    dim `You: ` prefix, as on the Messaging list, and the body follows it by
    the `body_line` rule in the columns left (`prefixed_body_line`); when the
    prefix alone fills the row, prefix and body are cut together with `…`.
    With `thanks`, Ines Okonkwo shows
    `You: Thanks Ines, I'll keep it in mind.` (her own older message matches
    too) and Felix Abernathy shows his only match,
    `Thanks for reviewing my first PR!`, not his newest message. The row
    doesn't depend on `unread`: a read and an unread conversation look the
    same.
- **Highlight:** on each line, the first match of the query in a searched
  field (not in a separator or label) that fits before the `…` is bold. For
  the new kinds the searched fields drawn are a comment body, a conversation
  name and a message body. A comment's first line (commenter, `· on`, post
  author, `'s post`) and the `You: ` prefix are never bold, and a
  conversation found only by its name has no bold on its second line.
  Nothing else in the results is bold, so bold always means "match".
  `match_ranges` finds matches in `text.to_lowercase()` and maps them back to
  whole characters of the original, because lowercasing can change length
  (`İ` becomes `i` plus a combining dot).
- **Selection:** the selected result gets the usual `▌` bar and background,
  and the list scrolls with `first_visible` (via `render_list`) to keep it in
  view. Headings are list items too, but never selected.
- **Header:** when the header has room for its search box, the box shows the
  query around the cursor, by the same rule as the input row. `header_fit` doesn't look at search, so the
  header lays out the same with search open or closed.

### Profile

`v` opens the profile of the person under the selection (see "Key
bindings"), and `Enter` on a notification about a profile opens that one
(see "Notifications"). It replaces the body under the header, whichever tab it was
opened from, as LinkedIn's profile page does; the header and its active tab
stay as they were. Captured from the real binary in a 120×30 tmux pane,
after `v` on Maren Holt's post (re-captured after removing connections,
which only added `x remove` to the footer):

```
╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ in    ⌕ Search                                 1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ Maren Holt · 1st                                                                                            Message  │
│ Staff Engineer at Quillfeather Systems                                                                               │
│ Lisbon, Portugal · 38 mutual connections                                                                             │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ About ───────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ I make build systems fast and boring. Fifteen years of backend work, the last five on Quillfeather's developer       │
│ platform. Ask me about caching, flaky tests or sourdough.                                                            │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ Experience ──────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ Staff Engineer                                                                                                       │
│ Quillfeather Systems · 2021 - present                                                                                │
│ Senior Software Engineer                                                                                             │
│ Ferngrove Analytics · 2015 - 2021                                                                                    │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ Activity ────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│ ▌I'm happy to share that our team cut the CI queue from 40 minutes to 6.                                             │
│ ▌342 reactions · 3 comments                                                                                          │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯







 enter open  m message  x remove  esc back  1-5 tabs  q quit
```

From the top (`profile_cards`, drawn by `render_profile_page`), each a
full-width card:

- **Top card** (no title, `profile_top_lines`): the name in bold and the
  degree, `Maren Holt · 1st`; the headline; then
  `location · N mutual connections` (singular for 1). The action goes on the
  right of the name row, as the buttons do on a My Network row and drawn by
  the same helpers: `Ignore   Accept` for a pending invitation
  (`invitation_buttons`), `+ Connect` or `◷ Pending` for a suggestion
  (`connect_button`), and a ` Message ` button, white on blue, for any
  connection: someone you have a conversation with, or a connection you've
  never messaged, including an invitation you've just accepted. A
  connection you've removed is a suggestion, so `+ Connect` takes the
  button's place, even with a conversation. When the
  whole name, the degree and the
  action don't fit on one row with two columns between, the action gets a
  row of its own under the location. Narrower still, the name is cut with
  `…` and the degree kept (`Theo Vasq… · 2nd`). Someone with no action (you,
  an ignored invitation) shows none.
- **About:** the member's few sentences, word-wrapped.
- **Experience:** two lines per role, newest first: the title in bold, then
  `Company · 2021 - present` dim. The first role is the current one and
  matches the headline.
- **Activity:** their posts, newest first, two lines each: the post's first
  line (`first_line`) cut with `…`, then its live `N reactions · M comments`
  (`counts_text`, also behind the feed card's counts line). The selected post
  has the usual `▌` bar and background (`render_list`), and the card the
  light blue border. With no posts the card says `No recent posts` and has
  a gray border.

**Your own profile** (from `v` on a post you published, or a repost of it)
has the top card with your name, no degree, your headline and
`312 connections` (live, so accepting an invitation raises it and
removing a connection lowers it), then only
Activity: no About, no Experience and no action.

**Short and narrow screens:** the top card is always first, at the top of
the body. The cards below it give way whole, About first, then Experience,
when they and Activity's first 4 rows (`ACTIVITY_MIN_HEIGHT`: its border
and one post) don't fit (`first_visible` with Activity as the selection),
so the selected post stays on screen; within Activity, `render_list`
scrolls to it. The last card shown is cut short at the bottom and keeps its
border, like the last feed card. Every member's profile shows all four
cards at 80×24; at 60×20 an invitation's profile drops About, and at 30×16
Experience too. Every line is cut or wrapped by display width (`truncate`,
`wrap`), so a published post of wide text stays inside the Activity card.

**Hints** (`profile_hints`) name only keys that do something on this
profile now. `j/k posts` shows only with two posts or more in Activity (with
one there's nothing to move to), and `enter open` only with at least one.
Then comes just the action the top card offers: `a accept  x ignore`
(invitation), `c connect` or `c withdraw` (suggestion, by its state, and
so for a connection you've removed), `m message  x remove` (a connection,
with a conversation or without one: the ` Message ` button shows exactly
when `m` does something, and `x` then asks to remove them), or nothing.
`x remove` goes right after `m message`, the two keys that act on a
connection, as `x ignore` follows `a accept`. Last
comes `esc back  1-5 tabs  q quit`, which always work. So Noor Haddad's
profile reads `a accept  x ignore  esc back  1-5 tabs  q quit`, Maren
Holt's (one post) `enter open  m message  x remove  esc back  1-5 tabs  q quit`
(61 columns), after removing her
`enter open  c connect  esc back  1-5 tabs  q quit`, an
accepted invitation's `m message  x remove  esc back  1-5 tabs  q quit`,
and an ignored one's just `esc back  1-5 tabs  q quit`. The longest
possible, a connection with two posts,
`j/k posts  enter open  m message  x remove  esc back  1-5 tabs  q quit`,
is 72 columns (an invitation with two posts, the longest before, is 71).
The seed never has that: every seed author has one post, and no
invitation posts. Nothing had to go to make room for `x remove`.

**Removing a connection (x):** on the profile of someone who is your
connection now (`Member::connected`: the nine seed connections, and anyone
whose invitation you've accepted this run), `x` asks first, as LinkedIn's
"More → Remove connection" does. Nothing changes yet: the footer becomes
the question in the toast style, then `y remove  n cancel` (see "Layout"),
and the rest of the screen is the profile exactly as it was. Captured from
the real binary in an 80×24 tmux pane after `v` on Maren Holt's post and
`x` (plain text doesn't show that the question is white on blue and bold):

```
╭──────────────────────────────────────────────────────────────────────────────╮
│ in     1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)│
╰──────────────────────────────────────────────────────────────────────────────╯
╭──────────────────────────────────────────────────────────────────────────────╮
│ Maren Holt · 1st                                                    Message  │
│ Staff Engineer at Quillfeather Systems                                       │
│ Lisbon, Portugal · 38 mutual connections                                     │
╰──────────────────────────────────────────────────────────────────────────────╯
╭ About ───────────────────────────────────────────────────────────────────────╮
│ I make build systems fast and boring. Fifteen years of backend work, the     │
│ last five on Quillfeather's developer platform. Ask me about caching, flaky  │
│ tests or sourdough.                                                          │
╰──────────────────────────────────────────────────────────────────────────────╯
╭ Experience ──────────────────────────────────────────────────────────────────╮
│ Staff Engineer                                                               │
│ Quillfeather Systems · 2021 - present                                        │
│ Senior Software Engineer                                                     │
│ Ferngrove Analytics · 2015 - 2021                                            │
╰──────────────────────────────────────────────────────────────────────────────╯
╭ Activity ────────────────────────────────────────────────────────────────────╮
│ ▌I'm happy to share that our team cut the CI queue from 40 minutes to 6.     │
│ ▌342 reactions · 3 comments                                                  │
╰──────────────────────────────────────────────────────────────────────────────╯
 Remove Maren Holt as a connection?  y remove  n cancel
```

`q`, `j` and `2` then left that screen exactly as it was. `y` removed
her: the name row read `Maren Holt · 2nd` with `+ Connect` on the right,
ending where ` Message ` ended, the footer the toast
`Connection removed`, and every other row the same, the same Activity post
selected. The next key brought the footer
`enter open  c connect  esc back  1-5 tabs  q quit`.

- **`y`** removes them: they are `2nd` (`Member::connected` cleared), your
  connections drop by one (312 → 311, on the Home profile card, the My
  Network card and your own profile), and they join the end of "People you
  may know" as `+ Connect` (see "My Network"), so `c` sends them an
  invitation (`◷ Pending`) as for any suggestion. It toasts
  `Connection removed`. The profile stays open on the same Activity post.
  They aren't told; nothing else changes (see "Messaging" and
  "Notifications" for what follows from no longer being a connection).
- **`z`**, while the toast shows, followed by `z undo` (see "Layout"),
  undoes it and toasts `Connection restored`: they are `1st` again
  (`Member::connected` set), your connections are back up by one, and the
  suggestion the removal appended to "People you may know" is gone, with
  the My Network selection on the same row as before. The confirm stays
  closed and the profile stays open on the same Activity post, showing
  ` Message ` again, and after the next key the footer
  `enter open  m message  x remove  esc back  1-5 tabs  q quit`. Casey
  Lindqvist's notification opens his message again.
- **`n` and `Esc`** close the confirm and change nothing, with no toast
  and no undo. `Esc` doesn't close the profile; the next one does.
- **Every other key does nothing** while the confirm is open (see
  "Confirms" in "Key bindings").
- **Once the offer has gone, nothing undoes it but connecting again**,
  which in this app only ever reaches `◷ Pending`. An invitation accepted
  from its profile and then removed there goes 312 → 313 → 312 and ends up
  a suggestion, not an invitation (or, with `z` straight away, a
  connection again at 313).
- **Where `x` does nothing else:** on a pending invitation's profile it
  ignores the invitation, as before. On a suggestion's (including a
  connection you've removed), an ignored invitation's and your own, it does
  nothing, not even a toast.

## Data model (`src/data.rs`)

```rust
struct Profile      { name, headline, connections: u32 }
struct Post         { id: PostId, author, headline, hours_ago: u32,
                      body: String, reactions: u32, comments: Vec<Comment>,
                      reaction: Option<Reaction> }
struct PostId(u32)
enum   Reaction     { Like, Celebrate, Support, Love, Insightful, Funny }
struct Comment      { author, headline, hours_ago: u32, body: String }
struct News         { title, hours_ago: u32, readers: u32 }
struct Person       { name, headline, mutual: u32 }
struct Suggestion   { person: Person, pending: bool }
struct Job          { title, company, location, workplace: Workplace,
                      days_ago: u32, applicants: u32, description,
                      saved: bool, applied: bool }
enum   Workplace    { Remote, Hybrid, OnSite }
struct Conversation { name, headline, messages: Vec<Message>, unread: bool,
                      starred: bool }
struct Message      { from_me: bool, body: String, hours_ago: u32 }
struct Notification { text, hours_ago: u32, unread: bool, is_new: bool,
                      target: Option<Target> }
enum   Target       { Profile(name), Message { name, draft } }
struct Member       { name, headline, location, mutual: u32, about,
                      experience: Vec<Role>, connected: bool }
struct Role         { title, company, years }
```

- **Strings are `&'static str`** except `Post::body`, `Message::body` and
  `Comment::body`, which are `String` because published posts, replies and
  comments hold typed text. A comment's author and headline are still
  `&'static str`: yours come from the profile.
- **Ages** are stored as `hours_ago` (or `days_ago` for jobs), not
  timestamps, so rendering and the tests are deterministic. What you publish,
  send or comment has age 0, shown as `now`.
- **`Notification::unread` drives the badge, and `is_new` drives the `●`.**
  `is_new` is set from `unread` when you enter the tab and cleared when you
  leave it. Both are `false` in the seed except `unread` on three items.
- **`Conversation::starred` is yours, set and cleared by `s` on the
  Messaging list.** Every seed conversation and every one you start has
  it `false`. Nothing else reads or changes it but the `Starred` filter
  and the `★` on the row, so starring never touches `unread` or the
  badge.
- **A notification's target is seed data.** `notification()` takes it as
  its last argument: `Profile(name)` for a profile page (a member's, or
  yours, named by the `YOU` constant that `profile()` uses too),
  `Message { name, draft }` for a message to a connection with `draft` in
  the reply box, or `None`. Nothing matches on the text, so rewording a
  notification can't change where it goes. Deleting one removes it with
  its target.
- **`Post::id` never changes, and is set once, where the post is built.**
  The `post` helper takes it as its first argument, and `data::posts` hands
  each seed post the next id as it builds it (0 to 8, in feed order), so no
  `Post` ever exists with a placeholder id. `App::publish` gives a new post
  one more than the highest id. Feed cards name their post by id, because
  publishing inserts at the front of `posts` and shifts every index.
- **`Post::reaction` is yours, and `reactions` counts it once.**
  `reactions` is everyone's, yours included while `reaction` is `Some`.
  Every seed post and every post you publish starts with `None`, so the
  seed counts are everyone else's. Reacting from none adds 1, switching
  from one reaction to another adds nothing, and taking yours away
  (`l`) takes 1 off. `Reaction::ALL` is the bar's order, `name()` its
  text in the bar and `label()` what the action row shows (`Liked` for
  Like, the name otherwise). The colors are `ui.rs`'s
  (`reaction_color`).
- **The comment count is `comments.len()`.** Unlike workit, there is no
  separate displayed total, so the card and the post view always agree,
  including right after you comment.
- **One `Member` per person, not per place.** `data::members()` holds a
  profile for every post author, invitation, suggestion and conversation
  partner (every commenter is one of those too): 16 people, each once, and
  never you. A person who posts, comments and messages you, like Maren Holt
  or Ines Okonkwo, has the one profile. Each copy of a headline elsewhere in
  the seed (posts, comments, invitations, suggestions, conversations) is
  the member's headline, the member's first role is `title at company` of
  that headline, and an invitation's or suggestion's `mutual` is the
  member's; a test holds all of this to the seed, so a profile can't
  contradict a post card.
- **`Member::connected` is the only stored degree.** It is `true` in the seed
  for the nine post authors (and so the four conversation partners) and
  `false` for the invitations and suggestions. Accepting an invitation sets
  it, and removing a connection clears it, so it is no longer set-only.
  Ignoring an invitation leaves it `false`. It is also who you can write to:
  the New message picker lists the members with it set, their profiles show
  ` Message ` (and `x` asks to remove them), `m` and `message` act only for
  them, and a notification's message target falls back to the profile
  without it. A removed connection becomes a `Suggestion` built from their
  member (name, headline, `mutual`), so the seed invariants above still
  hold after a removal: one member per person, every headline and mutual
  count the member's, and nobody both a connection and on My Network, or on
  it twice.
- **Seed:** you are "Jordan Vale" with 312 connections. 9 posts, 5 news items,
  3 invitations, 4 suggestions, 6 jobs (1 saved), 4 conversations (2 unread,
  none starred; five of your nine connections have none until you write to
  them),
  5 notifications (3 unread, 4 with a target) and 16 members, each with a real city, a few
  sentences of About and two roles. Companies (Quillfeather Systems,
  Brightkettle, Pinecrest Studio, Harborline, Tinderbox Robotics, Larkspur
  Labs, and on Experience cards a few more, such as Ferngrove Analytics and
  Copperline Telecom) and people are invented. Cities are real.

## App state (`src/app.rs`)

| Field | Meaning |
|---|---|
| `profile`, `posts`, `news`, `invitations`, `suggestions`, `jobs`, `conversations`, `notifications`, `members` | seed data, mutated in place. `posts` holds every post once, newest first. `members` holds one profile per person other than you |
| `feed: Vec<Card>` | the Home feed, top to bottom. A `Card { post: PostId, repost: bool }` is a post's own card or your repost of it. Every post has exactly one own card, in the order of `posts`, and reposts go in between |
| `tab: Tab` | `Home`, `Network`, `Jobs`, `Messaging`, `Notifications` |
| `mode: Mode` | `Browse`, `PostDetail { comment }`, `CommentBox { comment }`, `Composer`, `Reply` |
| `post_sel`, `network_sel`, `job_sel`, `chat_sel`, `notif_sel` | one selection per list, kept while you visit other tabs. `post_sel` indexes `feed`. `job_sel` indexes `jobs`, and `chat_sel` `conversations`, not the filtered list. `notif_sel` is clamped when a notification is deleted (and set back on it when `z` restores it); `chat_sel` keeps its row in the shown list when a conversation is deleted or leaves the filtered list; each is 0 with none left |
| `job_filter: JobFilter` | `All`, `Remote`, `Hybrid`, `OnSite` or `Saved`: which jobs the Jobs list shows. Not persisted, but kept like a selection |
| `chat_filter: ChatFilter` | `All`, `Unread` or `Starred`: which conversations the Messaging list shows. Not persisted, but kept like a selection. Never touches `open_chat` |
| `job_scroll` | lines of the Jobs details card scrolled off the top, never more than `job_scroll_max`. Back to 0 when the selected job changes, kept like a selection otherwise |
| `job_scroll_max` | how far the selected job's details can scroll on the current screen, set by `fit_job_details` |
| `open_chat: Option<usize>` | the thread shown in Messaging. `None` until you press Enter, and again once that conversation is deleted (until `z` undoes that). Kept, hidden, while an empty thread covers it. Moved with its conversation when one above it is deleted or one is started at the top, and back when the deletion is undone. Independent of `chat_filter`: a thread the filter hides (opened under `Unread`, so read) stays open, and no filter change or row leaving the list moves it |
| `new_chat: Option<&'static str>` | the connection whose empty thread is open (picked in the New message picker, or `m` on their profile, with no conversation yet). `Some` only in `Mode::Reply` on Messaging. The first message turns it into a conversation; `Esc` and `set_tab` drop it |
| `draft`, `reply`, `comment_draft` | composer, reply box and comment box: each a `TextField`, the text and its cursor |
| `search: Option<Search>` | `Some { query, selected }` while search is open. `query` is a `TextField`, `selected` indexes `App::search_hits` |
| `send: Option<SendPicker>` | `Some { query, selected }` while the Send picker is open. `query` is the filter, a `TextField`, and `selected` indexes `App::send_recipients` |
| `new_message: Option<NewMessagePicker>` | `Some { query, selected }` while the New message picker is open. `query` is the filter, a `TextField`, and `selected` indexes `App::connections` |
| `reaction_bar: Option<Reaction>` | `Some(focus)` while the reaction bar is open over the selected post, `focus` being the focused name. Opened by `L` on Home (feed or post view) on your reaction, or `Like` |
| `profile_page: Option<ProfilePage>` | `Some { name, post }` while a profile is open over the current tab and mode. `name` is whose (a member's or yours), `post` indexes `App::activity(name)` |
| `confirm: Option<Confirm>` | `Some` while a y/n confirm is open; one field, so two can never be open at once. `RemoveConnection(name)`: "Remove … as a connection?" over `name`'s profile (the open one), opened by `x` on a connection's profile. `DeleteConversation(name)`: "Delete conversation with …?" over the Messaging list, `name` being whose conversation (the one under the cursor when `x` was pressed), a name rather than an index, so `chat_sel` and `open_chat` stay the only stored indexes into `conversations`; opened by `x` on the list. `y`, `n` and `Esc` close either. The variant gives the question (`question()`), the `y` hint's label (`yes()`: `remove` or `delete`) and what `y` does |
| `status: Option<&'static str>` | toast text. Every toast is a fixed string. Cleared on the next key press |
| `undo: Option<Undo>` | `Some` while a deletion's toast shows: what `z` puts back. Set with the toast by the four deletions, taken by the next key whatever it is, so it lives exactly as long as the toast, and only the latest deletion can be undone, once. `Notification { index, notification }`, `Comment { post, index, comment }` (`post` a `PostId`), `Conversation { index, conversation, chat_sel, open_chat }` (both stored indexes as they were before), `Connection { name, connections, suggested }` (the count before, and whether a suggestion was appended). The footer reads it for `z undo` |
| `should_quit` | checked by the event loop in `main.rs` |

`App` does no I/O. `App::new()` seeds it from `data.rs`, and
`App::on_key(KeyEvent)` is the only way it changes, apart from
`App::fit_job_details(max)` (below).

- **The job details scroll is clamped where it is stored.** If `App` kept an
  unclamped offset and `draw` clamped it, `J` past the end would bank
  presses that `K` then had to pay back before the text moved. But only the
  event loop knows the screen size, and only the layout in `ui.rs` knows
  how many rows the details take. So `ui::job_scroll_max(&App, Size)`, a
  pure function built on the same `screen_areas`, `jobs_areas`, `card` and
  `job_detail_lines` that `render_jobs` uses, measures the lines that don't
  fit, and `main.rs` hands that to `App::fit_job_details(max)` before every
  frame (so before every key, and after every resize). It stores `max` in
  `job_scroll_max` and pulls `job_scroll` down to it, so a terminal that
  grew is accounted for before the next key. `J` adds one up to
  `job_scroll_max`, `K` takes one off down to 0, so every key that can move
  the text does. `draw` still takes `&App`: it clamps `job_scroll` again
  against what fits in the frame it is drawing, which keeps a frame drawn
  before the app has heard of a resize free of blank rows too. In the real
  loop the two agree.

- **The Jobs filter selects jobs, not rows.** `job_sel` indexes `jobs`, so
  the selection follows the job when the filter changes, and the shown list
  (`App::shown_jobs`) is computed when asked, never stored. The selected job
  is `App::selected_job()`: `job_sel` while `job_filter` shows it. Every key
  that changes the filter or what it shows keeps that true or empties the
  list: `f` (`set_job_filter`) keeps `job_sel` when the new filter shows it
  and otherwise moves it to the first shown job; `s` under `Saved`
  (`drop_unsaved_job`) moves it to the job that took its row, clamped; a
  search jump to a job the filter hides sets the filter back to `All`.
  Saving under another filter, applying and `J`/`K` change no list. With an
  empty list `job_sel` stays where it was but `selected_job()` is `None`, so
  nothing is selected: `s`, `e`, `j`, `k`, `J` and `K` do nothing, the next
  `f` selects the first job of its filter, and `ui::job_scroll_max` is 0.
  `job_scroll` goes back to 0 exactly when `selected_job()` changes
  (`reset_job_scroll_if_moved`), which is when `job_sel` changed before
  there were filters. Nothing outside the Jobs tab touches `job_filter` but
  that search jump: `set_tab`, search, the Send picker and a profile leave
  it alone.
- **The Messaging filter selects conversations, not rows,** as the Jobs
  filter selects jobs. `chat_sel` indexes `conversations`, so the
  selection follows the conversation when the filter changes, and the
  shown list (`App::shown_chats`, `ChatFilter::matches` reading `unread`
  and `starred` as they are now) is computed when asked, never stored. The
  conversation under the cursor is `App::selected_chat()`: `chat_sel`
  while `chat_filter` shows it, and every key on the list (`Enter`, `v`,
  `u`, `s`, `x`) goes through it, so none acts on a hidden row. Every
  change to the filter or to what it shows keeps that true or empties the
  list:
  - `f` (`set_chat_filter`) keeps `chat_sel` when the new filter shows it
    and otherwise moves it to the first shown conversation;
  - `Enter`, `u` and `s` on the list, and deleting, go through
    `keeping_chat_row`, which notes the cursor's row in the shown list,
    makes the change, and puts `chat_sel` on the conversation now at that
    row, clamped. A row that still matches is still at that row, so under
    `All` (and for `Enter` under `Starred`, `u` under `Starred` and `s`
    under `Unread`) nothing moves; a row that stopped matching (`Enter`
    and `u` under `Unread`, `s` under `Starred`) or was deleted lets the
    next one slide under the cursor;
  - the routes from elsewhere that open a conversation
    (`go_to_conversation`) set the filter back to `All` first when it
    wouldn't show it once it is open (always under `Unread`, since opening
    marks it read), so the opened conversation is always under the
    cursor;
  - `start_conversation` sets the filter back to `All` when it can't show
    the new conversation (under `Unread` or `Starred`; a new one is read
    and unstarred).

  Sending a reply or a post touches neither `unread` nor `starred`, so it
  changes no list. With an empty list `chat_sel` stays where it was (or
  goes to the last row when a delete leaves it past the end) but
  `selected_chat()` is `None`: `Enter`, `j`, `k`, `v`, `u`, `x` and `s` do
  nothing, and the next `f` selects the first conversation of its filter.
  `open_chat` is never touched by any of this but deleting, which keeps it
  naming the same conversation as before. Nothing outside Messaging
  touches `chat_filter` but `go_to_conversation` and
  `start_conversation`: `set_tab`, search, the pickers and a profile leave
  it alone, and `badge`, `search_hits` and `send_recipients` go by every
  conversation, whatever it is.
- **Derived counts:** badges (`App::badge`) and saved jobs
  (`App::saved_jobs`) are computed when asked, never stored. So is whether a
  post is reposted (`App::reposted(id)`: is there a repost card for it).
- **A repost is a card, not a post.** It holds only its original's id, so
  there is nothing to copy and nothing to go stale: `App::post(id)` finds
  the post wherever publishing has moved it. `selected_post` (and
  `selected_post_mut`) go through the selected card to the post behind it,
  and everything that acts on "the selected post" uses them: `l`, `Enter`,
  `j`/`k` in the post view, posting and deleting comments, the Send picker's
  post row and `send_post`, `L` and reacting from the bar. So all of
  them act on the original from a repost card. With no reposts, `feed[i]` is `posts[i]`'s card, so
  `post_sel` means what it did before reposts existed.
- **Reposting** (`repost`, `r` on Home, from the feed or the post view)
  inserts `Card { post, repost: true }` at index 0 for the selected card's
  post, adds 1 to `post_sel` so the selection stays on the same card, and
  toasts "Reposted". `mode` is untouched, so the post view stays open with
  the same comment selected. If the post already has a repost card, `r`
  toasts "Already reposted" and changes nothing. A repost card's post is its
  original, so `r` on it gets that toast too, and a repost is never reposted
  itself. Your own posts can be reposted. Nothing undoes a repost.
- **Search results** are never stored either. `App::search_hits(query)`
  recomputes them from the current state each time, as `SearchHit` values
  (`Invitation(i)`, `Suggestion(i)`, `Job(i)`, `Post(i)`,
  `Comment { post, comment }`, `Conversation { chat, message }`) indexing
  the live lists. Posts and comments come from `posts`, not `feed`, so a
  reposted post and each of its comments are found once, as the original.
  A jump to either lands on the post's own card (`card_of`), never on a
  repost.
  The query is trimmed and lowercased (`search_needle`), and a field matches
  when its `to_lowercase()` contains that. Fields: invitation and suggestion
  name and headline; job title, company and location; post author, headline
  and body; comment body (not its author or headline); conversation name and
  every message body (not its headline). Notifications and news aren't
  searched. Jobs are searched whatever `job_filter` shows. The order is people (invitations, then suggestions), jobs, posts
  in feed order, comments (by post in feed order, then in post view order),
  then conversations in Messaging list order. A post and one of its comments
  are separate results: neither makes the other match. A conversation is one
  result however many of its messages match, and its `message` is the index
  of the message its row shows: the newest whose body matches, or the newest
  when only the name matches (`None` only for a conversation with no
  messages, which the seed and the app never make). "Newest" is last in the
  thread, where replies and shared posts are appended. The rule lives here,
  next to the matching, so a row can't show a message that isn't the match.
  A query that is empty once trimmed matches nothing.
- **One editor for every text box.** `TextField { text, cursor }` holds a
  box's text and its cursor, a byte index into `text` that is always on a
  `char` boundary, so no slice at it can panic. Its fields are private:
  `text()`, `cursor()` and `is_empty()` read it, `clear()` empties it with
  the cursor at 0, and `TextField::from(&str)` (used by tests, and for the
  congratulations draft) puts the cursor at the end. `TextField::on_key` does all the editing for all six
  boxes (see "Text boxes" in "Key bindings") and reports what happened as an
  `Edit`: `Changed` when the text changed, `Unchanged` when it didn't (the
  cursor may have moved, or the key did nothing), or the key it leaves to
  the box's owner, `Enter`, `Esc`, `Up` or `Down`. `on_composer_key`,
  `on_comment_key` and `on_reply_key` act on `Enter` and `Esc` and ignore
  the rest. A step is one `char`, so `日` is one step and `Backspace` or
  `Delete` removes it whole. (A `char` isn't always what you'd call a
  character: an emoji with a skin tone, or a letter with a combining accent,
  is two or more steps.)
- **One filter box for search and the pickers.** `Search`, `SendPicker` and
  `NewMessagePicker` are all `FilterBox { query, selected }`, with `query` a
  `TextField`.
  `FilterBox::on_key(key, len)` hands the key to `TextField::on_key`, then:
  `Changed` selects the first item again, while `Unchanged` (a cursor move,
  or `Backspace` at the start or `Delete` at the end) keeps the selection;
  `↑`/`↓` move, stopping at 0 and `len - 1`. It hands `Enter` and `Esc` back
  as a `BoxKey`, and `on_search_key`, `on_send_key` and
  `on_new_message_key` decide what they do (jump, send or open, close).
- **Search sits on top of `mode`.** Opening it leaves `tab`, `mode` and every
  selection alone, so Esc (`search = None`) puts back exactly what was there,
  including the post view and its selected comment.
- **The Send picker sits on top of `mode`** too. `s` opens it from
  `on_home_key`, so only on Home, in the feed or the post view, and only
  when there is a selected post. It leaves `tab`, `mode` and every selection
  alone, so Esc and a successful Enter (`send = None`) put back the feed with
  the same post or the post view with the same comment. Search and the picker
  are never open together: `/` is typed into the picker and `s` into search.
- **Recipients** are never stored. `App::send_recipients(filter)` returns the
  indexes of the conversations whose `name.to_lowercase()` contains
  `search_needle(filter)`, in list order. Headlines and messages aren't
  matched. A filter that is empty once trimmed lists every conversation.
- **The New message picker sits on top of `mode`** too, after the Send
  picker in `on_key`'s order (search, the Send picker, the New message
  picker, the reaction bar, the two confirms, the profile, then the
  mode). `n` opens it from
  `on_messaging_key`, so only on Messaging with the list focused, never
  over a profile or from the reply box. It leaves `tab`, `mode` and every
  selection alone, so `Esc` puts back exactly what was there. No other
  overlay can be open with it: `/`, `s` and `n` are typed into it, and
  `n` into search and the reply box.
- **The reaction bar sits on top of `mode`** too, like the Send picker.
  `L` opens it from `on_home_key`, so only on Home, in the feed or the
  post view, and only with a selected post (never over a profile, search,
  a picker or a text box, which all take `L` first). It leaves `tab`,
  `mode` and every selection alone, and while it is open `on_key` sends
  every key but Ctrl-C to `on_reaction_key`, so nothing can change them:
  `Esc` and `Enter` (`reaction_bar = None`) put back the feed with the
  same card or the post view with the same comment. `Enter` calls
  `react(focus)`, which goes through `selected_post_mut` and adds 1 only
  when the post had no reaction. No other overlay can be open with it.
- **Connections** are never stored either. `App::connections(filter)`
  returns the indexes into `members` of the members with `connected` set
  whose `name.to_lowercase()` contains `search_needle(filter)`, in
  `members` order, so accepting an invitation adds them at once and
  removing one drops them at once. Headlines
  aren't matched. `members` never holds you.
- **Messaging someone** (`message(name)`) is what `Enter` in the New
  message picker, `m` on a profile and `Enter` on a notification that is
  a message all do, and only for a connection (`is_connection`). With a
  conversation, it is
  `go_to_conversation`. Without one, it switches to
  Messaging (`set_tab`, which closes a profile), clears `reply`, sets
  `new_chat` and focuses the reply box; `chat_sel`, `chat_filter`,
  `open_chat` and `conversations` stay as they were. Anyone else (a
  pending invitation, a suggestion, a removed connection even with a
  conversation, you) gets nothing. A conversation is still opened from Messaging and by a search
  jump, which go through `open_conversation` and `go_to_conversation`, not
  `message`, so a removed connection's conversation stays reachable.
- **The empty thread** is `new_chat` over `Mode::Reply`. `ui` draws it in
  place of `open_chat`, which keeps the thread it covers. `Esc` in the
  reply box clears `new_chat` with the draft, so the covered thread (or
  none) shows again; `set_tab` and `open_conversation` clear it too, so it
  never outlives `Mode::Reply`.
- **Starting a conversation** (`start_conversation`, the first `Enter` in
  an empty thread with a non-blank reply) inserts
  `Conversation { name, headline, messages: [the reply], unread: false,
  starred: false }` at index 0 of `conversations`, the headline from the
  member, sets `chat_filter` back to `All` if it can't show it, then clears
  `new_chat` and sets `chat_sel` and `open_chat` to 0. Inserting at the
  front shifts every other conversation's index by one, as publishing
  shifts `posts`, and deleting one (below) shifts every row under it.
  Indexes into `conversations` are stored in only two
  places, `chat_sel` and `open_chat`, and both are set to the new one.
  The delete confirm holds a name, not an index, for that reason.
  Everything else that names a conversation by index is computed when
  asked (`search_hits`, `send_recipients`, `profile_action`,
  `conversation_of`), and the overlays whose `selected` indexes such a
  list (search, the Send picker) can't be open while the reply box has
  focus, or while the delete confirm is open (it opens from the list with
  no overlay open, and swallows `/`). So nothing is left pointing at the
  wrong conversation.
- **Marking read or unread** (`toggle_unread`, `u` on the Messaging list)
  flips `unread` on the selected conversation (`selected_chat`) and toasts
  "Marked as unread" or "Marked as read". The badge is computed, so it
  follows. Nothing else is touched: not `open_chat`, `mode`, `reply`, the
  order or the messages; under `Unread` the row leaves the list and
  `keeping_chat_row` moves `chat_sel` (above). With none shown it does
  nothing.
- **Starring** (`toggle_starred`, `s` on the Messaging list) flips
  `starred` on the selected conversation and toasts "Starred" or
  "Unstarred". Nothing else is touched: not `unread` (so not the badge),
  `open_chat`, `mode`, `reply`, the order or the messages; under `Starred`
  an unstarred row leaves the list and `keeping_chat_row` moves
  `chat_sel`. With none shown it does nothing.
- **Deleting a conversation** goes through the confirm. `x` on the
  Messaging list sets `confirm = Some(Confirm::DeleteConversation(name))` for
  the selected conversation and nothing else (nothing with none shown). `y`
  closes it and calls `delete_conversation(name)`, which finds the row
  with `conversation_of`, removes it and fixes the two stored indexes:
  `chat_sel` keeps its row in the shown list, clamped
  (`keeping_chat_row`; under `All` that is its value clamped to the list,
  as before the filters), as deleting a notification clamps `notif_sel`,
  and is 0 with none left, and `open_chat` keeps naming
  the same conversation: unchanged when it was above the deleted row, one
  less when it was below, `None` when it was the deleted one. Then it
  toasts "Conversation deleted" and keeps the conversation, its index and
  `chat_sel` and `open_chat` as they were before in `undo`. The badge is computed, so it drops by 1
  if the conversation was unread. `new_chat` is always `None` here, since
  it is `Some` only in `Mode::Reply`, where `x` is typed. The member is
  untouched (`connected` stays set), so `profile_action` gives
  `NewMessage` and `message` an empty thread, as for any connection with
  no conversation.
- **Sending** (`send_post`) closes the picker and pushes a `Message` from you
  at age 0 onto the end of the recipient's messages, where the recipient is
  the selected row of the filtered list. The body is `Shared a post by
  <author>: <first line of the body>` (`first_line`, the text before the
  first newline; a published post has none, so it's the whole post). From a
  repost card that is the original's author and body, exactly as from the
  original's card. Then it
  toasts "Post sent". It changes nothing else: not `unread` (so the badge
  stays), the order of the conversations, `chat_sel`, `open_chat`, `reply`,
  the post's reactions, your reaction or its comments, or `post_sel`. Sending the
  same post twice sends two messages. Messages are searched, so
  `shared a post` then finds the recipient's conversation.
- **Switching tabs** (with `1`-`5`, `Tab` or `BackTab`) closes the post view,
  the profile page and an empty thread, so coming back to Home shows the
  feed with the same post selected.
  Entering Notifications from another tab copies each `unread` into `is_new`
  and clears `unread`. Leaving it clears `is_new`. Pressing `5` while already
  there changes nothing. A profile opened over Notifications leaves `tab`
  alone, so it is not leaving: every route out of it goes through
  `set_tab`, which sees `Notifications` as the tab being left (and `5` as
  staying).
- **Acting on a notification** (`on_notifications_key`) reads the
  selected one's target (`App::notification_target`, `None` with no
  notifications). That is the seed's target as it stands now: a
  `Message { name, .. }` whose `name` isn't a connection any more comes
  back as `Profile(name)`, so `Enter` and the footer (`notifications_hints`
  reads the same function) agree. The seed's `Notification::target` is
  never changed. `Enter` on `Profile(name)` is `open_profile(name)`; on
  `Message { name, draft }` it is `message(name)`, then, if that focused
  the reply box, `reply = TextField::from(draft)`, so the draft replaces
  what `message` cleared, with the cursor at the end. `None` does nothing.
  Neither changes `notifications`, `notif_sel` or `is_new` itself.
- **Deleting a notification** (`x` on Notifications) removes
  `notifications[notif_sel]`, clamps `notif_sel` to the list (0 when
  empty), as removing an invitation clamps `network_sel`, and toasts
  "Notification deleted", keeping the notification and its index in
  `undo`. It leaves every other `is_new` and `unread`
  alone, so the markers stay and the badge stays 0. With none, `x` does
  nothing and offers no undo. Notifications are stored nowhere else, so nothing is left
  pointing at the deleted one.
- **Removing an invitation** keeps `network_sel` and clamps it to the list. The
  next row slides under the cursor, or the cursor moves up when the last row
  goes. An empty list leaves it at 0, where `a`, `x` and `c` do nothing.
- **Publishing** inserts the post at index 0 of `posts`, with a new id, and
  its card at index 0 of `feed`, and sets `post_sel` to 0. The published body
  is the draft with surrounding whitespace trimmed.
- **The comment box** is `Mode::CommentBox { comment }`, where `comment` is
  the comment selected in the post view when you pressed `c`. Esc goes back to
  `PostDetail { comment }`, so the same comment is selected again. `c` clears
  `comment_draft` (text and cursor), so every visit starts empty with the
  cursor at 0, and Esc clears it too.
- **Commenting** (`post_comment`) pushes a `Comment` onto the end of the
  selected post's `comments` (the newest goes last, as in the seed): your
  profile's name and headline, age 0, and the draft with surrounding
  whitespace trimmed (what's inside is kept as typed). Then it selects the new
  comment (`PostDetail { comment: len - 1 }`), clears the draft and toasts
  "Comment posted". It changes nothing else: not the reactions or your reaction,
  `post_sel`, or another tab. Comments are searched by body, so a commented
  word makes the comment a result (but not its post), until it's deleted.
- **Deleting a comment** (`delete_comment`, `x` in `PostDetail`) removes the
  selected comment only when its author is your profile's name, and toasts
  "Comment deleted". The selection keeps its index, clamped to the list, as
  removing an invitation does on My Network: the next comment slides under
  the cursor, or the cursor moves up when the last one goes, and an empty
  list leaves it at 0. It keeps the comment, its index and its post's id
  in `undo`. Anyone else's comment, or a post with no comments,
  gets nothing, not even a toast or an undo. Reactions, your reaction, `post_sel` and the
  other posts' comments don't change.
- **Opening a conversation** (`open_conversation`) is shared by `Enter` on
  Messaging, a search jump, `m` and picking someone you talk to in the New
  message picker: it marks the selected conversation read, sets
  `open_chat`, clears `new_chat` and `reply` and focuses the reply box
  (`Mode::Reply`). It does nothing with none selected. Under `Unread` the
  opened conversation then leaves the list but stays `open_chat`; `Enter`
  wraps it in `keeping_chat_row`, and the other routes go through
  `go_to_conversation`, which sets the filter first.
- **A profile sits on top of `mode`,** like search. `v` (or `Enter` on My
  Network, or on a notification about a profile) sets `profile_page` and leaves `tab`, `mode` and every selection
  alone, so Esc (`profile_page = None`) puts back exactly what was there,
  including the post view's selected comment and the open thread. While it
  is open, `on_key` sends keys to `on_profile_key` (after search and the
  picker, before the mode), so nothing reaches the tab underneath. `/`
  opens search over it, and search's Esc returns to it. Switching tabs
  (`set_tab`) closes it, which also covers every search jump, `m` and
  `Enter` on Activity.
- **Nothing on a profile is stored but whose it is and the selected post.**
  `App::degree(name)` reads `Member::connected` (`1st` or `2nd`; `None` for
  you). `App::profile_action(name)` looks the name up in the live lists:
  `Invitation(i)` while they're in `invitations`, `Suggestion(i)` while in
  `suggestions` (`+ Connect` or `◷ Pending` from its `pending`), otherwise
  `Message(chat)` for a connection you have a conversation with,
  `NewMessage` for any other connection (both draw ` Message ` and hint
  `m message  x remove`), and nothing for you or anyone else, even someone
  with a conversation who isn't a connection (removing one makes them a
  suggestion, so in practice that is `Suggestion`). `App::activity(name)` is the indexes of their posts in `posts`, which
  is newest first, so a post you publish goes first in your Activity at
  once. Counts are read from the posts when drawn.
- **Accepting, ignoring and connecting share one function.**
  `act_on_network_item(code, item)` does what `a`, `x` and `c` do, with the
  same toasts, then clamps `network_sel` as removing an invitation always
  has. My Network calls it with the selected row, a profile with the
  person's own row (`network_item_of(name)`), or `None`, which does nothing
  but the clamp. Accepting also sets `connected`, so the open profile shows
  `1st` and ` Message ` at once. A profile opened from My Network is the
  selected row's, so after `a` or `x` there and Esc, the list shows the same
  selection as `a` or `x` on the row would.
- **Removing a connection** goes through the confirm. `x` on a profile
  whose person `is_connection` sets
  `confirm = Some(Confirm::RemoveConnection(name))` and
  nothing else; on anyone else `x` goes to `act_on_network_item` as before
  (ignoring a pending invitation, otherwise nothing). While either confirm
  is open `on_key` sends every key but Ctrl-C to `on_confirm_key`, which
  the two share, so nothing reaches the profile, the list or the tab: `y`
  closes it and, by the variant, calls `remove_connection(name)` or
  `delete_conversation(name)`, `n` and `Esc` close it, and everything else,
  with Ctrl or Alt or not, does nothing. The footer is shared too
  (`Confirm::question` and `Confirm::yes`, see "Layout"). `remove_connection` clears
  `connected`, takes 1 off `Profile::connections`, pushes
  `Suggestion { person, pending: false }` (the member's name, headline and
  `mutual`) onto the end of `suggestions`, unless they are already on My
  Network, which a connection never is, and toasts "Connection removed",
  setting `undo` to `Undo::Connection` (see "Undoing a deletion").
  Appending moves no row, so `network_sel` isn't touched. `profile_page`
  is left alone, so the profile stays open on the same post, and
  `conversations`, posts and the other people don't change. The confirm
  can't be open with any other overlay: search, the pickers and the text
  boxes take `x` first, and the confirm swallows `/`, the only key that
  opens one over a profile.
- **Undoing a deletion** (`App::restore`). `on_key`, after Ctrl-C and
  clearing the toast, takes `undo` whatever the key is. If the key is `z`
  with no modifiers it calls `restore` and stops there; otherwise the key
  goes on as it always has, the offer gone. The offer is only ever set
  on Notifications, in the post view, on the Messaging list and on a
  profile, where `z` does nothing, with no text box, overlay, bar or
  confirm open, so the intercept takes nothing from any other key, and
  with no offer `z` goes where it always went (typed in every text box,
  nothing elsewhere). Since `z` is the first key after the deletion,
  nothing has moved since, so the indexes it saved are still right, and
  putting back exactly what it changed is the state from just before the
  deleting key (with the confirm closed):
  - a notification is inserted at `index` and `notif_sel` set to it (its
    `unread` and `is_new` come with it, so the badge and the `●` are as
    before, and the visit goes on);
  - a comment is inserted at `index` in the post with id `post` (the one
    under `post_sel`, a repost card's original included) and the mode set
    to `PostDetail { comment: index }`;
  - a conversation is inserted at `index`, and `chat_sel` and `open_chat`
    set back to the values saved before the deletion: the two stored
    indexes into `conversations`, valid again once it is back. `chat_filter`
    was never touched, and the conversation matched it, so it is shown
    under the cursor;
  - a connection gets `connected` back, `Profile::connections` its saved
    value (not +1, in case the removal saturated), and, if the removal
    appended them, their suggestion, the last one, is removed, which
    moves no row above it, so `network_sel` is unchanged.

  Each then toasts its "… restored". `undo` is `None` again, so a second
  `z` reaches the tab and does nothing, not even a toast.
- **The routes out are shared too.** `go_to_post(i, mode)` (Home, on post
  `i`'s own card via `card_of`, then `mode`) is what search's post and
  comment jumps and `Enter` on Activity (`PostDetail { comment: 0 }`) use.
  `go_to_conversation(chat)` (Messaging, `chat_filter` back to `All`
  unless it shows `chat` once opened, `chat_sel = chat`, then
  `open_conversation`) is what search's conversation jump uses, and
  `message(name)` (above) what `m` and the New message picker use.
- **Text boxes:** a key is typed when it is `KeyCode::Char` without Ctrl or
  Alt. Shift is fine. Every place that empties a box (`Esc`, publishing,
  posting a comment, sending a reply, `c`, `open_conversation`, opening an
  empty thread, and opening search or either picker, which start from
  `FilterBox::default()`) leaves it with empty text and the cursor at 0.

## Key bindings

**Global:** Ctrl-C quits from any mode, including the text boxes.

**Undo:** `z` (no modifiers) right after one of the four deletions, while
its toast shows with `z undo` after it, undoes that deletion (see
"Undoing a deletion" in "App state"): `Notification restored`,
`Comment restored`, `Conversation restored` or `Connection restored`. Any
other key, Ctrl-`z` and Alt-`z` included, ends the offer and does what it
does without one. Otherwise `z` does nothing anywhere, not even a toast,
and is typed in every text box.

Everywhere except the composer, the reply box, the comment box, search, the
Send picker, the New message picker, the reaction bar and the two
confirms:

| Key | Action |
|---|---|
| `1`-`5` | switch tab (from a profile too, closing it) |
| `Tab` / `Shift-Tab` | next / previous tab, wrapping both ways |
| `j`/`↓`, `k`/`↑` | move the selection in the current list (comments in the post view, Activity on a profile) |
| `/` | open search (also from the post view and a profile) |
| `Esc` | close the profile, or else the post view. Otherwise nothing, so it never quits |
| `q` | quit |

Per tab:

| Tab | Key | Action |
|---|---|---|
| Home | `l` | with no reaction, like the selected post (reactions +1); with any reaction, Like or another, take it away (−1), as clicking the button does on LinkedIn. So on a liked or unreacted post it likes and unlikes as it always did. Also in the post view |
| Home | `L` | open the reaction bar for the selected post (Shift-l), from the feed or the post view (whichever comment is selected), focused on your reaction or on Like. See "Reaction bar" below |
| Home | `Enter` | open the post view |
| Home | `p` | open the composer (from the feed, not the post view) |
| Home | `c` | in the post view, focus the "Add a comment" box with an empty draft. In the feed it does nothing |
| Home | `x` | in the post view, delete the selected comment if it's yours: "Comment deleted", then `z` undoes it. Otherwise, and in the feed, nothing |
| Home | `s` | open the Send picker for the selected post, from the feed or the post view |
| Home | `r` | repost the selected post to the top of the feed: "Reposted", the selection stays on the same post (and comment, in the post view). "Already reposted" and no change if it is reposted already, including on its repost card |
| Home | `v` | open the profile of the selected post's author, from the feed or the post view (always the post's author there, whichever comment is selected). On a repost card, the original's author. On a post you published, your own profile |
| My Network | `a` | accept the selected invitation: removed, connections +1, "Invitation accepted" |
| My Network | `x` | ignore it: removed, connections unchanged, "Invitation ignored" |
| My Network | `c` | on a suggestion, Connect ↔ Pending: "Invitation sent" / "Invitation withdrawn" |
| My Network | `v` / `Enter` | open the selected invitation's or suggestion's profile |
| Jobs | `s` | save / unsave: "Job saved" / "Job unsaved". Under `Saved`, an unsaved job leaves the list and the next one (or the new last) is selected |
| Jobs | `e` | Easy Apply: "Application sent", then "Already applied" with no change |
| Jobs | `J` / `K` | scroll the details down / up one line (Shift-j / Shift-k), stopping at the top and where the description ends on the last row |
| Jobs | `f` | next filter: All → Remote → Hybrid → On-site → Saved → All. The selected job stays if the new filter shows it, otherwise its first job is selected. Also on an empty list |
| Messaging | `Enter` | open the selected conversation, mark it read, focus the reply box. Under `Unread` it then leaves the list (staying open on the right) and the next unread one is under the cursor, or the one above when it was the last |
| Messaging | `n` | open the New message picker over the list (from the list, not the reply box) |
| Messaging | `v` | open the profile of the selected conversation's person (the one under the cursor, not the open thread), from the list |
| Messaging | `u` | mark the selected conversation (under the cursor, not the open thread) unread: `●`, bold, badge +1, "Marked as unread"; on an unread one, read without opening it: badge −1, "Marked as read". Nothing else changes, the open thread included, except that under `Unread` a row marked read leaves the list and the next one (or the new last) is under the cursor |
| Messaging | `s` | star the selected conversation (under the cursor, not the open thread): `★` before its age, "Starred"; on a starred one, unstar it: "Unstarred". Nothing else changes, the badge and the open thread included, except that under `Starred` an unstarred row leaves the list and the next one (or the new last) is under the cursor |
| Messaging | `f` | next filter: All → Unread → Starred → All. The selected conversation stays if the new filter shows it, otherwise its first one is selected. The open thread and the badge don't change. Also on an empty list |
| Messaging | `x` | ask to delete the selected conversation: the footer becomes `Delete conversation with <name>?  y delete  n cancel` and nothing changes until `y`. See "Confirms" below |
| Notifications | `Enter` | open what the selected notification is about: a profile page over the tab (yours, or Ines Okonkwo's), which keeps the visit going, or a message to Casey Lindqvist with `Congratulations on 5 years, Casey!` in the reply box, which leaves the tab. Nothing on one about nothing |
| Notifications | `x` | delete the selected notification: "Notification deleted", the next one (or the new last) selected, the other markers kept; then `z` undoes it |

`v` does nothing on Jobs and Notifications, and on a profile. `x` does
nothing in the feed and on Jobs, not even a toast. (Before conversation
actions it did nothing on Messaging either.) `u` does nothing on Home
(feed and post view), My Network, Jobs, Notifications and a profile, not
even a toast. With no conversations shown (none left, or none matching
the filter), `Enter`, `j`, `k`, `v`, `u`, `x` and `s` do nothing on
Messaging, not even a toast; `f` and `n` still work. `Enter`
does nothing on Jobs, and on Notifications on "You appeared in 12
searches this week". With no notifications left, `x`, `Enter`, `j` and `k`
do nothing there, not even a toast. `f` does
nothing on Home (feed and post view), My Network, Notifications and a
profile, not even a toast. (Before the Messaging filters it did nothing on
Messaging either.) `n` does nothing on Home (feed and post
view), My Network, Jobs, Notifications and a profile, not even a toast.
`L` does nothing on My Network, Jobs, Messaging, Notifications and a
profile, not even a toast. On Jobs with an empty filtered list, `s`,
`e`, `j`, `k`, `J` and `K` do nothing, not even a toast; `f` still works.

**Profile:** keys go to the profile, never to the tab and mode under it, so
`l`, `L`, `r`, `s`, `p`, `e`, `f`, `J`, `K`, `v`, `n` and `u` do nothing there.

| Key | Action |
|---|---|
| `j`/`↓`, `k`/`↑` | move through Activity, stopping at both ends |
| `Enter` | go to the selected Activity post: Home, on the post's own card (never a repost), in the post view with its first comment selected, the route a search jump to a comment takes. Nothing with no Activity |
| `a` / `x` | accept / ignore their pending invitation, exactly as on My Network (same toasts, connections, badge and clamped `network_sel`). The profile stays open: accepted, it shows `1st` and ` Message `; ignored, `2nd` and no action |
| `x` | on a connection's profile (with ` Message `), ask to remove them: the footer becomes `Remove <name> as a connection?  y remove  n cancel` and nothing changes until `y`. See "Confirms" below |
| `c` | connect to / withdraw from their suggestion, as on My Network. The button follows at once |
| `m` | message them (`message`): your conversation with them opens as `Enter` on Messaging opens it (`open_conversation`: Messaging, marked read, reply draft cleared, reply box focused); a connection without one gets an empty thread on Messaging, exactly as picking them in the New message picker does. That includes an invitation you've just accepted there. Nothing on a pending invitation, a suggestion or your own profile |
| `Esc` | close the profile, back to exactly the tab, mode and selections it was opened from (on Notifications, with the visit's markers) |
| `/` | search over the profile. Esc from search returns to it; a jump closes it |
| `1`-`5`, `Tab`, `Shift-Tab` | switch tab, closing the profile, as from the post view |
| `q` | quit |

`a` and `c` do nothing, not even a toast, when the person isn't a
pending invitation (`a`) or a suggestion (`c`): on a connection's
profile, your own, or after accepting or ignoring. `x` does nothing, not
even a toast, on a suggestion's profile (a connection you've removed
included), an ignored invitation's and your own. (Before removing
connections, `x` did nothing on a connection's profile either.) `m` does
nothing, not even a toast, where no ` Message ` shows: a pending or ignored
invitation, a suggestion (so a connection you've removed, even with a
conversation), and you.

`a`/`x` on a suggestion and `c` on an invitation do nothing, not even a
toast. `s` does nothing on My Network, Notifications and a profile, not
even a toast. (Before starring it did nothing on Messaging either.) `r` does
nothing on My Network, Jobs, Messaging and Notifications. On a repost card,
`l`, `L`, `Enter`, `s` and, in its post view, `c` and `x` act on the original. `J` and
`K` do nothing off Jobs, including in the post view. Opening Notifications by any route marks them all read.

**Text boxes:** the composer, the comment box, the reply box, search, the
Send picker and the New message picker edit their text the same way
(`TextField::on_key`):

| Key | Action |
|---|---|
| a printable key | typed at the cursor, which moves past it. Shift is fine |
| `←` / `→` | move the cursor one character, stopping at both ends. A character is a `char`, so `日` is one step and never split |
| `Home` / `End` | move the cursor to the start / end |
| `Backspace` | delete the character before the cursor. Nothing at the start |
| `Delete` | delete the character under the cursor. Nothing at the end |

Every Ctrl- or Alt-modified key does nothing in a text box, the arrows,
`Home`, `End`, `Delete`, `Backspace`, `Enter` and `Esc` included, and
Ctrl-C still quits. (Before the boxes shared `TextField`, the composer and
the reply box let a modified `Enter`, `Esc` or `Backspace` through; now they
are like the others.) `Tab` and `BackTab` do nothing. Every box opens
empty with the cursor at 0, and is that again whenever it is emptied.
Outside the text boxes `←`, `→`, `Home`, `End` and `Delete` do nothing, as
before.

**Composer:** every printable key, including `q`, `j`, `k`, `J`, `K`, `l`, `L`,
`1`-`5`, `a`, `x`, `c`, `s`, `e`, `f`, `r`, `v`, `m`, `n` and `u`, is typed, and the text
edits as above. `Enter` publishes the draft as edited
and toasts "Post published", or toasts "Write something first" and stays open
when the draft is empty or only whitespace. `Esc` discards the draft. `↑`,
`↓`, `Tab` and `BackTab` do nothing.

**Search:** a text box like the composer. Every printable key without Ctrl
or Alt is typed, including `q`, `j`, `k`, `J`, `K`, `l`, `L`, `p`, `a`, `x`, `c`,
`s`, `e`, `f`, `r`, `v`, `m`, `n`, `u`, `/` and `1`-`5`, and does nothing else (`J`/`K` on Jobs don't
scroll, `f` doesn't filter, and `n`, `u`, `s`, `x` and `f` over Messaging
open no picker and mark, star, delete and filter nothing). The query edits as in "Text boxes" above; `Backspace` at the
start, on an empty query too, does nothing (search stays open). `↓`/`↑`
move through the results, stopping at both ends. Any change to the query
selects the first result again; only a real change counts, so moving the
cursor, `Backspace` at the start and `Delete` at the end keep the selected
result. `Enter` closes search and goes to the selected result, switching tabs
the way `1`-`5` do (so leaving Notifications ends the visit):

| Result | Lands on |
|---|---|
| invitation `i` | My Network, `network_sel = i` |
| suggestion `i` | My Network, `network_sel = invitations + i` |
| job `i` | Jobs, `job_sel = i`, the details at the top. If `job_filter` hides job `i`, it goes back to `All`; if it shows it, it stays |
| post `i` | Home feed (not the post view), `post_sel` on post `i`'s own card (`i` itself until you repost) |
| comment `c` of post `p` | Home, `post_sel` on post `p`'s own card, the post view with `PostDetail { comment: c }`: the comment is selected and scrolled into view, and `j`/`k` carry on from it. Esc goes back to the feed on post `p` |
| conversation `i` | Messaging, `chat_sel = i`, opened as `Enter` on it opens it: `open_chat = Some(i)`, marked read (the badge drops), reply draft cleared, reply box focused. If `chat_filter` wouldn't show it once read (always `Unread`; `Starred` when it isn't starred), it goes back to `All`; otherwise it stays |

`Enter` with no results, or an empty query, toasts "No results" and keeps
search open with the query. `Esc` closes it and discards the query. `Tab`,
`BackTab` and every Ctrl- or Alt-modified key, the arrows included, do
nothing (Ctrl-C still quits).

**Comment box:** a text box like search. Every printable key without Ctrl or
Alt is typed, including `q`, `j`, `k`, `J`, `K`, `l`, `L`, `c`, `x`, `p`, `f`, `r`,
`v`, `m`, `n`, `u`, `/` and `1`-`5`, and does nothing else (no quit, comment move, like, delete,
repost, composer, search or tab switch). The draft edits as in "Text boxes"
above, and `←`/`→` move the cursor, not the selected comment; `Backspace` at
the start, on an empty draft too, does nothing (the box keeps focus).
`Enter` posts the comment as edited, selects it and toasts "Comment
posted", or toasts "Write something first" and keeps the box focused, with
the draft as it was, when the draft is empty or only whitespace. `Esc`
discards the draft and returns to the post view with the same comment
selected. `Tab`, `BackTab`, `↑`/`↓` and every Ctrl- or Alt-modified key do
nothing (Ctrl-C still quits).

**Send picker:** a text box like search. Every printable key without Ctrl
or Alt is typed into the filter, including `q`, `j`, `k`, `J`, `K`, `l`, `L`, `c`,
`x`, `p`, `s`, `f`, `r`, `v`, `m`, `n`, `u`, `/` and `1`-`5`, and does nothing else (no
quit, tab switch, move, like, comment box, delete, repost, composer or search). The filter edits as in
"Text boxes" above; `Backspace` at the start, on an empty filter too, does
nothing (the picker stays open). `↓`/`↑` move through the recipients,
stopping at both ends, and any change to the filter selects the first
recipient again, while moving the cursor, `Backspace` at the start and
`Delete` at the end keep it. `Enter` sends the post to the selected recipient,
closes the picker and toasts "Post sent", or, with no matches, toasts "No
matches" and keeps the picker open with the filter as typed. `Esc` closes it
and discards the filter. `Tab`, `BackTab` and every Ctrl- or Alt-modified key,
the arrows included, do nothing (Ctrl-C still quits).

**New message picker:** a text box like the Send picker. Every printable
key without Ctrl or Alt is typed into the filter, including `q`, `j`, `k`,
`J`, `K`, `l`, `L`, `a`, `x`, `c`, `s`, `e`, `f`, `r`, `p`, `v`, `m`, `n`, `u`, `/` and
`1`-`5`, and does nothing else (no quit, tab switch, move, profile, search,
second picker, mark or delete). The filter edits as in "Text boxes" above; `Backspace`
at the start, on an empty filter too, does nothing (the picker stays open).
`↓`/`↑` move through your connections, stopping at both ends, and any
change to the filter selects the first one again, while moving the
cursor, `Backspace` at the start and `Delete` at the end keep it. `Enter`
closes the picker and messages the selected connection (`message`): their
conversation opens as `Enter` on its row opens it, or, without one, their
empty thread opens with the reply box focused. With no matches it toasts
"No matches" and keeps the picker open with the filter as typed. `Esc`
closes it, discards the filter and changes nothing else. `Tab`, `BackTab`
and every Ctrl- or Alt-modified key, the arrows included, do nothing
(Ctrl-C still quits).

**Reply box:** printable keys, `J`, `K`, `L`, `s`, `f`, `r`, `v`, `m`, `n`, `u`, `x` and `y` included, are typed the same way (in an empty thread's too), and the
reply edits as in "Text boxes" above. `Enter` appends the reply as edited
(trimmed) to the thread as yours, clears the box and keeps focus; in an
empty thread the first one creates the conversation at the top of the list
and opens it (see "Messaging"). An empty or whitespace-only reply does
nothing. `Esc` discards the text and returns focus to the list; in an empty
thread it discards the thread too, and the thread open before shows again.
`↑`, `↓`, `Tab` and `BackTab` do nothing.

**Reaction bar:** open over the selected post's action row, it takes every
key but Ctrl-C (`on_reaction_key`), like the pickers, and changes only
which reaction is focused until `Enter`:

| Key | Action |
|---|---|
| `←` / `→` | move the focus one name, stopping at Like and Funny. Shift is fine. A narrow bar follows the focus (see "Reaction bar" under "Home") |
| `Enter` | react with the focused reaction and close the bar. From none, the post gets it and its reactions go up by 1; from another reaction it switches and the count stays; on the one you have nothing changes. No toast in any case, as with `l` |
| `Esc` | close the bar and change nothing. It doesn't close the post view |

Every other key does nothing, including `q`, `j`/`k`, `↑`/`↓`, `l`, `L`,
`1`-`5`, `Tab`/`Shift-Tab`, `/`, `c`, `x`, `r`, `s`, `v`, `p`, `Home`,
`End`, `Backspace` and `Delete`, and so does every Ctrl- or Alt-modified
key, the arrows, `Enter` and `Esc` included. Ctrl-C still quits. The
feed selection, the selected comment and the mode are the same after the
bar closes as before it opened.

**Confirms:** the remove confirm, open over a connection's profile
after `x`, and the delete confirm, open over the Messaging list after
`x`, take every key but Ctrl-C (`on_confirm_key`, which they share),
like the reaction bar, and change nothing until `y`:

| Confirm | Key | Action |
|---|---|---|
| Remove | `y` | remove the connection and close the confirm: `2nd`, connections −1, the last "People you may know" suggestion (`+ Connect`), "Connection removed", then `z` undoes it. The profile stays open on the same Activity post |
| Remove | `n` / `Esc` | close the confirm and change nothing, with no toast. `Esc` doesn't close the profile |
| Delete | `y` | delete the conversation and close the confirm: gone from the list, the next row under the cursor (or the new last), the open thread still open unless it was the one deleted, the badge −1 if it was unread, "Conversation deleted", then `z` undoes it |
| Delete | `n` / `Esc` | close the confirm and change nothing, with no toast |

Every other key does nothing, including `q`, `x`, `u`, `m`, `c`, `a`,
`j`/`k`, `↑`/`↓`, `Enter`, `/`, `1`-`5`, `Tab`/`Shift-Tab`, `v`, `Y` and
`N`, and so does every Ctrl- or Alt-modified key, `y`, `n` and `Esc`
included. Ctrl-C still quits. `u`, `x`, `y` and `n` are still typed in the
composer, the comment box, the reply box, search (over a profile and over
Messaging too), the Send picker and the New message picker, which never
open a confirm.

## Files

```
workedin/
  PLAN.md
  Cargo.toml    ratatui 0.30 only, edition 2024
  Cargo.lock
  src/
    main.rs     ratatui::init()/restore() plus cursor::Show, the panic hook, the event loop
                (which fits the job details scroll to the screen before each frame)
    app.rs      state, key handling, badges, search, sending, messaging, profiles,
                notification targets, undo. No rendering, no I/O
    data.rs     seed profile, posts, news, people, jobs, conversations, notifications,
                and one member profile per person
    ui.rs       draw(frame, &App): all rendering, pure
```

**Terminal restore:** `ratatui::init()` enables raw mode, enters the alternate
screen and installs a panic hook that calls `ratatui::restore()`. `restore()`
doesn't show the cursor, so `main.rs` wraps that hook to also send
`cursor::Show`, and does the same after a normal quit. Both paths were checked
in tmux: after `q`, and after a temporarily injected panic, `stty` matched
its state from before launch, the alternate screen was off and the cursor was
visible. Both were checked again after the comment box was added, the panic
injected while the box had focus, and again after the Send picker was added,
the panic injected while the picker was open. After search learned comments
and messages, both were checked again in a 120×30 private tmux session:
`q` after jumping to a conversation, and a temporarily injected panic fired
by a key while search showed `typo`'s post, comment and message results.
Each time `stty -a` matched its output from before launch, the alternate
screen was off and the cursor was visible. The injected panic was then
removed.

After the job details learned to scroll, the binary was run in an 80×20
private tmux session: `3`, then `J` until ` ↓ more ` went (two presses, with
`to a non-engineer.` on the card's last row), two more `J` that changed
nothing, and a `K` that moved the text at once. Back at the bottom, the
window was resized to 120×30: the card showed from the top with no
indicators. After `q`, `stty -a` differed from before launch only in the new
rows and columns, the alternate screen was off and the cursor was visible.

After Repost was added, the binary was run in a 120×30 private tmux session:
`r` on Maren Holt's post put the repost card first, with a gray border,
while her own card below kept the light blue one, and the footer showed
"Reposted". `l` made both cards `343 reactions` and `Liked`. `k`, `Enter`,
`c`, a comment and `Enter` showed `4 comments` in the post view, and after
`Esc` both cards showed `4 comments`, with the repost card selected.
Publishing `hello` put it first and the repost below it still showed Maren
Holt's post. After `q`, `stty -a` matched its output from before launch,
the alternate screen was off and the cursor was visible.

After profile pages were added, both paths were checked again in a 120×30
private tmux session (`tmux -L wprof`): `q` from Baptiste Moreau's profile
(opened with `2`, `j`, `v`, showing `Ignore   Accept`), and a temporarily
injected panic fired by a key on Maren Holt's profile, after `j`. Each time
`stty -a` matched its output from before launch, `#{alternate_on}` was 0
and `#{cursor_flag}` 1, and after the panic its message was printed on the
normal screen. The injected panic was then removed.

## Testing

356 unit tests, run with `cargo test` (about 25 s):

- **`app.rs`** (204), on the seed data:
  - Like adds 1 to reactions and a second press restores the count.
  - The post view opens on Enter, `j`/`k` walk its comments, and Esc returns
    to the same post. Switching tabs closes it.
  - Composer: `q`, `1`, `j`, `l`, `a`, `x`, `c`, `s`, `e` and space are typed
    and do nothing else, and `Tab` doesn't switch tabs. Backspace deletes. Esc
    discards. Empty and whitespace-only publishes are rejected with the toast
    and the composer stays open. Publishing puts the post first, authored by
    you at age 0, and selects it.
  - Accept and ignore: connection count and My Network badge. Removing the
    last invitation, with and without suggestions after it, keeps the
    selection in bounds. `c` on an invitation and `a`/`x` on a suggestion do
    nothing. `c` toggles Connect/Pending with both toasts.
  - Easy Apply twice: the second press only toasts "Already applied". Saving a
    job changes the saved count by one each way.
  - Opening an unread conversation decrements the Messaging badge. Sending
    appends a message from you. An empty send does nothing. Digits and `q`
    typed in the reply box don't switch tabs or quit.
  - Opening Notifications, with `5` or `BackTab`, clears its badge.
  - The notifications that were unread are `is_new` for the whole visit,
    including after `j` and a second `5`. Leaving with `1` or `Tab` clears
    them, and the next visit has none, with the badge still at 0.
  - `Tab` and `BackTab` wrap in both directions.
  - `q` quits, Esc doesn't, and toasts clear on the next key.
  - Search, opening and closing: `/` opens it from Browse on every tab and
    from the post view. Esc restores the tab, the mode (with the selected
    comment), all five selections, the open thread and the Notifications
    markers. `/` is typed in the composer and the reply box.
  - Search typing: `q1jlpaxcse5/` on My Network is typed, with no quit, tab
    switch, move, accept, ignore or connect. Shift is fine. `Tab`, `BackTab`
    and Ctrl/Alt keys change nothing. Backspace on an empty query keeps search
    open. Ctrl-C quits.
  - `BRIGHT`, `brightkettle` and `  bRiGhT ` give exactly Baptiste Moreau,
    Mateo Achebe, Developer Advocate at Brightkettle, then Tobias
    Ferreira-Lund's and Hana Sorensen's posts. Headlines, bodies and
    locations match, and so does a comment (`Number 5 is the real secret`).
    News and blank queries don't.
  - Live results: an accepted invitation drops out, a published
    `Rust meetup at Brightkettle` is the first post result, and a connected
    suggestion is pending.
  - `Enter` on each kind of result lands on the right tab and selection; the
    post jump lands in the feed even from the post view. No results toasts
    "No results" and stays open. The selection clamps at both ends and goes
    back to the first result when the query changes. Jumping from
    Notifications clears its markers, Esc doesn't.
  - Comment box, opening: `c` in the feed changes nothing, `c` on My Network
    still toggles Connect/Pending, and `c` in the post view focuses the box
    with the third comment remembered. Esc discards the draft and selects the
    third comment again, and reopening starts empty.
  - Comment box typing: `q1jklcp/ 5` is typed, with no quit, tab switch,
    comment move, like, composer or search. Shift is fine. `←` and `→` move
    the cursor and nothing else (the same comment stays selected). `Tab`,
    `BackTab`, `↑`, `↓` and Ctrl/Alt keys (including Ctrl-Enter,
    Alt-Backspace, Ctrl-Esc, Ctrl-`←` and Alt-`Home`) change nothing.
    Backspace on an empty draft keeps focus. Ctrl-C quits.
  - Posting on Maren Holt's post: a fourth comment, last, by Jordan Vale with
    your headline, age 0 and the trimmed body (inner double space kept),
    selected, with "Comment posted". Reactions, your reaction, `post_sel`, the
    other tabs and the other posts' comments are unchanged, and `/` then Esc
    keeps the new comment selected. Empty and whitespace-only drafts toast
    "Write something first" and keep focus and the draft.
  - A comment on Lucia Brandt's post survives Esc, a trip to Jobs and back and
    reopening the post. `zebra` from `zebra crossing` finds that comment only,
    not the post.
  - Deleting: with three comments of yours after Maren Holt's three, `x` on
    the middle one leaves the third under the cursor, `x` on the last moves
    the cursor up, each with "Comment deleted", until only the seed is left.
    Then `x` on a seed comment does nothing. Reactions, your reactions,
    `post_sel` and the other posts' comments are unchanged. Deleting the only
    comment on Lucia Brandt's post empties it with the selection at 0, and a
    second `x` toasts nothing.
  - No seed comment is yours. `x` in the feed, on each of Maren Holt's seed
    comments and on a post with no comments changes nothing and toasts
    nothing. In the comment box, with your own comment selected, `x` is
    typed.
  - Send picker, opening: `s` opens it with an empty filter from the feed
    (second post selected) and from the post view (third comment selected).
    Esc puts back exactly the same snapshot, sends nothing, and reopening
    starts empty. `/` then Esc still keeps the comment. `s` on Jobs still
    saves and unsaves, on My Network and Notifications it changes nothing
    (Messaging stars with it; see "Messaging filters"), and it is typed in
    the composer, the comment box, the reply box and search (so the picker
    can't open from search).
  - Send picker typing: with your own comment selected in the post view,
    `q1jklcxps/` is typed, with no quit, tab switch, comment move, comment
    box, like, delete, composer or search. Shift is fine. `Tab`, `BackTab`
    and Ctrl/Alt keys (including Ctrl-Enter, Alt-Enter and Ctrl-Esc) change
    nothing and send nothing. Backspace on an empty filter keeps it open. In
    the feed `p` and `l` are typed too. Ctrl-C quits.
  - Filtering: an empty or blank filter lists all four conversations,
    `  MAREN ` gives exactly Maren Holt, `o` gives Maren Holt, Ravi Tenorio
    and Ines Okonkwo in that order, and `Quillfeather`, `recruiter` and
    `coffee chat` (a headline word, a headline word, a message) give nothing.
    `↓`/`↑` clamp at both ends, and typing or deleting selects the first
    recipient again.
  - Sending Maren Holt's post to Felix Abernathy (filter `felix`) from the
    post view, with Ines Okonkwo's thread open and half a reply: exactly
    `Shared a post by Maren Holt: I'm happy to share that our team cut the CI
    queue from 40 minutes to 6.`, from you at age 0, is appended to Felix's
    conversation and no other, with "Post sent". The tab, mode (second
    comment selected), every selection, `open_chat`, the reply draft, the
    conversations' order and `unread` flags, the badge (2), and every post's
    reactions, your reaction and comments are unchanged. A second send adds a
    second message, and `Shared a post` finds Felix's conversation once,
    showing the newer of the two. Sending from the feed returns to the feed
    with the same post.
  - Sending to Maren Holt, who is unread, keeps her unread and the badge at
    2. `Enter` with `zqzq` toasts "No matches" and keeps the filter. A post
    you published is sent as `Shared a post by Jordan Vale: …` with the
    trimmed text.
  - Comments and messages: `typo` gives exactly Felix Abernathy's post, Maren
    Holt's comment on it and Felix's conversation (`Post(6)`,
    `Comment { post: 6, comment: 0 }`,
    `Conversation { chat: 3, message: Some(2) }`); `caching` gives Hana
    Sorensen's comment and Maren Holt's conversation; `felix` gives his post
    and his conversation but neither of his comments; `thanks` gives Wendell
    Achterberg's post, then Ines Okonkwo (two matching messages, one result)
    and Felix Abernathy. `bright` is unchanged. `the` lists comments by post,
    then in post view order.
  - The chosen message: `thanks` picks Ines Okonkwo's message 1 (your reply,
    not her older match) and Felix Abernathy's message 0 (his only match, not
    his newest), and `felix`, a name-only match, picks his newest, message 2.
  - A commenter's name (`noor haddad` is only the invitation), comment and
    conversation headlines (`quillfeather`, `Technical Recruiter`), news
    (`standing desks`) and notifications (`impressions`) don't make comment
    or conversation results.
  - `Enter` on Maren Holt's `typo` comment, from the post view of another
    post, lands on Felix's post (`post_sel = 6`) with
    `PostDetail { comment: 0 }`, and Esc returns to the feed on his post.
    From Jobs, `roadmap` lands on Wendell Achterberg's third comment, and `k`
    moves to the second.
  - `Enter` on Ravi Tenorio's conversation (`agenda`, the third result)
    opens it on Messaging: `chat_sel` and `open_chat` 1, read, the badge from
    2 to 1, a stale reply draft cleared, the reply box focused (a typed reply
    sends), and every snapshot field the same as `Enter` on him in Messaging.
  - Jumping to a comment or a conversation from Notifications ends the visit.
  - Live: a comment you post is found (and not by your name), follows its
    post down the feed when you publish, and is gone once deleted. A reply to
    Ines makes her conversation match. After sharing Maren Holt's post to
    Felix with `s`, `shared a post` finds his conversation, and Enter opens
    that conversation.
  - Job details scroll, with `fit_job_details` standing in for the event
    loop and Shift held as a terminal sends it: `J` and `K` move one line
    and stop at both ends, changing nothing else (selections, tab, mode,
    jobs, posts, people, drafts, overlays, toast). `K` at the top changes
    nothing. On Home (feed and post view), My Network, Messaging (list and
    after closing a thread) and Notifications (also after a second `5`),
    `J`/`K` change nothing and the Jobs scroll is still there on `3`.
  - No dead keys: 14 `J` on a 4-line overflow stop at 4, and the first `K`
    gives 3. After scrolling to 6, a screen that grows to an overflow of 2
    pulls it to 2 and the first `K` gives 1; an overflow of 0 gives 0 and `J`
    stays there; shrinking keeps the offset.
  - `j`, `↓`, `k` and `↑` to another job start it at the top, while `k` on
    the first job and `j` on the last keep the scroll. A search jump to a
    job (`lisbon`) starts at the top from another job, from the same job
    and from Home; a jump to a post leaves the Jobs scroll alone.
  - The scroll survives `3` → `1` → `3`, `Tab` then `BackTab`, `/` with a
    query then Esc, and `s`, `s`, `e`, `e` (all four toasts), and `K` still
    moves it after.
  - `J` and `K` are typed in search on all five tabs (`JK`, with the
    snapshot and the scroll unchanged), the composer, the comment box, the
    Send picker from the feed and the post view, and the reply box.
  - Reposting from the feed (Tobias Ferreira-Lund's post): a repost card
    for his post goes first, "Reposted", the selection moves to card 2, his
    own card, and `posts` doesn't grow. From Maren Holt's post view with the
    third comment selected: the same comment stays selected, `k` carries on
    from it, and Esc lands on her own card.
  - `r` on My Network, Jobs, Messaging and Notifications changes nothing:
    the snapshot, the feed, every post's reactions, your reaction and comments,
    jobs, invitations and connections, and no toast.
  - A second `r` on the original, on the repost and in the repost's post
    view each toast "Already reposted" and change nothing else, leaving one
    repost. Your own published post can be reposted.
  - From the repost: `l` likes the original (343, liked) and `l` on the
    original unlikes it. A comment posted from the repost's post view is the
    original's fourth, selected, and shows in the original's post view too;
    Esc returns to the repost card. Deleting it from the repost's post view
    brings back 3 and moves the cursor up. Other posts are untouched.
  - Reposting Maren Holt's post, publishing `hello`, then reposting Lucia
    Brandt's gives exactly `+Lucia Brandt, Jordan Vale, +Maren Holt, Maren
    Holt, …, Lucia Brandt, Wendell Achterberg`, and each repost's id is its
    original's.
  - With Felix Abernathy's post reposted, `typo` still gives exactly
    `Post(6)`, `Comment { post: 6, comment: 0 }` and his conversation. The
    post jump lands on his own card (7, not the repost), and so does the
    comment jump from the repost's post view, with `PostDetail { comment: 0 }`.
  - `s` on a repost, from the feed and from its post view, sends exactly
    what `s` on Maren Holt's own card sends.
  - `r` is typed in search on all five tabs and over the post view (query
    `r`, nothing else changed), the composer, the comment box, the Send
    picker from the feed and the post view, and the reply box, and never
    reposts.
  - Post ids are unique across the 9 seed posts and still after publishing
    two more.
  - `assert_feed_matches_posts` checks that `feed` and `posts` agree: every
    post has exactly one card of its own, those cards come in `posts` order,
    and every repost card names a post in `posts`, at most one per post. It
    runs at the end of every repost test (on every app in the ones that
    build several), after publishing in
    `reposts_keep_their_original_when_cards_go_in_above`, and in the id test.
  - Profiles, with `world` (the snapshot plus the feed, every post's
    reactions, your reaction and comments, jobs, invitations, suggestions,
    connections, conversations and the three drafts) as the "nothing else
    changed" check:
    - Every entry point: `v` on the feed (Maren Holt, then Tobias
      Ferreira-Lund), in the post view with the third comment selected (the
      post's author, the comment still selected), on invitations and
      suggestions with `v` and with `Enter`, and on Messaging (the
      conversation under the cursor, with another thread open, which stays
      open and nothing is marked read). Opening changes nothing in `world`.
      `v` on Jobs and Notifications changes nothing and toasts nothing.
    - On a repost card, from the feed and from its post view, `v` opens the
      original's author; on a repost of your own post, your profile.
    - Esc puts back exactly the `world` it was opened from, after `j`, `k`,
      an unknown key and a search opened, typed and closed (which returns
      to the profile): from the feed, the post view (third comment), a
      repost card, My Network and Messaging with an open thread.
    - On a profile `l`, `r`, `s`, `p`, `c`, `a`, `e`, `v`, `J`, `K` and
      Backspace on a connection's profile change nothing and toast nothing
      (`x` asks to remove them; see "Removing a connection" below).
      Ctrl-C and `q` quit.
    - `1`-`5`, `Tab` and `BackTab` close it, landing in Browse on the new
      tab, and `1` then shows the feed on the same post. A search jump from
      a profile goes to the result and closes it.
    - Accepting Baptiste Moreau on his profile: "Invitation accepted",
      313 connections, badge 2, the profile still open, now `1st` with
      `NewMessage` (` Message `); then `a` and `c` do nothing. After Esc, `world`
      equals `a` on his row in My Network, selection included. Ignoring
      Noor Haddad: "Invitation ignored", 312, `2nd`, no action, and a second
      `a` does nothing.
    - With no suggestions, `a` and `x` on the last invitation's profile
      clamp `network_sel` to 1 at once, and after Esc `world` equals the
      same key on the row. With suggestions, the first one slides under the
      cursor.
    - `c` on Amara Lindgren's profile: "Invitation sent", pending, still
      `2nd`, then "Invitation withdrawn". `a`, `x` and `m` on a suggestion,
      `c` on an invitation and `a` and `c` on a connection do nothing, and
      `x` on a connection only opens the confirm, changing nothing.
    - `m` on Ravi Tenorio's profile from the feed: Messaging, `chat_sel` and
      `open_chat` 1, read, badge 1, `Reply`, the stale draft cleared, and
      `world` equal to `Enter` on him in Messaging. From Messaging it opens
      Felix Abernathy's thread over Maren Holt's. On Saoirse Kimura, a
      suggestion, it does nothing. (On Tobias Ferreira-Lund, a connection
      without a conversation, it did nothing until New message; see below.)
    - `Enter` on Activity: from Messaging, Ines Okonkwo's post opens in the
      post view on card 2 with comment 0, Esc returns to the feed on it, and
      it lands exactly where search's jump to her post's comment lands. With
      Hana Sorensen's post reposted, `Enter` from the repost's profile lands
      on her own card (6). With no Activity it does nothing.
    - Your own profile after publishing two posts: Activity `[0, 1]`, newest
      first, no degree, no action, no member; `j`/`↓` stop at 1, `k`/`↑` at
      0; `a`, `x`, `c` and `m` do nothing; `Enter` on the older post opens
      it. Seed authors have one post each, invitations none.
    - `v` and `m` are typed in the composer, the comment box, the reply box,
      search on every tab, over the post view and over a profile, and the
      Send picker from the feed and the post view, and open nothing.
    - One profile per person, with the headline shown everywhere: every
      post author, commenter, invitation, suggestion and conversation (you
      excepted, whose headline is the profile's) has exactly one member,
      with the same headline; every member is someone the app shows, there
      are 16, the first role is `title at company` of the headline and
      `present`, there is an earlier role, a `City, Region` location and an
      About of more than one sentence. Invitations' and suggestions'
      `mutual` match their member's and they are `2nd`; post authors and
      conversation partners are `1st`.
  - Text boxes:
    - `TextField` on its own: typing after `←` inserts before the last
      character with the cursor past it, `Home` then typing inserts at the
      start, `Backspace` and `Delete` in the middle each remove one
      character, and `Backspace`/`←` at the start and `Delete`/`→` at the
      end change nothing and report `Unchanged`. `Enter`, `Esc`, `↑` and
      `↓` come back to the owner; `Tab` and `BackTab` do nothing. With Ctrl
      or Alt, the arrows, `Home`, `End`, `Delete`, `Backspace`, a letter,
      `Enter`, `Esc` and `↑` do nothing. Shift-`X` is typed.
    - `日` is one step each way and deleted whole by `Delete` and by
      `Backspace`. From every cursor position in a text of 1- to 4-byte
      characters, every editing key leaves the cursor on a `char` boundary
      without panicking.
    - In each of the five boxes, through `App::on_key`: `←` then typing
      inserts in the middle, `Home` then typing at the start, `End` goes
      back, `Backspace` and `Delete` in the middle, `Backspace` and `←` at
      the start and `Delete` and `→` at the end changing nothing, `日`
      stepped over in one move and deleted whole, and Ctrl/Alt-modified
      arrows, `Home`, `End`, `Delete` and `Backspace`, `Tab` and `BackTab`
      changing nothing. The tab, mode and every selection stay put, with
      no toast. In the composer, comment box and reply box `↑`/`↓` change
      nothing.
    - Edited in the middle, then submitted: the composer publishes
      `Hello world` (typed `Helo world`), the comment box posts
      `Great post`, the reply box sends `See you there`, search opens
      exactly where typing `lisbon` straight would (typed `lisbn`, `←`,
      `o`), and the Send picker sends to Felix Abernathy (typed `flix`).
    - Search (`bright`) and the picker (`o`): with the third result
      selected, `←`, `→`, `Home`, `Backspace` at the start, `End`, `Delete`
      at the end and `→` keep it; typing in the middle, `Delete` at the
      start and a `Backspace` that deletes select the first again.
    - Every box is empty with the cursor at 0 when it opens, after `Esc`,
      after publishing, posting or sending, after `Enter` on a
      conversation over a stale reply, and after a search jump to one.
    - `←`, `→`, `Home`, `End` and `Delete` change nothing (`world`, the
      profile, the overlays, the toast) on Home, in the post view, on My
      Network, Jobs, Messaging (list and with a thread open),
      Notifications and on a member's profile and yours.
  - Job filters:
    - `f` steps All → Remote → Hybrid → On-site → Saved → All with no
      toast, showing exactly the seed's six jobs, then Senior Rust Engineer
      and Developer Advocate, Terminal UI Designer and Engineering Manager,
      Site Reliability Engineer and Data Engineer, and the Senior Rust
      Engineer alone.
    - From Developer Advocate scrolled two lines: Remote keeps him and the
      scroll; Hybrid, On-site and Saved each select their first job from
      the top; All keeps the Senior Rust Engineer and his scroll.
    - Under Hybrid, `k`/`↑` on the first job and `j`/`↓` on the last keep
      the job and the scroll, and `j` goes from Terminal UI Designer
      straight to Engineering Manager. With one job neither moves.
    - The empty Saved list: no selected job, and `s`, `e`, `j`, `k`, `J`,
      `K`, `↓`, `↑`, `Enter` and `v` change nothing (selections, jobs, the
      scroll, the filter, the toast); `f` goes to All on the Senior Rust
      Engineer. Leaving an empty list after unsaving the Data Engineer last
      selects All's first job, not him.
    - Unsaving under Saved, with three saved jobs, from the first row (the
      next job selected, scroll 0), the middle row (the next) and the last
      (the new last), each "Job unsaved", then down to none. The saved count
      follows and All still lists six.
    - `s` under All and Remote keeps the job, the scroll and the list;
      Saved then keeps a job saved under Remote selected.
    - Search jumps: under Hybrid to the Senior Rust Engineer (`lisbon`),
      the filter goes back to All with him selected at the top; under Remote
      to Developer Advocate (`brightkettle`) it stays Remote; from Home under
      Saved, and from an empty Saved list, it goes back to All. `engineer`
      finds the same four jobs under every filter.
    - The filter and the selected job survive `1` then `3`, `Tab` then
      `BackTab`, `/` then Esc, a profile closed with Esc and with `3`, `s`,
      `s`, `e`, `e`, `J`, `K` and a search jump to a post.
    - `f` changes nothing (`world`, the profile, the filter, no toast) on
      Home, in the post view, on a profile from Home, from My Network and
      from Messaging, on My Network and Notifications. (On the Messaging
      list it steps the Messaging filter and leaves this one alone; see
      "Messaging filters".) It is typed in search on all five tabs, the composer,
      the comment box, the Send picker from the feed and the post view, and
      the reply box, and never filters.
  - New message, with `world` as the "nothing else changed" check:
    - `n` on the Messaging list opens the picker with an empty filter, the
      first row selected and `world` unchanged; it lists exactly the nine
      connections in `members()` order (also for a blank filter), never
      Jordan Vale. `Esc` closes it, discards the filter and changes nothing
      (also with Maren Holt's thread open, which stays), and reopening
      starts empty with the cursor at 0.
    - Filtering: `  MAREN ` gives Maren Holt; `o` gives Maren Holt, Tobias
      Ferreira-Lund, Ines Okonkwo, Ravi Tenorio and Hana Sorensen in that
      order; headline words, invitations, suggestions, `jordan` and `zqzq`
      give nothing.
    - `↑` at the top and `↓` past the ninth stop at 0 and 8; typing and
      `Backspace` select the first again, the cursor keys keep the
      selection, and `Enter` on the third of `o`'s matches opens Ines
      Okonkwo's conversation.
    - `Enter` with `zqzq`, and with `Noor Haddad`, toasts "No matches",
      keeps the picker and the filter and changes nothing.
    - `q1jknmv/5axcsefrpJKl ` and Shift-`Z` are typed into the filter, with
      no quit, profile, search, Send picker or change to `world`; `Tab`,
      `BackTab` and Ctrl/Alt keys (letters, `Enter`, `Esc`, `Backspace`,
      `←`, `↓`) change nothing; `Backspace` on an empty filter keeps it
      open; Ctrl-C quits. The filter edits like every box: `helo`, `←`,
      `l` gives `hello`, `日` at the start is one step and deleted whole,
      and Ctrl/Alt `←`, `Home` and `Backspace` do nothing.
    - Accepting Baptiste Moreau and ignoring Noor Haddad on My Network:
      the picker lists the nine and then Baptiste Moreau (in `members()`
      order), not Noor, and picking him opens his empty thread.
    - Picking Ravi Tenorio over a stale reply draft opens his conversation
      (`chat_sel` and `open_chat` 1, read, badge 1, draft cleared, `Reply`)
      with no conversation added, and `world` and every message equal to
      `Enter` on his row.
    - Picking Tobias Ferreira-Lund with Maren Holt's thread open and Ravi
      Tenorio under the cursor: `new_chat` is his, `Reply`, the draft
      empty, `chat_sel` 1 and `open_chat` 0 unchanged, the four
      conversations, the badge (1), the Send picker's recipients and
      search unchanged. A blank reply does nothing. `Esc` after typing
      `Hi` drops the thread and the draft, `world` and every message equal
      the state before `n`, and he still offers `NewMessage`. With nothing
      open before, nothing is open after; `set_tab` drops the thread too.
    - The first message: picking Hana Sorensen with Ines Okonkwo's thread
      open and sending `  Coffee  next week?  ` puts her conversation at
      index 0 with her headline, read, holding exactly
      `(from you, "Coffee  next week?", 0)`. The four seed conversations
      follow, their messages and `unread` flags intact, the badge still 2;
      `chat_sel` and `open_chat` are 0, `new_chat` is gone, the box is
      empty and focused. A second reply appends (two messages, still five
      conversations). After `Esc`, `jjj` and `Enter` open Ines Okonkwo,
      now row 3, and `n` then Hana opens hers without adding one.
    - Then it is ordinary: `coffee  next` finds exactly
      `Conversation { chat: 0, message: Some(0) }` and the jump from Home
      opens it; the Send picker lists her first and sending appends to
      her; her profile offers `Message(0)` and `m` opens it.
    - `m` on Tobias Ferreira-Lund's profile from Home, with Ines Okonkwo's
      thread open and a stale draft: the profile closes, Messaging, `Reply`,
      his empty thread, `chat_sel` and `open_chat` 2, the four
      conversations; `world` equals picking him in the picker. `Esc` shows
      Ines Okonkwo's thread again. On a freshly accepted Baptiste Moreau,
      `m` opens his empty thread, and a sent message creates his
      conversation at 0 with his headline.
    - `m` changes nothing, toasts nothing and keeps the profile on a pending
      and an ignored invitation, a suggestion (connect and pending) and
      your own profile, none of which offers a message.
    - `n` changes nothing (`world`, the profile, no picker or thread, no
      toast) on Home, in the post view, on My Network, Jobs and
      Notifications, and on profiles from Home, My Network and Messaging and
      your own. `nn` is typed in the composer, the comment box, the reply
      box, search (on Home and over Messaging), the Send picker, the New
      message picker and an empty thread's reply box, opening and dropping
      nothing.
  - Notifications, with `SEED_MARKERS` (the three unread ones) as the
    visit's markers:
    - The seed: each notification's text, age, `unread`, `is_new` and
      target exactly as in the table in "Notifications"; Casey Lindqvist
      is a connection with no conversation.
    - `Enter` on rows 0 and 1 opens your own profile, on row 2 Ines
      Okonkwo's, each with post 0 selected, the tab still Notifications,
      no toast and the markers kept; `j` on hers stays on her one post.
      On row 3 it changes nothing in the snapshot, toasts nothing and
      opens no profile or thread.
    - Over Notifications, Ines Okonkwo's profile keeps the markers while
      open (`j`, `k`) and after `Esc`, which shows row 2 selected again
      with the badge at 0; so does your own from row 1. `5` closes it and
      keeps the markers and the selection. `2`, `Tab`, `Shift-Tab`, `m`,
      `Enter` on her Activity post and a `typo` search jump each leave
      the tab, close the profile and clear the markers, and the next
      visit has none. Her `m` opens her conversation with an empty draft.
    - Casey Lindqvist: `Enter` on row 4 opens his empty thread on
      Messaging (`Reply`, `new_chat` his, `chat_sel` 0 and `open_chat`
      `None` as they were, four conversations) with exactly
      `Congratulations on 5 years, Casey!` and the cursor at its end, no
      toast, the markers cleared and all five notifications still there.
      `Backspace`, typing, `Home` and typing edit it like any reply.
      Sending it puts his conversation first holding exactly that
      message, `chat_sel` 0 and `open_chat` 0; back on Notifications (row
      4 kept), with his conversation marked unread by hand, `Enter` opens
      it read, with no empty thread, the draft prefilled again and no
      conversation added, and sending appends. `Esc` from the empty
      thread drops it and the draft, with nothing open and no
      conversation added. A draft already in the box (`half a reply`) is
      replaced, with and without his conversation. ` x5` is typed after
      the draft, deleting nothing and switching no tab.
    - `x` on row 1 deletes it with "Notification deleted", row 1 is now
      Ines Okonkwo's, the markers read `[true, true, false, false]` and
      the badge is 0; `x` on the last row selects the new last; after `1`
      and `5` the deleted ones are still gone and no row is marked.
      Deleting all five from row 2 keeps `notif_sel` at `min(2, len - 1)`;
      with none, `x`, `Enter`, `j` and `k` change nothing and toast
      nothing, and after `4` and `5` there are still none.
    - `v`, `n`, `f`, `s`, `e`, `l`, `r`, `p`, `a` and `c` on row 4 change
      nothing: the snapshot, no toast, profile, overlay or draft.
    - Search over Notifications types `x` and deletes nothing;
      `viewed your profile` finds nothing, and `Enter` toasts "No
      results".
    - `x` still ignores an invitation on My Network and on a profile
      (which stays open), deletes your comment in the post view, and does
      nothing in the feed, with the five notifications untouched each
      time.
  - Reactions, with `world` as the "nothing else changed" check and `L`
    sent with Shift as a terminal sends it:
    - `L` then `Enter` on Tobias Ferreira-Lund's unreacted post: the bar
      opens on Like changing nothing, then Like, 1,205 reactions, the bar
      closed, no toast, and `world` equal to `l` on the same post.
    - Like to Celebrate (343, unchanged), then Celebrate to Funny (343),
      the tab, mode and `post_sel` unchanged and every other post
      untouched. `Enter` on the Celebrate you already have changes
      nothing.
    - `l` on a Celebrate post takes it away (342, `None`), and the next
      `l` likes (343); in the post view `l` takes Insightful away and the
      comment stays selected.
    - `Esc` after moving the focus changes nothing, in the post view with
      the third comment selected (still open, the same comment) and in the
      feed (the same card). `Enter` from the post view keeps the comment.
    - The bar opens on Like with no reaction and on each of the six when it
      is yours; `←` at Like and ten `→` stop at both ends, stepping
      through `Reaction::ALL` in order; Shift-`←` moves; after `l` it
      opens on Like again.
    - Through a repost card: Love on Maren Holt's original (343), the
      selection still on the repost, nine posts, `assert_feed_matches_posts`;
      her own card then opens on Love and switches to Insightful; the
      repost's post view switches to Support, and `l` there takes it away.
    - With the bar open from the feed, a repost card and the post view
      (third comment), `q12345jklLpcxrsvn/fJKae m`, Shift-`L`, `Tab`,
      `BackTab`, `↓`, `↑`, `Home`, `End`, `Backspace`, `Delete` and
      Ctrl/Alt `←`, `→`, `Enter`, `Esc`, `q` and `l` each leave the focus,
      `world` and the toast alone, quit nothing and open nothing. Ctrl-C
      quits.
    - `L` (plain and with Shift) changes nothing and toasts nothing on My
      Network, Jobs (also scrolled), Messaging (also after closing a
      thread), Notifications, profiles from the feed, the post view and My
      Network, and your own. It is typed (`LL`) in the composer, the
      comment box, the reply box, search over the feed and the post view,
      the Send picker from both, and the New message picker, with no bar
      and no reaction.
  - Removing a connection, with `world` as the "nothing else changed"
    check:
    - `x` on Maren Holt's profile opens the confirm (`RemoveConnection`, hers)
      and changes nothing: `world`, the suggestions, the profile and its
      post, `1st`, 312, `Message(0)`, no toast.
    - `y` (with a second post of hers selected): the confirm closed,
      "Connection removed", the profile open on the same post, `2nd`, 311,
      the fifth and last suggestion exactly her name, member headline and
      38 mutual, not pending, the other four unchanged, `Suggestion(4)`;
      the snapshot (`network_sel` included), invitations, every message
      and every post's author, reactions, your reaction and comments
      unchanged. On a fresh removal the seed invariants hold
      (`assert_one_member_per_person`) with 16 members.
    - With the third suggestion selected on My Network and Maren removed
      over it, `Esc` shows `network_sel` 5, still Saoirse Kimura.
    - `n` and `Esc` each close it and change nothing (`world`, the
      suggestions, `1st`, no toast), with the profile still open on the
      same post; `x` asks again, and after closing it `Esc` closes the
      profile.
    - With the confirm open (and a reply draft), `q`, `x`, `m`, `c`, `a`,
      `j`, `k`, `↓`, `↑`, `Enter`, `/`, `1`-`5`, `Tab`, `BackTab`, `v`,
      `l`, `L`, `s`, `Y`, `N`, space, `Backspace`, `←`, `Home`, and Ctrl
      and Alt `y`, `n`, `Esc`, `q` and `Enter` each leave the confirm open,
      `world`, the profile and the toast alone, open nothing and quit
      nothing. Ctrl-C quits.
    - After removing Maren Holt: the New message picker lists eight, not
      her (also for `maren`); `m` on her profile changes nothing; `c`
      sends an invitation (pending, still `2nd`, 311) and withdraws it;
      `maren` finds her as a suggestion and the jump lands on
      `Suggestion(4)`, `network_sel` 7; the picker's `maren` toasts "No
      matches"; her conversation is still first, opens with `Enter` and
      takes `Still here`, with still four conversations.
    - After removing Casey Lindqvist, on Notifications row 4: the seed
      target is still the message, `notification_target` is
      `Profile(CASEY)`, and `Enter` opens his profile over the tab
      (Browse, no empty thread, empty reply, the markers kept, his action
      `Suggestion(4)`); `Esc` returns to row 4.
    - Baptiste Moreau accepted on his profile (313), then `x` (313, the
      confirm his) and `y`: "Connection removed", 312, `2nd`, the last
      suggestion exactly his name, headline, 3 mutual and not pending, the
      invitations Noor Haddad and Yuki Tanabe, badge 2, `Suggestion(4)`,
      the invariants holding; `c` then only reaches pending, at 312.
    - `x` changes nothing, toasts nothing and opens no confirm on Amara
      Lindgren's profile (connect and pending), on Noor Haddad's after
      ignoring her, on your own and on Maren Holt's after removing her;
      on Noor Haddad's pending invitation it still ignores it, with no
      confirm.
    - `xyn` is typed in the composer, the comment box, the reply box,
      search, the Send picker, the New message picker and search over
      Maren Holt's profile, opening no confirm and removing nobody.
  - Conversation actions, with `world` as the "nothing else changed"
    check where nothing should change:
    - `u` on Ines Okonkwo (read): unread, badge 3, "Marked as unread",
      and the snapshot (`chat_sel` 2, `open_chat` `None`), the order,
      every message and the three drafts unchanged; `u` again: read,
      badge 2, "Marked as read". With her thread open and the cursor on
      Maren Holt (unread), `u` marks Maren read without opening her
      (badge 1, `open_chat` still 2, `Browse`). `u` on the open thread
      makes it unread and leaves it open; `Enter` marks it read again.
    - `x` on Maren Holt opens the confirm (`DeleteConversation`, hers)
      and changes nothing in `world` or any message, no
      toast; on Felix Abernathy's row it asks about him. `n` and `Esc`
      each close it and change nothing, no toast, and `x` asks again.
    - With the confirm open (Ravi Tenorio, Ines's thread open), `q`, `x`,
      `u`, `j`, `k`, `↓`, `↑`, `Enter`, `v`, `/`, `m`, `Y`, `N`, space,
      `Tab`, `BackTab`, `Backspace`, `1`-`5`, and Ctrl and Alt `y`, `n`,
      `Esc`, `q`, `Enter` and `x` each leave the confirm open, `world`,
      the four conversations and the toast alone, open nothing and quit
      nothing. Ctrl-C quits.
    - Deleting with Ines Okonkwo's thread (row 2) open: Felix, below and
      last, moves the cursor up to 2 and leaves `open_chat` 2; Ravi, above,
      leaves the cursor on 1 (Ines slid under it), `open_chat` 1, still
      Ines, badge 1; Ines herself makes `open_chat` `None` with Felix under
      the cursor, the others' messages and flags as in the seed. Each
      toasts "Conversation deleted".
    - The example in "Messaging": Ines open, `kk`, `x`, `y` gives Ravi,
      Ines, Felix, `chat_sel` 0, `open_chat` 1, badge 1, Browse, the draft
      unchanged, and Maren still a connection at 312.
    - After deleting Maren's conversation: `caching write-up` finds
      nothing and `maren` no conversation; the Send picker lists Ravi,
      Ines and Felix and nothing for `maren`; her profile offers
      `NewMessage` and `m` opens her empty thread with three
      conversations, and `Hi again` puts her conversation back on top,
      selected and open; the New message picker opens her empty thread
      too. Casey Lindqvist's congratulations, sent and then deleted (his
      was the open thread, so `open_chat` is `None`), give his empty
      thread with the draft again from the notification. Maren removed as
      a connection, then her conversation deleted: `Suggestion(4)`, not in
      `connections`, and `message` changes nothing.
    - A conversation started with Tobias Ferreira-Lund (row 0), then Ravi
      Tenorio (row 2) deleted: `open_chat` still 0 (Tobias), Ines under
      the cursor, and his thread still takes a reply.
    - All four deleted: `chat_sel` 0, `open_chat` `None`, badge 0; `Enter`,
      `j`, `k`, `↓`, `↑`, `v`, `u`, `x` and `y` change nothing, toast
      nothing and open no confirm, profile or reply box. `n` opens the
      picker, Ravi Tenorio's empty thread opens, and `Coffee?` makes his
      the only conversation, selected and open.
    - `uxyn` is typed in the reply box and `ux` in an empty thread's,
      search over Messaging, the composer, the comment box, the Send
      picker and the New message picker, marking and deleting nothing.
      `u` changes nothing (`world`, the profile, no toast or confirm, the
      five notifications) in the feed, the post view, on My Network, Jobs,
      Notifications and profiles from Home and Messaging, and `x` nothing
      in the feed and on Jobs.
  - Messaging filters, with `world` as the "nothing else changed" check:
    - `s` on Ines Okonkwo with Maren Holt's thread open: `starred` set on
      her row only, "Starred", and `world` (order, cursor, open thread,
      messages, `unread`, drafts), the names and the badge (1) unchanged;
      `s` again: "Unstarred" and the seed back. `s` on unread Ravi Tenorio
      keeps him unread, the badge 2, and opens nothing. No seed
      conversation is starred.
    - `f` steps All → Unread (Maren, Ravi, Maren selected) → Starred
      (empty, nothing selected) → All (Maren selected), with no toast,
      the badge 2 and `open_chat` untouched. The selection stays on Ravi
      under Unread, falls to Maren from Ines, falls to Felix under Starred
      and stays on him back under All; `j`/`k` stop at both ends of a
      two-row Starred list.
    - The filter survives `1` and `4`, `Tab` and `4`, `/` and Esc, and a
      profile and Esc; a new app starts on All; the Jobs and Messaging
      filters are separate both ways, and `f` from the reply box is typed.
    - The seed example in "Messaging", step by step: Unread (Maren, Ravi,
      badge 2); `Enter`: Maren open, `Reply`, Ravi alone and selected,
      badge 1; `Esc`, `Enter`: Ravi open, empty, nothing selected, badge
      0; `Esc`, `f`: Starred, empty; `f`: All, four rows, Maren selected,
      Ravi still open. `Enter` on Unread's last row moves the cursor up;
      under Starred and All the opened row stays selected.
    - `u` under Unread drops Maren then Ravi ("Marked as read", badge 1
      then 0), and on the last row moves the cursor up; under All and
      Starred the row stays. `s` under Starred drops the row
      ("Unstarred"), moving the cursor up from the last row and leaving an
      empty list; `s` under Unread stars and keeps it.
    - Deleting under a filter, with `open_chat` above (Maren, deleting
      Ravi from Starred), below (Felix, deleting Ravi from Starred's last
      row) and at the deleted one (Ravi), Ines open while Maren is deleted
      from Unread, and the only starred one deleted: each time the
      expected rows shown, the expected one under the cursor (none for the
      empty list), the open thread still the same conversation or `None`,
      `chat_sel` in bounds, the badge down by one exactly when it was
      unread, and the filter kept.
    - Search jumps: under Unread, `agenda` to Ravi goes to All with him
      selected, open and read; from Home too (`next typo`, Felix). Under
      Starred with Maren starred, the jump to her keeps Starred, and the
      jump to Felix goes to All. With an empty Starred list search still
      finds every conversation.
    - The New message picker under Unread: Ravi goes to All with him
      selected and open; Tobias Ferreira-Lund changes nothing (Unread,
      `chat_sel` 1, `open_chat` `None`) until `Hi`, which goes to All with
      his read, unstarred conversation first, selected and open, badge 2;
      `Esc` instead leaves Unread with Ravi selected. Under Starred the
      first message goes to All too.
    - `m` on Maren Holt's profile from Home under Unread goes to All;
      under Starred with her starred it keeps Starred; on Tobias's (no
      conversation) it opens his empty thread and changes neither.
      Casey Lindqvist's notification under Unread opens his empty thread
      with the filter and cursor kept, and sending goes to All with his
      conversation selected and open; with his conversation, marked
      unread, under Starred and then under Unread (where he shows), it
      goes to All, opens it read and prefills the draft.
    - Empty lists (Starred; Unread emptied by `u` with Ines open; Unread
      with no conversations): `Enter`, `j`, `k`, `↓`, `↑`, `v`, `u`, `x`
      and `s` change nothing in `world` or the stars, toast nothing and
      open no confirm or profile; `f` steps the filter and `n` opens the
      picker. Ines stays open on the emptied Unread list.
    - `s` and `f` are typed in the reply box, an empty thread's, the New
      message picker and search over Messaging, starring and filtering
      nothing; on My Network, Notifications and profiles from Messaging
      and Home they change nothing (`world`, the profile, both filters,
      no toast, no Send picker).
    - A reply under Starred and a post shared to unread Ravi under Unread
      move no row in or out; the Send picker lists all four conversations
      over an empty Starred list.
  - Undo, with `everything` (the whole `App` as `Debug` text, toast and
    offer aside; `App` derives `Debug` and `Clone` in tests only) as the
    "exactly as before" check:
    - Notifications: `x` then `z` on the top, a middle and the last row
      gives back `everything` from before `x`, "Notification restored",
      the row selected, the seed markers and badge 0; an unread one comes
      back unread with the badge back up; the only one left comes back to
      an empty list with its target; Casey Lindqvist's, restored, opens
      his message with the draft.
    - Comments: with Maren Holt's three comments made yours, each of the
      three rows deleted and restored, selected, the bodies in order;
      Lucia Brandt's only comment back over an empty list, selected and
      found by search again; one deleted from a repost card goes back to
      the original with the repost card still selected.
    - Conversations, each checked by one helper: `everything`, the name
      under the cursor, the shown rows, the open thread's name, the badge,
      the filter, the Send picker and search. Under All: the top row with
      the open thread below, a middle row that is the open thread, the
      last row with the open thread above, a row with none open, the only
      one left, and a starred unread one with its messages and flags.
      Under Unread and Starred: the open thread above, at and below the
      deleted row, and the only shown row, eight cases.
    - Connections: Maren Holt removed and restored from her second post
      gives back `everything`, `1st`, 312, the seed suggestions,
      `Message(0)`, the same Activity post, `x` asking again and `m`
      messaging her. Opened over My Network on the third suggestion and on
      the last row, `network_sel` and its item are the same after `Esc`.
      An invitation accepted on its profile, removed and restored is a
      connection at 313 with `NewMessage`. Casey Lindqvist's removal
      undone gives his notification `Target::Message` back, the visit
      going on, and `Enter` his prefilled empty thread.
    - The window, for all four deletions: `w`, `F5`, Ctrl-`z`, Alt-`z`,
      `j` or `1` after the deletion does exactly what it does with no
      offer (`everything` and the toast compared against a copy with
      `undo` cleared), and a `z` after it changes nothing and toasts
      nothing. `z` twice undoes once; after two notifications deleted, `z`
      brings back only the second. Delete, undo, delete, undo ends where it
      started, each deletion equal to the first.
    - `z` with no offer changes nothing and toasts nothing in the feed,
      the post view, on Notifications, Messaging, a profile, My Network,
      Jobs and after a toast that isn't a deletion's. `n` and `Esc` on
      both confirms, `x` on someone else's comment, on a post with no
      comments, with no notifications, on an empty Messaging list and on a
      suggestion's profile give no undo. `z` is typed in the comment box
      and the reply box right after a deletion (restoring nothing), and in
      the composer, the comment box, the reply box, search, the Send
      picker and the New message picker. Ctrl-C quits while the offer
      shows.
- **`ui.rs`** (152), rendering into a `TestBackend`:
  - The helpers `age`, `thousands`, `count`, `wrap`, `hard_wrap`,
    `truncate` and `first_visible`, plus `width_of`, `head` and `tail`
    (`around_cursor` and `wrap_with_cursor` under "Cursor rendering"). The
    text helpers are also checked on double-width text.
  - At 120×30, Home shows all three columns, in order. At 90×30 the sidebar
    is gone, and at 70×30 the profile card is too. The exact thresholds: the
    sidebar shows at 100 but not 99, and the card at 80 but not 79.
  - Every size from 1×1 to 140×40 renders without panicking, for 54 states:
    Home, Home with two reposts around a published post (Maren Holt's
    repost selected), post view, the post view of a repost, comment box (empty and with text), post view after
    commenting, composer (empty and with text), My Network (invitation and
    suggestion selected), Jobs (with and without a toast, scrolled two lines,
    and scrolled past the end so it draws as the bottom at every size), Messaging, reply
    box (with text and empty), Notifications, search (with matches, empty, no match, and over
    the post view), the Send picker (from the feed, and with `o` over the
    post view), and profiles: Maren Holt's from the feed, Tobias
    Ferreira-Lund's from the post view, an invitation's, an accepted
    invitation's, a suggestion's (connect and pending), Ines Okonkwo's from
    Messaging, yours with two posts, Maren Holt's after removing her, and
    search over a profile, and Notifications on Casey Lindqvist's row after
    removing him, and Jobs
    filtered to Remote, to Saved (one job) and to an empty Saved list, and
    the New message picker (empty, with `o`, with no match, and over Maren
    Holt's thread with the second row selected) and Tobias Ferreira-Lund's
    empty thread (empty, with text, after sending, and over Maren Holt's
    thread), and Notifications with Casey Lindqvist's row selected, with
    the searches row, after deleting the last row, down to Casey's one
    row, with none, with Ines Okonkwo's profile over it, and Casey's empty
    thread with the congratulations draft. One thread per state.
  - Card counts and `Like` → `Liked`. A published post renders first with
    `now`. The post view shows the full body and comments.
  - Reposts at 120×30: after `r` on Maren Holt's post the first card is
    exactly the card in "Reposts" above, row for row, with a dim
    `reposted this` line and a gray border, and her own card below it is
    selected, with the same lines and styles and `Reposted` bold light blue
    on both. At 120×40 Tobias Ferreira-Lund's card, which isn't reposted, has
    the same cells as without the repost, one card lower. After `l` on the
    repost, `343 reactions · 3 comments` and `Liked  Comment  Reposted  Send`
    show twice, and unliking on the original puts both back.
  - The post view of a repost shows `Reposted`, the original's comments and
    no `reposted this` line, and equals the original's post view cell for
    cell. A comment posted there shows `4 comments` in it and twice on the
    feed, and in the original's post view.
  - The `reposted this` line needs 35 columns of terminal below 80. With
    the repost selected it reads exactly `Jordan Vale reposted this · now`
    at 35, `Jorda… reposted this · now` at 30, `J… reposted this · now` at
    26, `Jordan Vale reposted…` at 25, `Jordan Vale…` at 24, 20 and 16,
    `Jordan…` at 12 and `Jor…` at 8. At every width from 6 to 35 the row
    keeps both borders and is exactly the terminal's width, and inside them
    it is the whole line, the name cut with the whole rest after it, or
    whole words ending in `…` (not on the `·`); a cut first word only
    where `Jordan…` doesn't fit.
  - My Network, Jobs, Messaging and Notifications render the same at
    120×30, 80×24 and 60×20 with two reposts and a published post in the
    feed as with the seed feed.
  - Badges in the header follow every count and disappear at 0.
  - Narrow header: at 80×24, 70×30 and 60×20 the header row starts with the
    logo and ends with the expected compact tabs, with all five numbers and
    the badges `(3)`, `(2)`, `(3)`, and no search box. 120×30 keeps the
    search box. With only numbers, the active tab keeps its name.
  - For every state and every width from 29 to 140, the header shows the logo,
    the numbers `12345` and exactly the non-zero badges.
  - Wide typed text (`a日本語…`, odd-width so a wide character lands on a row
    boundary) at 40×16: the composer's side borders are intact and the whole
    draft is visible inside the box, and after publishing every body row ends
    in a card border and the card shows the whole text. At 60×20 the reply box
    shows the end of the reply, filling the box to within one column, with
    every border in place, and the sent message wraps inside the thread
    in full. Making `width_of` count `char`s instead fails these tests.
  - Notifications: on a visit the badge is gone and exactly the three
    previously unread items show `●`, still after `j`. After leaving and
    coming back no `●` is left.
  - The profile card's saved jobs and connections follow the Jobs and My
    Network tabs.
  - Job details, scrolling with `J` fitted to the screen before every key
    as `main.rs` does: at 80×20 the Senior Rust Engineer starts at the top
    with ` ↓ more ` ending the bottom border and no ` ↑ more `, the last row
    `You have shipped Rust in production, enjoy`. Two `J` put `to a
    non-engineer.` on the last row inside the card with ` ↑ more ` and a
    plain bottom border; three more `J` leave the screen identical and the
    first `K` shows `writing tests, and can explain a tricky bug` last with
    ` ↓ more ` back. One `J` at 60×20 shows both. At 120×30 no job shows
    either and `J` leaves the screen identical. Scrolled to the bottom at
    60×20, the next frame at 120×30 equals the unscrolled one, before and
    after `fit_job_details` (before it, all but the footer, which still
    reads `J/K scroll` for the screen the app was last fitted to; the event
    loop never draws that frame); at 60×23 the end stays on the last row and
    the first `K` moves the rows down one.
  - The details card at the top, scrolled two lines and past the end, at
    every size from 1×1 to 140×40: the corners are always `╭╮╰╯`, ` ↑ more `
    shows exactly when lines are hidden above and it fits beside the whole
    title, ` ↓ more ` exactly when lines are hidden below and it fits, a
    one-row card shows neither, and at the bottom the last row inside is
    never blank.
  - The Jobs footer, fitted to 80×20 where the Senior Rust Engineer's
    details overflow, reads exactly
    `j/k move  s save  e easy apply  f filter  1-5 tabs  q quit  J/K scroll`.
    At every narrower width it is that line cut on the right, and it starts
    with exactly what the footer without `J/K scroll` showed at that width.
    Fitted to 80×24, where they fit, it has no `J/K scroll`.
    No other tab's footer has `J/K`. Home, My Network, Messaging and
    Notifications render the same at 120×30, 80×20 and 60×20 with the Jobs
    details scrolled as without.
  - My Network, Jobs and Messaging contents, including `◷ Pending`,
    `✔ Applied`, unread markers and the reply box.
  - Every state's hint set is at most 80 columns, and is what the footer
    shows at 80×24. `every_state` holds 33 different sets: the 12 base
    footers (the post view with someone else's comment selected, and each
    text box empty, the New message picker included, and Jobs fitted to
    60×20, with `J/K scroll`), the post view with your comment, 7 profile
    footers (Tobias Ferreira-Lund's from the post view now reads like Maren
    Holt's, `enter open  m message  x remove  …`, an accepted invitation's
    is `m message  x remove  esc back  1-5 tabs  q quit`, and Maren Holt's
    after removing her `enter open  c connect  …`), the 6 text boxes holding
    text, which add `←/→ cursor`, and the Jobs footers with nothing fitted
    (no `J/K scroll`), for one shown job and for an empty list, and the
    Notifications footers for a profile target (the seed's, now the base
    one), a message target, no target, a single notification (Casey's) and
    none. The post view footer reads exactly
    `j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit`
    (78 columns with the padding) and the
    comment box's `type write  backspace delete  enter post  esc cancel`.
    Those hints and every comment box label are single width.
  - Comment box states, at 120×30, 80×24 and 60×20: `Press c to comment`
    (dim, gray border), `Add a comment…▏` and `Nice one▏` (light blue
    border), and back to `Press c to comment` after Esc. A draft of wide text
    four times wider than the box shows its end and fills the box to within one
    column.
  - Posting raises `3 comments` to `4 comments` in the post view and on the
    feed card, with the new comment selected. On Lucia Brandt's post, `No
    comments yet` and `0 comments` become the `Comments` heading, the comment
    and `1 comment`, also on the card.
  - Deleting your comment brings `4 comments` back to `3 comments` in the
    post view and on the feed card, shows "Comment deleted" and selects the
    last seed comment. Deleting the only comment on Lucia Brandt's post shows
    `No comments yet` and `0 comments` again. `x` on a seed comment leaves the
    count and shows no toast.
  - After three long comments (the last ending in wide text), the newest is
    selected and at 120×30 and 60×20 its author line, headline and every body
    line are on screen above the box, ending on the row right above it.
  - The post view at every size from 1×1 to 140×40 with the box unfocused,
    focused and empty, focused with a short draft and with a 3,000-character
    draft mixing `日本語` and ASCII, and with the long comments (unfocused and
    focused): whenever the box shows, every row of it starts and ends with
    its border and is exactly the box's width, by display width. At 120×30,
    80×24 and 60×20 the box shows in full in every one of those states, and the
    header keeps the logo, all five numbers and the badges at 140, 120, 80, 70
    and 60 columns.
  - No seed string, tab label or hint contains a character that isn't single
    width, and no rendered cell on any screen holds one. The same goes for
    every search label.
  - Search overlay at 120×30: the input row, the headings in order, each
    result's two lines (including the `· Invitation` / `· Connect` labels and
    a body cut with `…`), the header box showing the query, no heading for an
    empty group, the empty prompt (also for a blank query) and `No results`.
    A long result list scrolls to the selection, and a connected suggestion
    shows `· Pending`.
  - Result count: `5 results` for `bright`, `1 result` for `lisbon`, nothing
    for an empty query or next to `No results`, and a 68-column query keeps
    both its end and `1 result` at 120 columns. `search_input` at every width
    from 40 down to 3: once the count is gone it doesn't come back, and
    whenever it shows, all of `bright` shows too (20 columns with the count,
    19 without), and a long query keeps at least 10 columns of its end next to
    the count and fills the row without it.
  - Excerpts: `excerpt_start` starts on a word, never on a space, and cuts
    only a word, or CJK text, wider than the budget. `body_line` matches the
    plain line when the match is visible (or absent), and otherwise gives
    `…`, whole words, the bold match and `…`, also for `İstanbul`, and never
    wider than the row at any width up to 40. Rendered: `skipped` gives an
    excerpt starting on a word of Maren Holt's body with only `skipped` bold.
    A match at the end of a long published body shows that end uncut, at
    most one word short of the row. In a CJK body, `東京駅` is the only bold
    run and the row fits the box; when the rest fits it shows uncut (at 120
    and 60 columns), and a long rest is cut with `…`. `CI queue`, visible
    from the start, keeps `I'm happy to share…`.
  - Highlighting: `match_ranges` on `İstanbul`, overlapping matches, a final
    sigma and CJK, and `hit_line` only bolding a match that fits before the
    `…` and is in a searched part. With `İstanbul office opening` published,
    `stan` finds the post and the only bold cells read exactly `stan` (at 120,
    60 and 30 columns, and none at 12, where the match is cut off). `日本語`
    bolds exactly `日本語`, and `BRIGHT` gives five bold runs, all `Bright`.
  - For an empty query, `bright`, a 3,000-character query mixing `日本語` and
    ASCII, and a query matching nothing, every size from 1×1 to 140×40
    renders, and every row of the overlay starts and ends with its border and
    is exactly the box's width, measured by display width. The long query
    shows its end in the input row and the header box, and the header keeps
    the logo, all five numbers and the badges at 140, 120, 80, 70 and 60
    columns.
  - Send picker at 120×30: the `Send` title, `To Type a name▏` with the
    placeholder dim, `Maren Holt · I'm happy to share…` cut with `…` to the
    row's exact width, the rule, all four recipients' two lines with the
    first selected (bar and background), then `To o▏` with three recipients
    and the bar on Ravi Tenorio after `↓`, `No matches` for `zqzq`, and the
    post row following the selected post. With filter `o`, the only bold
    cells inside the border are the first match in each name, `o` in Maren
    Holt and Ravi Tenorio and `O` in Ines Okonkwo (the cell keeps the name's
    case), each at that name's first match; an empty filter bolds nothing,
    `FELIX` bolds `Felix`, and `ra` over the post view bolds `Ra`. At 50×20
    Felix Abernathy's headline
    is cut with `…`. A filter of wide text four times wider than the row
    shows its end and fills the row to within one column, at 120×30, 80×24
    and 60×20.
  - On Messaging after sending Maren Holt's post to Felix Abernathy: his row
    shows `now` and `You: Shared a post by`, the badge is still `(2)`, and
    with his thread open the last message is `Jordan Vale · now` and the
    whole shared text, wrapped, at 120×30 and 60×20.
  - Over a published post of wide text (eight times `a日本語…`), search (empty,
    `日本語` matching that post, and `zqzq`) and the composer (empty, a short
    draft and a wide draft) at every size from 1×1 to 140×40: every row of
    the box starts and ends with its border and is exactly the box's width,
    by display width.
  - The Send picker at every size from 1×1 to 140×40 from the feed (empty
    filter, `o`, `zqzq`, a 3,000-character filter mixing `日本語` and ASCII),
    from the post view (`felix` and the long filter), and over a published
    post of wide text eight times `a日本語…` long. Plus that post sent to
    Maren Holt with her thread open on Messaging. Whenever the picker is
    drawn, every row of it starts and ends with its border and is exactly the
    box's width, by display width. The header keeps the logo, all five
    numbers and exactly the non-zero badges at 140, 120, 80, 70 and 60
    columns in every one of those states. The long filter shows its end, the
    wide post's row is cut to within one column of the row, and the sent wide
    post shows in full at the bottom of the thread.
  - The Home, post view and picker footers read exactly as listed in "Key
    bindings" at 80×24, are at most 80 columns, and they and every picker
    label are single width.
  - Comments and messages at 120×30: `typo` shows `Posts`, `Comments`,
    `Messages` with `Maren Holt · on Felix Abernathy's post` / `Welcome
    aboard. The typo had it coming.` and `Felix Abernathy` / `On to the next
    typo.`; `caching` shows both new kinds; with a comment and a reply added,
    `bright` has all five groups in order (the end scrolls into view); the
    new empty prompt.
  - The conversation row: `thanks` shows `You: Thanks Ines, I'll keep it in
    mind.` and Felix's only match rather than his newest message; `felix`
    (name only) shows the newest message with no bold on it; a newer matching
    reply takes over.
  - Bold: `typo` gives exactly three `typo` runs, none on the comment's first
    line. `you` after replying `See you there` bolds only the body's `you`,
    never `You: `; `thanks` bolds `thanks`, `Thanks`, `Thanks`. With your
    comment `Holt's team rocks`, `holt` bolds nothing on
    `Jordan Vale · on Maren Holt's post`.
  - Excerpts: a match at the end of a long comment and a long reply shows
    `…` (or `You: …`) and that end, starting on a word, at 120×30 and 60×20;
    with `İstanbul` in both, `stan` keeps the word whole and bolds exactly
    `stan`, at 120, 60 and 40 columns.
  - A read conversation's overlay cells equal an unread one's.
  - At 80×24, `Enter` on `roadmap` shows Wendell Achterberg's third comment
    with the `┃` bar, which isn't on screen with the first comment selected.
  - A published comment and a sent reply of 3,000 characters mixing `日本語`
    and ASCII, ending in `bright終了`: `bright` (all five groups, first and
    last selected), `終了` and `日本語` (CJK only, comment and message), over
    the post view, and over Felix's open thread, at every size from 1×1 to
    140×40: every row of the box starts and ends with its border and is
    exactly its width by display width. At 120×30 `終了` shows both excerpts
    with the match bold. The new labels are single width.
  - Profiles at 120×30: Maren Holt's top card reads `Maren Holt · 1st` with
    `Message` (on blue) on the right, the headline and `Lisbon, Portugal ·
    38 mutual connections`; About's first row; Experience's four lines;
    Activity's first line and `342 reactions · 3 comments` with the bar and
    background on the selected post, Activity's border light blue and the
    top card's gray; the header still shows `1 Home`.
  - The action follows the person: `Ignore   Accept` and `No recent posts`
    for Baptiste Moreau, then `1st` and ` Message ` after `a`; `2nd` and no
    button after `x` on Noor Haddad; `+ Connect`, `◷ Pending`, `+ Connect`
    for Amara Lindgren with `c` and `cc`; ` Message ` for Tobias
    Ferreira-Lund, a connection without a conversation.
  - Your profile: `Jordan Vale` with no degree, your headline,
    `312 connections` (313 after accepting), no About, Experience or
    button, and Activity newest first, the bar following `j`.
  - Live counts: after a like and a comment, Maren Holt's Activity shows
    `343 reactions · 4 comments`.
  - At 80×24 every one of the 16 members' profiles shows all four cards and
    its headline.
  - Short screens: an invitation's profile drops About at 60×20 and
    Experience too at 30×16, and at every height from 4 to 40 the top card
    is first at the top of the body. With four posts by Maren Holt at 80×24,
    all four cards still show and `j` three times brings the fourth into
    Activity's rows. With twelve posts of yours at 80×24 and the last
    selected, it is on screen and so is your name.
  - The top card at 38 columns keeps `Theo Vasquez-Hart · 2nd  + Connect` on
    one row; at 37 `+ Connect` moves to a row of its own; at 20 the name is
    cut and the degree kept: `│ Theo Vasq… · 2nd │`.
  - Every profile state from `every_state`, your profile with a published
    post of wide text, and three My Network profiles, at every size from
    1×1 to 140×40: every card `profile_cards` lays out is inside the body,
    and every card at least 2×2 has every row starting and ending with its
    border and exactly the card's width, by display width. The wide post's
    Activity line is cut with `…` to within one column of its row at 60×20.
  - The footers read exactly as listed under "Layout" for Home, the post
    view, My Network and Messaging, and for profiles of an invitation, a
    suggestion (connect and withdraw), Maren Holt and you, at 80×24. Home
    is 76 columns, the post view 78 and My Network exactly 80. The hints and
    every profile label are single width, and so is every member string in
    the seed check.
  - Profile footers, exhaustively: for an invitation, a suggestion (connect
    and pending), a connection with a conversation, one without, an
    accepted and an ignored invitation, you, and a seed connection and an
    accepted invitation each removed (`xy`), each with 0, 1 and 2 posts
    (the connection without a conversation and the accepted invitation
    hint `m message  x remove` like the connection with one, and both
    removed ones `c connect`)
    (`profile_with_posts` gives them seed posts), the footer is exactly
    `[j/k posts  ][enter open  ][action  ]esc back  1-5 tabs  q quit`, with
    `j/k posts` only at 2 and `enter open` from 1. None is wider than 72:
    a connection with two posts is exactly 72,
    `j/k posts  enter open  m message  x remove  esc back  1-5 tabs  q quit`,
    and an invitation with two posts 71.
  - The post view footer: on Maren Holt's post, `r repost` with a seed
    comment selected, `x delete` in its place (78 columns) once your comment
    is posted and selected, `r repost` again after `k` and after deleting it.
    On Lucia Brandt's post, no `j/k comments` with no comments or only your
    one, and `x delete` for yours, in the original's post view and in the
    post view of its repost.
  - Cursor rendering:
    - `around_cursor` is exactly `tail` with the cursor at the end and
      `head` from the start with it at the start, at every width, for ASCII
      and wide text; it shows a text that fits whole; it keeps the end while
      a third of the width is before the cursor and otherwise puts the
      cursor a third in; it never splits `日`. For every cursor and width up
      to 30 the two parts meet at the cursor, fit the width, and the
      window's start never moves against the cursor.
    - `wrap_with_cursor` puts the `▏` on the right row, at the start, the
      middle and the end, and next to `日`.
    - At 120×30, `Nice one` with the cursor four steps left shows
      `Nice▏ one` in the comment box, the reply box and the composer,
      `To Nice▏ one` in the picker, `⌕ Nice▏ one` in search and in the top
      bar. In the comment box the cells read exactly `Nice▏ one`, only the
      `▏` light blue.
    - `Start ` and four times the wide text, at 120×30, 80×24 and 60×20, in
      the five boxes: after `Home` the row starts with the `▏`, then
      `Start a日`; after `Home` then `End` the screen is identical to the
      one before `Home`, and in the one-line boxes it shows the end of the
      text. The top bar shows `⌕ ▏Start a日` after `Home`.
    - A composer draft four rows and more taller than the box: with the
      cursor at the start the first rows show, exactly; with it on a middle
      row that row is at the top; at the end, as before, the last row ends
      in the `▏`.
    - The five boxes empty, and with 3,000 characters of `日本語 text` and
      the cursor at the start, in the middle, at the end, just after a `日`
      and just before one, at every size from 1×1 to 140×40: every row of
      the box starts and ends with its border and is exactly the box's
      width, by display width, and wherever the box has at least one row
      and one column inside its border and padding, the `▏` is inside it
      exactly once. With search open, the top bar's search box holds it
      exactly once whenever it shows.
    - Short boxes: `thread_areas` gives the reply box `min(height, 3)` rows
      at the bottom at every height from 0 to 40, the rows above taking the
      rest. On a 9-row screen the overlays have one row inside, and it is
      the input row: `To ▏` at 12 columns, `To f▏e` for the picker and
      `⌕ t▏y` for search at 30. `search_input` at 2 and 1 columns reads `⌕▏`
      and `▏`, `send_input` at 3 reads `To▏`, and empty at 1, `▏`. The
      composer at 40 columns shows `Jordan Vale`, a blank line and `draft▏`
      on a 9-row screen, then drops the blank line at 8 and the name at 7.
    - Each text box's footer at 80×24 reads exactly its old set while empty
      and that set plus `←/→ cursor` with text; the hints are single width;
      `←` changes the screen there, and `→` changes it back.
  - Every key a footer names does something, and the ones a profile footer
    leaves out do nothing (`every_key_a_footer_names_does_something`). For
    17 states (profiles of every kind with 0, 1, 2 or 3 posts, Maren Holt's
    with the remove confirm open and after removing her, post views
    with and without your comment and with no comments, and Jobs with an
    empty Saved list), each hinted key (for `j/k`, `j` or `k`; for `1-5`,
    one of the digits) changes the 120×30 screen or quits. Each of `j`,
    `k`, `Enter`, `a`, `x`, `c` and `m` whose hint is absent from a profile
    footer changes nothing, neither do `j`, `k` and `x` when the post view
    leaves them out, nor `j`, `k`, `s`, `e`, `J` and `K` on the empty Jobs
    list.
  - Job filters:
    - The filter row at 120×30 reads `All  Remote  Hybrid  On-site  Saved`
      for every filter, and at 80×24 `All  Remote  Hybrid …` (All, Remote,
      Hybrid), `… Remote  Hybrid  On-site …` and `… Hybrid  On-site
      Saved`. At both sizes exactly the active pill's cells are underlined,
      bold and light blue, and every other letter and `…` on the row is dim.
    - Each filter lists exactly its jobs at 120×40, in seed order, three
      rows each from the row under the pills, the first with the `▌` bar.
    - The title at 120×30 and 80×24 is ` Jobs for you ` for All and
      ` Jobs for you · Remote (2) `, `Hybrid (2)`, `On-site (2)`,
      `Saved (1)` and, empty, `Saved (0)`; at 60×20 ` Remote (2) `. At every
      width from 1 to 140 the top border keeps both corners and the title is
      the long one whenever it fits, else the short one whenever that fits,
      else the short one cut with `…`.
    - The empty Saved list shows `No saved jobs` and `Select a job`, no bar,
      no job, no details and no indicators at 120×30, 80×24 and 60×20, with
      `job_scroll_max` 0; with no Remote jobs left, Remote shows `No jobs
      match` and `Remote (0)`. Unsaving the only saved job under Saved
      shows the toast, the empty list and `Saved (0)`, and Home's profile
      card `Saved jobs 0`.
    - `filter_row` for every filter at every width from 0 to 60: never
      wider than the width; whole pills in seed order holding the active
      label whenever it fits, with a `…` exactly on each side that leaves
      pills out; the label cut with `…` only when it doesn't fit; the full
      row from 36.
    - The list card for every filter, the empty Saved list and an empty
      Remote list at every size from 1×1 to 140×40: every row starts and
      ends with its border, and the active label is on the filter row
      whenever the card is tall enough and its inside as wide as the label.
    - Footers fitted as the event loop fits them: at 80×24 (everything
      fits) `j/k move  s save  e easy apply  f filter  1-5 tabs  q quit`
      for All, `s save  e easy apply  f filter  1-5 tabs  q quit` for the
      one saved job (where `j` and `k` change nothing) and
      `f filter  1-5 tabs  q quit` for none; at 80×20 the same plus
      `J/K scroll` for All (72 columns), Remote and the one saved job, and
      still nothing for none. In each, `J/K scroll` is there exactly when
      `J` changes the screen. No other tab but Messaging, which has its
      own filters, says `filter`.
    - Under every filter at 60×20, `J` fitted before each key stops where
      ` ↓ more ` goes and ` ↑ more ` shows, with the last row inside the
      card not blank, and the first `K` brings ` ↓ more ` back.
  - New message:
    - The picker at 120×30: titled ` New message ` with a light blue
      border, `To Type a name▏` (the placeholder dim), a rule, then the
      nine connections as name and headline rows, exactly, the first with
      the bar and background, and nothing below; the header still shows
      `4 Messaging (2)`. With `lu` and `↓`: Tobias Ferreira-Lund, then
      Lucia Brandt selected, nothing else, and the bold runs exactly `Lu`
      and `Lu`. `zqzq` shows `No matches`.
    - At 80×24 the first rows fit inside the box and Wendell Achterberg is
      off screen; after eight `↓` he is the last two rows, selected,
      Maren Holt has scrolled off, and the filter row stays.
    - `Start ` and four times the wide text in the filter, at 120×30, 80×24
      and 60×20: the row shows the end of the filter before the `▏`,
      filling it to within a few columns, `Home` shows `To ▏Start a日`,
      `Home` then `End` gives the same screen as before, and no row is
      wider than the box.
    - An empty thread at 120×30 and 80×24: titled with his name, his name
      and headline, the rule, the dim `Start a conversation with Tobias
      Ferreira-Lund` (one row at 120, two at 80), blank rows, then the
      focused reply box (light blue border) showing `▏Write a message…`;
      the list has no Tobias row, Maren Holt is still selected and unread,
      and the badge shows. Typed text shows in the box (`Hello Tobias▏`);
      at 60×20 the prompt wraps as `Start a conversation with` /
      `Tobias Ferreira-Lund`. Over Maren Holt's thread, her messages are
      hidden and come back with `Press enter to reply` after `Esc`; with
      nothing open before, `Select a conversation` comes back.
    - After sending `Hello Tobias`: his row is first and selected, `now`,
      with `You: Hello Tobias`, Maren Holt's row under it; the thread shows
      `Jordan Vale · now` and the message, no prompt, and an empty focused
      box; the badge is still 2, and his profile's footer reads
      `enter open  m message  x remove  esc back  1-5 tabs  q quit`.
    - Footers at 80×24: Messaging
      `j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`
      (73 columns; 68 before conversation actions and 76 before the
      filters), the picker `type filter  ↑/↓ move  enter open  esc cancel`
      and the same plus `←/→ cursor` with text (also with no match), an
      empty thread's reply box exactly as any reply box, and an accepted
      invitation's profile `m message  x remove  esc back  1-5 tabs  q quit`; all
      single width and at most 80. `n new` is not on a thread's reply box,
      Home, My Network, Notifications or a profile.
    - The picker (empty, with 3,000 characters of `日本語 name` at the end
      and the start, and with the last row selected) and the empty thread
      (empty, with that text at the end and the start, and over a
      published post of wide text) at every size from 1×1 to 140×40: no
      panic, the picker's box, or the reply box, has every row starting
      and ending with its border at exactly its width, with the `▏` inside
      once wherever there is room, and the thread card keeps its border.

  - Notifications:
    - Footers at 80×24, exactly: rows 0, 1 and 2
      `j/k move  enter view  x delete  tab next  1-5 tabs  q quit`, row 3
      `j/k move  x delete  tab next  1-5 tabs  q quit`, row 4
      `j/k move  enter message  x delete  tab next  1-5 tabs  q quit` (63
      columns, the longest), Maren Holt's row alone
      `enter view  x delete  tab next  1-5 tabs  q quit`, Casey's alone
      `enter message  x delete  …`, the searches row alone
      `x delete  tab next  1-5 tabs  q quit`, and none
      `tab next  1-5 tabs  q quit`; each at most 80.
    - Every key those footers name changes the screen (`hint_keys` now
      maps `tab` to `Tab`), and the ones left out don't: `Enter` on the
      searches row, `j`/`k` with one, and `j`, `k`, `Enter` and `x` with
      none.
    - After `x` on row 1, at 120×30 and 80×24: the card titled
      ` Notifications `, `terminal layouts` gone, two `●` (Maren Holt's
      and Ines Okonkwo's, hers with the bar), the searches and Casey rows
      still there and no badge. The toast reads `Notification deleted`.
    - With none, at 120×30 and 80×24: the title kept, `No notifications`
      on the first row inside, dim, where a row's text starts, and no bar,
      `●` or age. The label is single width.
    - The seed, after a delete, one left and none, at every size from 1×1
      to 90×30: the card has every row starting and ending with its border
      at exactly its width.

  - Reactions:
    - The action row at 120×30, in the feed and the post view, for no
      reaction and each of the six: `Like` gray and regular, `Liked` bold
      light blue, `Celebrate` bold green, `Support` bold magenta, `Love`
      bold red, `Insightful` bold yellow, `Funny` bold cyan, then
      `  Comment  ` gray as before, and `342` or `343 reactions ·
      3 comments`; no `Liked` unless it's Like.
    - Like, Celebrate, Funny and `l` in turn: `Liked`, `Celebrate`,
      `Funny`, then `Like`, each label replacing the last, the count 343
      until `l` brings back 342.
    - Love through Maren Holt's repost card shows
      `Love  Comment  Reposted  Send` in bold red on both cards (rows 14
      and 23) with `343 reactions · 3 comments` twice; Funny through her
      own card shows on both too.
    - The bar at 120×30 and 80×24 on her card: row 13 is the whole bar
      padded to the border, `Like` white on
      blue and bold with no blue cell after it, the other names gray and
      regular; every other row but the footer is the same cell for cell
      as with the bar closed, so no card changed height; the footer reads
      `←/→ choose  enter react  esc cancel`.
    - Over Celebrate, focused there it is white on blue; with the focus on
      Funny the row is unchanged in text, `Celebrate` bold green, `Funny`
      white on blue, `Like` gray. With Like yours and not focused it is
      bold light blue. `Esc` brings back `Liked`, `Enter` on Celebrate
      `Celebrate`.
    - In the post view (second comment), on a repost card and in the
      repost's post view, at 120×30 and 80×24: exactly one row besides the
      footer changes, from `Like  Comment  Repost…` to the bar, and the
      border cells on it don't.
    - `reaction_bar_line`: the examples above exactly (at 36 on Like, on
      Funny and on Insightful; at 26 on Insightful
      `…  Love  Insightful  Funny`, 26 wide, and at 25
      `…  Love  Insightful  …`), the whole bar at 52 and 49, `Insightful`
      alone at 12 and `Insig…` at 6, `…` at 1 and nothing at 0. On
      screen: `│ Like  Celebrate  Support  Love  …    │`, and
      `│ …  Support  Love  Insightful  Funny  │` on Funny and on
      Insightful, at 40×24, `│ …  Love  Insightful  Funny │` at 30×24 and
      `│ Like  Celebrate  Support  Love  Insightful  …  │` at 50×24. For
      every focus, every reaction of yours and every width from 0 to 60:
      never wider than the width, single width, the whole bar from 49,
      otherwise whole names in order holding the focus with a `…` exactly
      on each side that hides names, starting as early as the focus
      allows and taking one more name on the right only when it wouldn't
      fit, or the focused name alone (cut only when too wide).
    - Every Home state in `every_state` fits 80 columns with the bar
      closed and, where `L` opens it (the feed, reposts and post views),
      open; the feed's and post view's sets say `l like  L react`; the bar
      stays closed under search, the Send picker, a profile and the text
      boxes. Exactly: Home (76), the post view (78) and with your comment
      (78), and the bar's (37), all single width, and so is every reaction
      name and label.
    - `L` changes the screen in the feed and the post view, and each key
      the bar's footer names (`←/→` by either arrow, `enter`, `esc`)
      changes its cells.
    - Four feed states (the bar on Like, on Funny over Celebrate, on a
      repost card, and over a wide published post) at every size from 1×1
      to 140×40, each drawn with the bar closed and open: no panic, and
      the two frames differ, footer aside, on at most one row and only
      inside the feed card's border and padding.
    - Maren Holt's post view at 80×24 with her third comment selected: the
      action row is off screen, and with the bar open it is the top row
      inside the card, `Like` on blue, with the bar's footer and the same
      comment selected. After `→` and `Esc` the screen is the one from
      before `L`, cell for cell. On her liked post, `→` and `Enter`
      (Celebrate) leave the screen as it was but for the action row's
      label, at 80×24 (where it is off screen, so nothing changes),
      120×30 and 120×40 (where `Liked` becomes `Celebrate`).
    - Short post views: at 80×12 the bar is the top row and the comment
      box stays; at 80×9, where the card's inside is the box's 3 rows,
      the box gives way and the bar shows, and `Esc` brings the box back
      exactly; a 60-word post with no comments at 40×12 scrolls down to
      the bar.
    - Six post views (the third comment, the first with the focus on Funny,
      a repost's, Lucia Brandt's with no comments, a long post and a wide
      one) at every size from 1×1 to 140×40, each drawn closed, open and
      after `→` and `Esc`, one terminal each: no panic, after `Esc` the
      frame equals the closed one, the open frame differs only inside the
      Post card and the footer, and whenever the card has a row inside
      and the bar has a column, one of its rows starts with the bar.
    - The full 80×24 card from "Reaction bar" above, row for row, with
      `Love` bold red and `Insightful` white on blue; Tobias
      Ferreira-Lund's card starting where it always does; and the 120×30
      row.

  - Removing a connection:
    - The confirm on Maren Holt's profile at 120×30 and 80×24: the footer
      row reads exactly
      ` Remove Maren Holt as a connection?  y remove  n cancel `, the
      question's cells white on `BLUE` and bold, then each hint cell the
      symbol and color `hints_line` gives it, not on blue; every other row
      equals the profile with the confirm closed, `Maren Holt · 1st`
      included. After `n`, and after `Esc`, the screen equals the
      profile's.
    - For each of the twelve people who can be removed (the nine seed
      connections and the three invitations once accepted) the footer at
      80×24 is exactly `Remove <name> as a connection?  y remove  n cancel`,
      at most 80 columns and single width; the widest is Tobias
      Ferreira-Lund's, 66.
    - After `y`, at 120×30 and 80×24: `Maren Holt · 2nd`, `+ Connect`, no
      ` Message `, the toast ` Connection removed `, and her post still
      selected; at 120×30 `+ Connect` ends in column 118, where ` Message `
      ended. Then the footer
      `enter open  c connect  esc back  1-5 tabs  q quit`, `◷ Pending`
      after `c`; Connections 311 on the Home card and the My Network card,
      her row last under "People you may know" with `+ Connect`, and
      `311 connections` on your own profile.
    - After removing Casey Lindqvist, his notification's footer at 80×24 is
      `j/k move  enter view  x delete  tab next  1-5 tabs  q quit`, and
      `Enter` shows `Casey Lindqvist · 2nd` with `+ Connect`.
    - The confirm over Maren Holt's profile from the feed, over Ines
      Okonkwo's on Notifications and over an accepted invitation's, at
      every size from 1×1 to 140×40: no panic, every cell above the footer
      equal to the profile with the confirm closed (so every card keeps
      its border exactly as the profile draws it), the footer the question
      and hints cut on the right, and no double-width cell.

  - Conversation actions:
    - The delete confirm on Maren Holt at 120×30 and 80×24: the footer row
      reads exactly ` Delete conversation with Maren Holt?  y delete  n cancel `,
      the question's cells white on `BLUE` and bold, then each hint cell
      as `hints_line` gives it, not on blue; every other row equals the
      list with the confirm closed, `▌● Maren Holt` included. After `n`,
      and after `Esc`, the screen equals the list's.
    - Messaging footers at 80×24, exactly: the seed (Maren unread)
      `j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`
      (73), Ines (read) and Maren after `u`
      `j/k move  enter open  n new  u unread  s star  x delete  f filter  q quit`
      (75), one left `enter open  n new  u unread  s star  x delete  f filter  q quit`
      (65) and none `n new  f filter  1-5 tabs  q quit` (35); all single
      width.
      `tab next` is gone and `Tab` still switches. No `u` hint on a reply
      box, an empty thread, the New message picker, Home, a profile or
      Notifications, and `x delete` only on Notifications besides.
      The confirm for each seed conversation and a started one with
      Tobias Ferreira-Lund reads
      `Delete conversation with <name>?  y delete  n cancel`, at most 80
      and single width; the widest is Tobias's, 68.
    - Every key those footers name changes the 120×30 screen or quits (for
      the seed, a read row, Ines's thread open, one left, none and the
      confirm), and the ones left out don't: `j`/`k` with one, and `j`,
      `k`, `Enter`, `u`, `x` and `v` with none.
    - `u` on Ines Okonkwo at 120×30 and 80×24: `▌● Ines Okonkwo`, her name
      bold and white, `(3)` in the header and the toast
      ` Marked as unread `; `u` again: `▌  Ines Okonkwo` and
      ` Marked as read `.
    - After the example's delete at 120×30 and 80×24: no Maren Holt,
      `▌● Ravi Tenorio`, Ines's and Felix's rows, Ines's thread titled on
      the right, `(1)` and ` Conversation deleted `. Deleting the open
      thread shows "Select a conversation" with Felix under the cursor.
    - With none, at 120×30 and 80×24: the title kept, the pill row, then
      `No conversations` on the next row, dim, where a row's text starts,
      no bar or `●`, "Select a conversation" on the right, no Messaging
      badge, and the footer `n new  f filter  1-5 tabs  q quit`. A message sent from the
      picker brings back a row, `▌  Ravi Tenorio` / `You: Coffee?`.
    - The delete confirm on Maren Holt, on Felix Abernathy under Ines's
      thread and on a started conversation with Tobias, at every size from
      1×1 to 140×40: no panic, every cell above the footer equal to the
      list with the confirm closed, the footer the question and hints cut
      on the right. No conversations (with and without the toast), one
      left, and Tobias's empty thread over no conversations, at every size
      from 1×1 to 140×40: no panic, the list card and the thread card
      have every row starting and ending with their border at exactly
      their width, and no double-width cell.

  - Messaging filters:
    - A starred row at 120×30 and 80×24 reads exactly
      `▌● Maren Holt             ★ 1h`, the `★` light blue; every other
      row above the footer is as without the star, and unstarring gives
      back the same screen. Tobias Ferreira-Lund starred shows his whole
      name and `★ now` at 120×30, and `▌  Tobias Ferreira-… ★ now` at
      60×20. The star, the title and the empty messages are single width.
    - The pill row at 120×30 and 80×24 reads `All  Unread  Starred` under
      All, Unread, Starred (empty) and Starred (two), with exactly the
      active pill's cells bold, light blue and underlined and the other
      pills dim; the title is ` Messaging `, ` Messaging · Unread (2) `,
      ` Messaging · Starred (0) ` and ` Messaging · Starred (2) `; the
      first shown conversation is on the row below. `filter_row` gives the
      same row for every `ChatFilter`.
    - `filtered_title` for every filter at every width from 0 to 40: the
      long form when it fits, then the short one, then cut with `…`, never
      wider than the room between the corners. `filter_row` at every width
      from 0 to 40: never wider, the active label whole whenever it fits;
      at 16 `All  Unread …` and `… Starred`, and `Starred` alone at 8, without the
      bar's column at 7 and cut at 6.
    - Empty lists at 120×30 and 80×24 (Starred; Unread emptied with Ines
      open; Unread with no conversations): the pill row, then
      `No starred conversations` or `No unread conversations`, dim, where a
      row's text starts, no bar in the card, Ines's thread still titled on
      the right (or "Select a conversation"), and the footer
      `n new  f filter  1-5 tabs  q quit`.
    - The seed example at 80×24 after `f` and `Enter`:
      ` Messaging · Unread (1) `, `▌● Ravi Tenorio             5h` alone,
      `Maren Holt` titled on the right, `4 Messaging (1)` and the reply
      box's footer; after `Esc` and `Enter`, ` Messaging · Unread (0) `,
      `No unread conversations`, Ravi's thread and no Messaging badge.
    - Footers at 80×24, exactly, with their widths: Unread on Maren (73),
      Maren starred (75), Ines starred (77, the longest), the cursor off a
      starred row (73), one shown (63 and 67) and none shown (35); each
      key named changes the screen (one of `j`/`k`), and on an empty list
      `j`, `k`, `u`, `s`, `x`, `v` and `Enter` don't, while unnamed `v` and
      `2` still act on the full list.
    - Unread, an empty Starred list, starred rows, Unread with the reply
      box focused, an emptied Unread list, Tobias starred, and Unread with
      no conversations, at every size from 1×1 to 120×30: no panic, every
      row of the list card starts and ends with its border, and the active
      pill shows whole whenever the card has room for it.

  - Undo, on the four offers (the second notification, your comment on
    Maren Holt's post, Maren Holt's conversation with Ines Okonkwo's
    thread open, and Maren Holt's connection):
    - At 120×30 and 80×24 the footer reads exactly ` <toast>  z undo `,
      the toast's cells white on `BLUE` and bold, then each `z undo` cell
      as `hints_line` gives it, not on blue, within 80 columns; at 80×24,
      trimmed, `Notification deleted  z undo` and the other three.
    - After `w`, `j` or `1` the footer has no `z undo` and no toast; after
      `z` it ends in `restored` with no `z undo`. `Marked as read`,
      `Starred` and `Job saved` have no `z undo`.
    - After `z`, every row above the footer at 120×30, 80×24 and 60×20
      equals the screen from just before the deleting key (the confirm
      closed), and after one more key the footer does too.
    - A restored comment shows `4 comments` in the post view, selected
      (`┃ Jordan Vale · now`), and on the feed card; Lucia Brandt's only
      comment brings back `· 1 comment` and drops "No comments yet". The
      restored conversation is `▌● Maren Holt` with Ines's thread titled
      on the right and `(2)`, then the seed footer; the open thread
      deleted and restored is back on the right. Maren Holt restored reads
      `Maren Holt · 1st` with ` Message `, then
      `enter open  m message  x remove  esc back  1-5 tabs  q quit`, and
      Home's `Connections      312`.
    - Each offer at every size from 1×1 to 140×40: no panic, every cell
      above the footer equal to the same state with no offer, the footer
      ` <toast>  z undo ` cut on the right (whole wherever it fits),
      exactly the screen's width, and no double-width cell.

These were checked by breaking the code on purpose and restoring it:
case-sensitive matching fails 8 tests (including the `BRIGHT` one), taking
highlight offsets from the lowercased string fails the `match_ranges` and
`İstanbul` highlight tests, making Esc fall back to Browse fails the Esc
restore test, not resetting the selection when typing fails the selection
test, and showing the start of a long query instead of its end fails the
every-size border test. For the excerpt and the count: starting the context
wherever the width allows instead of on a word fails 4 tests (including
`excerpt_starts_on_a_word_unless_the_word_is_too_wide` and the `skipped`
one), always showing the plain body line fails 4 (including the `skipped`,
end-of-body and CJK ones), measuring the rest of the body by `char` count
fails the CJK excerpt test, and keeping the count however narrow the row
fails `the_count_goes_before_the_end_of_the_query`.

For commenting, these breaks were each caught and then restored: inserting the
comment at the front instead of the end fails 3 tests
(`posting_a_comment_appends_it_and_selects_it`,
`a_posted_comment_raises_the_count_everywhere`,
`the_newest_long_comment_shows_whole_above_the_box`); letting `l` like the
post while the box has focus fails
`the_comment_box_types_keys_instead_of_acting_on_them` and
`a_posted_comment_raises_the_count_everywhere` (its comment has an `l`);
taking the draft's tail by `char` count instead of display width fails
`a_long_comment_draft_shows_its_end` and
`the_post_view_stays_inside_its_borders_at_every_size`; scrolling by the
whole card's height instead of the rows above the box fails
`a_posted_comment_raises_the_count_everywhere` and
`the_newest_long_comment_shows_whole_above_the_box`; and making Esc select
the first comment fails `c_focuses_the_comment_box_only_in_the_post_view`.

For deleting: letting `x` delete anyone's comment fails 3 tests
(`x_deletes_your_comment_and_keeps_the_index`,
`x_leaves_seed_comments_and_empty_posts_alone`,
`deleting_a_comment_lowers_the_count_everywhere`); not clamping the selection
fails `x_deletes_your_comment_and_keeps_the_index` and
`deleting_a_comment_lowers_the_count_everywhere`; and letting `x` delete from
the comment box fails `x_is_typed_in_the_comment_box` and
`the_post_view_stays_inside_its_borders_at_every_size` (its long draft has
`x`s in it).

For sending, each break was caught and then restored: sending to the
conversation at the filtered index in the unfiltered list fails 3 tests
(`sending_maren_holts_post_to_felix`, `a_published_post_is_sent_under_your_name`,
`a_sent_post_shows_on_messaging`); letting `j` move the selection while the
picker is open fails `the_send_picker_types_keys_instead_of_acting_on_them`;
marking the recipient read fails
`sending_to_an_unread_conversation_keeps_it_unread`; taking the filter's end
by `char` count instead of display width fails
`a_long_send_filter_shows_its_end` and
`the_send_picker_stays_inside_its_border_at_every_size`; and not blanking a
wide character left of the box fails
`the_send_picker_stays_inside_its_border_at_every_size` (at 134×13 the wide
post's text under the box's left edge hid the `╰`, which is how that bug was
found).

For the other overlays, which had the same bug before the picker existed:
clearing search with a plain `Clear` again fails
`search_stays_inside_its_border_over_a_wide_post` (first at 134×13, the
bottom row missing its `╰`), and doing the same in the composer fails
`the_composer_stays_inside_its_border_over_a_wide_post` (first at 70×13).
Drawing every picker name bold, as it was at first, fails
`only_the_first_match_in_each_name_is_bold`, and so does not searching the
names (no bold at all). Leaving the selection alone on `Backspace` in
`FilterBox::on_key` fails both `selection_clamps_and_resets_when_the_query_changes`
(search) and `send_selection_clamps_and_resets_when_the_filter_changes`
(the picker), since they share it.

For searching comments and messages, each break was caught and then
restored: choosing the oldest matching message instead of the newest
(`position` for `rposition` in `App::search_hits`) fails 4
(`comments_and_conversations_are_found_in_order`,
`sending_maren_holts_post_to_felix`,
`a_conversation_shows_its_newest_matching_message` and
`bold_marks_only_the_match_in_comment_and_message_rows`); matching comment
authors fails 5 (`comments_and_conversations_are_found_in_order`,
`authors_headlines_news_and_notifications_dont_match`,
`comments_you_post_or_delete_are_found_or_not`,
`a_conversation_shows_its_newest_matching_message` and
`bold_marks_only_the_match_in_comment_and_message_rows`); landing
with the comment's index as `post_sel` fails
`enter_on_a_comment_opens_its_post_with_the_comment_selected`,
`comments_you_post_or_delete_are_found_or_not` and
`enter_on_a_comment_far_down_shows_it_selected_at_80x24`; opening the
conversation without marking it read fails
`enter_on_a_conversation_opens_it_like_messaging_does`; drawing `You: ` bold
fails `bold_marks_only_the_match_in_comment_and_message_rows`,
`excerpts_for_matches_deep_in_a_long_comment_and_message` and
`long_comments_and_replies_stay_inside_the_search_border_at_every_size`; and
searching conversation headlines fails
`authors_headlines_news_and_notifications_dont_match`.

For scrolling the job details, each break was caught and then restored:
letting `J` go past `job_scroll_max` (clamping only when drawing) fails 3
(`shift_j_and_k_scroll_the_details_one_line_and_stop_at_the_end`,
`the_first_k_after_overscrolling_moves_the_text` and
`the_first_k_after_the_screen_grows_moves_the_text`); not pulling the
scroll back in `fit_job_details` fails
`the_first_k_after_the_screen_grows_moves_the_text` and
`a_terminal_that_grows_shows_no_blank_rows`; not clamping in `render_jobs`
fails `a_terminal_that_grows_shows_no_blank_rows` and
`the_details_card_keeps_its_corners_at_every_size`; not resetting on `j`/`k`
fails `moving_through_the_jobs_starts_each_at_the_top`, and not resetting
on a search jump fails `a_search_jump_to_a_job_starts_at_the_top`; showing
` ↑ more ` whatever the width, or with no `─` between it and the title,
showing ` ↓ more ` whatever the width, or showing either on a one-row card
fails `the_details_card_keeps_its_corners_at_every_size`; and dropping the
hint, or putting it second (right after `j/k move`) instead of last, fails
`the_jobs_footer_shows_j_k_scroll`.

For reposting, each break was caught and then restored: leaving `post_sel`
alone on `r` (so the selection slides onto the repost) fails 10, including
`r_reposts_to_the_top_and_keeps_the_selection_in_the_feed`,
`r_in_the_post_view_keeps_the_post_and_comment`,
`a_repost_card_shows_the_original_under_one_line` and every test built on
`every_state`; making `App::reposted` always false fails 6 (including
`a_post_is_reposted_once`, `liking_either_card_changes_both` and
`the_post_view_of_a_repost_is_the_originals`); jumping to `post_sel = i`
instead of the post's own card fails
`search_finds_a_reposted_post_once_and_lands_on_the_original`; acting on
`posts[post_sel]` instead of the card's post fails
`likes_and_comments_from_a_repost_change_the_original` and
`liking_either_card_changes_both`; treating a `PostId` as an index into
`posts` fails 6, including
`reposts_keep_their_original_when_cards_go_in_above` and
`your_own_post_can_be_reposted`; and cutting the whole `reposted this` line
instead of the name fails `a_narrow_reposted_line_is_cut_inside_the_card`.
So does going back to the first version of `reposted_line`, which kept a
lone `…` and let the border clip the rest (`… reposted t`). Giving every
published post `PostId(0)` fails 6, including `post_ids_are_unique` and
`reposts_keep_their_original_when_cards_go_in_above`; publishing a post
without its card fails 13, including `post_ids_are_unique` (through
`assert_feed_matches_posts`) and every test built on `every_state`.

For profile pages, each break was caught and then restored: making `Esc`
on a profile also drop to Browse fails
`esc_returns_to_exactly_where_the_profile_was_opened`; not setting
`connected` on accept fails `accepting_on_a_profile_makes_them_first_degree`
and `the_action_follows_the_person`; listing Activity oldest first fails 3
(`your_own_profile_lists_your_posts_newest_first`,
`your_own_profile_shows_your_connections_and_posts` and
`short_screens_drop_about_then_experience_but_keep_the_selection`); landing
`go_to_post` on `post_sel = i` instead of the post's own card fails
`enter_on_activity_opens_the_post_on_its_own_card` and
`search_finds_a_reposted_post_once_and_lands_on_the_original`; letting
`set_tab` keep the profile open fails 4, including
`switching_tabs_closes_the_profile` and
`m_opens_the_conversation_like_messaging_does`; dropping the clamp from
`act_on_network_item` fails `removal_keeps_selection_in_bounds` and
`removing_the_last_row_from_a_profile_clamps_the_selection`; leaving
`open_conversation` out of `go_to_conversation` fails 3, including
`m_opens_the_conversation_like_messaging_does`; making `v` in the post view
open the selected comment's author fails 4, including
`v_opens_the_profile_under_the_selection_everywhere`; cutting the Activity
line by `char` count fails `profiles_stay_inside_their_borders_at_every_size`;
always putting the action beside the name fails
`a_narrow_top_card_puts_the_action_on_its_own_row`; and letting Activity
claim its whole height instead of `ACTIVITY_MIN_HEIGHT` fails
`short_screens_drop_about_then_experience_but_keep_the_selection`. That last
break first passed every test, since no seed member has more than one post;
the test now gives Maren Holt four posts to catch it.

For the footers that follow the state, each break was caught and then
restored. Showing `j/k posts` with one post, or `enter open` with none,
fails 4 each (`profile_footers_name_only_what_works`,
`profile_hints_and_labels`, `every_key_a_footer_names_does_something` and
`every_hint_set_fits_80_columns`). Never showing `x delete`, or showing it
beside `r repost` instead of in its place (90 columns), fails
`the_post_view_footer_names_x_delete_only_for_your_comment` and
`every_hint_set_fits_80_columns`. Always showing `j/k comments` fails
`the_post_view_footer_names_x_delete_only_for_your_comment` and
`every_key_a_footer_names_does_something`. Making `is_yours` true for any
post holding a comment of yours fails
`the_post_view_footer_names_x_delete_only_for_your_comment`.

For the movable cursor, each break was caught and then restored. Selecting
the first result on every key, moves included, fails
`only_a_real_change_to_the_query_selects_the_first_result_again`. Always
showing the end of a one-line box (`tail`) whatever the cursor fails
`around_cursor_shows_the_end_the_start_or_the_cursor_a_third_in` and
`a_long_text_shows_its_start_with_the_cursor_there_and_its_end_as_before`.
Always showing the end of the composer's draft fails
`a_composer_draft_taller_than_the_box_shows_the_cursors_row` and
`every_box_keeps_its_cursor_inside_its_border_at_every_size`. Not putting
the cursor back to 0 in `TextField::clear` fails 18, including
`every_box_opens_empty_with_the_cursor_at_0` (and panics elsewhere once the
next character goes in past the end). Showing `←/→ cursor` in an empty box
fails 4, including
`text_box_footers_name_the_cursor_keys_once_there_is_text` and
`every_hint_set_fits_80_columns`. Drawing the `▏` over the next character
fails `the_cursor_shows_in_the_middle_of_every_box` and the long-text test.
Making `Backspace` delete the last character instead of the one before
the cursor fails 4, and stepping `←` one byte instead of one `char` fails
`a_double_width_character_is_one_step` and
`every_text_box_moves_the_cursor_and_edits_in_the_middle`. Letting
Ctrl/Alt-modified keys through except Ctrl with a letter fails 5,
including the three "types keys instead of acting on them" tests.

For the cursor always showing, each fix was undone and caught, then
restored. Going back to the Send picker's single four-row `Layout` (which
gave a lone inside row to the post line, first at 9×9), keeping the
whole `⌕ ` in a row under 3 columns (first at 9×9), and always keeping the
composer's name and blank line (first at 9×7) each fail
`every_box_keeps_its_cursor_inside_its_border_at_every_size` and
`short_boxes_keep_their_input_row`. Going back to `thread_areas`' single
four-row `Layout`, which squeezes the reply box to 1 or 2 rows on a thread
with 3 or 4 rows inside, fails `short_boxes_keep_their_input_row` (the
every-size sweep can't see this one, since a reply box squeezed below 3
rows has no row inside).

For the job filters, each break was caught and then restored. Making `f`
always select the filter's first job fails
`the_filter_keeps_the_selected_job_or_moves_to_the_first_match` and
`unsaving_under_saved_moves_to_the_next_job`; not resetting the scroll when
`f` changes the job fails the first of those; leaving the selection alone
when `s` drops a job from Saved fails
`unsaving_under_saved_moves_to_the_next_job` and
`leaving_an_empty_list_selects_the_first_match`; keeping a filter that hides
the jumped-to job, or always going back to All, fails
`a_search_jump_shows_the_job_even_when_the_filter_hides_it`; always drawing
the whole filter row fails 3 (`the_filter_row_marks_the_active_pill_at_120_and_80`,
`the_filter_row_keeps_the_active_label_and_fits_at_every_width` and
`the_jobs_list_stays_inside_its_card_at_every_size`); always showing the
full Jobs footer fails 3 (`jobs_footers_name_only_what_works`,
`every_hint_set_fits_80_columns` and
`every_key_a_footer_names_does_something`); showing `J/K scroll` whatever
`job_scroll_max` fails 3 (`jobs_footers_name_only_what_works`,
`every_hint_set_fits_80_columns` and `the_jobs_footer_shows_j_k_scroll`);
always using the long title
fails `the_list_title_counts_the_jobs_shown`; and letting `selected_job`
ignore the filter fails 6, including
`an_empty_saved_list_ignores_every_job_key` and
`an_empty_list_says_so_and_selects_no_job`.

After the job filters, the binary was run in a 120×30 private tmux session
(`tmux -L wfilter`): `3` and `f` gave the Jobs capture above; `f` three
more times and `s` showed "Job unsaved", `Jobs for you · Saved (0)` and
`No saved jobs`; resized to 80×24, `f` then three more `f` showed
`Jobs for you · On-site (2)` over `… Remote  Hybrid  On-site …`. `q` quit.
After `J/K scroll` learned to follow the screen, in an 80×24 session
(`tmux -L wfilter2`): `3` showed the footer without it, `f` four times
`s save  e easy apply  f filter  1-5 tabs  q quit`, `s` (and Esc for the
toast) `f filter  1-5 tabs  q quit`, and `f` then a resize to 80×20 brought
`J/K scroll` back. The capture above was taken again then.

For New message, each break was caught and then restored: inserting the
new conversation at the end instead of the top fails 4
(`the_first_message_creates_the_conversation_at_the_top`,
`a_new_conversation_is_searched_sent_to_and_messaged_like_any_other`,
`m_on_a_connection_without_a_conversation_opens_an_empty_thread` and
`a_started_conversation_tops_the_list_and_shows_its_message`); leaving
`new_chat` set on `Esc` fails 3, including
`picking_someone_new_opens_an_empty_thread_that_esc_drops` and
`an_empty_thread_shows_a_prompt_over_a_focused_reply_box`; listing every
member, not just connections, fails 6, including
`n_opens_the_new_message_picker_listing_your_connections` and
`the_new_message_picker_lists_your_connections`; dropping
`ProfileAction::NewMessage` fails 7, including
`accepting_on_a_profile_makes_them_first_degree`,
`the_action_follows_the_person` and `profile_footers_name_only_what_works`;
not moving `chat_sel` to the new conversation fails
`the_first_message_creates_the_conversation_at_the_top`; letting `set_tab`
keep `new_chat` fails
`picking_someone_new_opens_an_empty_thread_that_esc_drops`; and dropping
`n new` from the Messaging footer fails `new_message_footers_fit_80_columns`
and `profile_hints_and_labels`.

After New message, the binary was run in a 120×30 private tmux session
(`tmux -L wnew`): `4` and `n` gave the picker capture in "Messaging", `tob`
and `Enter` the empty thread capture, and `Hey Tobias` and `Enter` put
`Tobias Ferreira-Lund  now` / `You: Hey Tobias` first in the list with the
message in the thread. In a second run, `4`, `n`, `cas`, `Enter` and `Esc`
brought "Select a conversation" back, and after `q` `#{alternate_on}` was 0
and `#{cursor_flag}` 1. (Sending `Esc` and `q` in one burst reads as
Alt-`q`, which a text box ignores, so they were sent apart.)

After the movable cursor, the binary was run in a 120×30 private tmux
session (`tmux -L wcursor`): the comment, Send picker and search captures
above came out as before but for the footer, and `←` and `Home` moved the
`▏` as captured.

For notification targets, each break was caught and then restored. Not
clamping `notif_sel` after a delete fails 4
(`x_deletes_the_selected_notification_and_keeps_the_index`,
`deleting_every_notification_leaves_keys_that_do_nothing`,
`notifications_footers_name_only_what_works` and
`every_key_the_notifications_footer_names_does_something`); not
prefilling the reply box, or prefilling it with the cursor at 0, fails 4
each, including
`congratulating_casey_opens_his_empty_thread_with_the_draft` and
`the_congratulations_replace_a_draft_in_the_reply_box`; clearing the
markers when a profile opens fails 3, including
`esc_from_a_profile_over_notifications_keeps_the_visit_and_selection`;
clearing them on a delete fails 2
(`x_deletes_the_selected_notification_and_keeps_the_index` and
`notifications_show_what_is_left_after_a_delete`); toasting on `Enter`
with no target fails 3, including
`enter_on_a_notification_about_nothing_does_nothing`; always showing
`enter view`, or always `j/k move`, fails 3 each
(`notifications_footers_name_only_what_works`,
`every_key_the_notifications_footer_names_does_something` and
`every_hint_set_fits_80_columns`); and not drawing `No notifications`
fails `no_notifications_says_so_under_the_title`.

Three existing tests changed with notification targets:
`every_hint_set_fits_80_columns` counts 32 hint sets instead of 28 (the
new Notifications states add five, and the seed's set replaces the old
fixed one); `hint_keys`, shared by the "every key a footer names does
something" tests, maps `tab` to `Tab`, since no footer those tests saw
said `tab next` before; and `no_double_width_characters` also checks a
message target's name and draft, new seed strings.

After notification targets, the binary was run in a 120×30 private tmux
session (`tmux -L wnotif`): `5` showed the footer
`j/k move  enter view  x delete  tab next  1-5 tabs  q quit`, `j` and `x`
"Notification deleted" with the two other markers kept and Ines Okonkwo's
row under the bar, `j` the footer without `enter`, `Enter` there nothing,
and `j` and `Enter` Casey Lindqvist's empty thread with
`Congratulations on 5 years, Casey!▏` in the reply box. Resized to 80×24,
deleting the rest showed `No notifications` under the title and
`tab next  1-5 tabs  q quit`. In a second session (`tmux -L wnotif2`),
`5`, `jj` and `Enter` showed Ines Okonkwo's profile with
`enter open  m message  esc back  1-5 tabs  q quit`, `Esc` the list with
her row selected and all three `●`, and `k` and `Enter` your own profile.

For reactions, each break was caught and then restored. Reserving room
for a `…` after Funny when extending the narrow bar (so 26 columns on
Insightful reads `…  Love  Insightful  …`) fails
`a_narrow_bar_shows_whole_names_around_the_focus`; not scrolling the post
view to the open bar fails 3 (`the_post_view_scrolls_to_an_open_bar_and_back`,
`a_short_post_view_still_shows_the_bar` and
`the_post_view_shows_an_open_bar_at_every_size`); scrolling only up to it,
never down, and keeping the comment box on a 3-row inside each fail the
last two;
counting you again when you switch reactions fails 6, including
`enter_switches_your_reaction_without_counting_you_twice` and
`switching_reactions_changes_the_label_but_not_the_count`; letting `l`
take away only Like fails 3, including `l_removes_any_reaction`; letting
the bar pass unbound keys to the feed, or ignoring Ctrl and Alt there,
fails `the_bar_swallows_every_other_key`; drawing the bar as an extra row
under the action row fails 6, including
`the_reaction_bar_replaces_the_selected_cards_action_row` and
`the_reaction_bar_stays_inside_its_card_at_every_size`; padding the
focused name like ` Message ` fails 5; and opening the bar on Like
whatever your reaction fails 4, including
`the_bar_opens_on_your_reaction_and_stops_at_both_ends`.

Existing tests changed with reactions, and only for that: every test that
read `Post::liked` reads `reaction` instead (`assert!(p.liked)` became
`Some(Reaction::Like)`, `!p.liked` `None`, and the `(reactions, liked)`
tuples in `untouched`, `unsent`, `unreposted` and `world` hold
`Option<Reaction>`; `unreposted`'s return type got a `PostStates` alias
for clippy), and the four footer tests that spell out the Home and post
view sets (`comment_hints_and_labels`, `send_hints_and_labels`,
`profile_hints_and_labels` and
`the_post_view_footer_names_x_delete_only_for_your_comment`) read
`L react` where `p post` and `c comment` were, with Home at 76 columns and
the post view at 78 instead of 75 and 80.

After reactions, the binary was run in an 80×24 private tmux session
(`tmux -L wreact`): `j`, `l`, `L` and `→` three times gave the capture in
"Reaction bar" under "Home", `Enter` `Love  Comment  Repost  Send` with
1,205 reactions, and at 40×24 `L` and five `→`
`│ …  Support  Love  Insightful  Funny  │`, which `Esc` put back to
`Love  Comment  Repost  Send`. Back at 80×24, `Enter`, `j`, `L` and `←` in
the post view showed the bar's footer over the comments, and `Esc` left
the post view open with its footer. After `Esc` and `q`, `stty -a` matched
its output from before launch, `#{alternate_on}` was 0 and
`#{cursor_flag}` 1. A 120×30 session (`tmux -L wreact2`) gave the
"Layout" capture again, identical but for the footer. After the post view
learned to scroll to the bar and the narrow bar to extend as far as
fits, an 80×24 session (`tmux -L wreact4`) gave the feed with the bar
open, Maren Holt's post view after `Enter`, `j`, `j` and `L` (the second
capture in "Reaction bar"; `Esc` gave back the screen from before `L`
exactly), at 40×24 `│ Like  Celebrate  Support  Love  …    │` and
`│ …  Support  Love  Insightful  Funny  │`, at 30×24
`│ …  Love  Insightful  Funny │`, and the first capture in "Reaction bar"
again, unchanged. At 80×12 the feed's bar was cut off with Maren Holt's
card. After `q`, `stty -a` differed only in rows and columns,
`#{alternate_on}` was 0 and `#{cursor_flag}` 1.

For removing connections, each break was caught and then restored. Not
adding the removed connection to the suggestions fails 7, including
`y_removes_the_connection_and_keeps_the_profile_open`,
`an_invitation_accepted_then_removed_is_a_suggestion` and
`y_shows_the_removed_connection_as_a_suggestion`; keeping the count fails
4, including `y_removes_the_connection_and_keeps_the_profile_open`;
removing on `x` with no confirm fails 10, including
`x_on_a_connections_profile_asks_first` and
`the_remove_confirm_footer_is_the_question_then_its_hints`; letting Ctrl-
or Alt-modified keys through to `y`/`n`/`Esc`, or handing every other key
on to the profile, fails `the_confirm_swallows_every_other_key`; keeping
the message target for someone who is no longer a connection fails
`removing_casey_turns_his_notification_into_a_profile_link` and
`a_removed_message_target_reads_enter_view`; letting `message` open a
removed connection's conversation fails
`a_removed_connection_cant_be_messaged_but_is_a_suggestion` and
`every_key_a_footer_names_does_something`; and dropping `x remove` from a
connection's footer fails 4, including
`profile_footers_name_only_what_works`.

Existing tests changed with removing connections, and only where it
forced them. `x` on a connection's profile used to do nothing, which
three app tests held: `c_on_a_suggestions_profile_connects_and_withdraws`
("on a connection's profile none of them do anything") now has `a` and
`c` do nothing and `x` open the confirm, changing nothing;
`accepting_on_a_profile_makes_them_first_degree` checks `a` and `c` after
accepting, not `x`; and `keys_on_a_profile_dont_act_on_the_tab_below`
leaves `x` out of its list. These three still passed unchanged, but only
because the confirm `x` opened swallowed the keys after it, so they no
longer said what they checked. A connection's profile footer gained
`x remove`, which changed the expected footers in
`profile_hints_and_labels`, `profile_footers_name_only_what_works` (whose
widest is now a connection with two posts, 72, not an invitation's 71;
the two removed rows are new), `new_message_footers_fit_80_columns` and
`a_started_conversation_tops_the_list_and_shows_its_message`, and took
`x` out of the "does nothing" lists of the four connection states in
`every_key_a_footer_names_does_something` (which also gained the confirm
and removed states). `every_hint_set_fits_80_columns` counts 33 sets
instead of 32: `every_state` gained Maren Holt's profile after removing
her (a new set) and Notifications on Casey Lindqvist's row after removing
him (the base set). The confirm itself isn't in `every_state`: its
footer is the question plus `hints`, which
`every_home_footer_fits_with_the_bar_open_and_closed` would compare with
`hints` alone, so it has tests of its own.

After removing connections, the binary was run in an 80×24 private tmux
session (`tmux -L wremove`): `v` showed Maren Holt's profile with
`enter open  m message  x remove  esc back  1-5 tabs  q quit`, `x` the
confirm capture in "Profile" (the screen above the footer unchanged), and
`q`, `j` and `2` left it exactly as it was. `y` showed `Maren Holt · 2nd`
with `+ Connect` and the toast `Connection removed`, then
`enter open  c connect  esc back  1-5 tabs  q quit`; `1` showed
`Connections 311` on the profile card, and `2` 311 on the "Manage my
network" card with her last under "People you may know" with
`+ Connect`. A 120×30 session gave the "Profile" capture again, identical
but for `x remove` in the footer, and after `q` `#{alternate_on}` was 0
and `#{cursor_flag}` 1. A second 80×24 session (`tmux -L wremove3`)
repeated `v`, `x`, `y` and a key on Maren Holt's profile with the same
screens, then `Esc`, `2` and seven `j` selected her row, last under
"People you may know" with `+ Connect` and `38 mutual`, under
`Connections 311`. `1`, three `j`, `v`, `x` and `y` removed Casey
Lindqvist (`Remove Casey Lindqvist as a connection?`, then `2nd` and
`+ Connect`); after `Esc`, `5` and four `j` his row's footer read
`j/k move  enter view  x delete  tab next  1-5 tabs  q quit`, and `Enter`
opened his profile with `enter open  c connect  esc back  1-5 tabs  q quit`,
not a thread. `4`, `Enter` on Maren Holt's conversation, a typed reply and
`Enter` put `Jordan Vale · now` and the reply at the bottom of her thread
and `You: Still happy to pair o…` on her row. After `q`,
`#{alternate_on}` was 0 and `#{cursor_flag}` 1.

For conversation actions, each break was caught and then restored. Not
shifting `open_chat` when a row above it is deleted fails 3
(`deleting_above_at_and_below_the_open_thread`,
`deleting_maren_with_ines_open_keeps_ines_open` and
`deleting_a_conversation_shows_what_is_left`); keeping `open_chat` on the
deleted row fails 4, including
`a_deleted_congratulations_conversation_gives_casey_an_empty_thread_again`;
not clamping `chat_sel` fails 3, including
`no_conversations_says_so_under_the_title`; letting Ctrl- or
Alt-modified keys through the shared `on_confirm_key` fails both
`the_confirm_swallows_every_other_key` and
`the_delete_confirm_swallows_every_other_key`; making `u` act on the
open thread instead of the row under the cursor fails
`u_marks_an_unread_conversation_read_without_opening_it`; deleting on
`x` with no confirm fails 10, including
`x_asks_before_deleting_a_conversation` and
`the_delete_confirm_footer_is_the_question_then_its_hints`; always
hinting `u unread` fails 3, including
`messaging_footers_name_only_what_works`; always hinting `j/k move` fails
3, including `every_key_the_messaging_footer_names_does_something`; and
not drawing `No conversations` fails
`no_conversations_says_so_under_the_title`.

Existing tests changed with conversation actions, and only where it
forced them: the Messaging list's footer lost `tab next` and gained
`u read  x delete`, which changed the expected seed footer in
`profile_hints_and_labels` and `new_message_footers_fit_80_columns` (and
its width there, 76 instead of 68). No test held `x` doing nothing on
Messaging, so none had to change for that. Both confirms then became one
field, `confirm: Option<Confirm>`, in place of `remove_confirm` (and a
second `delete_confirm` field), so the type can't hold two open
confirms, and the question moved from `ui::confirm_question` to
`Confirm::question`. That changed the remove confirm's tests
mechanically, and nothing else in them: `app.remove_confirm == Some(name)`
became `app.confirm == Some(Confirm::RemoveConnection(name))` (and
`None` stayed `None`) in `accepting_on_a_profile_makes_them_first_degree`,
`an_invitation_accepted_then_removed_is_a_suggestion`,
`c_on_a_suggestions_profile_connects_and_withdraws`,
`n_and_esc_close_the_confirm_and_change_nothing`,
`the_confirm_swallows_every_other_key`,
`x_does_nothing_where_there_is_no_connection_to_remove`,
`x_on_a_connections_profile_asks_first`,
`x_y_and_n_are_typed_in_every_text_box` and
`y_removes_the_connection_and_keeps_the_profile_open`, and
`confirm_question(name)` became `Confirm::RemoveConnection(name).question()`
in `every_remove_confirm_footer_fits_80_columns` and
`the_remove_confirm_renders_at_every_size` (which also checks the open
confirm with `matches!`). `every_hint_set_fits_80_columns`
still counts 33 sets: `every_state`'s Messaging state has the new seed
set in place of the old one. The delete confirm and the empty list
aren't in `every_state`, for the remove confirm's reason and to leave
that count alone; they have tests of their own.

After conversation actions, the binary was run in an 80×24 private tmux
session (`tmux -L wdelete`): `4`, `jj`, `Enter`, `Esc` and `kk` showed
the list with Ines Okonkwo's thread open and the footer
`j/k move  enter open  n new  u read  x delete  v profile  1-5 tabs  q quit`,
and `x` the confirm capture in "Messaging" (the screen above the footer
unchanged). `q`, `j` and `2` left it exactly as it was. `y` showed Ravi
Tenorio, Ines Okonkwo and Felix Abernathy, her thread still open,
`4 Messaging (1)` and `Conversation deleted`, then the footer with
`u unread`; `j` and `u` gave her row the `●` back, `(2)` and
`Marked as unread`. Three more `x` and `y` left `No conversations`, no
badge and `n new  1-5 tabs  q quit`, and `Enter` and `u` did nothing. In a
second session `n`, `ravi`, `Enter`, `Hi` and `Enter` from the empty list
put `Ravi Tenorio  now` / `You: Hi` back in the list with his thread
open. In a third, run from a shell (`tmux -L wdelete3`), `4`, `x` and
`n`, then `x` and `Esc`, changed nothing, and `x` and `y` deleted Maren
Holt's conversation; after `q` `stty -a` matched its output from before
launch, `#{alternate_on}` was 0 and `#{cursor_flag}` 1. After the two
confirms became one `confirm: Option<Confirm>`, the walk was repeated
with `cargo run` in an 80×24 session (`tmux -L wconvo`): `4`, `jj` and
`u` gave Ines Okonkwo the `●`, `(3)` and `Marked as unread`, and `u`
took them away with `Marked as read`; `x` asked
`Delete conversation with Ines Okonkwo?  y delete  n cancel` with every
row above the footer unchanged, `q`, `j`, `2`, `u`, `Tab` and `Enter`
left it as it was, and `n`, and `x` then `Esc`, each gave back the
screen from before `x` exactly. `Enter`, `Esc`, `x` and `y` deleted her
open conversation, with Felix Abernathy under the cursor and "Select a
conversation" on the right; three more `x` and `y` left
`No conversations` and `n new  1-5 tabs  q quit`, where `Enter`, `k`,
`v`, `u`, `x` and `y` changed nothing. `n`, `ines`, `Enter`, `Hi again`
and `Enter` opened her empty thread and then put her conversation first,
and `Esc` showed
`enter open  n new  u unread  x delete  v profile  1-5 tabs  q quit`.
After `q`, `#{alternate_on}` was 0 and `#{cursor_flag}` 1.

For the Messaging filters, eight existing tests had to change, each because
the feature changed what it checked, and only there:
`f_does_nothing_off_jobs` (its two Messaging-list routes went, since `f`
filters there now; a profile from Messaging took their place) and
`s_does_nothing_elsewhere_and_is_typed_in_text_boxes` (Messaging left its
list of tabs where `s` does nothing, since `s` stars there now); the
footer strings, and widths, in `messaging_footers_name_only_what_works`,
`new_message_footers_fit_80_columns` and `profile_hints_and_labels`;
`no_conversations_says_so_under_the_title` (the pill row above
`No conversations`, one row lower, and `f filter` in its footer);
`jobs_footers_name_only_what_works` (no longer asserts that Messaging's
footer lacks `filter`); and `a_started_conversation_tops_the_list_and_shows_its_message`,
through its helper `list_rows`, which now starts below the pill row
(its other caller, `an_empty_thread_shows_a_prompt_over_a_focused_reply_box`,
only checks what the rows contain, and is unchanged). `every_hint_set_fits_80_columns` still counts 33 sets:
`every_state`'s Messaging state has the new seed set in place of the old
one, and the filtered states have tests of their own. Each of these
breaks was caught and then restored: opening under Unread without
`keeping_chat_row` fails 4 tests (the seed example in `app.rs` and
`ui.rs`, `enter_under_unread_on_the_last_row_moves_the_cursor_up` and the
filter footers); a jump that keeps the filter fails 3
(`a_search_jump_shows_the_conversation_even_when_the_filter_hides_it`,
`the_new_message_picker_under_unread` and
`m_on_a_profile_and_the_casey_notification_under_a_filter`); a first
message that keeps the filter fails the last two of those; drawing no star
fails `a_starred_row_shows_a_star_before_its_age`; letting
`selected_chat` ignore the filter fails 7 (including the empty-list,
delete and seed-example tests); and clamping `chat_sel` by index on delete
fails `deleting_under_a_filter_keeps_the_row_and_the_open_thread`.

After the Messaging filters, the binary was run in an 80×24 private tmux
session (`tmux -L wfilt`): `4` and `f` showed Maren Holt and Ravi Tenorio
under ` Messaging · Unread (2) ` with
`j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`,
and `Enter` the capture in "Messaging". `Esc` and `Enter` left
` Messaging · Unread (0) `, `No unread conversations`, Ravi's thread on the
right, no Messaging badge and `n new  f filter  1-5 tabs  q quit`; `f`
gave ` Messaging · Starred (0) ` and `No starred conversations`, and `f`
the four rows under ` Messaging `. `jj` and `s` put `★ 1d` on Ines
Okonkwo's row with the toast `Starred`, and the next keys the footer with
`u unread  s unstar`. `q` quit cleanly. The New message, empty thread and
delete confirm captures in "Messaging" were then taken again (`tmux -L
wfilt2`) and differ from the old ones only by the pill row.

For undo, each break was caught and then restored: not setting
`open_chat` back fails 4 tests (including
`a_conversation_deleted_under_a_filter_comes_back_under_the_cursor` and
`an_undone_conversation_and_connection_show_again`); leaving the
appended suggestion fails 5 (including
`z_makes_a_removed_connection_a_connection_again` and
`undoing_a_removal_keeps_the_my_network_selection_on_its_row`); not
setting `notif_sel` back fails
`z_puts_a_deleted_notification_back_where_it_was`; not selecting the
restored comment fails 5, including
`z_puts_a_deleted_comment_back_where_it_was`; drawing no `z undo` fails
3, `a_deletions_toast_is_followed_by_z_undo`,
`the_undo_offer_renders_at_every_size` and
`notifications_show_what_is_left_after_a_delete`; and undoing on Ctrl-`z` or
Alt-`z` fails `any_other_key_ends_the_offer`. Setting `chat_sel` to the
restored row instead of its saved value fails nothing, and is the same
thing: `y` deletes the conversation under the cursor, which the confirm
kept there.

Existing tests changed with undo, and only where it forced them: one.
`notifications_show_what_is_left_after_a_delete` asserted the footer
after `x` was exactly `Notification deleted`; it is now
`Notification deleted  z undo`, the offer this feature adds. Every other
test that looks at a deletion's toast reads `app.status`, which is
unchanged, or checks that the footer starts with or contains it.
`every_hint_set_fits_80_columns` still counts 33 sets: the offers aren't
in `every_state`, since their footer is a toast and `z undo`, not a hint
set, and they have tests of their own.

After undo, `cargo build`'s binary was run in 80×24 panes on a private
tmux server, one session per walk (`tmux -L wundo new-session -d -x 80
-y 24`, keys sent with `send-keys`, screens read with `capture-pane -p`):

- `4`, `jj`, `Enter`, `Esc`, `kk`, `x` and `y` gave the capture under
  "Delete conversation" in "Messaging", identical row for row, with
  `Conversation deleted  z undo`; `z` put Maren Holt back under the
  cursor with `4 Messaging (2)`, Ines Okonkwo's thread still open and
  `Conversation restored`, and `w` brought back
  `j/k move  enter open  n new  u read  s star  x delete  f filter  q quit`.
- `5`, `j` and `x` took `Your post on terminal layouts passed 1,000
  impressions` out of the second row, with
  `Notification deleted  z undo`; `z` put it back there, selected, with
  its `●`, and `Notification restored`.
- `Enter`, `c`, `Posted by mistake` and `Enter` on Maren Holt's post, then
  `x`, left Hana Sorensen's comment selected and
  `Comment deleted  z undo` (and `342 reactions · 3 comments`, seen after
  `kk` in a second session); `z` gave `┃ Jordan Vale · now` /
  `┃ Posted by mistake` selected again and `Comment restored`, and `kkk`
  scrolled up to `342 reactions · 4 comments`, which the feed card also
  read after `Esc`.
- `v` on Maren Holt's post, `x` and `y` gave `Maren Holt · 2nd` with
  `+ Connect` and `Connection removed  z undo`; `z` gave
  `Maren Holt · 1st` with ` Message ` and `Connection restored`, and one
  more key `enter open  m message  x remove  esc back  1-5 tabs  q quit`.
  `Esc` showed `Connections      312`, and `2` "People you may know" with
  the four seed suggestions and not her.
- `5`, `x`, `j` and `z`: after `j` the footer was
  `j/k move  enter view  x delete  tab next  1-5 tabs  q quit`, with no
  `z undo`, and `z` changed nothing: four notifications, no toast.

The server was then stopped with `tmux -L wundo kill-server`.

## Ideas

Mouse support.
