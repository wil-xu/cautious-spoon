use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::Constraint;
use ratatui::layout::Layout;
use ratatui::layout::Position;
use ratatui::layout::Rect;
use ratatui::layout::Size;
use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Style;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Block;
use ratatui::widgets::BorderType;
use ratatui::widgets::Clear;
use ratatui::widgets::Padding;
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::app::Card;
use crate::app::ChatFilter;
use crate::app::JobFilter;
use crate::app::ListFilter;
use crate::app::Mode;
use crate::app::NetworkItem;
use crate::app::NewMessagePicker;
use crate::app::ProfileAction;
use crate::app::ProfilePage;
use crate::app::Search;
use crate::app::SearchHit;
use crate::app::SendPicker;
use crate::app::Tab;
use crate::app::TextField;
use crate::app::first_line;
use crate::app::search_needle;
use crate::data::Job;
use crate::data::Post;
use crate::data::Reaction;
use crate::data::Target;

const BLUE: Color = Color::Rgb(10, 102, 194);
const LIGHT_BLUE: Color = Color::Rgb(112, 181, 249);
const RED: Color = Color::Rgb(204, 16, 22);
const GREEN: Color = Color::Rgb(87, 166, 74);
const DIM: Color = Color::Rgb(140, 140, 140);
const BORDER: Color = Color::Rgb(66, 66, 66);
const HIGHLIGHT_BG: Color = Color::Rgb(29, 40, 54);

const PROFILE_WIDTH: u16 = 24;
const SIDEBAR_WIDTH: u16 = 30;
/// The Home sidebar shows at this terminal width or more.
const SIDEBAR_MIN_WIDTH: u16 = 100;
/// The Home profile card shows at this terminal width or more.
const PROFILE_MIN_WIDTH: u16 = 80;
const CARD_BODY_LINES: usize = 3;
const MESSAGING_LIST_WIDTH: u16 = 34;
const JOB_DETAILS: &str = " Job details ";
/// On the details card's top and bottom border while lines are hidden there.
const MORE_ABOVE: &str = " ↑ more ";
const MORE_BELOW: &str = " ↓ more ";

/// `now`, `3h`, `2d` or `1w`, as LinkedIn shows on a card.
fn age(hours: u32) -> String {
    match hours {
        0 => "now".to_owned(),
        1..24 => format!("{hours}h"),
        24..168 => format!("{}d", hours / 24),
        _ => format!("{}w", hours / 168),
    }
}

/// `1,204`.
fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// `1 reaction`, `1,204 reactions`.
fn count(n: u32, noun: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    format!("{} {noun}{s}", thousands(n))
}

/// Display width in terminal columns. Typed text can hold characters such as
/// `日` that take two columns, so every measurement here uses this rather than
/// the `char` count.
fn width_of(text: &str) -> usize {
    Span::raw(text).width()
}

/// The longest start of `text` that fits in `width` columns.
fn head(text: &str, width: usize) -> &str {
    let mut end = 0;
    for (i, ch) in text.char_indices() {
        let next = i + ch.len_utf8();
        if width_of(&text[..next]) > width {
            break;
        }
        end = next;
    }
    &text[..end]
}

/// The longest end of `text` that fits in `width` columns.
fn tail(text: &str, width: usize) -> &str {
    let mut start = text.len();
    for (i, _) in text.char_indices().rev() {
        if width_of(&text[i..]) > width {
            break;
        }
        start = i;
    }
    &text[start..]
}

/// The part of a one-line box's text to show, as the text before the cursor
/// and the text after it, in `width` columns (the cursor's own column is
/// extra). Stateless: it depends only on the text, the cursor and the width.
/// It is the end of the text (`tail`) while that shows at least a third of
/// the width before the cursor, or all of the text. Otherwise the cursor sits
/// a third of the way in (or nearer the left edge, close to the start of the
/// text) and the text after it fills the rest. So with the cursor at the end
/// the box shows exactly what `tail` shows, with it at the start it shows the
/// start, and moving the cursor never jumps the text: going left from the
/// end, the cursor walks to a third of the way in, then the text scrolls
/// under it.
fn around_cursor(text: &str, cursor: usize, width: usize) -> (&str, &str) {
    let end = tail(text, width);
    let start = text.len() - end.len();
    let context = width / 3;
    if cursor >= start && (start == 0 || width_of(&text[start..cursor]) >= context) {
        return (&text[start..cursor], &text[cursor..]);
    }
    let before = tail(&text[..cursor], context);
    let after = head(&text[cursor..], width.saturating_sub(width_of(before)));
    (before, after)
}

/// A one-line box's text in `width` columns plus the cursor's: the part
/// `around_cursor` picks, with the `▏` between the text before and after the
/// cursor, all in `style` but the cursor.
fn text_with_cursor(field: &TextField, width: usize, style: Style) -> Vec<Span<'static>> {
    let (before, after) = around_cursor(field.text(), field.cursor(), width);
    vec![
        Span::styled(before.to_owned(), style),
        Span::styled("▏", Style::new().fg(LIGHT_BLUE)),
        Span::styled(after.to_owned(), style),
    ]
}

/// Splits typed text into rows of at most `width` columns, keeping every
/// space, so a text box shows exactly what was typed. A character wider than
/// `width` gets a row of its own.
fn hard_wrap(text: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut rest = text;
    loop {
        let mut row = head(rest, width);
        if row.is_empty() {
            // Always make progress, even when one character doesn't fit.
            row = rest.char_indices().nth(1).map_or(rest, |(i, _)| &rest[..i]);
        }
        rows.push(row.to_owned());
        rest = &rest[row.len()..];
        if rest.is_empty() {
            return rows;
        }
    }
}

/// Greedy word wrap by display width. Words wider than `width` are
/// hard-split, and newlines start a new line.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    text.split('\n')
        .flat_map(|para| {
            let mut lines = Vec::new();
            let mut cur = String::new();
            for word in para.split_whitespace() {
                let mut pieces = hard_wrap(word, width);
                let word = pieces.pop().expect("hard_wrap returns at least one row");
                for piece in pieces {
                    if !cur.is_empty() {
                        lines.push(std::mem::take(&mut cur));
                    }
                    lines.push(piece);
                }
                let needed = width_of(&cur) + usize::from(!cur.is_empty()) + width_of(&word);
                if needed > width && !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(&word);
            }
            lines.push(cur);
            lines
        })
        .collect()
}

/// `text` cut to `width` columns, ending in `…` when cut.
fn truncate(text: &str, width: usize) -> String {
    if width_of(text) <= width {
        return text.to_owned();
    }
    format!("{}…", head(text, width.saturating_sub(1)))
}

/// `left` and `right` on one line of `width` columns, with the gap between.
fn spread(left: Vec<Span<'static>>, right: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let used: usize = left.iter().chain(&right).map(Span::width).sum();
    let gap = Span::raw(" ".repeat(width.saturating_sub(used).max(1)));
    Line::from(
        left.into_iter()
            .chain([gap])
            .chain(right)
            .collect::<Vec<_>>(),
    )
}

fn stat_line(label: &'static str, value: usize, width: usize) -> Line<'static> {
    spread(
        vec![Span::styled(label, Style::new().fg(DIM))],
        vec![Span::styled(
            value.to_string(),
            Style::new().fg(LIGHT_BLUE).bold(),
        )],
        width,
    )
}

fn card(title: &str, selected: bool) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if selected { LIGHT_BLUE } else { BORDER })
        .title(Span::styled(title, Style::new().bold()))
        .padding(Padding::horizontal(1))
}

fn usize_of(n: u16) -> usize {
    usize::from(n)
}

fn u16_of(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

/// The first item to draw so that the selected item fits in `rows`, starting
/// from the top: the list only scrolls once the selection would fall off the
/// bottom.
fn first_visible(heights: &[usize], selected: usize, rows: usize) -> usize {
    let Some(last) = heights.len().checked_sub(1) else {
        return 0;
    };
    let selected = selected.min(last);
    let mut first = 0;
    while first < selected && heights[first..=selected].iter().sum::<usize>() > rows {
        first += 1;
    }
    first
}

/// Draws items of one or more lines each, top to bottom. The selected item
/// gets a blue bar and a highlighted background.
fn render_list(
    frame: &mut Frame,
    area: Rect,
    items: Vec<Vec<Line<'static>>>,
    selected: Option<usize>,
) {
    let heights: Vec<usize> = items.iter().map(Vec::len).collect();
    let first = selected.map_or(0, |s| first_visible(&heights, s, usize_of(area.height)));
    let mut y = area.y;
    for (i, lines) in items.into_iter().enumerate().skip(first) {
        if y >= area.bottom() {
            break;
        }
        let h = u16_of(lines.len()).min(area.bottom() - y);
        let is_selected = selected == Some(i);
        let bar = Span::styled(if is_selected { "▌" } else { " " }, Style::new().fg(BLUE));
        let lines: Vec<Line> = lines
            .into_iter()
            .map(|line| {
                let mut spans = vec![bar.clone()];
                spans.extend(line.spans);
                Line::from(spans)
            })
            .collect();
        let bg = if is_selected {
            HIGHLIGHT_BG
        } else {
            Color::Reset
        };
        frame.render_widget(
            Paragraph::new(lines).bg(bg),
            Rect::new(area.x, y, area.width, h),
        );
        y += h;
    }
}

/// The header, body and footer of a screen of size `area`.
fn screen_areas(area: Rect) -> [Rect; 3] {
    Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area)
}

pub(crate) fn draw(frame: &mut Frame, app: &App) {
    let [header, body, footer] = screen_areas(frame.area());

    render_header(frame, app, header);
    render_footer(frame, app, footer);
    match (&app.profile_page, app.tab) {
        // A profile replaces the body, whichever tab it was opened from.
        (Some(page), _) => render_profile_page(frame, app, page, body),
        (None, Tab::Home) => render_home(frame, app, body),
        (None, Tab::Network) => render_network(frame, app, body),
        (None, Tab::Jobs) => render_jobs(frame, app, body),
        (None, Tab::Messaging) => render_messaging(frame, app, body),
        (None, Tab::Notifications) => render_notifications(frame, app, body),
    }
    if app.mode == Mode::Composer {
        render_composer(frame, app, body);
    }
    if let Some(search) = &app.search {
        render_search(frame, app, search, body);
    }
    if let Some(picker) = &app.send {
        render_send(frame, app, picker, body);
    }
    if let Some(picker) = &app.new_message {
        render_new_message(frame, app, picker, body);
    }
}

/// How much of each tab label fits in the header. The header tries them in
/// this order, after first dropping the search box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabStyle {
    /// `2 My Network (3)`.
    Full,
    /// `2 Network (3)`.
    Short,
    /// `2 (3)`, except the active tab, which keeps its short label.
    Numbers,
    /// `2 (3)` for every tab, one space apart.
    Bare,
}

impl TabStyle {
    const ALL: [TabStyle; 4] = [
        TabStyle::Full,
        TabStyle::Short,
        TabStyle::Numbers,
        TabStyle::Bare,
    ];
}

fn short_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Home => "Home",
        Tab::Network => "Network",
        Tab::Jobs => "Jobs",
        Tab::Messaging => "Msgs",
        Tab::Notifications => "Notifs",
    }
}

/// `4 Messaging (2)`, or `4 Messaging` when there's nothing unread, with the
/// label shortened or dropped for narrow headers.
fn tab_label(app: &App, tab: Tab, style: TabStyle) -> (String, Option<String>) {
    let n = Tab::ALL
        .iter()
        .position(|&t| t == tab)
        .expect("every tab is listed in Tab::ALL")
        + 1;
    let badge = match app.badge(tab) {
        0 => None,
        b => Some(format!(" ({b})")),
    };
    let label = match style {
        TabStyle::Full => format!("{n} {}", tab.label()),
        TabStyle::Short => format!("{n} {}", short_label(tab)),
        TabStyle::Numbers if tab == app.tab => format!("{n} {}", short_label(tab)),
        TabStyle::Numbers | TabStyle::Bare => n.to_string(),
    };
    (label, badge)
}

fn tabs_line(app: &App, style: TabStyle) -> Line<'static> {
    let gap = if style == TabStyle::Bare { " " } else { "  " };
    let mut spans = Vec::new();
    for (i, &tab) in Tab::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(gap));
        }
        let (label, badge) = tab_label(app, tab, style);
        let style = if tab == app.tab {
            Style::new()
                .fg(Color::White)
                .bold()
                .add_modifier(Modifier::UNDERLINED)
        } else {
            Style::new().fg(DIM)
        };
        spans.push(Span::styled(label, style));
        if let Some(badge) = badge {
            spans.push(Span::styled(badge, Style::new().fg(RED).bold()));
        }
    }
    Line::from(spans)
}

const LOGO_WIDTH: u16 = 4;
const SEARCH_MIN_WIDTH: u16 = 10;
const HEADER_GAP: u16 = 2;

/// Whether the search box shows, and the tab labels, for a header whose
/// inside is `width` columns: the search box goes first, then the labels
/// shorten. The logo always stays.
fn header_fit(app: &App, width: u16) -> (bool, Line<'static>) {
    for style in TabStyle::ALL {
        let tabs = tabs_line(app, style);
        let needed = LOGO_WIDTH + HEADER_GAP + u16_of(tabs.width());
        if style == TabStyle::Full && needed + HEADER_GAP + SEARCH_MIN_WIDTH <= width {
            return (true, tabs);
        }
        if needed <= width {
            return (false, tabs);
        }
    }
    (false, tabs_line(app, TabStyle::Bare))
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(BORDER);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let (show_search, tabs) = header_fit(app, inner.width);
    let [logo, rest] = Layout::horizontal([Constraint::Length(LOGO_WIDTH), Constraint::Fill(1)])
        .spacing(HEADER_GAP)
        .areas(inner);
    frame.render_widget(
        Span::styled(" in ", Style::new().fg(Color::White).bg(BLUE).bold()),
        logo,
    );

    let tabs_width = u16_of(tabs.width());
    if show_search {
        let [search, tabs_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(tabs_width)])
                .spacing(HEADER_GAP)
                .areas(rest);
        let text = match &app.search {
            // Two columns of padding and the icon, then the cursor.
            Some(s) => [Span::styled(" ⌕ ", Style::new().fg(LIGHT_BLUE))]
                .into_iter()
                .chain(text_with_cursor(
                    &s.query,
                    usize_of(search.width).saturating_sub(4),
                    Style::new().fg(Color::White),
                ))
                .collect(),
            None => vec![
                Span::styled(" ⌕ ", Style::new().fg(DIM)),
                Span::styled("Search", Style::new().fg(DIM)),
            ],
        };
        frame.render_widget(Paragraph::new(Line::from(text)).bg(HIGHLIGHT_BG), search);
        frame.render_widget(tabs, tabs_area);
    } else if tabs_width <= rest.width {
        frame.render_widget(tabs.right_aligned(), rest);
    } else {
        // Too narrow for even the bare tabs: keep the first ones visible.
        frame.render_widget(tabs, rest);
    }
}

/// Key hints for the current tab and mode. Each set fits on one line at 80
/// columns. The post view's and a profile's name only the keys that do
/// something in the current state.
fn hints(app: &App) -> Vec<(&'static str, &'static str)> {
    if let Some(search) = &app.search {
        return text_box_hints(
            &search.query,
            [
                ("type", "search"),
                ("↑/↓", "move"),
                ("enter", "open"),
                ("esc", "close"),
            ],
        );
    }
    if let Some(picker) = &app.send {
        return text_box_hints(
            &picker.query,
            [
                ("type", "filter"),
                ("↑/↓", "move"),
                ("enter", "send"),
                ("esc", "cancel"),
            ],
        );
    }
    if let Some(picker) = &app.new_message {
        return text_box_hints(
            &picker.query,
            [
                ("type", "filter"),
                ("↑/↓", "move"),
                ("enter", "open"),
                ("esc", "cancel"),
            ],
        );
    }
    if app.reaction_bar.is_some() {
        return vec![("←/→", "choose"), ("enter", "react"), ("esc", "cancel")];
    }
    if let Some(confirm) = app.confirm {
        // After the question, which `render_footer` draws.
        return vec![("y", confirm.yes()), ("n", "cancel")];
    }
    if let Some(page) = &app.profile_page {
        return profile_hints(app, page);
    }
    match (app.tab, app.mode) {
        (_, Mode::Composer) => text_box_hints(
            &app.draft,
            [
                ("type", "write"),
                ("backspace", "delete"),
                ("enter", "publish"),
                ("esc", "discard"),
            ],
        ),
        (_, Mode::Reply) => text_box_hints(
            &app.reply,
            [
                ("type", "write"),
                ("backspace", "delete"),
                ("enter", "send"),
                ("esc", "back to list"),
            ],
        ),
        (_, Mode::CommentBox { .. }) => text_box_hints(
            &app.comment_draft,
            [
                ("type", "write"),
                ("backspace", "delete"),
                ("enter", "post"),
                ("esc", "cancel"),
            ],
        ),
        (_, Mode::PostDetail { comment }) => post_view_hints(app, comment),
        // `1-5 tabs` made room for `v profile`, as `tab next` did for
        // `r repost`, and `p post` for `L react`: the "Start a post (press
        // p)" box above the feed already names `p`. All three keys still
        // work.
        (Tab::Home, Mode::Browse) => vec![
            ("j/k", "move"),
            ("l", "like"),
            ("L", "react"),
            ("enter", "open"),
            ("r", "repost"),
            ("s", "send"),
            ("v", "profile"),
            ("q", "quit"),
        ],
        (Tab::Network, Mode::Browse) => vec![
            ("j/k", "move"),
            ("a", "accept"),
            ("x", "ignore"),
            ("c", "connect"),
            ("v", "profile"),
            ("tab", "next"),
            ("1-5", "tabs"),
            ("q", "quit"),
        ],
        // `f filter` took `tab next`'s place; see `jobs_hints`.
        (Tab::Jobs, Mode::Browse) => jobs_hints(app),
        // `u` and `x` took `tab next`'s place, and `s` and `f` took
        // `1-5 tabs`' and `v profile`'s; see `messaging_hints`.
        (Tab::Messaging, Mode::Browse) => messaging_hints(app),
        (Tab::Notifications, Mode::Browse) => notifications_hints(app),
    }
}

/// The Messaging list's hints, from the filtered list and the conversation
/// under the cursor, in the order
/// `j/k move  enter open  n new  u <verb>  s <verb>  x delete  f filter  q quit`.
/// `u` says what it will do to the conversation under the cursor, `u read`
/// on an unread one and `u unread` on a read one, and `s` likewise, `s star`
/// or `s unstar`. `n new` stays right after `enter open`, the two ways to
/// open a thread; `u`, `s` and `x`, which act on the row, follow; then
/// `f filter`, which acts on the list. To make room for `s` and `f` (with
/// them the old set would be 98 columns), the list dropped `1-5 tabs` and
/// `v profile`, as Home dropped `1-5 tabs` for `v profile`: the header shows
/// the tab numbers, and `v` is the profile key everywhere, named on Home,
/// the post view and My Network. Both still work. `j/k move` needs two shown
/// conversations, as on Notifications. With none shown, only
/// `n new  f filter  1-5 tabs  q quit` is left, since `Enter`, `j`, `k`, `u`,
/// `s`, `x` and `v` do nothing there, and there is room for `1-5 tabs`.
fn messaging_hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let mut hints = Vec::new();
    if app.shown_chats().len() >= 2 {
        hints.push(("j/k", "move"));
    }
    match app.selected_chat().map(|i| &app.conversations[i]) {
        Some(chat) => hints.extend([
            ("enter", "open"),
            ("n", "new"),
            ("u", if chat.unread { "read" } else { "unread" }),
            ("s", if chat.starred { "unstar" } else { "star" }),
            ("x", "delete"),
            ("f", "filter"),
            ("q", "quit"),
        ]),
        None => hints.extend([
            ("n", "new"),
            ("f", "filter"),
            ("1-5", "tabs"),
            ("q", "quit"),
        ]),
    }
    hints
}

/// The Notifications hints, from the list and the selected notification:
/// `j/k move` only with two or more to move between, `enter view` or
/// `enter message` by what the selected one is about (none when it is about
/// nothing), and `x delete` only with one to delete. With none left it is
/// just `tab next  1-5 tabs  q quit`.
fn notifications_hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let count = app.notifications.len();
    let mut hints = Vec::new();
    if count >= 2 {
        hints.push(("j/k", "move"));
    }
    match app.notification_target() {
        Some(Target::Profile(_)) => hints.push(("enter", "view")),
        Some(Target::Message { .. }) => hints.push(("enter", "message")),
        None => {}
    }
    if count >= 1 {
        hints.push(("x", "delete"));
    }
    hints.extend([("tab", "next"), ("1-5", "tabs"), ("q", "quit")]);
    hints
}

/// The Jobs hints, from the filtered list and the screen. `f filter` took
/// `tab next`'s place: with it the full set would be 82 columns. `Tab` still
/// works, as it does on Home, `1-5 tabs` names the numbers the header shows,
/// and every other tab's footer still says `tab next`. Dropping `q quit` or
/// cutting `e easy apply` short would have saved too little, and `J/K scroll`
/// is the only cue that the details scroll. `j/k move` needs two shown jobs,
/// as `j/k comments` needs two comments. `J/K scroll` needs the selected
/// job's details to overflow the card on this screen (`job_scroll_max`, which
/// the event loop sets before every frame): at 80×24 every seed job fits, and
/// `J` and `K` do nothing. An empty list leaves only
/// `f filter  1-5 tabs  q quit`, since `s`, `e`, `j`, `k`, `J` and `K` do
/// nothing there.
fn jobs_hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let shown = app.shown_jobs().len();
    let mut hints = Vec::new();
    if shown >= 2 {
        hints.push(("j/k", "move"));
    }
    if shown >= 1 {
        hints.extend([("s", "save"), ("e", "easy apply")]);
    }
    hints.extend([("f", "filter"), ("1-5", "tabs"), ("q", "quit")]);
    if app.selected_job().is_some() && app.job_scroll_max > 0 {
        // Last, so every footer narrower than the full set reads as the
        // set without it.
        hints.push(("J/K", "scroll"));
    }
    hints
}

/// A text box's hints: `base`, then `←/→ cursor` once the box holds text,
/// since in an empty box the arrows have nowhere to go. It says `cursor`, not
/// `move`, because search and the two pickers already use `↑/↓ move` for the
/// results. It goes last, so a footer too narrow for it reads as it did
/// before the cursor could move.
fn text_box_hints(
    field: &TextField,
    base: [(&'static str, &'static str); 4],
) -> Vec<(&'static str, &'static str)> {
    let mut hints = base.to_vec();
    if !field.is_empty() {
        hints.push(("←/→", "cursor"));
    }
    hints
}

/// The post view's hints. `j/k comments` only when there are comments to
/// move between, and `x delete` only when the selected comment is yours, in
/// place of `r repost`: the footer has room for one of them next to
/// `v profile`, and Repost is still spelled out on the card's action row.
/// `L react` took `c comment`'s place, since the "Add a comment" box under
/// the comments already says `Press c to comment`. `c` still works.
fn post_view_hints(app: &App, comment: usize) -> Vec<(&'static str, &'static str)> {
    let comments = app.selected_post().map_or(0, |p| p.comments.len());
    let mut hints = Vec::new();
    if comments >= 2 {
        hints.push(("j/k", "comments"));
    }
    hints.extend([("l", "like"), ("L", "react")]);
    hints.push(if app.is_yours(comment) {
        ("x", "delete")
    } else {
        ("r", "repost")
    });
    hints.extend([
        ("s", "send"),
        ("v", "profile"),
        ("esc", "back"),
        ("q", "quit"),
    ]);
    hints
}

/// A profile's hints: `j/k posts` only with posts to move between, `enter
/// open` only with a post to open, then just the action its top card offers,
/// with `x remove` after `m message` for a connection.
fn profile_hints(app: &App, page: &ProfilePage) -> Vec<(&'static str, &'static str)> {
    let posts = app.activity(page.name).len();
    let mut hints = Vec::new();
    if posts >= 2 {
        hints.push(("j/k", "posts"));
    }
    if posts >= 1 {
        hints.push(("enter", "open"));
    }
    match app.profile_action(page.name) {
        Some(ProfileAction::Invitation(_)) => hints.extend([("a", "accept"), ("x", "ignore")]),
        Some(ProfileAction::Suggestion(i)) if app.suggestions[i].pending => {
            hints.push(("c", "withdraw"));
        }
        Some(ProfileAction::Suggestion(_)) => hints.push(("c", "connect")),
        Some(ProfileAction::Message(_) | ProfileAction::NewMessage) => {
            hints.extend([("m", "message"), ("x", "remove")]);
        }
        None => {}
    }
    hints.extend([("esc", "back"), ("1-5", "tabs"), ("q", "quit")]);
    hints
}

/// What follows a toast: `z undo` after a deletion's, while `z` would undo
/// it, and nothing after any other.
fn undo_hints(app: &App) -> Vec<(&'static str, &'static str)> {
    if app.undo.is_some() {
        vec![("z", "undo")]
    } else {
        Vec::new()
    }
}

fn hints_line(hints: &[(&'static str, &'static str)]) -> Line<'static> {
    let spans: Vec<Span> = hints
        .iter()
        .flat_map(|&(key, what)| {
            [
                Span::styled(format!(" {key} "), Style::new().fg(LIGHT_BLUE).bold()),
                Span::styled(format!("{what} "), Style::new().fg(DIM)),
            ]
        })
        .collect();
    Line::from(spans)
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let toast = |text: &str| {
        Span::styled(
            format!(" {text} "),
            Style::new().fg(Color::White).bg(BLUE).bold(),
        )
    };
    // An open confirm's question goes first, in the toast style, then its
    // hints (`Confirm::question`, `hints`). A deletion's toast is followed
    // the same way by `z undo` while the offer stands (`App::undo`), which
    // is exactly as long as the toast shows.
    let line = match (app.status, app.confirm) {
        (Some(status), _) => {
            let mut spans = vec![toast(status)];
            spans.extend(hints_line(&undo_hints(app)).spans);
            Line::from(spans)
        }
        (None, Some(confirm)) => {
            let mut spans = vec![toast(&confirm.question())];
            spans.extend(hints_line(&hints(app)).spans);
            Line::from(spans)
        }
        (None, None) => hints_line(&hints(app)),
    };
    frame.render_widget(line, area);
}

// ---------------------------------------------------------------- Home

/// Home's profile card, center column and sidebar. A column that doesn't fit
/// is zero wide.
fn home_columns(area: Rect) -> [Rect; 3] {
    let show_profile = area.width >= PROFILE_MIN_WIDTH;
    let show_sidebar = area.width >= SIDEBAR_MIN_WIDTH;
    Layout::horizontal([
        Constraint::Length(if show_profile { PROFILE_WIDTH } else { 0 }),
        Constraint::Min(0),
        Constraint::Length(if show_sidebar { SIDEBAR_WIDTH } else { 0 }),
    ])
    .areas(area)
}

fn render_home(frame: &mut Frame, app: &App, area: Rect) {
    let [left, center, right] = home_columns(area);
    if left.width > 0 {
        render_profile(frame, app, left);
    }
    if right.width > 0 {
        render_news(frame, app, right);
    }
    match app.mode {
        Mode::PostDetail { comment } | Mode::CommentBox { comment } => {
            render_post_detail(frame, app, center, comment);
        }
        Mode::Browse | Mode::Composer | Mode::Reply => render_feed(frame, app, center),
    }
}

fn render_profile(frame: &mut Frame, app: &App, area: Rect) {
    let block = card(" You ", false);
    let width = usize_of(block.inner(area).width);
    let mut lines = vec![Line::styled(
        app.profile.name,
        Style::new().fg(Color::White).bold(),
    )];
    lines.extend(
        wrap(app.profile.headline, width)
            .into_iter()
            .map(|l| Line::styled(l, Style::new().fg(DIM))),
    );
    lines.push(Line::raw(""));
    lines.push(stat_line(
        "Connections",
        usize::try_from(app.profile.connections).unwrap_or(usize::MAX),
        width,
    ));
    lines.push(stat_line("Saved jobs", app.saved_jobs(), width));

    let height = u16_of(lines.len() + 2).min(area.height);
    frame.render_widget(Paragraph::new(lines).block(block), Rect { height, ..area });
}

fn render_news(frame: &mut Frame, app: &App, area: Rect) {
    let block = card(" WorkedIn News ", false);
    let width = usize_of(block.inner(area).width);
    let mut lines = vec![Line::styled("Top stories", Style::new().fg(DIM).bold())];
    for item in &app.news {
        for (i, l) in wrap(item.title, width.saturating_sub(2))
            .into_iter()
            .enumerate()
        {
            let bullet = if i == 0 { "· " } else { "  " };
            lines.push(Line::from(vec![
                Span::styled(bullet, Style::new().fg(LIGHT_BLUE)),
                Span::styled(l, Style::new().fg(Color::White).bold()),
            ]));
        }
        lines.push(Line::styled(
            format!(
                "  {} ago · {} readers",
                age(item.hours_ago),
                thousands(item.readers)
            ),
            Style::new().fg(DIM),
        ));
    }
    let height = u16_of(lines.len() + 2).min(area.height);
    frame.render_widget(Paragraph::new(lines).block(block), Rect { height, ..area });
}

fn author_line(author: &'static str, hours_ago: u32, width: usize) -> Line<'static> {
    let when = format!(" · {}", age(hours_ago));
    let name = truncate(author, width.saturating_sub(width_of(&when)));
    Line::from(vec![
        Span::styled(name, Style::new().fg(Color::White).bold()),
        Span::styled(when, Style::new().fg(DIM)),
    ])
}

/// `Jordan Vale reposted this · now`, dim, over a repost card. When it doesn't
/// fit, the name is cut like the author line's, as long as one column of it
/// shows. Narrower than that, the line keeps the whole words that fit and
/// ends in `…`, so it never stops partway through a word.
fn reposted_line(name: &'static str, width: usize) -> Line<'static> {
    let rest = format!(" reposted this · {}", age(0));
    let line = format!("{name}{rest}");
    let text = if width_of(&line) <= width {
        line
    } else if width >= width_of(&rest) + 2 {
        // One column of the name and its `…`, then all of the rest.
        format!("{}{rest}", truncate(name, width - width_of(&rest)))
    } else {
        // The longest run of whole words that leaves room for the `…`, not
        // counting a lone `·`. Without even the first word, cut it instead.
        line.match_indices(' ')
            .map(|(i, _)| &line[..i])
            .rfind(|words| !words.ends_with('·') && width_of(words) < width)
            .map_or_else(|| truncate(name, width), |words| format!("{words}…"))
    };
    Line::styled(text, Style::new().fg(DIM))
}

/// `342 reactions · 3 comments`.
fn counts_text(post: &Post) -> String {
    let comments = u32::try_from(post.comments.len()).unwrap_or(u32::MAX);
    format!(
        "{} · {}",
        count(post.reactions, "reaction"),
        count(comments, "comment")
    )
}

fn counts_line(post: &Post) -> Line<'static> {
    Line::styled(counts_text(post), Style::new().fg(DIM))
}

/// The color your reaction is drawn in, on the action row and in the
/// reaction bar.
fn reaction_color(reaction: Reaction) -> Color {
    match reaction {
        Reaction::Like => LIGHT_BLUE,
        Reaction::Celebrate => GREEN,
        Reaction::Support => Color::Magenta,
        Reaction::Love => RED,
        Reaction::Insightful => Color::Yellow,
        Reaction::Funny => Color::Cyan,
    }
}

/// `Like  Comment  Repost  Send`, where Like becomes your reaction (`Liked`,
/// `Celebrate`, …) bold in its color, and Repost becomes `Reposted`, bold
/// light blue.
fn actions_line(post: &Post, reposted: bool) -> Line<'static> {
    let rest = Style::new().fg(Color::Gray);
    let done = Style::new().fg(LIGHT_BLUE).bold();
    let like = match post.reaction {
        Some(r) => Span::styled(r.label(), Style::new().fg(reaction_color(r)).bold()),
        None => Span::styled("Like", rest),
    };
    let repost = if reposted {
        Span::styled("Reposted", done)
    } else {
        Span::styled("Repost", rest)
    };
    Line::from(vec![
        like,
        Span::styled("  Comment  ", rest),
        repost,
        Span::styled("  Send", rest),
    ])
}

/// Columns between two names in the reaction bar.
const REACTION_GAP: &str = "  ";
/// Stands for the names a narrow reaction bar leaves out on that side.
const MORE_REACTIONS: &str = "…";

/// The reaction bar for a row `width` columns wide, in place of the action
/// row: `Like  Celebrate  Support  Love  Insightful  Funny` (49 columns),
/// `focus` white on blue with no padding, so nothing shifts as it moves,
/// `current` (your reaction) bold in its color when not focused, the rest
/// gray. When the whole bar doesn't fit it shows a run of whole names with a
/// `…` for the names hidden on each side that has any, spaced like a name.
/// The run starts at the earliest name from which, extended to the right as
/// far as fits, it still reaches `focus`, and it extends as far right as
/// fits. When not even `focus` fits with its markers, `focus` shows alone,
/// cut with `…`.
fn reaction_bar_line(focus: Reaction, current: Option<Reaction>, width: usize) -> Line<'static> {
    let names = Reaction::ALL;
    let f = focus.index();
    let last_name = names.len() - 1;
    let gap = width_of(REACTION_GAP);
    let marker = width_of(MORE_REACTIONS) + gap;
    // Names `first..=last`, the gaps between them and the markers they need.
    let run_width = |first: usize, last: usize| {
        names[first..=last]
            .iter()
            .map(|r| width_of(r.name()))
            .sum::<usize>()
            + gap * (last - first)
            + if first > 0 { marker } else { 0 }
            + if last < last_name { marker } else { 0 }
    };
    let focused = Style::new().fg(Color::White).bg(BLUE).bold();
    let style = |r: Reaction| {
        if r == focus {
            focused
        } else if Some(r) == current {
            Style::new().fg(reaction_color(r)).bold()
        } else {
            Style::new().fg(Color::Gray)
        }
    };
    let dim = Style::new().fg(DIM);

    // A run that reaches the focus extended as far right as it fits does
    // so already at the focus, since every name added widens it.
    let Some(first) = (0..=f).find(|&first| run_width(first, f) <= width) else {
        if width == 0 {
            return Line::default();
        }
        return Line::from(Span::styled(truncate(focus.name(), width), focused));
    };
    let mut last = f;
    while last < last_name && run_width(first, last + 1) <= width {
        last += 1;
    }
    let mut spans = Vec::new();
    if first > 0 {
        spans.push(Span::styled(MORE_REACTIONS, dim));
        spans.push(Span::raw(REACTION_GAP));
    }
    for (n, &r) in names[first..=last].iter().enumerate() {
        if n > 0 {
            spans.push(Span::raw(REACTION_GAP));
        }
        spans.push(Span::styled(r.name(), style(r)));
    }
    if last < last_name {
        spans.push(Span::raw(REACTION_GAP));
        spans.push(Span::styled(MORE_REACTIONS, dim));
    }
    Line::from(spans)
}

/// The body cut to `CARD_BODY_LINES` rows, ending in `…more` when cut.
fn preview(body: &str, width: usize) -> Vec<String> {
    let mut lines = wrap(body, width);
    if lines.len() > CARD_BODY_LINES {
        lines.truncate(CARD_BODY_LINES);
        let last = lines.last_mut().expect("CARD_BODY_LINES is not 0");
        *last = format!("{} …more", head(last, width.saturating_sub(6)).trim_end());
    }
    lines
}

/// The lines inside a feed card. A repost card is the original's lines under
/// one `reposted this` line.
fn card_lines(app: &App, card: Card, width: usize) -> Vec<Line<'static>> {
    let Some(post) = app.post(card.post) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if card.repost {
        lines.push(reposted_line(app.profile.name, width));
    }
    lines.extend([
        author_line(post.author, post.hours_ago, width),
        Line::styled(truncate(post.headline, width), Style::new().fg(DIM)),
    ]);
    lines.extend(
        preview(&post.body, width)
            .into_iter()
            .map(|l| Line::styled(l, Style::new().fg(Color::White))),
    );
    lines.push(counts_line(post));
    lines.push(actions_line(post, app.reposted(post.id)));
    lines
}

fn render_feed(frame: &mut Frame, app: &App, area: Rect) {
    let [start, feed] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("✎ ", Style::new().fg(LIGHT_BLUE)),
            Span::styled("Start a post", Style::new().fg(Color::Gray)),
            Span::styled("  (press p)", Style::new().fg(DIM)),
        ]))
        .block(card("", false)),
        start,
    );

    // 2 border columns and 2 padding columns.
    let width = usize_of(feed.width.saturating_sub(4));
    let mut cards: Vec<Vec<Line>> = app
        .feed
        .iter()
        .map(|&c| card_lines(app, c, width))
        .collect();
    // The reaction bar takes the selected card's action row, its last line,
    // so no card changes height.
    if let (Some(focus), Some(post)) = (app.reaction_bar, app.selected_post())
        && let Some(row) = cards.get_mut(app.post_sel).and_then(|c| c.last_mut())
    {
        *row = reaction_bar_line(focus, post.reaction, width);
    }
    let heights: Vec<usize> = cards.iter().map(|c| c.len() + 2).collect();
    let first = first_visible(&heights, app.post_sel, usize_of(feed.height));

    let mut y = feed.y;
    for (i, lines) in cards.into_iter().enumerate().skip(first) {
        if y >= feed.bottom() {
            break;
        }
        let h = u16_of(lines.len() + 2).min(feed.bottom() - y);
        frame.render_widget(
            Paragraph::new(lines).block(card("", i == app.post_sel)),
            Rect::new(feed.x, y, feed.width, h),
        );
        y += h;
    }
}

const COMMENT_BOX_HEIGHT: u16 = 3;
/// A border and a padding column on each side, and one column of text.
const COMMENT_BOX_MIN_WIDTH: u16 = 5;

/// The Post card's inside, split into the scrolling post and comments, and
/// the comment box under them. The box goes only when it fits whole: then
/// the comments get whatever rows are left, possibly none.
fn post_detail_areas(inner: Rect) -> (Rect, Option<Rect>) {
    if inner.height < COMMENT_BOX_HEIGHT || inner.width < COMMENT_BOX_MIN_WIDTH {
        return (inner, None);
    }
    let [content, comment_box] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(COMMENT_BOX_HEIGHT)]).areas(inner);
    (content, Some(comment_box))
}

fn render_post_detail(frame: &mut Frame, app: &App, area: Rect, selected: usize) {
    let Some(post) = app.selected_post() else {
        return;
    };
    let block = card(" Post ", true);
    let inner = block.inner(area);
    let width = usize_of(inner.width);
    frame.render_widget(block, area);
    // On a card whose inside is only the comment box's height, the box
    // would leave the post no row at all; while the reaction bar is open
    // the box gives way, so the bar has a row.
    let (content, comment_box) = if app.reaction_bar.is_some() && inner.height <= COMMENT_BOX_HEIGHT
    {
        (inner, None)
    } else {
        post_detail_areas(inner)
    };

    let mut lines = vec![author_line(post.author, post.hours_ago, width)];
    lines.extend(
        wrap(post.headline, width)
            .into_iter()
            .map(|l| Line::styled(l, Style::new().fg(DIM))),
    );
    lines.push(Line::raw(""));
    lines.extend(
        wrap(&post.body, width)
            .into_iter()
            .map(|l| Line::styled(l, Style::new().fg(Color::White))),
    );
    lines.push(Line::raw(""));
    lines.push(counts_line(post));
    let action_row = lines.len();
    lines.push(match app.reaction_bar {
        Some(focus) => reaction_bar_line(focus, post.reaction, width),
        None => actions_line(post, app.reposted(post.id)),
    });
    lines.push(Line::styled("─".repeat(width), Style::new().fg(BORDER)));
    if post.comments.is_empty() {
        lines.push(Line::styled("No comments yet", Style::new().fg(DIM)));
    } else {
        lines.push(Line::styled("Comments", Style::new().bold()));
    }

    // Scroll just far enough to show the end of the selected comment.
    let mut selected_end = 0;
    for (i, comment) in post.comments.iter().enumerate() {
        let bar = Span::styled(
            if i == selected { "┃ " } else { "  " },
            Style::new().fg(BLUE),
        );
        let text_width = width.saturating_sub(2);
        let mut block = vec![
            author_line(comment.author, comment.hours_ago, text_width),
            Line::styled(truncate(comment.headline, text_width), Style::new().fg(DIM)),
        ];
        block.extend(
            wrap(&comment.body, text_width)
                .into_iter()
                .map(|l| Line::styled(l, Style::new().fg(Color::Gray))),
        );
        lines.push(Line::raw(""));
        lines.extend(block.into_iter().map(|line| {
            let mut spans = vec![bar.clone()];
            spans.extend(line.spans);
            Line::from(spans)
        }));
        if i == selected {
            selected_end = lines.len();
        }
    }
    let rows = usize_of(content.height);
    let mut scroll = selected_end.saturating_sub(rows);
    // While the reaction bar is open, scroll just far enough that its row
    // shows too: up to it when the selected comment has pushed it off the
    // top, down to it when a long post leaves it below. Nothing is stored,
    // so closing the bar puts the view back exactly as it was.
    if app.reaction_bar.is_some() && rows > 0 {
        scroll = scroll
            .min(action_row)
            .max((action_row + 1).saturating_sub(rows));
    }
    frame.render_widget(Paragraph::new(lines).scroll((u16_of(scroll), 0)), content);

    if let Some(area) = comment_box {
        render_comment_box(frame, app, area);
    }
}

/// The "Add a comment" box at the bottom of the post view, drawn like the
/// Messaging reply box.
fn render_comment_box(frame: &mut Frame, app: &App, area: Rect) {
    let focused = matches!(app.mode, Mode::CommentBox { .. });
    let block = card(" Add a comment ", focused);
    let box_width = usize_of(block.inner(area).width);
    let cursor = Span::styled("▏", Style::new().fg(LIGHT_BLUE));
    let line = match (focused, app.comment_draft.is_empty()) {
        (false, _) => Line::styled("Press c to comment", Style::new().fg(DIM)),
        (true, true) => Line::from(vec![
            Span::styled(
                head("Add a comment…", box_width.saturating_sub(1)),
                Style::new().fg(DIM),
            ),
            cursor,
        ]),
        (true, false) => {
            // Keep the cursor in view (`around_cursor`). One column goes to
            // the cursor.
            Line::from(text_with_cursor(
                &app.comment_draft,
                box_width.saturating_sub(1),
                Style::new(),
            ))
        }
    };
    frame.render_widget(Paragraph::new(line).block(block), area);
}

/// A rectangle of at most `width`×`height`, centered in `area`.
fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

/// Clears `area` for an overlay. A double-width character just left of it
/// would spill into its first column and hide the left border, since the
/// terminal draws both halves of it, so that character is blanked too.
fn clear_overlay(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
    let Some(x) = area.left().checked_sub(1) else {
        return;
    };
    let buf = frame.buffer_mut();
    for y in area.top()..area.bottom() {
        let cell = &mut buf[(x, y)];
        if width_of(cell.symbol()) > 1 {
            cell.set_symbol(" ");
        }
    }
}

/// Where the composer box goes over the body.
fn composer_area(body: Rect) -> Rect {
    centered(body, body.width.saturating_sub(4).min(64), 12)
}

/// The composer's draft with the `▏` inserted at the cursor, split into rows
/// by `hard_wrap`, and the index of the row holding the cursor.
fn wrap_with_cursor(draft: &TextField, width: usize) -> (Vec<String>, usize) {
    let (before, after) = draft.text().split_at(draft.cursor());
    let rows = hard_wrap(&format!("{before}▏{after}"), width);
    // The rows are consecutive slices of the text, so the cursor's row is
    // the one whose bytes cover byte `before.len()`, where the `▏` starts.
    let mut end = 0;
    let row = rows
        .iter()
        .position(|row| {
            end += row.len();
            end > before.len()
        })
        .unwrap_or(rows.len() - 1);
    (rows, row)
}

fn render_composer(frame: &mut Frame, app: &App, area: Rect) {
    let popup = composer_area(area);
    clear_overlay(frame, popup);
    let block = card(" Create a post ", true);
    let inner = block.inner(popup);
    let width = usize_of(inner.width);
    frame.render_widget(block, popup);

    let mut lines = vec![
        Line::from(vec![
            Span::styled(app.profile.name, Style::new().fg(Color::White).bold()),
            Span::styled(" · Post to Anyone", Style::new().fg(DIM)),
        ]),
        Line::raw(""),
    ];
    // The first draft row, with the cursor, always shows: in a box too short
    // for all three, the blank line goes first, then the name.
    lines.truncate(usize_of(inner.height).saturating_sub(1));
    let cursor = Span::styled("▏", Style::new().fg(LIGHT_BLUE));
    if app.draft.is_empty() {
        lines.push(Line::from(vec![
            cursor,
            Span::styled("What do you want to talk about?", Style::new().fg(DIM)),
        ]));
    } else {
        let rows = usize_of(inner.height).saturating_sub(lines.len()).max(1);
        let (text, row) = wrap_with_cursor(&app.draft, width);
        // The last rows that still hold the cursor's: the end of the draft
        // while the cursor is in it, otherwise the cursor's row at the top.
        let skip = text.len().saturating_sub(rows).min(row);
        lines.extend(text.into_iter().skip(skip).map(Line::raw));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

// -------------------------------------------------------------- Search

const SEARCH_PROMPT: &str = "Type to search people, jobs, posts, comments and messages";
const NO_RESULTS: &str = "No results";

/// An overlay's input row and the rows under it. The input row is split off
/// first, so with room for only one row it is the input row that shows,
/// with the cursor in it.
fn input_first(inner: Rect) -> [Rect; 2] {
    Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner)
}

/// Where the search overlay goes over the body.
fn search_area(body: Rect) -> Rect {
    centered(
        body,
        body.width.saturating_sub(4).min(80),
        body.height.saturating_sub(2).min(24),
    )
}

/// The byte ranges of `text` that match `needle`, a lowercased query, in
/// order. The match runs on `text.to_lowercase()`, as `App::search_hits`
/// does, but lowercasing can change a string's length (`İ` becomes two
/// characters), so each range is mapped back to whole characters of `text`.
fn match_ranges(text: &str, needle: &str) -> Vec<Range<usize>> {
    if needle.is_empty() {
        return Vec::new();
    }
    // `(offset in lower, offset in text)` at every character of `text`, and
    // at the end. `str::to_lowercase` lowercases each character on its own,
    // except for a final `Σ`, whose two forms are the same length.
    let lower = text.to_lowercase();
    let mut bounds = Vec::new();
    let mut at = 0;
    for (i, ch) in text.char_indices() {
        bounds.push((at, i));
        at += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
    }
    bounds.push((at, text.len()));
    debug_assert_eq!(at, lower.len());
    // The character of `text` that holds byte `at` of `lower`, or the next
    // one when `up` and `at` falls inside a character.
    let to_text = |at: usize, up: bool| match bounds.binary_search_by_key(&at, |&(l, _)| l) {
        Ok(k) => bounds[k].1,
        Err(k) if up => bounds[k.min(bounds.len() - 1)].1,
        Err(k) => bounds[k - 1].1,
    };

    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(found) = lower[from..].find(needle) {
        let start = from + found;
        ranges.push(to_text(start, false)..to_text(start + needle.len(), true));
        // Matches may overlap: carry on from the next character.
        from = start + lower[start..].chars().next().map_or(1, char::len_utf8);
    }
    ranges
}

/// One line of a search result, cut to `width` columns with `…`. Each part is
/// `(text, style, searched)`, and the first match of `needle` in a searched
/// part that fits in `width` is drawn bold.
fn hit_line(parts: &[(&str, Style, bool)], needle: &str, width: usize) -> Vec<Span<'static>> {
    if width == 0 {
        return Vec::new();
    }
    let full: String = parts.iter().map(|&(text, ..)| text).collect();
    let cut = width_of(&full) > width;
    let shown = if cut {
        head(&full, width - 1).len()
    } else {
        full.len()
    };

    let mut mark: Option<Range<usize>> = None;
    let mut start = 0;
    for &(text, _, searched) in parts {
        if mark.is_none() && searched {
            mark = match_ranges(text, needle)
                .into_iter()
                .map(|r| start + r.start..start + r.end)
                .find(|r| r.end <= shown);
        }
        start += text.len();
    }

    let mut spans = Vec::new();
    let mut start = 0;
    for &(text, style, _) in parts {
        let (lo, hi) = (start.min(shown), (start + text.len()).min(shown));
        let mut cuts = vec![lo, hi];
        if let Some(m) = &mark {
            cuts.extend([m.start, m.end].into_iter().filter(|&b| lo < b && b < hi));
        }
        cuts.sort_unstable();
        for pair in cuts.windows(2) {
            let piece = pair[0]..pair[1];
            if piece.is_empty() {
                continue;
            }
            let bold = mark
                .as_ref()
                .is_some_and(|m| m.start <= piece.start && piece.end <= m.end);
            let style = if bold {
                style.fg(Color::White).add_modifier(Modifier::BOLD)
            } else {
                style
            };
            spans.push(Span::styled(full[piece].to_owned(), style));
        }
        start += text.len();
    }
    if cut {
        spans.push(Span::styled("…", Style::new().fg(DIM)));
    }
    spans
}

/// Where an excerpt's context starts, as a byte offset into `text`: the
/// earliest word start whose text up to `at` fits in `budget` columns, so no
/// word is cut at the start. When no word start fits (a word, or CJK text
/// without spaces, is wider than `budget`), as much of the end as fits.
fn excerpt_start(text: &str, at: usize, budget: usize) -> usize {
    let before = &text[..at];
    let word_start = |i: usize| i == 0 || before[..i].ends_with(char::is_whitespace);
    // A match that starts a word needs no context to stay whole.
    let mut start = word_start(at).then_some(at);
    let mut fallback = at;
    for (i, _) in before.char_indices().rev() {
        if width_of(&before[i..]) > budget {
            break;
        }
        fallback = i;
        if word_start(i) && !before[i..].starts_with(char::is_whitespace) {
            start = Some(i);
        }
    }
    let start = start.unwrap_or(fallback);
    // Never lead with a space.
    at - before[start..].trim_start().len()
}

/// A post's body on one line, cut with `…`. When that hides the body's first
/// match, an excerpt instead: `…`, a few words before the match, the match,
/// then as much as fits.
fn body_line(body: &str, needle: &str, style: Style, width: usize) -> Vec<Span<'static>> {
    let line = hit_line(&[(body, style, true)], needle, width);
    let Some(first) = match_ranges(body, needle).into_iter().next() else {
        return line;
    };
    let shown = if width_of(body) > width {
        head(body, width.saturating_sub(1)).len()
    } else {
        body.len()
    };
    if first.end <= shown || width == 0 {
        return line;
    }
    // The room after the leading `…`. The context gets a third of it, or,
    // when the rest of the body fits after it, whatever the rest leaves, if
    // that's more. Otherwise the end is cut with `…`.
    let room = width - 1;
    let rest = width_of(&body[first.start..]);
    let cut_budget = (room / 3).min(room.saturating_sub(width_of(&body[first.clone()]) + 1));
    let budget = if rest <= room {
        cut_budget.max(room - rest)
    } else {
        cut_budget
    };
    let start = excerpt_start(body, first.start, budget);
    let mut spans = vec![Span::styled("…", Style::new().fg(DIM))];
    spans.extend(hit_line(&[(&body[start..], style, true)], needle, room));
    spans
}

/// The query keeps at least this many columns (or all of a shorter query)
/// before the result count shows.
const QUERY_MIN_WIDTH: usize = 10;

/// The search box's first row: `⌕ `, the query around the cursor
/// (`around_cursor`), then `N results` on the right. The count goes first when
/// the row is too narrow, so the query, and the cursor in it, stay in view.
fn search_input(query: &TextField, results: usize, width: usize) -> Line<'static> {
    // The icon gives way before the cursor does, in a row under 3 columns.
    let icon = head("⌕ ", width.saturating_sub(1));
    // The icon and the cursor.
    let fixed = width_of(icon) + 1;
    let keep = width_of(query.text()).min(QUERY_MIN_WIDTH);
    let label = Some(results)
        .filter(|&n| n > 0)
        .map(|n| count(u32::try_from(n).unwrap_or(u32::MAX), "result"))
        .filter(|label| fixed + keep + 2 + width_of(label) <= width);
    let room = width.saturating_sub(fixed + label.as_deref().map_or(0, |l| width_of(l) + 2));
    let mut left = vec![Span::styled(icon, Style::new().fg(LIGHT_BLUE))];
    left.extend(text_with_cursor(query, room, Style::new().fg(Color::White)));
    match label {
        Some(label) => spread(left, vec![Span::styled(label, Style::new().fg(DIM))], width),
        None => Line::from(left),
    }
}

fn search_group(hit: SearchHit) -> &'static str {
    match hit {
        SearchHit::Invitation(_) | SearchHit::Suggestion(_) => "People",
        SearchHit::Job(_) => "Jobs",
        SearchHit::Post(_) => "Posts",
        SearchHit::Comment { .. } => "Comments",
        SearchHit::Conversation { .. } => "Messages",
    }
}

/// `prefix`, never bold, then `body` on one line by the `body_line` rule in
/// the columns left after it. When the prefix alone fills the row, the two
/// are cut together with `…` instead.
fn prefixed_body_line(
    prefix: &str,
    body: &str,
    needle: &str,
    styles: (Style, Style),
    width: usize,
) -> Vec<Span<'static>> {
    let used = width_of(prefix);
    if used >= width {
        return hit_line(
            &[(prefix, styles.0, false), (body, styles.1, true)],
            needle,
            width,
        );
    }
    let mut spans = Vec::new();
    if !prefix.is_empty() {
        spans.push(Span::styled(prefix.to_owned(), styles.0));
    }
    spans.extend(body_line(body, needle, styles.1, width - used));
    spans
}

/// A result's two lines. Only bold text is a match, so nothing else is bold.
fn hit_lines(app: &App, hit: SearchHit, needle: &str, width: usize) -> Vec<Line<'static>> {
    let white = Style::new().fg(Color::White);
    let gray = Style::new().fg(Color::Gray);
    let dim = Style::new().fg(DIM);
    let person = |name: &str, headline: &str, label: &'static str| {
        let label = format!(" · {label}");
        let mut second = hit_line(
            &[(headline, dim, true)],
            needle,
            width.saturating_sub(width_of(&label)),
        );
        second.push(Span::styled(label, Style::new().fg(LIGHT_BLUE)));
        vec![
            Line::from(hit_line(&[(name, white, true)], needle, width)),
            Line::from(second),
        ]
    };
    match hit {
        SearchHit::Invitation(i) => {
            let p = &app.invitations[i];
            person(p.name, p.headline, "Invitation")
        }
        SearchHit::Suggestion(i) => {
            let s = &app.suggestions[i];
            let label = if s.pending { "Pending" } else { "Connect" };
            person(s.person.name, s.person.headline, label)
        }
        SearchHit::Job(i) => {
            let job = &app.jobs[i];
            vec![
                Line::from(hit_line(
                    &[(job.title, Style::new().fg(LIGHT_BLUE), true)],
                    needle,
                    width,
                )),
                Line::from(hit_line(
                    &[
                        (job.company, white, true),
                        (" · ", dim, false),
                        (job.location, gray, true),
                        (" · ", dim, false),
                        (job.workplace.label(), dim, false),
                    ],
                    needle,
                    width,
                )),
            ]
        }
        SearchHit::Post(i) => {
            let post = &app.posts[i];
            // Same length as the body, so match offsets carry over.
            let body = post.body.replace('\n', " ");
            vec![
                Line::from(hit_line(
                    &[
                        (post.author, white, true),
                        (" · ", dim, false),
                        (post.headline, dim, true),
                    ],
                    needle,
                    width,
                )),
                Line::from(body_line(&body, needle, gray, width)),
            ]
        }
        SearchHit::Comment { post, comment } => {
            let post = &app.posts[post];
            let comment = &post.comments[comment];
            let body = comment.body.replace('\n', " ");
            vec![
                Line::from(hit_line(
                    &[
                        (comment.author, white, false),
                        (" · on ", dim, false),
                        (post.author, white, false),
                        ("'s post", dim, false),
                    ],
                    needle,
                    width,
                )),
                Line::from(body_line(&body, needle, gray, width)),
            ]
        }
        SearchHit::Conversation { chat, message } => {
            let chat = &app.conversations[chat];
            // `App::search_hits` chose the message; this only draws it.
            let shown = message.and_then(|m| chat.messages.get(m));
            let second = shown.map_or_else(Vec::new, |m| {
                let who = if m.from_me { "You: " } else { "" };
                let body = m.body.replace('\n', " ");
                prefixed_body_line(who, &body, needle, (dim, gray), width)
            });
            vec![
                Line::from(hit_line(&[(chat.name, white, true)], needle, width)),
                Line::from(second),
            ]
        }
    }
}

fn render_search(frame: &mut Frame, app: &App, search: &Search, body: Rect) {
    let popup = search_area(body);
    clear_overlay(frame, popup);
    let block = card(" Search ", true);
    let inner = block.inner(popup);
    let width = usize_of(inner.width);
    frame.render_widget(block, popup);
    let [input, rest] = input_first(inner);
    let [rule, results] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(rest);

    let needle = search_needle(search.query.text());
    let hits = app.search_hits(search.query.text());
    frame.render_widget(search_input(&search.query, hits.len(), width), input);
    frame.render_widget(
        Line::styled("─".repeat(width), Style::new().fg(BORDER)),
        rule,
    );
    if hits.is_empty() {
        let text = if needle.is_empty() {
            SEARCH_PROMPT
        } else {
            NO_RESULTS
        };
        frame.render_widget(
            Line::styled(truncate(text, width), Style::new().fg(DIM)),
            results,
        );
        return;
    }

    // One column goes to the selection bar.
    let width = width.saturating_sub(1);
    let mut items = Vec::new();
    let mut selected = None;
    let mut group = None;
    for (i, &hit) in hits.iter().enumerate() {
        let heading = search_group(hit);
        if group != Some(heading) {
            let mut lines = Vec::new();
            if group.is_some() {
                lines.push(Line::raw(""));
            }
            lines.push(Line::styled(heading, Style::new().fg(LIGHT_BLUE)));
            items.push(lines);
            group = Some(heading);
        }
        if i == search.selected {
            selected = Some(items.len());
        }
        items.push(hit_lines(app, hit, &needle, width));
    }
    render_list(frame, results, items, selected);
}

// ---------------------------------------------------------------- Send

const SEND_PLACEHOLDER: &str = "Type a name";
const NO_MATCHES: &str = "No matches";

/// The Send picker's first row: `To ` and the filter around the cursor
/// (`around_cursor`), or a dim placeholder and the cursor when the filter is
/// empty.
fn send_input(filter: &TextField, width: usize) -> Line<'static> {
    // `To ` gives way before the cursor does, in a row under 4 columns.
    let label = head("To ", width.saturating_sub(1));
    let room = width.saturating_sub(width_of(label) + 1);
    let mut spans = vec![Span::styled(label, Style::new().fg(LIGHT_BLUE))];
    if filter.is_empty() {
        spans.extend([
            Span::styled(
                head(SEND_PLACEHOLDER, room).to_owned(),
                Style::new().fg(DIM),
            ),
            Span::styled("▏", Style::new().fg(LIGHT_BLUE)),
        ]);
    } else {
        spans.extend(text_with_cursor(
            filter,
            room,
            Style::new().fg(Color::White),
        ));
    }
    Line::from(spans)
}

/// The Send picker, sized and placed like the search overlay: the filter, the
/// post being sent, a rule, then the matching conversations.
fn render_send(frame: &mut Frame, app: &App, picker: &SendPicker, body: Rect) {
    let popup = search_area(body);
    clear_overlay(frame, popup);
    let block = card(" Send ", true);
    let inner = block.inner(popup);
    let width = usize_of(inner.width);
    frame.render_widget(block, popup);
    let [input, rest] = input_first(inner);
    let [post_row, rule, list] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(rest);

    frame.render_widget(send_input(&picker.query, width), input);
    if let Some(post) = app.selected_post() {
        // No needle, so nothing is bold: `hit_line` only cuts with `…`.
        let line = hit_line(
            &[
                (post.author, Style::new().fg(Color::White), false),
                (" · ", Style::new().fg(DIM), false),
                (first_line(&post.body), Style::new().fg(Color::Gray), false),
            ],
            "",
            width,
        );
        frame.render_widget(Line::from(line), post_row);
    }
    frame.render_widget(
        Line::styled("─".repeat(width), Style::new().fg(BORDER)),
        rule,
    );

    let recipients = app.send_recipients(picker.query.text());
    if recipients.is_empty() {
        frame.render_widget(
            Line::styled(truncate(NO_MATCHES, width), Style::new().fg(DIM)),
            list,
        );
        return;
    }
    // One column goes to the selection bar. As in search, only the first
    // match in each name is bold, so bold always means "match".
    let width = width.saturating_sub(1);
    let needle = search_needle(picker.query.text());
    let items = recipients
        .iter()
        .map(|&i| {
            let chat = &app.conversations[i];
            vec![
                Line::from(hit_line(
                    &[(chat.name, Style::new().fg(Color::White), true)],
                    &needle,
                    width,
                )),
                Line::styled(truncate(chat.headline, width), Style::new().fg(DIM)),
            ]
        })
        .collect();
    render_list(frame, list, items, Some(picker.selected));
}

// --------------------------------------------------------- New message

/// The New message picker, sized and placed like the Send picker: the
/// filter, a rule, then your matching connections, each with name and
/// headline.
fn render_new_message(frame: &mut Frame, app: &App, picker: &NewMessagePicker, body: Rect) {
    let popup = search_area(body);
    clear_overlay(frame, popup);
    let block = card(" New message ", true);
    let inner = block.inner(popup);
    let width = usize_of(inner.width);
    frame.render_widget(block, popup);
    let [input, rest] = input_first(inner);
    let [rule, list] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(rest);

    frame.render_widget(send_input(&picker.query, width), input);
    frame.render_widget(
        Line::styled("─".repeat(width), Style::new().fg(BORDER)),
        rule,
    );

    let people = app.connections(picker.query.text());
    if people.is_empty() {
        frame.render_widget(
            Line::styled(truncate(NO_MATCHES, width), Style::new().fg(DIM)),
            list,
        );
        return;
    }
    // One column goes to the selection bar. Only the first match in each
    // name is bold, as in the Send picker.
    let width = width.saturating_sub(1);
    let needle = search_needle(picker.query.text());
    let items = people
        .iter()
        .map(|&i| {
            let member = &app.members[i];
            vec![
                Line::from(hit_line(
                    &[(member.name, Style::new().fg(Color::White), true)],
                    &needle,
                    width,
                )),
                Line::styled(truncate(member.headline, width), Style::new().fg(DIM)),
            ]
        })
        .collect();
    render_list(frame, list, items, Some(picker.selected));
}

// ---------------------------------------------------------- My Network

/// `Ignore  Accept`, on an invitation's row and on its profile.
fn invitation_buttons() -> Vec<Span<'static>> {
    vec![
        Span::styled("Ignore", Style::new().fg(DIM)),
        Span::raw("  "),
        Span::styled(" Accept ", Style::new().fg(Color::White).bg(BLUE).bold()),
    ]
}

/// `+ Connect`, or `◷ Pending` once sent, on a suggestion's row and profile.
fn connect_button(pending: bool) -> Span<'static> {
    if pending {
        Span::styled("◷ Pending", Style::new().fg(DIM))
    } else {
        Span::styled("+ Connect", Style::new().fg(LIGHT_BLUE).bold())
    }
}

fn render_network(frame: &mut Frame, app: &App, area: Rect) {
    let show_side = area.width >= PROFILE_MIN_WIDTH;
    let [left, main] = Layout::horizontal([
        Constraint::Length(if show_side { PROFILE_WIDTH } else { 0 }),
        Constraint::Min(0),
    ])
    .areas(area);

    if show_side {
        let block = card(" Manage my network ", false);
        let width = usize_of(block.inner(left).width);
        let pending = app.suggestions.iter().filter(|s| s.pending).count();
        let lines = vec![
            stat_line(
                "Connections",
                usize::try_from(app.profile.connections).unwrap_or(usize::MAX),
                width,
            ),
            stat_line("Invitations", app.invitations.len(), width),
            stat_line("Sent", pending, width),
        ];
        let height = u16_of(lines.len() + 2).min(left.height);
        frame.render_widget(Paragraph::new(lines).block(block), Rect { height, ..left });
    }

    let wanted = u16_of((app.invitations.len() * 2).max(1) + 2);
    let [inv_area, sug_area] = Layout::vertical([
        Constraint::Length(wanted.min((main.height / 2).max(3))),
        Constraint::Min(0),
    ])
    .areas(main);
    let (inv_sel, sug_sel) = match app.network_item() {
        Some(NetworkItem::Invitation(i)) => (Some(i), None),
        Some(NetworkItem::Suggestion(i)) => (None, Some(i)),
        None => (None, None),
    };

    let title = match app.invitations.len() {
        0 => " Invitations ".to_owned(),
        n => format!(" Invitations ({n}) "),
    };
    let block = card(&title, inv_sel.is_some());
    let inner = block.inner(inv_area);
    frame.render_widget(block, inv_area);
    // One column goes to the selection bar.
    let width = usize_of(inner.width.saturating_sub(1));
    if app.invitations.is_empty() {
        frame.render_widget(
            Line::styled("No pending invitations", Style::new().fg(DIM)),
            inner,
        );
    } else {
        let items = app
            .invitations
            .iter()
            .map(|p| {
                let name = truncate(p.name, width.saturating_sub(18));
                vec![
                    spread(
                        vec![Span::styled(name, Style::new().fg(Color::White).bold())],
                        invitation_buttons(),
                        width,
                    ),
                    Line::styled(
                        truncate(&format!("{} · {} mutual", p.headline, p.mutual), width),
                        Style::new().fg(DIM),
                    ),
                ]
            })
            .collect();
        render_list(frame, inner, items, inv_sel);
    }

    let block = card(" People you may know ", sug_sel.is_some());
    let inner = block.inner(sug_area);
    frame.render_widget(block, sug_area);
    let width = usize_of(inner.width.saturating_sub(1));
    let items = app
        .suggestions
        .iter()
        .map(|s| {
            let button = connect_button(s.pending);
            let name = truncate(s.person.name, width.saturating_sub(11));
            vec![
                spread(
                    vec![Span::styled(name, Style::new().fg(Color::White).bold())],
                    vec![button],
                    width,
                ),
                Line::styled(
                    truncate(
                        &format!("{} · {} mutual", s.person.headline, s.person.mutual),
                        width,
                    ),
                    Style::new().fg(DIM),
                ),
            ]
        })
        .collect();
    render_list(frame, inner, items, sug_sel);
}

// ------------------------------------------------------------- Profile

const ABOUT: &str = " About ";
const EXPERIENCE: &str = " Experience ";
const ACTIVITY: &str = " Activity ";
const NO_RECENT_POSTS: &str = "No recent posts";
/// The Activity card's border and one post: what it keeps on screen before
/// the cards above it give way.
const ACTIVITY_MIN_HEIGHT: usize = 4;

/// What a profile card holds: plain lines, or Activity's posts with the
/// selected one.
enum ProfileBody {
    Lines(Vec<Line<'static>>),
    Posts(Vec<Vec<Line<'static>>>, usize),
}

/// One card of a profile page: where it goes, its title, what it holds and
/// whether it has the selection.
struct ProfileCard {
    area: Rect,
    title: &'static str,
    body: ProfileBody,
    selected: bool,
}

/// The top card's button for `action`, as My Network and Messaging draw it.
fn action_spans(app: &App, action: ProfileAction) -> Vec<Span<'static>> {
    match action {
        ProfileAction::Invitation(_) => invitation_buttons(),
        ProfileAction::Suggestion(i) => vec![connect_button(
            app.suggestions.get(i).is_some_and(|s| s.pending),
        )],
        ProfileAction::Message(_) | ProfileAction::NewMessage => vec![Span::styled(
            " Message ",
            Style::new().fg(Color::White).bg(BLUE).bold(),
        )],
    }
}

/// The top card: `name · 1st` with the action on the right when it all fits
/// (on a row of its own otherwise), the headline, then the location and
/// mutual connections, or for you the connection count.
fn profile_top_lines(app: &App, name: &'static str, width: usize) -> Vec<Line<'static>> {
    let bold = Style::new().fg(Color::White).bold();
    let dim = Style::new().fg(DIM);
    let (headline, details) = match app.member(name) {
        Some(m) => (
            m.headline,
            format!("{} · {}", m.location, count(m.mutual, "mutual connection")),
        ),
        None => (
            app.profile.headline,
            count(app.profile.connections, "connection"),
        ),
    };
    let degree = app
        .degree(name)
        .map_or_else(String::new, |d| format!(" · {}", d.label()));
    let first = if width_of(&degree) < width {
        vec![
            Span::styled(truncate(name, width - width_of(&degree)), bold),
            Span::styled(degree.clone(), dim),
        ]
    } else {
        hit_line(&[(name, bold, false), (&degree, dim, false)], "", width)
    };
    let action = app
        .profile_action(name)
        .map_or_else(Vec::new, |a| action_spans(app, a));
    let action_width: usize = action.iter().map(Span::width).sum();
    let beside = width_of(name) + width_of(&degree) + 2 + action_width <= width;

    let mut lines = Vec::new();
    if !action.is_empty() && beside {
        lines.push(spread(first, action.clone(), width));
    } else {
        lines.push(Line::from(first));
    }
    lines.push(Line::styled(
        truncate(headline, width),
        Style::new().fg(Color::Gray),
    ));
    lines.push(Line::styled(truncate(&details, width), dim));
    if !action.is_empty() && !beside {
        lines.push(Line::from(action));
    }
    lines
}

/// The cards of `page` in the body `area`, top to bottom. The top card is
/// always first. Below it come About, Experience and Activity (only Activity
/// on your own profile), and when they don't all fit, About and then
/// Experience give way, whole, so that Activity keeps room for its selected
/// post. The last card shown is cut short at the bottom, keeping its border.
fn profile_cards(app: &App, page: &ProfilePage, area: Rect) -> Vec<ProfileCard> {
    // 2 border columns and 2 padding columns.
    let width = usize_of(area.width.saturating_sub(4));
    let lines = |rows: Vec<String>, style: Style| -> Vec<Line<'static>> {
        rows.into_iter().map(|l| Line::styled(l, style)).collect()
    };
    let mut rest = Vec::new();
    if let Some(m) = app.member(page.name) {
        rest.push((
            ABOUT,
            ProfileBody::Lines(lines(wrap(m.about, width), Style::new().fg(Color::Gray))),
            false,
        ));
        let mut roles = Vec::new();
        for role in &m.experience {
            roles.push(Line::styled(
                truncate(role.title, width),
                Style::new().fg(Color::White).bold(),
            ));
            roles.push(Line::styled(
                truncate(&format!("{} · {}", role.company, role.years), width),
                Style::new().fg(DIM),
            ));
        }
        rest.push((EXPERIENCE, ProfileBody::Lines(roles), false));
    }
    let posts = app.activity(page.name);
    let activity = if posts.is_empty() {
        ProfileBody::Lines(vec![Line::styled(
            truncate(NO_RECENT_POSTS, width),
            Style::new().fg(DIM),
        )])
    } else {
        // One column goes to the selection bar.
        let width = width.saturating_sub(1);
        let items = posts
            .iter()
            .map(|&i| {
                let post = &app.posts[i];
                vec![
                    Line::styled(
                        truncate(first_line(&post.body), width),
                        Style::new().fg(Color::White),
                    ),
                    Line::styled(truncate(&counts_text(post), width), Style::new().fg(DIM)),
                ]
            })
            .collect();
        ProfileBody::Posts(items, page.post.min(posts.len() - 1))
    };
    rest.push((ACTIVITY, activity, !posts.is_empty()));

    let height = |body: &ProfileBody| match body {
        ProfileBody::Lines(lines) => lines.len() + 2,
        ProfileBody::Posts(items, _) => items.iter().map(Vec::len).sum::<usize>() + 2,
    };
    let mut cards = Vec::new();
    let top = profile_top_lines(app, page.name, width);
    let top_height = u16_of(top.len() + 2).min(area.height);
    cards.push(ProfileCard {
        area: Rect {
            height: top_height,
            ..area
        },
        title: "",
        body: ProfileBody::Lines(top),
        selected: false,
    });
    let mut y = area.y + top_height;
    let mut needs: Vec<usize> = rest.iter().map(|(_, body, _)| height(body)).collect();
    if let Some(activity) = needs.last_mut() {
        *activity = (*activity).min(ACTIVITY_MIN_HEIGHT);
    }
    let first = first_visible(&needs, needs.len() - 1, usize_of(area.bottom() - y));
    for (title, body, selected) in rest.into_iter().skip(first) {
        if y >= area.bottom() {
            break;
        }
        let h = u16_of(height(&body)).min(area.bottom() - y);
        cards.push(ProfileCard {
            area: Rect::new(area.x, y, area.width, h),
            title,
            body,
            selected,
        });
        y += h;
    }
    cards
}

/// A profile page in place of the body: the top card, About, Experience and
/// Activity.
fn render_profile_page(frame: &mut Frame, app: &App, page: &ProfilePage, area: Rect) {
    for section in profile_cards(app, page, area) {
        let block = card(section.title, section.selected);
        let inner = block.inner(section.area);
        frame.render_widget(block, section.area);
        match section.body {
            ProfileBody::Lines(lines) => frame.render_widget(Paragraph::new(lines), inner),
            ProfileBody::Posts(items, selected) => {
                render_list(frame, inner, items, Some(selected));
            }
        }
    }
}

// ---------------------------------------------------------------- Jobs

/// The Jobs list and details card in the body `area`.
fn jobs_areas(area: Rect) -> [Rect; 2] {
    Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(area)
}

/// Everything in the details card, one row per line, unscrolled.
fn job_detail_lines(job: &Job, width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = wrap(job.title, width)
        .into_iter()
        .map(|l| Line::styled(l, Style::new().fg(Color::White).bold()))
        .collect();
    lines.push(Line::raw(job.company));
    lines.push(Line::from(vec![
        Span::styled(job.location, Style::new().fg(Color::Gray)),
        Span::styled(" · ", Style::new().fg(DIM)),
        Span::styled(job.workplace.label(), Style::new().fg(Color::Gray).bold()),
    ]));
    lines.push(Line::styled(
        format!(
            "Posted {} ago · {}",
            age(job.days_ago * 24),
            count(job.applicants, "applicant")
        ),
        Style::new().fg(DIM),
    ));
    lines.push(Line::raw(""));
    let apply = if job.applied {
        Span::styled("✔ Applied", Style::new().fg(GREEN).bold())
    } else {
        Span::styled(
            " Easy Apply ",
            Style::new().fg(Color::White).bg(BLUE).bold(),
        )
    };
    let save = if job.saved {
        Span::styled("★ Saved", Style::new().fg(LIGHT_BLUE).bold())
    } else {
        Span::styled("☆ Save", Style::new().fg(LIGHT_BLUE))
    };
    lines.push(Line::from(vec![apply, Span::raw("   "), save]));
    lines.push(Line::raw(""));
    lines.push(Line::styled("About the job", Style::new().bold()));
    lines.extend(
        wrap(&job.description.replace('\n', "\n\n"), width)
            .into_iter()
            .map(|l| Line::styled(l, Style::new().fg(Color::Gray))),
    );
    lines
}

/// The lines of the selected job's details that don't fit in the card on a
/// `screen`-sized terminal: how far `J` can scroll. The event loop hands it to
/// `App::fit_job_details` before every frame, since `App` never sees the
/// screen. With no job selected (an empty filtered list) there is nothing to
/// scroll.
pub(crate) fn job_scroll_max(app: &App, screen: Size) -> usize {
    let body = screen_areas(Rect::from((Position::ORIGIN, screen)))[1];
    let inner = card(JOB_DETAILS, false).inner(jobs_areas(body)[1]);
    app.selected_job().map_or(0, |i| {
        job_detail_lines(&app.jobs[i], usize_of(inner.width))
            .len()
            .saturating_sub(usize_of(inner.height))
    })
}

const JOBS_FOR_YOU: &str = " Jobs for you ";
/// Columns between two filter pills.
const PILL_GAP: &str = "  ";
/// Stands for the pills a narrow filter row leaves out on that side.
const MORE_PILLS: &str = "…";
const NO_SAVED_JOBS: &str = "No saved jobs";
const NO_JOBS_MATCH: &str = "No jobs match";
const SELECT_A_JOB: &str = "Select a job";

/// The list card's title for a card `width` columns wide: ` Jobs for you `
/// with `All`, otherwise also the filter and how many jobs it shows,
/// ` Jobs for you · Remote (2) ` (`filtered_title`).
fn jobs_title(app: &App, width: u16) -> String {
    filtered_title(JOBS_FOR_YOU, app.job_filter, app.shown_jobs().len(), width)
}

/// A filtered list card's title for a card `width` columns wide: `base`
/// (` Jobs for you `, ` Messaging `) under the first filter, otherwise also
/// the filter and how many items it shows, ` Jobs for you · Remote (2) `. On
/// a card too narrow for that it drops `base`, ` Remote (2) `, and narrower
/// still that is cut with `…`, so it never runs into the corners.
fn filtered_title<F: ListFilter>(base: &str, filter: F, shown: usize, width: u16) -> String {
    if filter.is_all() {
        return base.to_owned();
    }
    let room = usize_of(width.saturating_sub(2));
    let short = format!(" {} ({shown}) ", filter.label());
    let long = format!("{base}·{short}");
    if width_of(&long) <= room {
        long
    } else if width_of(&short) <= room {
        short
    } else {
        truncate(&short, room)
    }
}

/// The filter pills for a list card `width` columns wide inside its padding,
/// `All  Remote  Hybrid  On-site  Saved` on Jobs and `All  Unread  Starred`
/// on Messaging, with the active one bold, light blue and underlined. Like a
/// list row, it starts after the selection bar's column. When the whole row
/// doesn't fit, it shows the run of whole pills that holds the active one
/// and starts as early as possible, with a dim `…` on each side that leaves
/// pills out. When not even the active pill fits with a `…`, it shows alone,
/// then without the bar's column, and only on a card narrower than its
/// label is it cut with `…`.
fn filter_row<F: ListFilter>(active: F, width: usize) -> Line<'static> {
    let pills = F::all();
    let a = active.index();
    let last_pill = pills.len() - 1;
    let gap = width_of(PILL_GAP);
    let marker = width_of(MORE_PILLS) + 1;
    // Pills `first..=last`, the gaps between them and the markers they need.
    let run_width = |first: usize, last: usize| {
        pills[first..=last]
            .iter()
            .map(|f| width_of(f.label()))
            .sum::<usize>()
            + gap * (last - first)
            + if first > 0 { marker } else { 0 }
            + if last < last_pill { marker } else { 0 }
    };
    let text_width = width.saturating_sub(1);
    let pill_style = |f: F| {
        if f == active {
            Style::new()
                .fg(LIGHT_BLUE)
                .bold()
                .add_modifier(Modifier::UNDERLINED)
        } else {
            Style::new().fg(DIM)
        }
    };
    let dim = Style::new().fg(DIM);

    let Some(first) = (0..=a).find(|&first| run_width(first, a) <= text_width) else {
        let label = active.label();
        let mut spans = Vec::new();
        if width_of(label) <= text_width {
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(truncate(label, width), pill_style(active)));
        return Line::from(spans);
    };
    let mut last = a;
    while last < last_pill && run_width(first, last + 1) <= text_width {
        last += 1;
    }
    let mut spans = vec![Span::raw(" ")];
    if first > 0 {
        spans.push(Span::styled(format!("{MORE_PILLS} "), dim));
    }
    for (n, &f) in pills[first..=last].iter().enumerate() {
        if n > 0 {
            spans.push(Span::raw(PILL_GAP));
        }
        spans.push(Span::styled(f.label(), pill_style(f)));
    }
    if last < last_pill {
        spans.push(Span::styled(format!(" {MORE_PILLS}"), dim));
    }
    Line::from(spans)
}

/// The filter row and the rows below it, inside a filtered list card (Jobs'
/// and Messaging's).
fn filtered_list_areas(inner: Rect) -> [Rect; 2] {
    Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner)
}

fn render_jobs(frame: &mut Frame, app: &App, area: Rect) {
    let [list_area, detail_area] = jobs_areas(area);

    let title = jobs_title(app, list_area.width);
    let block = card(&title, false);
    let inner = block.inner(list_area);
    frame.render_widget(block, list_area);
    let [filter_area, rows_area] = filtered_list_areas(inner);
    frame.render_widget(
        filter_row(app.job_filter, usize_of(inner.width)),
        filter_area,
    );
    let width = usize_of(inner.width.saturating_sub(1));
    let shown = app.shown_jobs();
    if shown.is_empty() {
        let message = if app.job_filter == JobFilter::Saved {
            NO_SAVED_JOBS
        } else {
            NO_JOBS_MATCH
        };
        frame.render_widget(
            Line::styled(
                format!(" {}", truncate(message, width)),
                Style::new().fg(DIM),
            ),
            rows_area,
        );
    }
    let items = shown
        .iter()
        .map(|&i| {
            let job = &app.jobs[i];
            let star = if job.saved { " ★" } else { "" };
            let mut place = vec![Span::styled(
                format!("{} · {}", job.location, job.workplace.label()),
                Style::new().fg(DIM),
            )];
            if job.applied {
                place.push(Span::styled("  Applied", Style::new().fg(GREEN).bold()));
            }
            vec![
                Line::from(vec![
                    Span::styled(
                        truncate(job.title, width.saturating_sub(2)),
                        Style::new().fg(LIGHT_BLUE).bold(),
                    ),
                    Span::styled(star, Style::new().fg(LIGHT_BLUE)),
                ]),
                Line::styled(truncate(job.company, width), Style::new().fg(Color::White)),
                Line::from(place),
            ]
        })
        .collect();
    let row = shown.iter().position(|&i| Some(i) == app.selected_job());
    render_list(frame, rows_area, items, row);

    let Some(job) = app.selected_job().map(|i| &app.jobs[i]) else {
        let block = card(JOB_DETAILS, false);
        let inner = block.inner(detail_area);
        frame.render_widget(block, detail_area);
        let [_, middle, _] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(inner);
        frame.render_widget(Paragraph::new(SELECT_A_JOB).fg(DIM).centered(), middle);
        return;
    };
    let mut block = card(JOB_DETAILS, false);
    let inner = block.inner(detail_area);
    let lines = job_detail_lines(job, usize_of(inner.width));
    // `App` keeps the scroll within what fits on the screen it was last told
    // about. Clamping again here keeps a frame drawn before it hears of a
    // resize right too: no blank rows below the end while lines above are
    // hidden.
    let max = lines.len().saturating_sub(usize_of(inner.height));
    let scroll = app.job_scroll.min(max);

    // An indicator goes in only where it fits whole, between the corners and,
    // on the top border, a column clear of the title. A card one row high has
    // its top and bottom border on the same row, so it gets none.
    let room = usize_of(detail_area.width.saturating_sub(2));
    let more = |text: &'static str| Line::styled(text, Style::new().fg(LIGHT_BLUE)).right_aligned();
    if detail_area.height >= 2 {
        if scroll > 0 && width_of(JOB_DETAILS) + 1 + width_of(MORE_ABOVE) <= room {
            block = block.title_top(more(MORE_ABOVE));
        }
        if scroll < max && width_of(MORE_BELOW) <= room {
            block = block.title_bottom(more(MORE_BELOW));
        }
    }
    frame.render_widget(block, detail_area);
    frame.render_widget(
        Paragraph::new(lines.into_iter().skip(scroll).collect::<Vec<_>>()),
        inner,
    );
}

// ----------------------------------------------------------- Messaging

/// Messaging's conversation list and thread, side by side.
fn messaging_areas(area: Rect) -> [Rect; 2] {
    Layout::horizontal([
        Constraint::Length(MESSAGING_LIST_WIDTH.min(area.width / 2)),
        Constraint::Min(0),
    ])
    .areas(area)
}

/// An open thread's inside, top to bottom: the name and headline, a rule,
/// the messages and the 3-row reply box. The reply box is split off first,
/// so on a short thread it stays whole, with room for the cursor, and the
/// rows above give way.
fn thread_areas(inner: Rect) -> [Rect; 4] {
    let [rest, reply] = Layout::vertical([Constraint::Min(0), Constraint::Length(3)]).areas(inner);
    let [head, rule, messages] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(rest);
    [head, rule, messages, reply]
}

const MESSAGING: &str = " Messaging ";
const NO_CONVERSATIONS: &str = "No conversations";
const NO_UNREAD_CONVERSATIONS: &str = "No unread conversations";
const NO_STARRED_CONVERSATIONS: &str = "No starred conversations";
/// Before the age on a starred conversation's name row.
const STAR: &str = "★ ";

/// The list card's title for a card `width` columns wide: ` Messaging `
/// with `All`, otherwise also the filter and how many conversations it
/// shows, ` Messaging · Unread (2) `, cut as `jobs_title` is
/// (`filtered_title`).
fn messaging_title(app: &App, width: u16) -> String {
    filtered_title(MESSAGING, app.chat_filter, app.shown_chats().len(), width)
}

fn render_messaging(frame: &mut Frame, app: &App, area: Rect) {
    let [list_area, thread_area] = messaging_areas(area);

    let title = messaging_title(app, list_area.width);
    let block = card(&title, app.mode == Mode::Browse);
    let inner = block.inner(list_area);
    frame.render_widget(block, list_area);
    // The pill row, then the conversations, as on Jobs.
    let [filter_area, rows_area] = filtered_list_areas(inner);
    frame.render_widget(
        filter_row(app.chat_filter, usize_of(inner.width)),
        filter_area,
    );
    let width = usize_of(inner.width.saturating_sub(1));
    let shown = app.shown_chats();
    if shown.is_empty() {
        // Indented one column, where a row's selection bar would be, as
        // `No notifications` is. `All` shows nothing only with no
        // conversations at all; the others say what they look for.
        let message = match app.chat_filter {
            ChatFilter::All => NO_CONVERSATIONS,
            ChatFilter::Unread => NO_UNREAD_CONVERSATIONS,
            ChatFilter::Starred => NO_STARRED_CONVERSATIONS,
        };
        frame.render_widget(
            Line::styled(
                format!(" {}", truncate(message, width)),
                Style::new().fg(DIM),
            ),
            rows_area,
        );
    }
    let items = shown
        .iter()
        .map(|&i| {
            let chat = &app.conversations[i];
            let last = chat.messages.last();
            let when = last.map_or_else(String::new, |m| age(m.hours_ago));
            let (dot, name_style, preview_style) = if chat.unread {
                (
                    "● ",
                    Style::new().fg(Color::White).bold(),
                    Style::new().fg(Color::White),
                )
            } else {
                ("  ", Style::new().fg(Color::Gray), Style::new().fg(DIM))
            };
            let preview = last.map_or_else(String::new, |m| {
                let who = if m.from_me { "You: " } else { "" };
                format!("{who}{}", m.body)
            });
            // The star goes just before the age, and the name gives way to
            // both.
            let star = if chat.starred { STAR } else { "" };
            let name = truncate(
                chat.name,
                width.saturating_sub(2 + width_of(star) + width_of(&when) + 1),
            );
            vec![
                spread(
                    vec![
                        Span::styled(dot, Style::new().fg(LIGHT_BLUE)),
                        Span::styled(name, name_style),
                    ],
                    vec![
                        Span::styled(star, Style::new().fg(LIGHT_BLUE)),
                        Span::styled(when, Style::new().fg(DIM)),
                    ],
                    width,
                ),
                Line::styled(
                    format!("  {}", truncate(&preview, width.saturating_sub(2))),
                    preview_style,
                ),
            ]
        })
        .collect();
    let row = shown.iter().position(|&i| Some(i) == app.selected_chat());
    render_list(frame, rows_area, items, row);

    // An empty thread covers the open one until its first message is sent.
    let open = app.open_chat.and_then(|i| app.conversations.get(i));
    let thread = match app.new_chat {
        Some(name) => Some((name, app.member(name).map_or("", |m| m.headline), None)),
        None => open.map(|chat| (chat.name, chat.headline, Some(chat))),
    };
    let Some((name, headline, chat)) = thread else {
        let block = card(" Conversation ", false);
        let inner = block.inner(thread_area);
        frame.render_widget(block, thread_area);
        let [_, middle, _] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(2),
            Constraint::Fill(1),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(vec![
                Line::raw("Select a conversation"),
                Line::raw("and press enter to open it"),
            ])
            .fg(DIM)
            .centered(),
            middle,
        );
        return;
    };

    let title = format!(" {name} ");
    let block = card(&title, false);
    let inner = block.inner(thread_area);
    frame.render_widget(block, thread_area);
    let width = usize_of(inner.width);
    let [head, rule, messages, reply] = thread_areas(inner);

    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(name, Style::new().fg(Color::White).bold()),
            Line::styled(truncate(headline, width), Style::new().fg(DIM)),
        ]),
        head,
    );
    frame.render_widget(
        Line::styled("─".repeat(width), Style::new().fg(BORDER)),
        rule,
    );

    let Some(chat) = chat else {
        // An empty thread: no messages yet, just the invitation to write one.
        let prompt = wrap(&format!("Start a conversation with {name}"), width)
            .into_iter()
            .map(|l| Line::styled(l, Style::new().fg(DIM)))
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(prompt), messages);
        render_reply_box(frame, app, reply);
        return;
    };
    let mut lines = Vec::new();
    for m in &chat.messages {
        if !lines.is_empty() {
            lines.push(Line::raw(""));
        }
        let who = if m.from_me {
            app.profile.name
        } else {
            chat.name
        };
        lines.push(author_line(who, m.hours_ago, width));
        lines.extend(
            wrap(&m.body, width.saturating_sub(2))
                .into_iter()
                .map(|l| Line::styled(format!("  {l}"), Style::new().fg(Color::Gray))),
        );
    }
    // Newest messages sit at the bottom, right above the reply box.
    let scroll = lines.len().saturating_sub(usize_of(messages.height));
    frame.render_widget(Paragraph::new(lines).scroll((u16_of(scroll), 0)), messages);
    render_reply_box(frame, app, reply);
}

/// The 3-row "Reply" box under a thread, focused in `Mode::Reply`.
fn render_reply_box(frame: &mut Frame, app: &App, reply: Rect) {
    let focused = app.mode == Mode::Reply;
    let block = card(" Reply ", focused);
    let box_width = usize_of(block.inner(reply).width);
    let cursor = Span::styled("▏", Style::new().fg(LIGHT_BLUE));
    let line = match (focused, app.reply.is_empty()) {
        (false, _) => Line::styled("Press enter to reply", Style::new().fg(DIM)),
        (true, true) => Line::from(vec![
            cursor,
            Span::styled("Write a message…", Style::new().fg(DIM)),
        ]),
        (true, false) => {
            // Keep the cursor in view (`around_cursor`). One column goes to
            // the cursor.
            Line::from(text_with_cursor(
                &app.reply,
                box_width.saturating_sub(1),
                Style::new(),
            ))
        }
    };
    frame.render_widget(Paragraph::new(line).block(block), reply);
}

// ------------------------------------------------------- Notifications

const NO_NOTIFICATIONS: &str = "No notifications";

fn render_notifications(frame: &mut Frame, app: &App, area: Rect) {
    let block = card(" Notifications ", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = usize_of(inner.width.saturating_sub(1));
    if app.notifications.is_empty() {
        // Indented one column, where a row's selection bar would be.
        frame.render_widget(
            Line::styled(
                format!(" {}", truncate(NO_NOTIFICATIONS, width)),
                Style::new().fg(DIM),
            ),
            inner,
        );
        return;
    }
    let items = app
        .notifications
        .iter()
        .map(|n| {
            // Opening the tab clears `unread` at once, so `is_new` is what
            // keeps this visit's new ones marked.
            let (dot, text_style) = if n.is_new || n.unread {
                ("● ", Style::new().fg(Color::White).bold())
            } else {
                ("  ", Style::new().fg(Color::Gray))
            };
            vec![
                Line::from(vec![
                    Span::styled(dot, Style::new().fg(LIGHT_BLUE)),
                    Span::styled(truncate(n.text, width.saturating_sub(2)), text_style),
                ]),
                Line::styled(format!("  {} ago", age(n.hours_ago)), Style::new().fg(DIM)),
            ]
        })
        .collect();
    render_list(frame, inner, items, Some(app.notif_sel));
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::buffer::Cell;
    use ratatui::crossterm::event::KeyCode;
    use ratatui::crossterm::event::KeyEvent;
    use ratatui::crossterm::event::KeyModifiers;

    use super::*;
    use crate::app::Confirm;

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn type_str(app: &mut App, s: &str) {
        for ch in s.chars() {
            press(app, KeyCode::Char(ch));
        }
    }

    fn buffer(app: &App, width: u16, height: u16) -> Buffer {
        let mut terminal =
            Terminal::new(TestBackend::new(width, height)).expect("test backend is infallible");
        terminal
            .draw(|f| draw(f, app))
            .expect("test backend is infallible");
        terminal.backend().buffer().clone()
    }

    fn screen(app: &App, width: u16, height: u16) -> String {
        let buf = buffer(app, width, height);
        (0..height)
            .map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The column where `needle` first appears on screen.
    fn column_of(s: &str, needle: &str) -> Option<usize> {
        s.lines()
            .find_map(|line| line.find(needle).map(|byte| line[..byte].chars().count()))
    }

    /// One app per screen and mode, so tests can cover every layout.
    fn every_state() -> Vec<(&'static str, App)> {
        let at = |keys: &[KeyCode], text: &str| {
            let mut app = App::new();
            for &k in keys {
                press(&mut app, k);
            }
            type_str(&mut app, text);
            app
        };
        let mut toast = at(&[KeyCode::Char('3'), KeyCode::Char('e')], "");
        toast.status = Some("Application sent");
        let comment = |text: &str| {
            at(
                &[KeyCode::Char('j'), KeyCode::Enter, KeyCode::Char('c')],
                text,
            )
        };
        let mut commented = comment("Agreed, the meeting-to-doc rule works");
        press(&mut commented, KeyCode::Enter);
        let jobs_partway = jobs_after_j(2, 60, 20);
        let mut jobs_bottom = jobs_after_j(0, 60, 20);
        // Past the end on every screen, so it draws as the bottom at each size.
        jobs_bottom.job_scroll = usize::MAX;
        // Maren Holt's and Lucia Brandt's posts reposted around a published
        // one, with the selection on Maren Holt's repost.
        let mut reposts = at(&[KeyCode::Char('r'), KeyCode::Char('p')], "hello");
        press(&mut reposts, KeyCode::Enter);
        for _ in 0..9 {
            press(&mut reposts, KeyCode::Char('j'));
        }
        press(&mut reposts, KeyCode::Char('r'));
        for _ in 0..8 {
            press(&mut reposts, KeyCode::Char('k'));
        }
        assert_eq!(reposts.feed.iter().filter(|c| c.repost).count(), 2);
        assert!(reposts.feed[reposts.post_sel].repost);
        vec![
            ("home", at(&[], "")),
            ("home reposts", reposts),
            ("detail", at(&[KeyCode::Char('j'), KeyCode::Enter], "")),
            (
                "detail repost",
                at(
                    &[KeyCode::Char('r'), KeyCode::Char('k'), KeyCode::Enter],
                    "",
                ),
            ),
            ("comment box", comment("A comment in progress")),
            ("comment box empty", comment("")),
            ("detail commented", commented),
            (
                "composer",
                at(
                    &[KeyCode::Char('p')],
                    "A long draft that wraps over several rows ",
                ),
            ),
            ("composer empty", at(&[KeyCode::Char('p')], "")),
            ("network", at(&[KeyCode::Char('2')], "")),
            (
                "network suggestions",
                at(&[KeyCode::Char('2'), KeyCode::End, KeyCode::Char('j')], ""),
            ),
            ("jobs", at(&[KeyCode::Char('3'), KeyCode::Char('s')], "")),
            ("jobs toast", toast),
            ("jobs partway", jobs_partway),
            ("jobs bottom", jobs_bottom),
            ("messaging", at(&[KeyCode::Char('4')], "")),
            (
                "reply",
                at(&[KeyCode::Char('4'), KeyCode::Enter], "a reply in progress"),
            ),
            ("reply empty", at(&[KeyCode::Char('4'), KeyCode::Enter], "")),
            ("notifications", at(&[KeyCode::Char('5')], "")),
            ("notifications message", notifications_after("jjjj")),
            ("notifications no target", notifications_after("jjj")),
            ("notifications deleted last", notifications_after("jjjjx")),
            ("notifications one", notifications_after("xxxx")),
            ("notifications none", notifications_after("xxxxx")),
            ("notifications profile", notifications_after("jj\n")),
            ("notifications congratulate", notifications_after("jjjj\n")),
            ("search", at(&[KeyCode::Char('/')], "bright")),
            ("search empty", at(&[KeyCode::Char('/')], "")),
            ("search no match", at(&[KeyCode::Char('/')], "zqzq")),
            (
                "search over post",
                at(
                    &[
                        KeyCode::Char('j'),
                        KeyCode::Enter,
                        KeyCode::Char('j'),
                        KeyCode::Char('/'),
                    ],
                    "hana",
                ),
            ),
            ("send", at(&[KeyCode::Char('s')], "")),
            (
                "send over post",
                at(
                    &[
                        KeyCode::Char('j'),
                        KeyCode::Enter,
                        KeyCode::Char('j'),
                        KeyCode::Char('s'),
                    ],
                    "o",
                ),
            ),
            ("profile", at(&[KeyCode::Char('v')], "")),
            (
                "profile over post",
                at(
                    &[
                        KeyCode::Char('j'),
                        KeyCode::Enter,
                        KeyCode::Char('j'),
                        KeyCode::Char('v'),
                    ],
                    "",
                ),
            ),
            (
                "profile invitation",
                at(&[KeyCode::Char('2'), KeyCode::Char('v')], ""),
            ),
            (
                "profile accepted",
                at(
                    &[KeyCode::Char('2'), KeyCode::Char('v'), KeyCode::Char('a')],
                    "",
                ),
            ),
            ("profile suggestion", network_profile(3, "")),
            ("profile pending", network_profile(3, "c")),
            ("profile messaging", {
                let mut app = at(&[KeyCode::Char('4'), KeyCode::Char('j')], "");
                press(&mut app, KeyCode::Char('v'));
                app
            }),
            ("profile me", own_profile(&["hello", "Second post"])),
            ("profile removed", {
                let mut app = at(&[KeyCode::Char('v')], "xy");
                app.status = None;
                app
            }),
            ("notifications casey removed", {
                let mut app = App::new();
                app.profile_page = Some(ProfilePage {
                    name: "Casey Lindqvist",
                    post: 0,
                });
                type_str(&mut app, "xy");
                press(&mut app, KeyCode::Esc);
                type_str(&mut app, "5jjjj");
                app
            }),
            (
                "search over profile",
                at(&[KeyCode::Char('v'), KeyCode::Char('/')], "maren"),
            ),
            ("jobs remote", at(&[KeyCode::Char('3')], "f")),
            ("jobs saved", at(&[KeyCode::Char('3')], "ffff")),
            ("jobs saved empty", {
                let mut app = at(&[KeyCode::Char('3')], "sffff");
                app.status = None;
                app
            }),
            ("new message", at(NEW_MESSAGE, "")),
            ("new message filtered", at(NEW_MESSAGE, "o")),
            ("new message no match", at(NEW_MESSAGE, "zqzq")),
            (
                "new message over thread",
                at(
                    &[
                        KeyCode::Char('4'),
                        KeyCode::Enter,
                        KeyCode::Esc,
                        KeyCode::Char('n'),
                        KeyCode::Down,
                    ],
                    "",
                ),
            ),
            ("new thread", at(NEW_THREAD, "")),
            ("new thread typed", at(NEW_THREAD, "Hello Tobias")),
            ("new thread sent", {
                let mut app = at(NEW_THREAD, "Hello Tobias");
                press(&mut app, KeyCode::Enter);
                app
            }),
            (
                "new thread over thread",
                at(
                    &[
                        KeyCode::Char('4'),
                        KeyCode::Enter,
                        KeyCode::Esc,
                        KeyCode::Char('n'),
                        KeyCode::Down,
                        KeyCode::Enter,
                    ],
                    "",
                ),
            ),
        ]
    }

    /// Notifications, opened with `5`, after `keys` (`\n` for Enter), with
    /// any toast cleared.
    fn notifications_after(keys: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('5'));
        for ch in keys.chars() {
            press(
                &mut app,
                if ch == '\n' {
                    KeyCode::Enter
                } else {
                    KeyCode::Char(ch)
                },
            );
        }
        app.status = None;
        app
    }

    /// Messaging with the New message picker open.
    const NEW_MESSAGE: &[KeyCode] = &[KeyCode::Char('4'), KeyCode::Char('n')];
    /// Tobias Ferreira-Lund's empty thread, picked as the second connection.
    const NEW_THREAD: &[KeyCode] = &[
        KeyCode::Char('4'),
        KeyCode::Char('n'),
        KeyCode::Down,
        KeyCode::Enter,
    ];

    /// My Network with row `row` selected, its profile opened with `v`, then
    /// `keys` typed on it.
    fn network_profile(row: usize, keys: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..row {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('v'));
        type_str(&mut app, keys);
        app
    }

    /// Your own profile after publishing `posts`, the last one newest.
    fn own_profile(posts: &[&str]) -> App {
        let mut app = App::new();
        for text in posts {
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, text);
            press(&mut app, KeyCode::Enter);
        }
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.profile_page.map(|p| p.name), Some("Jordan Vale"));
        app
    }

    /// The inside of the post view's Post card on a `width`×`height` screen.
    fn post_inner(width: u16, height: u16) -> Rect {
        let body = screen_areas(Rect::new(0, 0, width, height))[1];
        card(" Post ", true).inner(home_columns(body)[1])
    }

    /// Where the comment box is on a `width`×`height` screen, if it shows.
    fn comment_box(width: u16, height: u16) -> Option<Rect> {
        post_detail_areas(post_inner(width, height)).1
    }

    /// Each row of `area` starts and ends with its border and is exactly as
    /// wide as the box, measured by display width.
    fn assert_bordered(buf: &Buffer, area: Rect, what: &str) {
        for y in area.top()..area.bottom() {
            let row = text_between(buf, y, area.left(), area.right());
            let ends = match y {
                y if y == area.top() => ('╭', '╮'),
                y if y == area.bottom() - 1 => ('╰', '╯'),
                _ => ('│', '│'),
            };
            assert!(
                row.starts_with(ends.0)
                    && row.ends_with(ends.1)
                    && width_of(&row) == usize_of(area.width),
                "{what}, row {y}: {row:?}"
            );
        }
    }

    /// The text inside the comment box's border, trimmed.
    fn comment_box_text(app: &App, width: u16, height: u16) -> String {
        let area = comment_box(width, height).expect("the box shows");
        let buf = buffer(app, width, height);
        assert_bordered(&buf, area, &format!("{width}x{height}"));
        text_between(&buf, area.y + 1, area.left() + 1, area.right() - 1)
            .trim()
            .to_owned()
    }

    fn post_view(down: usize) -> App {
        let mut app = App::new();
        for _ in 0..down {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        app
    }

    fn comment_on(app: &mut App, text: &str) {
        press(app, KeyCode::Char('c'));
        type_str(app, text);
        press(app, KeyCode::Enter);
    }

    #[test]
    fn the_comment_box_shows_each_state() {
        let mut app = post_view(0);
        for (width, height) in [(120, 30), (80, 24), (60, 20)] {
            assert_eq!(comment_box_text(&app, width, height), "Press c to comment");
        }
        let area = comment_box(120, 30).expect("the box shows");
        let border = |app: &App| buffer(app, 120, 30)[(area.x, area.y)].fg;
        assert_eq!(border(&app), BORDER);
        // The unfocused box is dim, like the reply box.
        let buf = buffer(&app, 120, 30);
        assert_eq!(buf[(area.x + 2, area.y + 1)].fg, DIM);

        press(&mut app, KeyCode::Char('c'));
        for (width, height) in [(120, 30), (80, 24), (60, 20)] {
            assert_eq!(comment_box_text(&app, width, height), "Add a comment…▏");
        }
        assert_eq!(border(&app), LIGHT_BLUE, "the focused box's color");

        type_str(&mut app, "Nice one");
        assert_eq!(comment_box_text(&app, 120, 30), "Nice one▏");
        assert_eq!(border(&app), LIGHT_BLUE);

        press(&mut app, KeyCode::Esc);
        assert_eq!(comment_box_text(&app, 120, 30), "Press c to comment");
        assert_eq!(border(&app), BORDER);
    }

    #[test]
    fn a_long_comment_draft_shows_its_end() {
        let draft = WIDE.repeat(4);
        let mut app = post_view(0);
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, &draft);
        for (width, height) in [(120, 30), (80, 24), (60, 20)] {
            let area = comment_box(width, height).expect("the box shows");
            assert!(
                width_of(&draft) > usize_of(area.width),
                "the draft must not fit"
            );
            let text = comment_box_text(&app, width, height);
            let shown = text.strip_suffix('▏').expect("the cursor at the end");
            assert!(draft.ends_with(shown), "{width}x{height}: {shown:?}");
            // A border and a padding column each side, and the cursor.
            let room = usize_of(area.width) - 5;
            assert!(
                width_of(shown) <= room && width_of(shown) + 1 >= room,
                "{width}x{height}: {shown:?} should fill {room} columns, less at most one"
            );
        }
    }

    #[test]
    fn a_posted_comment_raises_the_count_everywhere() {
        let mut app = post_view(0);
        let reactions = app.posts[0].reactions;
        let before = format!("{reactions} reactions · 3 comments");
        assert!(screen(&app, 120, 30).contains(&before));

        comment_on(&mut app, "  Congrats to the whole team  ");
        let after = format!("{reactions} reactions · 4 comments");
        let s = screen(&app, 120, 30);
        assert!(s.contains("Comment posted"), "{s}");
        assert!(s.contains(&after), "post view: {s}");
        assert!(s.contains("┃ Jordan Vale · now"), "selected: {s}");
        assert!(s.contains("┃ Congrats to the whole team"), "{s}");

        press(&mut app, KeyCode::Esc);
        let s = screen(&app, 120, 30);
        assert!(s.contains(&after), "feed card: {s}");
        assert!(!s.contains(&before), "{s}");
    }

    #[test]
    fn deleting_a_comment_lowers_the_count_everywhere() {
        let mut app = post_view(0);
        let reactions = app.posts[0].reactions;
        comment_on(&mut app, "Posted by mistake");
        assert!(screen(&app, 120, 30).contains(&format!("{reactions} reactions · 4 comments")));

        press(&mut app, KeyCode::Char('x'));
        let three = format!("{reactions} reactions · 3 comments");
        let s = screen(&app, 120, 30);
        assert!(s.contains("Comment deleted"), "{s}");
        assert!(s.contains(&three), "post view: {s}");
        assert!(!s.contains("Posted by mistake"), "{s}");
        // The cursor moved up to the last seed comment.
        assert!(s.contains("┃ Hana Sorensen · now"), "{s}");

        press(&mut app, KeyCode::Esc);
        let s = screen(&app, 120, 30);
        assert!(
            s.contains(&three) && !s.contains("4 comments"),
            "feed card: {s}"
        );

        // The only comment on Lucia Brandt's post: back to No comments yet.
        let mut app = post_view(7);
        comment_on(&mut app, "Floor three thanks you");
        press(&mut app, KeyCode::Char('x'));
        let s = screen(&app, 120, 30);
        assert!(s.contains("No comments yet"), "{s}");
        assert!(!s.contains("│ Comments "), "{s}");
        assert!(s.contains("· 0 comments"), "{s}");
        press(&mut app, KeyCode::Esc);
        assert!(screen(&app, 120, 30).contains("· 0 comments"));

        // A seed comment stays, with no toast.
        let mut app = post_view(0);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('x'));
        let s = screen(&app, 120, 30);
        assert!(s.contains(&three), "{s}");
        let footer = s.lines().last().expect("screen has rows").trim();
        assert!(
            footer.starts_with("j/k comments") && !footer.contains("Comment deleted"),
            "no toast: {s}"
        );
    }

    #[test]
    fn the_first_comment_replaces_no_comments_yet() {
        let mut app = post_view(7);
        assert_eq!(app.posts[7].author, "Lucia Brandt");
        let s = screen(&app, 120, 30);
        assert!(s.contains("No comments yet"), "{s}");
        assert!(s.contains("· 0 comments"), "{s}");
        assert!(!s.contains("Comments "), "{s}");

        comment_on(&mut app, "Floor three thanks you");
        let s = screen(&app, 120, 30);
        assert!(!s.contains("No comments yet"), "{s}");
        assert!(s.contains("│ Comments "), "the heading: {s}");
        assert!(s.contains("┃ Floor three thanks you"), "{s}");
        assert!(
            s.contains("· 1 comment ") && !s.contains("1 comments"),
            "{s}"
        );

        press(&mut app, KeyCode::Esc);
        let s = screen(&app, 120, 30);
        assert!(
            s.contains("· 1 comment ") && !s.contains("1 comments"),
            "feed: {s}"
        );
    }

    /// Maren Holt's post with three long comments of yours, the last one mixing
    /// in double-width text.
    fn long_comments() -> (App, Vec<String>) {
        let mut app = post_view(0);
        let bodies: Vec<String> = (1..=3)
            .map(|n| {
                let tail = if n == 3 { WIDE } else { "and that is that." };
                format!(
                    "Comment {n}: {}{tail}",
                    "the caching write-up was great and I learned a lot from it, ".repeat(3)
                )
            })
            .collect();
        for body in &bodies {
            comment_on(&mut app, body);
        }
        (app, bodies)
    }

    #[test]
    fn the_newest_long_comment_shows_whole_above_the_box() {
        let (app, bodies) = long_comments();
        let newest = bodies.last().expect("three bodies");
        assert_eq!(app.mode, Mode::PostDetail { comment: 5 });
        assert_eq!(&app.posts[0].comments[5].body, newest);
        for (width, height) in [(120, 30), (60, 20)] {
            let buf = buffer(&app, width, height);
            let inner = post_inner(width, height);
            let area = comment_box(width, height).expect("the box shows");
            assert_bordered(&buf, area, &format!("{width}x{height}"));
            // The selected comment's rows, all above the box.
            let rows: Vec<String> = (inner.top()..area.top())
                .map(|y| text_between(&buf, y, inner.left(), inner.right()))
                .filter_map(|row| row.strip_prefix("┃ ").map(|r| r.trim_end().to_owned()))
                .collect();
            assert!(rows.len() > 4, "{width}x{height}: wraps: {rows:#?}");
            assert_eq!(rows[0], "Jordan Vale · now", "{width}x{height}: {rows:#?}");
            assert_eq!(rows[1], app.profile.headline, "{width}x{height}");
            assert_eq!(&rows[2..].join(" "), newest, "{width}x{height}: {rows:#?}");
            // It ends right above the box.
            let last = text_between(&buf, area.top() - 1, inner.left(), inner.right());
            assert!(last.starts_with("┃ "), "{width}x{height}: {last:?}");
        }
    }

    #[test]
    fn the_post_view_stays_inside_its_borders_at_every_size() {
        let long: String = "日本語 text".repeat(375);
        assert_eq!(long.chars().count(), 3_000);
        let focused = |text: &str| {
            let mut app = post_view(0);
            press(&mut app, KeyCode::Char('c'));
            type_str(&mut app, text);
            app
        };
        let (comments, _) = long_comments();
        let (mut comments_focused, _) = long_comments();
        press(&mut comments_focused, KeyCode::Char('c'));
        type_str(&mut comments_focused, "more");
        let states = [
            ("unfocused", post_view(0)),
            ("focused empty", focused("")),
            ("focused short", focused("Nice one")),
            ("focused long", focused(&long)),
            ("long comments", comments),
            ("long comments focused", comments_focused),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            if let Some(area) = comment_box(width, height) {
                                let buf = terminal.backend().buffer();
                                assert_bordered(buf, area, &format!("{name} at {width}x{height}"));
                            }
                        }
                    }
                });
            }
        });

        for (name, app) in &states {
            // In full at these sizes.
            for (width, height) in [(120, 30), (80, 24), (60, 20)] {
                let area = comment_box(width, height).expect("the box shows");
                assert_eq!(area.height, COMMENT_BOX_HEIGHT);
                assert!(!comment_box_text(app, width, height).is_empty(), "{name}");
            }
            // The header keeps the logo, every tab and every badge.
            for width in [140, 120, 80, 70, 60] {
                let row = header_row(app, width, 30);
                assert!(row.starts_with("│ in "), "{name} at {width}: {row:?}");
                let (numbers, badges) = tabs_and_badges(&row);
                assert_eq!(numbers, "12345", "{name} at {width}: {row:?}");
                assert_eq!(badges, ["3", "2", "3"], "{name} at {width}: {row:?}");
            }
        }

        // The long draft shows its end.
        let text = comment_box_text(&states[3].1, 120, 30);
        let shown = text.strip_suffix('▏').expect("the cursor at the end");
        assert!(width_of(shown) > 50 && long.ends_with(shown), "{shown:?}");
    }

    #[test]
    fn comment_hints_and_labels() {
        let footer = |app: &App| {
            screen(app, 80, 24)
                .lines()
                .last()
                .expect("screen has rows")
                .trim()
                .to_owned()
        };
        let mut app = post_view(0);
        assert_eq!(
            footer(&app),
            "j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit"
        );
        assert!(hints_line(&hints(&app)).width() <= 80);
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(
            footer(&app),
            "type write  backspace delete  enter post  esc cancel"
        );
        assert!(hints_line(&hints(&app)).width() <= 80);
        for (key, what) in hints(&app) {
            assert_single_width("comment hints", key);
            assert_single_width("comment hints", what);
        }
        for label in [
            " Add a comment ",
            "Press c to comment",
            "Add a comment…",
            "Comment posted",
            "Comment deleted",
            "Write something first",
            "▏",
            "┃ ",
        ] {
            assert_single_width("comment box", label);
        }
    }

    #[test]
    fn helpers() {
        assert_eq!(age(0), "now");
        assert_eq!(age(23), "23h");
        assert_eq!(age(50), "2d");
        assert_eq!(age(400), "2w");
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1_204), "1,204");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert_eq!(count(1, "reaction"), "1 reaction");
        assert_eq!(count(2_390, "reaction"), "2,390 reactions");
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(wrap("abcdefg", 3), ["abc", "def", "g"]);
        assert_eq!(wrap("a\nb", 5), ["a", "b"]);
        assert_eq!(hard_wrap("ab  cd", 3), ["ab ", " cd"]);
        assert_eq!(truncate("hello", 4), "hel…");
        assert_eq!(truncate("hi", 4), "hi");
        // Typed text can be double width.
        assert_eq!(width_of("日本"), 4);
        assert_eq!(head("日本語", 5), "日本");
        assert_eq!(tail("日本語", 5), "本語");
        assert_eq!(tail("ab日", 3), "b日");
        assert_eq!(hard_wrap("a日本語", 4), ["a日", "本語"]);
        assert_eq!(hard_wrap("日", 1), ["日"], "always makes progress");
        assert_eq!(hard_wrap("", 4), [""]);
        assert_eq!(wrap("日本語 abc", 6), ["日本語", "abc"]);
        assert_eq!(wrap("日本語です", 4), ["日本", "語で", "す"]);
        assert_eq!(truncate("日本語", 5), "日本…");
        assert_eq!(first_visible(&[3, 3, 3], 2, 6), 1);
        assert_eq!(
            first_visible(&[3, 3, 3], 0, 1),
            0,
            "never past the selection"
        );
        assert_eq!(first_visible(&[], 4, 10), 0);
    }

    #[test]
    fn home_at_120_shows_three_columns() {
        let app = App::new();
        let s = screen(&app, 120, 30);
        let profile = column_of(&s, "Connections").expect("profile card shown");
        let feed = column_of(&s, "Start a post").expect("composer box shown");
        let news = column_of(&s, "WorkedIn News").expect("sidebar shown");
        assert!(
            profile < feed && feed < news,
            "{profile} {feed} {news}\n{s}"
        );
        assert!(profile < usize::from(PROFILE_WIDTH));
        assert!(news >= 120 - usize::from(SIDEBAR_WIDTH));
        for needle in [
            "in",
            "Search",
            "1 Home",
            "Maren Holt",
            "Saved jobs",
            "Top stories",
        ] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
    }

    #[test]
    fn narrow_home_hides_side_columns() {
        let app = App::new();
        let s = screen(&app, 90, 30);
        assert!(!s.contains("WorkedIn News"), "{s}");
        assert!(s.contains("Connections"), "{s}");
        assert!(s.contains("Start a post"), "{s}");

        let s = screen(&app, 70, 30);
        assert!(!s.contains("WorkedIn News"), "{s}");
        assert!(!s.contains("Connections"), "{s}");
        assert!(s.contains("Start a post"), "{s}");

        // The exact thresholds.
        assert!(screen(&app, 100, 30).contains("WorkedIn News"));
        assert!(!screen(&app, 99, 30).contains("WorkedIn News"));
        assert!(screen(&app, 80, 30).contains("Connections"));
        assert!(!screen(&app, 79, 30).contains("Connections"));
    }

    #[test]
    fn every_size_renders_without_panicking() {
        // One thread per state: 11 × 5,600 frames is slow on a single core.
        std::thread::scope(|scope| {
            for (name, app) in every_state() {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, &app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn post_card_shows_counts_and_like_state() {
        let mut app = App::new();
        let post = &app.posts[0];
        let counts = format!(
            "{} reactions · {} comments",
            post.reactions,
            post.comments.len()
        );
        let s = screen(&app, 120, 30);
        assert!(s.contains(&counts), "missing {counts:?} in:\n{s}");
        assert!(s.contains("Like  Comment  Repost  Send"), "{s}");
        assert!(!s.contains("Liked"), "{s}");
        assert!(s.contains("Maren Holt · 2h"), "{s}");

        press(&mut app, KeyCode::Char('l'));
        let s = screen(&app, 120, 30);
        assert!(s.contains("Liked  Comment  Repost  Send"), "{s}");
        assert!(s.contains(&format!("{} reactions", app.posts[0].reactions)));
    }

    /// Maren Holt's post reposted, at 120×30, as the card above hers.
    const MAREN_REPOST: [&str; 10] = [
        "╭────────────────────────────────────────────────────────────────╮",
        "│ Jordan Vale reposted this · now                                │",
        "│ Maren Holt · 2h                                                │",
        "│ Staff Engineer at Quillfeather Systems                         │",
        "│ I'm happy to share that our team cut the CI queue from 40      │",
        "│ minutes to 6.                                                  │",
        "│ No heroics: we cached the dependency build, split the sl …more │",
        "│ 342 reactions · 3 comments                                     │",
        "│ Like  Comment  Reposted  Send                                  │",
        "╰────────────────────────────────────────────────────────────────╯",
    ];

    /// The cells of rows `ys` in the Home feed column at 120 columns.
    fn feed_cells(buf: &Buffer, ys: std::ops::Range<u16>) -> Vec<Vec<Cell>> {
        ys.map(|y| (24..90).map(|x| buf[(x, y)].clone()).collect())
            .collect()
    }

    fn reposted(down: usize) -> App {
        let mut app = App::new();
        for _ in 0..down {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Reposted"));
        app
    }

    #[test]
    fn a_repost_card_shows_the_original_under_one_line() {
        let app = reposted(0);
        let buf = buffer(&app, 120, 30);
        let rows: Vec<String> = (6..16).map(|y| text_between(&buf, y, 24, 90)).collect();
        assert_eq!(rows, MAREN_REPOST, "\n{}", screen(&app, 120, 30));
        assert_eq!(buf[(26, 7)].fg, DIM, "the reposted line is dim");
        assert_eq!(buf[(26, 7)].modifier, Modifier::empty());
        assert_eq!(buf[(24, 6)].fg, BORDER, "the repost card isn't selected");

        // Maren Holt's own card is below, selected, with the same lines.
        assert_eq!(buf[(24, 16)].fg, LIGHT_BLUE, "her card is selected");
        assert_eq!(text_between(&buf, 16, 24, 90), MAREN_REPOST[0]);
        assert_eq!(
            feed_cells(&buf, 17..24)
                .into_iter()
                .map(|row| row.into_iter().skip(1).take(64).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            feed_cells(&buf, 8..15)
                .into_iter()
                .map(|row| row.into_iter().skip(1).take(64).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            "the original's lines, styles included"
        );
        assert_eq!(text_between(&buf, 23, 24, 90), MAREN_REPOST[8]);
        // `Reposted` is bold light blue on both cards.
        for y in [14, 23] {
            for x in 41..49 {
                let cell = &buf[(x, y)];
                assert_eq!(cell.fg, LIGHT_BLUE, "{x},{y}");
                assert!(cell.modifier.contains(Modifier::BOLD), "{x},{y}");
            }
        }
        assert_eq!(app.status, Some("Reposted"));
        assert!(
            screen(&app, 120, 30)
                .lines()
                .last()
                .is_some_and(|l| l.contains(" Reposted "))
        );
    }

    #[test]
    fn a_post_you_havent_reposted_renders_as_before() {
        // Tobias Ferreira-Lund's card, below Maren Holt's, with and without
        // her repost above it.
        let before = buffer(&App::new(), 120, 40);
        let after = buffer(&reposted(0), 120, 40);
        assert!(text_between(&before, 16, 24, 90).starts_with("│ Tobias Ferreira-Lund · 4h "));
        assert_eq!(feed_cells(&before, 15..24), feed_cells(&after, 25..34));
        assert!(text_between(&before, 22, 24, 90).contains("Like  Comment  Repost  Send"));
    }

    #[test]
    fn liking_either_card_changes_both() {
        let mut app = reposted(0);
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('l'));
        let s = screen(&app, 120, 30);
        assert_eq!(s.matches("343 reactions · 3 comments").count(), 2, "{s}");
        assert_eq!(
            s.matches("Liked  Comment  Reposted  Send").count(),
            2,
            "{s}"
        );
        assert!(!s.contains("342"), "{s}");
        // Unliking from the original undoes both.
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('l'));
        let s = screen(&app, 120, 30);
        assert_eq!(s.matches("342 reactions · 3 comments").count(), 2, "{s}");
        assert_eq!(s.matches("Like  Comment  Reposted  Send").count(), 2, "{s}");
    }

    #[test]
    fn the_post_view_of_a_repost_is_the_originals() {
        let mut app = reposted(0);
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 40);
        for text in [
            "Maren Holt · 2h",
            "342 reactions · 3 comments",
            "Like  Comment  Reposted  Send",
            "Comments",
            "Felix Abernathy · 1h",
            "Can confirm.",
            "Hana Sorensen · now",
        ] {
            assert!(s.contains(text), "{text:?} in:\n{s}");
        }
        assert!(!s.contains("reposted this"), "{s}");
        let mut original = reposted(0);
        press(&mut original, KeyCode::Enter);
        assert_eq!(buffer(&app, 120, 40), buffer(&original, 120, 40));

        // A comment from here is on both cards and in both post views.
        comment_on(&mut app, "Saw it on my feed");
        let s = screen(&app, 120, 40);
        assert!(s.contains("342 reactions · 4 comments"), "{s}");
        assert!(s.contains("Saw it on my feed"), "{s}");
        press(&mut app, KeyCode::Esc);
        let s = screen(&app, 120, 30);
        assert_eq!(s.matches("342 reactions · 4 comments").count(), 2, "{s}");
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        assert!(screen(&app, 120, 40).contains("Saw it on my feed"));
    }

    #[test]
    fn a_narrow_reposted_line_is_cut_inside_the_card() {
        // With the repost selected, so the feed doesn't scroll past it.
        let mut app = reposted(0);
        press(&mut app, KeyCode::Char('k'));
        // Below 80 columns the feed is the whole width: 4 columns of border
        // and padding, so the line needs 35.
        let row = |width: u16| text_between(&buffer(&app, width, 20), 7, 0, width);
        for (width, want) in [
            (35, "│ Jordan Vale reposted this · now │"),
            (30, "│ Jorda… reposted this · now │"),
            (26, "│ J… reposted this · now │"),
            (25, "│ Jordan Vale reposted… │"),
            (24, "│ Jordan Vale…         │"),
            (20, "│ Jordan Vale…     │"),
            (16, "│ Jordan Vale… │"),
            (12, "│ Jordan…  │"),
            (8, "│ Jor… │"),
        ] {
            assert_eq!(row(width), want, "{width}");
        }

        let whole = "Jordan Vale reposted this · now";
        let rest = " reposted this · now";
        for width in 6..=35 {
            let row = row(width);
            assert_eq!(width_of(&row), usize_of(width), "{width}: {row:?}");
            let inside = row
                .strip_prefix("│ ")
                .and_then(|r| r.strip_suffix(" │"))
                .unwrap_or_else(|| panic!("{width}: {row:?} keeps its borders"))
                .trim_end();
            let name_cut = inside
                .strip_suffix(rest)
                .and_then(|name| name.strip_suffix('…'))
                .is_some_and(|name| !name.is_empty() && "Jordan Vale".starts_with(name));
            if inside == whole || name_cut {
                continue;
            }
            let words = inside
                .strip_suffix('…')
                .unwrap_or_else(|| panic!("{width}: {inside:?} ends in …"));
            // Whole words, unless not even the first one fits with its `…`.
            let first_fits = width_of("Jordan") < usize_of(width) - 4;
            assert!(
                if first_fits {
                    whole.starts_with(words) && whole[words.len()..].starts_with(' ')
                } else {
                    "Jordan".starts_with(words)
                },
                "{width}: {inside:?} stops partway through a word"
            );
            assert!(!words.ends_with('·'), "{width}: {inside:?}");
        }
    }

    #[test]
    fn other_tabs_render_the_same_with_reposts() {
        let with_reposts = || {
            let mut app = reposted(0);
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, "hello");
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('r'));
            assert_eq!(app.feed.iter().filter(|c| c.repost).count(), 2);
            app
        };
        for tab in ['2', '3', '4', '5'] {
            let mut with = with_reposts();
            let mut without = App::new();
            press(&mut with, KeyCode::Char(tab));
            press(&mut without, KeyCode::Char(tab));
            for (width, height) in [(120, 30), (80, 24), (60, 20)] {
                assert_eq!(
                    buffer(&with, width, height),
                    buffer(&without, width, height),
                    "tab {tab} at {width}x{height}"
                );
            }
        }
    }

    #[test]
    fn published_post_renders_first_with_now() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "Shipped the terminal app");
        let s = screen(&app, 120, 30);
        assert!(s.contains("Create a post"), "{s}");
        assert!(s.contains("Shipped the terminal app"), "{s}");

        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 30);
        assert!(!s.contains("Create a post"), "{s}");
        assert!(s.contains("Post published"), "{s}");
        let mine = s.find("Jordan Vale · now").expect("new post shown");
        let theirs = s.find("Maren Holt · 2h").expect("old first post shown");
        assert!(mine < theirs, "{s}");
    }

    #[test]
    fn post_detail_shows_full_body_and_comments() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 40);
        // The fifth item is past the card preview's three lines.
        assert!(s.contains("5. Bring snacks to design reviews."), "{s}");
        assert!(s.contains("Comments"), "{s}");
        assert!(s.contains("Number 5 is the real secret"), "{s}");

        press(&mut app, KeyCode::Esc);
        let s = screen(&app, 120, 40);
        assert!(!s.contains("Number 5 is the real secret"), "{s}");
    }

    #[test]
    fn badges_follow_counts() {
        let mut app = App::new();
        let s = screen(&app, 120, 30);
        for needle in ["2 My Network (3)", "4 Messaging (2)", "5 Notifications (3)"] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
        assert!(!s.contains("Home ("), "{s}");
        assert!(!s.contains("Jobs ("), "{s}");

        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('a'));
        assert!(screen(&app, 120, 30).contains("2 My Network (2)"));
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('a'));
        let s = screen(&app, 120, 30);
        assert!(!s.contains("My Network ("), "hidden at 0:\n{s}");
        assert!(s.contains("No pending invitations"), "{s}");

        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        assert!(screen(&app, 120, 30).contains("4 Messaging (1)"));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('5'));
        let s = screen(&app, 120, 30);
        assert!(
            s.contains("5 Notifications") && !s.contains("Notifications ("),
            "{s}"
        );
    }

    #[test]
    fn profile_card_follows_saved_jobs_and_connections() {
        let mut app = App::new();
        let stat = |app: &App, label: &str| -> String {
            let s = screen(app, 120, 30);
            let line = s
                .lines()
                .find(|l| l.contains(label))
                .unwrap_or_else(|| panic!("missing {label:?} in:\n{s}"));
            let after = &line[line.find(label).expect("just found") + label.len()..];
            after
                .trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .expect("split yields at least one item")
                .to_owned()
        };
        assert_eq!(stat(&app, "Saved jobs"), app.saved_jobs().to_string());
        let saved = app.saved_jobs();

        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('s'));
        assert!(screen(&app, 120, 30).contains("★ Saved"));
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(stat(&app, "Saved jobs"), (saved + 1).to_string());

        assert_eq!(stat(&app, "Connections"), "312");
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(stat(&app, "Connections"), "313");
    }

    #[test]
    fn network_lists_both_sections() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        let s = screen(&app, 120, 30);
        for needle in [
            "Invitations (3)",
            "People you may know",
            "Noor Haddad",
            "Mateo Achebe",
            "Accept",
            "+ Connect",
        ] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('c'));
        assert!(screen(&app, 120, 30).contains("◷ Pending"));
    }

    /// What the event loop does before every frame: tells the app how far the
    /// job details scroll on a `width`×`height` screen.
    fn fit(app: &mut App, width: u16, height: u16) {
        app.fit_job_details(job_scroll_max(app, Size::new(width, height)));
    }

    /// Jobs on a `width`×`height` screen after `J` `n` times, each key fitted
    /// to the screen first, as the event loop delivers it.
    fn jobs_after_j(n: usize, width: u16, height: u16) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        for _ in 0..n {
            fit(&mut app, width, height);
            press(&mut app, KeyCode::Char('J'));
        }
        fit(&mut app, width, height);
        app
    }

    /// The Job details card on a `width`×`height` screen.
    fn job_card(width: u16, height: u16) -> Rect {
        jobs_areas(screen_areas(Rect::new(0, 0, width, height))[1])[1]
    }

    /// The details card's top border, its inside rows with the trailing
    /// blanks trimmed, and its bottom border.
    fn job_card_rows(app: &App, width: u16, height: u16) -> (String, Vec<String>, String) {
        let buf = buffer(app, width, height);
        let area = job_card(width, height);
        let inner = card(JOB_DETAILS, false).inner(area);
        let rows = (inner.y..inner.bottom())
            .map(|y| {
                text_between(&buf, y, inner.x, inner.right())
                    .trim_end()
                    .to_owned()
            })
            .collect();
        (
            text_between(&buf, area.y, area.x, area.right()),
            rows,
            text_between(&buf, area.bottom() - 1, area.x, area.right()),
        )
    }

    /// A border of `─` between its two corners.
    fn plain_border(row: &str, left: char, right: char) -> bool {
        let inside: Vec<char> = row.chars().collect();
        inside.first() == Some(&left)
            && inside.last() == Some(&right)
            && inside[1..inside.len() - 1].iter().all(|&c| c == '─')
    }

    #[test]
    fn the_end_of_a_long_job_description_can_be_reached() {
        let app = jobs_after_j(30, 80, 20);
        let s = screen(&app, 80, 20);
        assert!(s.contains("non-engineer."), "{s}");
    }

    #[test]
    fn long_details_start_at_the_top_with_more_below() {
        let app = jobs_after_j(0, 80, 20);
        let (top, rows, bottom) = job_card_rows(&app, 80, 20);
        assert!(
            top.starts_with("╭ Job details ─") && top.ends_with("─╮"),
            "{top}"
        );
        assert!(!top.contains("↑ more"), "{top}");
        assert!(
            bottom.starts_with("╰─") && bottom.ends_with("─ ↓ more ╯"),
            "{bottom}"
        );
        assert_eq!(
            rows.first().map(String::as_str),
            Some("Senior Rust Engineer")
        );
        assert_eq!(
            rows.last().map(String::as_str),
            Some("You have shipped Rust in production, enjoy")
        );
    }

    #[test]
    fn scrolled_to_the_bottom_the_last_line_is_on_the_last_row() {
        let mut app = jobs_after_j(2, 80, 20);
        assert_eq!(app.job_scroll, app.job_scroll_max);
        let (top, rows, bottom) = job_card_rows(&app, 80, 20);
        assert!(
            top.starts_with("╭ Job details ─") && top.ends_with("─ ↑ more ╮"),
            "{top}"
        );
        assert!(plain_border(&bottom, '╰', '╯'), "{bottom}");
        assert_eq!(rows.last().map(String::as_str), Some("to a non-engineer."));

        // More `J` changes nothing, and the first `K` moves the text.
        let at_bottom = screen(&app, 80, 20);
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('J'));
            fit(&mut app, 80, 20);
            assert_eq!(screen(&app, 80, 20), at_bottom);
        }
        press(&mut app, KeyCode::Char('K'));
        fit(&mut app, 80, 20);
        let (_, rows, bottom) = job_card_rows(&app, 80, 20);
        assert_eq!(
            rows.last().map(String::as_str),
            Some("writing tests, and can explain a tricky bug")
        );
        assert!(bottom.ends_with("─ ↓ more ╯"), "{bottom}");
    }

    #[test]
    fn partway_down_both_indicators_show() {
        let app = jobs_after_j(1, 60, 20);
        assert!(app.job_scroll > 0 && app.job_scroll < app.job_scroll_max);
        let (top, rows, bottom) = job_card_rows(&app, 60, 20);
        assert!(
            top.starts_with("╭ Job details ─") && top.ends_with("─ ↑ more ╮"),
            "{top}"
        );
        assert!(
            bottom.starts_with("╰─") && bottom.ends_with("─ ↓ more ╯"),
            "{bottom}"
        );
        assert_eq!(
            rows.first().map(String::as_str),
            Some("Quillfeather Systems")
        );
    }

    #[test]
    fn details_that_fit_show_no_indicators_and_dont_scroll() {
        let mut app = jobs_after_j(0, 120, 30);
        for job in 0..app.jobs.len() {
            let s = screen(&app, 120, 30);
            let (top, rows, bottom) = job_card_rows(&app, 120, 30);
            assert!(!s.contains("more"), "job {job}:\n{s}");
            assert!(top.starts_with("╭ Job details ─"), "{top}");
            assert!(plain_border(&bottom, '╰', '╯'), "{bottom}");
            assert_eq!(rows[0], app.jobs[job].title);
            for _ in 0..3 {
                press(&mut app, KeyCode::Char('J'));
                fit(&mut app, 120, 30);
                assert_eq!(screen(&app, 120, 30), s, "job {job}");
            }
            press(&mut app, KeyCode::Char('j'));
            fit(&mut app, 120, 30);
        }
    }

    #[test]
    fn a_terminal_that_grows_shows_no_blank_rows() {
        let unscrolled = screen(&jobs_after_j(0, 120, 30), 120, 30);
        let mut app = jobs_after_j(20, 60, 20);
        assert!(app.job_scroll > 0);
        // The first frame at the new size, before the app hears of it, and
        // the ones after. Until it hears, only the footer, which follows
        // the screen the app was last fitted to, still offers `J/K scroll`.
        // The event loop fits before every frame, so that one is never
        // drawn.
        let body = |s: &str| s.lines().take(29).collect::<Vec<_>>().join("\n");
        assert_eq!(body(&screen(&app, 120, 30)), body(&unscrolled));
        fit(&mut app, 120, 30);
        assert_eq!(app.job_scroll, 0);
        assert_eq!(screen(&app, 120, 30), unscrolled);

        // Growing only a little keeps the end on the last row.
        let mut app = jobs_after_j(20, 60, 20);
        for fitted in [false, true] {
            if fitted {
                fit(&mut app, 60, 23);
            }
            let (top, rows, bottom) = job_card_rows(&app, 60, 23);
            assert_eq!(rows.last().map(String::as_str), Some("a non-engineer."));
            assert!(top.ends_with("─ ↑ more ╮"), "{top}");
            assert!(plain_border(&bottom, '╰', '╯'), "{bottom}");
        }
        let before = job_card_rows(&app, 60, 23).1;
        press(&mut app, KeyCode::Char('K'));
        fit(&mut app, 60, 23);
        let after = job_card_rows(&app, 60, 23).1;
        assert_eq!(after[1..], before[..before.len() - 1], "one line down");
    }

    /// The details card's corners and indicators on one screen size.
    fn check_job_card(app: &App, name: &str, width: u16, height: u16) {
        let area = job_card(width, height);
        let at = format!("{name} at {width}x{height}");
        let buf = buffer(app, width, height);
        let top = text_between(&buf, area.y, area.x, area.right());
        if area.height == 1 {
            // The top and bottom border share the row: no indicator.
            assert!(!top.contains("more"), "{at}: {top}");
        }
        if area.width < 2 || area.height < 2 {
            return;
        }
        let corners = [
            (area.x, area.y),
            (area.right() - 1, area.y),
            (area.x, area.bottom() - 1),
            (area.right() - 1, area.bottom() - 1),
        ]
        .map(|(x, y)| buf[(x, y)].symbol().to_owned());
        assert_eq!(corners, ["╭", "╮", "╰", "╯"], "{at}");

        let max = job_scroll_max(app, Size::new(width, height));
        let scroll = app.job_scroll.min(max);
        let low = text_between(&buf, area.bottom() - 1, area.x, area.right());
        let room = usize_of(area.width) - 2;
        let up_fits = width_of(JOB_DETAILS) + 1 + width_of(MORE_ABOVE) <= room;
        let down_fits = width_of(MORE_BELOW) <= room;
        assert_eq!(top.contains("↑ more"), scroll > 0 && up_fits, "{at}: {top}");
        assert_eq!(
            low.contains("↓ more"),
            scroll < max && down_fits,
            "{at}: {low}"
        );
        if up_fits {
            assert!(top.starts_with("╭ Job details ─"), "{at}: {top}");
        }

        // Never blank rows below the end while lines above are hidden.
        let inner = card(JOB_DETAILS, false).inner(area);
        if scroll > 0 && scroll == max && !inner.is_empty() {
            let last = text_between(&buf, inner.bottom() - 1, inner.x, inner.right());
            assert!(!last.trim().is_empty(), "{at}");
        }
    }

    #[test]
    fn the_details_card_keeps_its_corners_at_every_size() {
        let mut bottom = jobs_after_j(0, 80, 20);
        bottom.job_scroll = usize::MAX;
        let states = [
            ("top", jobs_after_j(0, 80, 20)),
            ("partway", jobs_after_j(2, 60, 20)),
            ("bottom", bottom),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    for width in 1..=140 {
                        for height in 1..=40 {
                            check_job_card(app, name, width, height);
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn the_jobs_footer_shows_j_k_scroll() {
        // At 80×20 the Senior Rust Engineer's details overflow the card.
        let app = jobs_after_j(0, 80, 20);
        assert!(app.job_scroll_max > 0);
        let footer = |app: &App, width: u16| {
            screen(app, width, 20)
                .lines()
                .last()
                .expect("screen has rows")
                .to_owned()
        };
        let full = footer(&app, 80);
        assert_eq!(
            full.trim(),
            "j/k move  s save  e easy apply  f filter  1-5 tabs  q quit  J/K scroll"
        );
        // The Jobs footer without `J/K scroll`. At every narrower width the
        // footer starts with exactly what that one showed there.
        let before = " j/k move  s save  e easy apply  f filter  1-5 tabs  q quit ";
        for width in 1..80 {
            let shown: String = before.chars().take(usize::from(width)).collect();
            let row = footer(&app, width);
            assert!(
                row.starts_with(shown.trim_end()),
                "{width} columns: {row:?}"
            );
            // Cut on the right, as every hint set is.
            let cut: String = full.chars().take(usize::from(width)).collect();
            assert_eq!(row, cut, "{width} columns");
        }
        for tab in ['1', '2', '4', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            assert!(!footer(&app, 80).contains("J/K"), "tab {tab}");
        }
        // Where the details fit, `J` and `K` do nothing, so it isn't there.
        let fits = jobs_after_j(0, 80, 24);
        assert_eq!(fits.job_scroll_max, 0);
        assert_eq!(
            footer_at_80(&fits),
            "j/k move  s save  e easy apply  f filter  1-5 tabs  q quit"
        );
    }

    #[test]
    fn the_job_scroll_leaves_other_tabs_alone() {
        for tab in ['1', '2', '4', '5'] {
            let mut fresh = App::new();
            press(&mut fresh, KeyCode::Char(tab));
            let mut scrolled = jobs_after_j(3, 60, 20);
            assert_eq!(scrolled.job_scroll, 3);
            press(&mut scrolled, KeyCode::Char(tab));
            for (width, height) in [(120, 30), (80, 20), (60, 20)] {
                assert_eq!(
                    screen(&scrolled, width, height),
                    screen(&fresh, width, height),
                    "tab {tab} at {width}x{height}"
                );
            }
        }
    }

    #[test]
    fn jobs_show_details_and_applied() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('j'));
        let s = screen(&app, 120, 30);
        for needle in [
            "Terminal UI Designer",
            "Pinecrest Studio",
            "Austin, TX · Hybrid",
            "About the job",
            "Easy Apply",
            "☆ Save",
        ] {
            assert!(s.contains(needle), "missing {needle:?} in:\n{s}");
        }
        press(&mut app, KeyCode::Char('e'));
        let s = screen(&app, 120, 30);
        assert!(s.contains("✔ Applied") && !s.contains("Easy Apply"), "{s}");
    }

    #[test]
    fn messaging_shows_thread_and_reply_box() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        let s = screen(&app, 120, 30);
        assert!(s.contains("Select a conversation"), "{s}");
        assert!(s.contains("● Maren Holt"), "unread marker:\n{s}");

        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "Sounds good");
        let s = screen(&app, 120, 30);
        assert!(!s.contains("● Maren Holt"), "marked read:\n{s}");
        assert!(s.contains("pair on the caching write-up"), "{s}");
        assert!(s.contains("Sounds good▏"), "{s}");

        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 30);
        assert!(s.contains("Jordan Vale · now"), "{s}");
        assert!(s.contains("You: Sounds good"), "list preview:\n{s}");
    }

    #[test]
    fn every_hint_set_fits_80_columns() {
        let mut seen = Vec::new();
        for (name, mut app) in every_state() {
            app.status = None;
            let set = hints(&app);
            let width = hints_line(&set).width();
            assert!(width <= 80, "{name}: {width} columns");
            let footer = screen(&app, 80, 24)
                .lines()
                .last()
                .expect("screen has rows")
                .trim_end()
                .to_owned();
            let (key, what) = set.last().expect("hint sets are not empty");
            assert!(
                footer.ends_with(&format!("{key} {what}")),
                "{name}: {footer:?}"
            );
            if !seen.contains(&set) {
                seen.push(set);
            }
        }
        assert_eq!(seen.len(), 33, "every hint set was checked");
    }

    fn header_row(app: &App, width: u16, height: u16) -> String {
        screen(app, width, height)
            .lines()
            .nth(1)
            .expect("the header has 3 rows")
            .to_owned()
    }

    /// The tab numbers outside parentheses, and the badges inside them.
    fn tabs_and_badges(row: &str) -> (String, Vec<String>) {
        let mut numbers = String::new();
        let mut badges = Vec::new();
        let mut badge: Option<String> = None;
        for ch in row.chars() {
            match (ch, badge.as_mut()) {
                ('(', None) => badge = Some(String::new()),
                (')', Some(_)) => badges.extend(badge.take()),
                (_, Some(b)) => b.push(ch),
                (d, None) if d.is_ascii_digit() => numbers.push(d),
                _ => {}
            }
        }
        (numbers, badges)
    }

    #[test]
    fn narrow_header_keeps_logo_tabs_and_badges() {
        let mut app = App::new();
        for (width, height, tabs) in [
            (
                80,
                24,
                "1 Home  2 My Network (3)  3 Jobs  4 Messaging (2)  5 Notifications (3)",
            ),
            (
                70,
                30,
                "1 Home  2 Network (3)  3 Jobs  4 Msgs (2)  5 Notifs (3)",
            ),
            (60, 20, "1 Home  2 (3)  3  4 (2)  5 (3)"),
        ] {
            let row = header_row(&app, width, height);
            assert!(row.starts_with("│ in "), "{width}x{height}: logo: {row:?}");
            assert!(
                row.ends_with(&format!("{tabs}│")),
                "{width}x{height}: {row:?}"
            );
            assert!(!row.contains("Search"), "search goes first: {row:?}");
            let (numbers, badges) = tabs_and_badges(&row);
            assert_eq!(numbers, "12345", "{width}x{height}: {row:?}");
            assert_eq!(badges, ["3", "2", "3"], "{width}x{height}: {row:?}");
        }

        let row = header_row(&app, 120, 30);
        assert!(row.contains("⌕ Search"), "{row:?}");
        assert!(row.contains("5 Notifications (3)│"), "{row:?}");

        // With only numbers, the active tab keeps its name.
        press(&mut app, KeyCode::Char('3'));
        let row = header_row(&app, 60, 20);
        assert!(row.ends_with("1  2 (3)  3 Jobs  4 (2)  5 (3)│"), "{row:?}");
    }

    #[test]
    fn header_fits_down_to_29_columns() {
        for (name, app) in every_state() {
            let want: Vec<String> = Tab::ALL
                .iter()
                .map(|&t| app.badge(t))
                .filter(|&b| b > 0)
                .map(|b| b.to_string())
                .collect();
            for width in 29..=140 {
                let row = header_row(&app, width, 10);
                assert!(row.starts_with("│ in "), "{name} at {width}: {row:?}");
                let (numbers, badges) = tabs_and_badges(&row);
                assert_eq!(numbers, "12345", "{name} at {width}: {row:?}");
                assert_eq!(badges, want, "{name} at {width}: {row:?}");
            }
        }
    }

    /// Row `y` from column `x0` up to `x1`, reading a double-width cell once.
    fn text_between(buf: &Buffer, y: u16, x0: u16, x1: u16) -> String {
        let mut text = String::new();
        let mut x = x0;
        while x < x1 {
            let sym = buf[(x, y)].symbol();
            text.push_str(sym);
            x += u16_of(width_of(sym).max(1));
        }
        text
    }

    /// The text inside columns `x0..x1` of rows `ys`, each row trimmed, joined
    /// without separators so wrapped words join up again.
    fn text_in(buf: &Buffer, ys: std::ops::Range<u16>, x0: u16, x1: u16) -> String {
        ys.map(|y| text_between(buf, y, x0, x1).trim().to_owned())
            .collect()
    }

    const WIDE: &str = "a日本語のテキストを入力しています。とても長い文章です";

    #[test]
    fn wide_text_stays_inside_the_composer_and_card() {
        let (width, height) = (40, 16);
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, WIDE);

        let buf = buffer(&app, width, height);
        let popup = composer_area(Rect::new(0, 3, width, height - 4));
        assert!(
            width_of(WIDE) > usize::from(popup.width),
            "the draft must wrap"
        );
        for y in popup.top() + 1..popup.bottom() - 1 {
            for x in [popup.left(), popup.right() - 1] {
                assert_eq!(buf[(x, y)].symbol(), "│", "border at {x},{y}");
            }
        }
        let inside = text_in(
            &buf,
            popup.top() + 1..popup.bottom() - 1,
            popup.left() + 1,
            popup.right() - 1,
        );
        assert!(
            inside.contains(&format!("{WIDE}▏")),
            "lost text: {inside:?}"
        );

        // Published, it wraps inside its card. At 40 columns the feed is the
        // only column, so every body row ends in a border.
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&app, width, height);
        for y in 3..height - 1 {
            let edge = buf[(width - 1, y)].symbol();
            assert!("│╮╯".contains(edge), "row {y} ends in {edge:?}");
        }
        let card = text_in(&buf, 6..height - 1, 1, width - 1);
        assert!(card.contains(WIDE), "lost text: {card:?}");
    }

    #[test]
    fn wide_text_stays_inside_the_reply_box_and_thread() {
        let (width, height) = (60, 20);
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, WIDE);

        let buf = buffer(&app, width, height);
        let row = (0..height)
            .map(|y| text_between(&buf, y, 0, width))
            .find(|l| l.contains('▏'))
            .expect("cursor shown");
        // List border, thread border, reply border, the reply, then the
        // reply's and the thread's right borders.
        let parts: Vec<&str> = row.split('│').collect();
        assert_eq!(parts.len(), 7, "{row:?}");
        let shown = parts[4]
            .trim()
            .strip_suffix('▏')
            .expect("cursor at the end");
        assert!(WIDE.ends_with(shown), "{shown:?} is the end of the reply");
        // One padding column on each side, and one for the cursor.
        let room = width_of(parts[4]) - 3;
        assert!(
            width_of(shown) + 1 >= room,
            "{shown:?} should fill {room} columns, less at most one"
        );

        // Sent, it wraps inside the thread.
        press(&mut app, KeyCode::Enter);
        let buf = buffer(&app, width, height);
        let list = MESSAGING_LIST_WIDTH.min(width / 2);
        for y in 4..height - 2 {
            assert_eq!(buf[(width - 1, y)].symbol(), "│", "row {y}");
        }
        let thread = text_in(&buf, 4..height - 1, list + 1, width - 1);
        assert!(thread.contains(WIDE), "lost text: {thread:?}");
    }

    #[test]
    fn notification_markers_last_one_visit() {
        let mut app = App::new();
        let unread: Vec<&str> = app
            .notifications
            .iter()
            .filter(|n| n.unread)
            .map(|n| n.text)
            .collect();
        press(&mut app, KeyCode::Char('5'));
        let s = screen(&app, 120, 30);
        assert!(!s.contains("Notifications ("), "badge cleared:\n{s}");
        assert_eq!(s.matches('●').count(), 3, "{s}");
        for text in &unread {
            assert!(
                s.contains(&format!("● {text}")),
                "{text:?} marked new:\n{s}"
            );
        }

        press(&mut app, KeyCode::Char('j'));
        assert_eq!(screen(&app, 120, 30).matches('●').count(), 3);

        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('5'));
        let s = screen(&app, 120, 30);
        assert_eq!(
            s.matches('●').count(),
            0,
            "markers gone after leaving:\n{s}"
        );
        assert!(!s.contains("Notifications ("), "{s}");
    }

    fn assert_single_width(what: &str, s: &str) {
        for ch in s.chars().filter(|&c| c != '\n') {
            let w = Span::raw(ch.to_string()).width();
            assert_eq!(w, 1, "{what}: {ch:?} (U+{:04X}) in {s:?}", u32::from(ch));
        }
    }

    #[test]
    fn no_double_width_characters() {
        let app = App::new();
        let p = &app.profile;
        let mut strings = vec![p.name, p.headline];
        for post in &app.posts {
            strings.extend([post.author, post.headline, post.body.as_str()]);
            for c in &post.comments {
                strings.extend([c.author, c.headline, c.body.as_str()]);
            }
        }
        strings.extend(app.news.iter().map(|n| n.title));
        for person in app
            .invitations
            .iter()
            .chain(app.suggestions.iter().map(|s| &s.person))
        {
            strings.extend([person.name, person.headline]);
        }
        for job in &app.jobs {
            strings.extend([
                job.title,
                job.company,
                job.location,
                job.workplace.label(),
                job.description,
            ]);
        }
        for chat in &app.conversations {
            strings.extend([chat.name, chat.headline]);
            strings.extend(chat.messages.iter().map(|m| m.body.as_str()));
        }
        strings.extend(app.notifications.iter().map(|n| n.text));
        for n in &app.notifications {
            if let Some(Target::Message { name, draft }) = n.target {
                strings.extend([name, draft]);
            }
        }
        for m in &app.members {
            strings.extend([m.name, m.headline, m.location, m.about]);
            for role in &m.experience {
                strings.extend([role.title, role.company, role.years]);
            }
        }
        strings.extend(Tab::ALL.iter().map(|t| t.label()));
        for s in strings {
            assert_single_width("data", s);
        }

        // Every label the renderer draws, on every screen.
        for (name, app) in every_state() {
            let buf = buffer(&app, 140, 40);
            for (key, what) in hints(&app) {
                assert_single_width(name, key);
                assert_single_width(name, what);
            }
            for cell in buf.content() {
                let sym = cell.symbol();
                assert!(
                    Span::raw(sym).width() <= 1,
                    "{name}: {sym:?} is double width"
                );
            }
        }
    }

    /// Where the search overlay is on a `width`×`height` screen.
    fn search_popup(width: u16, height: u16) -> Rect {
        search_area(screen_areas(Rect::new(0, 0, width, height))[1])
    }

    /// Each row inside the search overlay's border, trimmed.
    fn search_rows(app: &App, width: u16, height: u16) -> Vec<String> {
        let buf = buffer(app, width, height);
        let popup = search_popup(width, height);
        (popup.top() + 1..popup.bottom() - 1)
            .map(|y| {
                text_between(&buf, y, popup.left() + 1, popup.right() - 1)
                    .trim()
                    .to_owned()
            })
            .collect()
    }

    /// The runs of bold cells inside `area`, row by row.
    fn bold_runs(buf: &Buffer, area: Rect) -> Vec<String> {
        let mut runs = Vec::new();
        for y in area.top()..area.bottom() {
            let mut run = String::new();
            let mut x = area.left();
            while x < area.right() {
                let cell = &buf[(x, y)];
                if cell.modifier.contains(Modifier::BOLD) {
                    run.push_str(cell.symbol());
                } else if !run.is_empty() {
                    runs.push(std::mem::take(&mut run));
                }
                x += u16_of(width_of(cell.symbol()).max(1));
            }
            if !run.is_empty() {
                runs.push(run);
            }
        }
        runs
    }

    fn searching(text: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, text);
        app
    }

    #[test]
    fn search_overlay_groups_results_under_headings() {
        let app = searching("bright");
        let rows = search_rows(&app, 120, 30);
        assert!(rows[0].starts_with("⌕ bright▏ "), "{rows:#?}");
        assert!(rows[0].ends_with(" 5 results"), "{rows:#?}");
        let at = |want: &str| {
            rows.iter()
                .position(|r| r == want)
                .unwrap_or_else(|| panic!("no row {want:?} in {rows:#?}"))
        };
        let (people, jobs, posts) = (at("People"), at("Jobs"), at("Posts"));
        assert!(people < jobs && jobs < posts, "{rows:#?}");
        // Two lines per result, the selected one with the bar.
        for (offset, want) in [
            (1, "▌Baptiste Moreau"),
            (2, "▌Frontend Engineer at Brightkettle · Invitation"),
            (3, "Mateo Achebe"),
            (4, "Developer Advocate at Brightkettle · Connect"),
        ] {
            assert_eq!(rows[people + offset], want, "{rows:#?}");
        }
        assert_eq!(rows[jobs + 1], "Developer Advocate");
        assert_eq!(rows[jobs + 2], "Brightkettle · Anywhere in Europe · Remote");
        assert_eq!(
            rows[posts + 1],
            "Tobias Ferreira-Lund · Product Manager at Brightkettle"
        );
        // The body on one line, newline as a space, cut with `…`.
        let body = &rows[posts + 2];
        assert!(
            body.starts_with(
                "Unpopular opinion: the best meeting is the one that turns into a doc. Wri"
            ),
            "{body:?}"
        );
        assert!(body.ends_with('…'), "{body:?}");
        assert_eq!(
            rows[posts + 3],
            "Hana Sorensen · Data Scientist at Brightkettle"
        );

        // The header's search box shows the query.
        let header = header_row(&app, 120, 30);
        assert!(header.contains("⌕ bright▏"), "{header:?}");
        assert!(!header.contains("Search"), "{header:?}");

        // Groups with no results have no heading.
        let rows = search_rows(&searching("baptiste"), 120, 30);
        assert!(rows.contains(&"People".to_owned()), "{rows:#?}");
        assert!(!rows.contains(&"Jobs".to_owned()) && !rows.contains(&"Posts".to_owned()));

        let rows = search_rows(&searching(""), 120, 30);
        assert_eq!(rows[2], SEARCH_PROMPT, "{rows:#?}");
        let rows = search_rows(&searching("zqzq"), 120, 30);
        assert_eq!(rows[2], NO_RESULTS, "{rows:#?}");
        assert!(!rows.contains(&"People".to_owned()));
        // Only spaces is no query at all.
        let rows = search_rows(&searching("   "), 120, 30);
        assert_eq!(rows[2], SEARCH_PROMPT, "{rows:#?}");
    }

    #[test]
    fn search_overlay_scrolls_to_the_selection_and_follows_state() {
        // "a" matches more results than fit: the last stays visible.
        let mut app = searching("a");
        let total = app.search_hits("a").len();
        for _ in 0..total {
            press(&mut app, KeyCode::Down);
        }
        let rows = search_rows(&app, 80, 24);
        let last = rows.iter().rposition(|r| r.starts_with('▌'));
        assert!(last.is_some(), "selection visible: {rows:#?}");
        assert!(!rows.contains(&"People".to_owned()), "scrolled: {rows:#?}");

        // A suggestion you've connected to shows Pending.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..6 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('c'));
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "mateo");
        let rows = search_rows(&app, 120, 30);
        assert!(
            rows.contains(&"▌Developer Advocate at Brightkettle · Pending".to_owned()),
            "{rows:#?}"
        );
    }

    #[test]
    fn match_ranges_map_back_to_the_original_text() {
        let ranges = |text: &str, needle: &str| -> Vec<(usize, usize)> {
            match_ranges(text, needle)
                .into_iter()
                .map(|r| (r.start, r.end))
                .collect()
        };
        assert_eq!(ranges("Brightkettle", "bright"), [(0, 6)]);
        assert_eq!(ranges("aaa", "aa"), [(0, 2), (1, 3)], "overlapping");
        assert_eq!(ranges("abc", ""), []);
        // `İ` (2 bytes) lowercases to `i` plus a combining dot (3 bytes).
        assert_eq!(ranges("İstanbul", "stan"), [(2, 6)]);
        assert_eq!(ranges("xİstanbul", "i̇stan"), [(1, 7)]);
        // A match that covers part of a character covers all of it.
        assert_eq!(ranges("İstanbul", "i"), [(0, 2)]);
        // A final sigma lowercases to `ς`, as in `App::search_hits`.
        assert_eq!(ranges("ΟΔΟΣ", "οδος"), [(0, 8)]);
        assert_eq!(ranges("会議は日本語で", "日本語"), [(9, 18)]);

        let style = Style::new();
        let bold = |spans: &[Span]| -> Vec<String> {
            spans
                .iter()
                .filter(|s| s.style.add_modifier.contains(Modifier::BOLD))
                .map(|s| s.content.to_string())
                .collect()
        };
        let line = hit_line(&[("a Bright b", style, true)], "bright", 20);
        assert_eq!(bold(&line), ["Bright"]);
        // Only the part of the line that fits counts.
        let line = hit_line(&[("abc bright", style, true)], "bright", 8);
        assert!(bold(&line).is_empty(), "{line:?}");
        let line = hit_line(&[("abc bright bright", style, true)], "bright", 8);
        assert!(bold(&line).is_empty(), "{line:?}");
        // Unsearched parts never highlight.
        let line = hit_line(
            &[("bright", style, false), (" x bright", style, true)],
            "bright",
            20,
        );
        assert_eq!(bold(&line), ["bright"]);
        assert_eq!(line[0].content, "bright");
        assert!(!line[0].style.add_modifier.contains(Modifier::BOLD));
        assert!(hit_line(&[("abc", style, true)], "b", 0).is_empty());
    }

    #[test]
    fn search_highlights_exactly_the_match() {
        let publish = |text: &str| {
            let mut app = App::new();
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, text);
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Char('/'));
            app
        };

        let mut app = publish("İstanbul office opening");
        type_str(&mut app, "stan");
        assert_eq!(app.search_hits("stan"), [SearchHit::Post(0)]);
        for (width, height) in [(120, 30), (60, 20), (30, 12), (12, 8)] {
            let buf = buffer(&app, width, height);
            let popup = search_popup(width, height);
            let runs = bold_runs(&buf, popup.inner(ratatui::layout::Margin::new(1, 1)));
            if width >= 30 {
                assert_eq!(runs, ["stan"], "{width}x{height}");
            } else {
                assert!(runs.is_empty(), "the match doesn't fit: {runs:?}");
            }
        }
        let rows = search_rows(&app, 120, 30);
        assert!(
            rows.contains(&"▌İstanbul office opening".to_owned()),
            "{rows:#?}"
        );

        let mut app = publish("会議は日本語で行います");
        type_str(&mut app, "日本語");
        let buf = buffer(&app, 120, 30);
        let popup = search_popup(120, 30);
        let runs = bold_runs(&buf, popup.inner(ratatui::layout::Margin::new(1, 1)));
        assert_eq!(runs, ["日本語"]);

        // Every bold run in a busy overlay is a match.
        let app = searching("BRIGHT");
        let buf = buffer(&app, 120, 30);
        let popup = search_popup(120, 30);
        let runs = bold_runs(&buf, popup.inner(ratatui::layout::Margin::new(1, 1)));
        assert_eq!(runs, ["Bright"; 5]);
    }

    #[test]
    fn search_overlay_stays_inside_its_border_at_every_size() {
        let long: String = "日本語 search".repeat(300);
        assert_eq!(long.chars().count(), 3_000);
        let states = [
            ("empty", searching("")),
            ("matches", searching("bright")),
            ("long", searching(&long)),
            ("no match", searching("zqzq")),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let popup = search_popup(width, height);
                            if popup.width < 2 || popup.height < 2 {
                                continue;
                            }
                            let buf = terminal.backend().buffer();
                            for y in popup.top()..popup.bottom() {
                                let row = text_between(buf, y, popup.left(), popup.right());
                                let ends = match y {
                                    y if y == popup.top() => ('╭', '╮'),
                                    y if y == popup.bottom() - 1 => ('╰', '╯'),
                                    _ => ('│', '│'),
                                };
                                assert!(
                                    row.starts_with(ends.0)
                                        && row.ends_with(ends.1)
                                        && width_of(&row) == usize_of(popup.width),
                                    "{name} at {width}x{height}, row {y}: {row:?}"
                                );
                            }
                        }
                    }
                });
            }
        });

        // The input row and the header box show the end of a long query.
        let app = &states[2].1;
        let rows = search_rows(app, 120, 30);
        let shown = rows[0]
            .strip_prefix("⌕ ")
            .and_then(|r| r.strip_suffix('▏'))
            .expect("icon and cursor");
        assert!(width_of(shown) > 60, "{shown:?}");
        assert!(long.ends_with(shown), "{shown:?}");
        let header = header_row(app, 120, 30);
        assert!(header.contains("search▏"), "{header:?}");
        // The header keeps the logo, every tab and every badge.
        for width in [140, 120, 80, 70, 60] {
            let row = header_row(app, width, 30);
            assert!(row.starts_with("│ in "), "{width}: {row:?}");
            let (numbers, badges) = tabs_and_badges(&row);
            assert_eq!(numbers, "12345", "{width}: {row:?}");
            assert_eq!(badges, ["3", "2", "3"], "{width}: {row:?}");
        }
    }

    #[test]
    fn search_labels_are_single_width() {
        for label in [
            SEARCH_PROMPT,
            NO_RESULTS,
            " Search ",
            "People",
            "Jobs",
            "Posts",
            " · Invitation",
            " · Connect",
            " · Pending",
            "⌕ ",
            "▏",
            "…",
            "─",
            "▌",
        ] {
            assert_single_width("search", label);
        }
        let app = searching("");
        for (key, what) in hints(&app) {
            assert_single_width("search hints", key);
            assert_single_width("search hints", what);
        }
        assert!(hints_line(&hints(&app)).width() <= 80);
    }

    /// The text of `spans`, and its bold pieces.
    fn spans_text(spans: &[Span]) -> (String, Vec<String>) {
        let text = spans.iter().map(|s| s.content.as_ref()).collect();
        let bold = spans
            .iter()
            .filter(|s| s.style.add_modifier.contains(Modifier::BOLD))
            .map(|s| s.content.to_string())
            .collect();
        (text, bold)
    }

    /// Whether `excerpt` appears in `body` starting on a word boundary.
    fn starts_a_word(body: &str, excerpt: &str) -> bool {
        body.match_indices(excerpt)
            .any(|(at, _)| at == 0 || body[..at].ends_with(' '))
    }

    fn publish_and_search(body: &str, query: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, body);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, query);
        app
    }

    /// The overlay's bold runs and the text of the row holding the selected
    /// post's body line, at `width`×`height`.
    fn post_body_row(app: &App, width: u16, height: u16) -> (Vec<String>, String) {
        let buf = buffer(app, width, height);
        let popup = search_popup(width, height);
        let runs = bold_runs(&buf, popup.inner(ratatui::layout::Margin::new(1, 1)));
        let rows = search_rows(app, width, height);
        let at = rows
            .iter()
            .position(|r| r == "Posts")
            .unwrap_or_else(|| panic!("no posts in {rows:#?}"));
        (runs, rows[at + 2].clone())
    }

    #[test]
    fn excerpt_starts_on_a_word_unless_the_word_is_too_wide() {
        let text = "alpha beta gamma";
        assert_eq!(excerpt_start(text, 11, 6), 6, "\"beta \" fits");
        assert_eq!(
            excerpt_start(text, 11, 20),
            0,
            "the earliest word that fits"
        );
        assert_eq!(excerpt_start(text, 11, 4), 11, "\"ta \" would cut a word");
        assert_eq!(excerpt_start(text, 11, 0), 11);
        // A match inside a word wider than the budget cuts it.
        assert_eq!(excerpt_start("alpha betagamma", 10, 3), 7);
        assert_eq!(excerpt_start("alpha betagamma", 10, 4), 6);
        // CJK has no spaces, so it is cut by display width.
        assert_eq!(excerpt_start("日本語のテキスト", 9, 4), 3);
        assert_eq!(excerpt_start("日本語のテキスト", 9, 5), 3);
        // Never a leading space.
        assert_eq!(excerpt_start("ab  cd", 4, 1), 4);
    }

    #[test]
    fn body_line_shows_an_excerpt_around_a_hidden_match() {
        let style = Style::new();
        // Visible from the start: exactly the plain line.
        let body = "I'm happy to share that our team cut the CI queue";
        assert_eq!(
            body_line(body, "happy", style, 30),
            hit_line(&[(body, style, true)], "happy", 30)
        );
        assert_eq!(
            spans_text(&body_line(body, "happy", style, 30)).1,
            ["happy"]
        );
        assert_eq!(
            body_line(body, "zzz", style, 30),
            hit_line(&[(body, style, true)], "zzz", 30)
        );

        // Hidden: `…`, whole words, the match, `…`.
        let body = "I'm happy to share that our team cut the CI queue from 40 minutes to 6.";
        let (text, bold) = spans_text(&body_line(body, "cut", style, 24));
        assert_eq!(bold, ["cut"]);
        assert!(text.starts_with('…') && text.ends_with('…'), "{text:?}");
        assert_eq!(width_of(&text), 24, "{text:?}");
        let excerpt = text.trim_matches('…');
        assert!(starts_a_word(body, excerpt), "{excerpt:?}");
        assert!(!excerpt.starts_with("cut"), "context first: {excerpt:?}");

        // `İ` changes length when lowercased; the excerpt keeps it whole.
        let body = "a b c d e f g h i j k l m n o p İstanbul office opening";
        let (text, bold) = spans_text(&body_line(body, "stan", style, 20));
        assert_eq!(bold, ["stan"], "{text:?}");
        assert!(text.contains("İstanbul"), "{text:?}");
        assert!(starts_a_word(body, text.trim_matches('…')), "{text:?}");
        assert!(width_of(&text) <= 20, "{text:?}");

        // Every width, for narrow-screen safety.
        for width in 0..40 {
            let (text, _) = spans_text(&body_line(body, "stan", style, width));
            assert!(width_of(&text) <= width, "{width}: {text:?}");
        }
    }

    #[test]
    fn skipped_shows_an_excerpt_with_the_match_bold() {
        let app = searching("skipped");
        assert_eq!(app.search_hits("skipped"), [SearchHit::Post(0)]);
        let (runs, row) = post_body_row(&app, 120, 30);
        assert_eq!(runs, ["skipped"], "{row:?}");
        let excerpt = row
            .strip_prefix("▌…")
            .and_then(|r| r.strip_suffix('…'))
            .unwrap_or_else(|| panic!("an excerpt: {row:?}"));
        let body = app.posts[0].body.replace('\n', " ");
        assert!(starts_a_word(&body, excerpt), "{excerpt:?}");
        assert!(
            excerpt.find("skipped").is_some_and(|i| i > 0),
            "{excerpt:?}"
        );
        // The plain start of the body is gone.
        assert!(!row.contains("I'm happy"), "{row:?}");
    }

    #[test]
    fn excerpt_for_a_match_at_the_end_of_a_long_body() {
        let body = format!(
            "Notes from the offsite. {}and last of all zebracorn.",
            "We talked about plans and more plans. ".repeat(6)
        );
        let app = publish_and_search(&body, "zebracorn");
        for (width, height) in [(120, 30), (60, 20)] {
            let (runs, row) = post_body_row(&app, width, height);
            assert_eq!(runs, ["zebracorn"], "{width}: {row:?}");
            let excerpt = row.strip_prefix("▌…").expect("an excerpt");
            assert!(
                excerpt.ends_with("zebracorn."),
                "no cut at the end: {row:?}"
            );
            assert!(body.ends_with(excerpt), "{excerpt:?}");
            assert!(starts_a_word(&body, excerpt), "{excerpt:?}");
            // With the whole end in view, the context fills the rest, short
            // of at most one word ("more " here) so as not to cut it. The
            // card has a border and a padding column on each side.
            let room = usize_of(search_popup(width, height).width) - 4;
            let shown = width_of(&row);
            assert!(shown <= room && shown + 6 > room, "{room}: {row:?}");
        }
    }

    #[test]
    fn excerpt_in_a_wide_character_body() {
        // The rest of the body fits, by display width, and leaves more than
        // the context's third of the row: no `…` at the end, and the context
        // fills the line. At 40 columns it would leave less, so the context
        // keeps its third and the end is cut.
        let body = format!("{}東京駅で会いましょう。", "会議の議事録です。".repeat(6));
        let app = publish_and_search(&body, "東京駅");
        for (width, height) in [(120, 30), (60, 20), (40, 16)] {
            let (runs, row) = post_body_row(&app, width, height);
            assert_eq!(runs, ["東京駅"], "{width}: {row:?}");
            let excerpt = row.strip_prefix("▌…").expect("an excerpt");
            let room = usize_of(search_popup(width, height).width) - 4;
            if width > 40 {
                assert!(body.ends_with(excerpt), "{width}: the end shows: {row:?}");
            } else {
                let excerpt = excerpt.strip_suffix('…').expect("cut at the end");
                assert!(body.contains(excerpt), "{excerpt:?}");
                assert!(!excerpt.starts_with("東京駅"), "context first: {excerpt:?}");
            }
            // Two columns per character, so at most one short.
            assert!(
                width_of(&row) <= room && width_of(&row) + 2 > room,
                "{room}: {row:?}"
            );
        }

        // A long rest: cut with `…` at the end, the match still whole.
        let body = format!(
            "{}東京駅{}",
            "会議の議事録です。".repeat(6),
            "で会いましょう。".repeat(6)
        );
        let app = publish_and_search(&body, "東京駅");
        for (width, height) in [(120, 30), (60, 20), (40, 16)] {
            let (runs, row) = post_body_row(&app, width, height);
            assert_eq!(runs, ["東京駅"], "{width}: {row:?}");
            let excerpt = row
                .strip_prefix("▌…")
                .and_then(|r| r.strip_suffix('…'))
                .unwrap_or_else(|| panic!("{width}: an excerpt cut at both ends: {row:?}"));
            assert!(body.contains(excerpt), "{excerpt:?}");
            assert!(!excerpt.starts_with("東京駅"), "context first: {excerpt:?}");
            let room = usize_of(search_popup(width, height).width) - 4;
            assert!(width_of(&row) <= room, "{room}: {row:?}");
        }
    }

    #[test]
    fn a_visible_body_match_keeps_the_plain_line() {
        let app = searching("CI queue");
        let (runs, row) = post_body_row(&app, 120, 30);
        assert_eq!(runs, ["CI queue"]);
        assert!(row.starts_with("▌I'm happy to share"), "{row:?}");
    }

    #[test]
    fn search_input_shows_the_result_count() {
        let first = |query: &str| search_rows(&searching(query), 120, 30)[0].clone();
        let row = first("bright");
        assert!(
            row.starts_with("⌕ bright▏") && row.ends_with(" 5 results"),
            "{row:?}"
        );
        let row = first("lisbon");
        assert!(
            row.starts_with("⌕ lisbon▏") && row.ends_with(" 1 result"),
            "{row:?}"
        );
        assert_eq!(first(""), "⌕ ▏", "nothing for an empty query");
        assert_eq!(first("zqzq"), "⌕ zqzq▏", "nothing extra for no results");

        // A long query keeps the count at full width, and its own end.
        let query = "Unpopular opinion: the best meeting is the one that turns into a doc";
        let row = first(query);
        assert!(
            row.contains("into a doc▏") && row.ends_with(" 1 result"),
            "{row:?}"
        );
    }

    #[test]
    fn the_count_goes_before_the_end_of_the_query() {
        let text = |query: &str, n: usize, width: usize| -> String {
            search_input(&TextField::from(query), n, width)
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect()
        };
        // A short query: whole until the count has gone.
        let mut dropped = false;
        for width in (3..=40).rev() {
            let row = text("bright", 5, width);
            if row.contains("results") {
                assert!(!dropped, "the count came back at {width}");
                assert!(row.starts_with("⌕ bright▏"), "{width}: {row:?}");
                assert_eq!(width_of(&row), width, "{width}: {row:?}");
            } else {
                dropped = true;
                if width >= 9 {
                    assert_eq!(row, "⌕ bright▏", "{width}: the query stays");
                }
            }
        }
        assert!(text("bright", 5, 20).ends_with("5 results"));
        assert_eq!(text("bright", 5, 19), "⌕ bright▏");

        // A long query: the count shows while the end keeps 10 columns.
        let query = "日本語 search ".repeat(20);
        for width in 4..=80 {
            let row = text(&query, 3, width);
            let shown = row
                .strip_prefix("⌕ ")
                .and_then(|r| r.split('▏').next())
                .expect("icon and cursor");
            assert!(query.ends_with(shown), "{width}: {row:?}");
            if row.contains("results") {
                assert!(width_of(shown) >= QUERY_MIN_WIDTH - 1, "{width}: {row:?}");
            } else {
                assert!(
                    width_of(shown) >= width - 4,
                    "{width}: the end fills the row"
                );
            }
        }
        assert!(text(&query, 3, 25).ends_with("3 results"));
        assert!(!text(&query, 3, 23).contains("results"));
    }

    /// The Send picker open on post `down` of the feed, with `filter` typed.
    fn sending(down: usize, filter: &str) -> App {
        let mut app = App::new();
        for _ in 0..down {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, filter);
        app
    }

    /// The text columns inside the Send picker's border and padding. The
    /// picker sits where the search overlay does, so `search_popup` and
    /// `search_rows` find it too.
    fn send_text_width(width: u16, height: u16) -> usize {
        usize_of(search_popup(width, height).width) - 4
    }

    const MAREN_SHARED: &str = "Shared a post by Maren Holt: I'm happy to share that our \
                                team cut the CI queue from 40 minutes to 6.";

    #[test]
    fn the_send_picker_shows_the_filter_post_and_recipients() {
        let app = sending(0, "");
        let rows = search_rows(&app, 120, 30);
        let popup = search_popup(120, 30);
        let buf = buffer(&app, 120, 30);
        let top = text_between(&buf, popup.top(), popup.left(), popup.right());
        assert!(top.starts_with("╭ Send ─"), "{top:?}");
        // The dim placeholder, then the cursor.
        assert_eq!(rows[0], "To Type a name▏", "{rows:#?}");
        let placeholder = popup.left() + 2 + 3;
        assert_eq!(buf[(placeholder, popup.top() + 1)].symbol(), "T");
        assert_eq!(buf[(placeholder, popup.top() + 1)].fg, DIM);
        // The post: author, then its first line, cut with `…` to fit.
        let post = &rows[1];
        assert!(
            post.starts_with("Maren Holt · I'm happy to share that our team cut the CI queue"),
            "{post:?}"
        );
        assert!(
            post.ends_with('…') && !post.contains("No heroics"),
            "{post:?}"
        );
        assert_eq!(width_of(post), send_text_width(120, 30), "{post:?}");
        assert!(rows[2].chars().all(|c| c == '─'), "the rule: {rows:#?}");
        // Every conversation, two lines each, the first one selected.
        assert_eq!(
            rows[3..11],
            [
                "▌Maren Holt",
                "▌Staff Engineer at Quillfeather Systems",
                "Ravi Tenorio",
                "Engineering Manager at Quillfeather Systems",
                "Ines Okonkwo",
                "Technical Recruiter at Harborline Talent",
                "Felix Abernathy",
                "Software Engineering Intern at Quillfeather Systems",
            ],
            "{rows:#?}"
        );
        assert_eq!(buf[(popup.left() + 4, popup.top() + 4)].bg, HIGHLIGHT_BG);
        assert!(rows[11..].iter().all(String::is_empty), "{rows:#?}");

        // A filter, with the cursor after it, and the selection moved.
        let mut app = sending(0, "o");
        press(&mut app, KeyCode::Down);
        let rows = search_rows(&app, 120, 30);
        assert_eq!(rows[0], "To o▏", "{rows:#?}");
        assert_eq!(
            rows[3..9],
            [
                "Maren Holt",
                "Staff Engineer at Quillfeather Systems",
                "▌Ravi Tenorio",
                "▌Engineering Manager at Quillfeather Systems",
                "Ines Okonkwo",
                "Technical Recruiter at Harborline Talent",
            ],
            "{rows:#?}"
        );
        assert!(!rows.iter().any(|r| r.contains("Felix")), "{rows:#?}");

        // Nothing matches.
        let rows = search_rows(&sending(0, "zqzq"), 120, 30);
        assert_eq!(rows[0], "To zqzq▏");
        assert!(rows[1].starts_with("Maren Holt · "), "{rows:#?}");
        assert_eq!(rows[3], NO_MATCHES, "{rows:#?}");

        // The post row follows the selected post.
        let rows = search_rows(&sending(1, ""), 120, 30);
        assert!(
            rows[1].starts_with("Tobias Ferreira-Lund · Unpopular opinion"),
            "{rows:#?}"
        );

        // In a narrow picker the headline is cut with `…`.
        let rows = search_rows(&sending(0, "felix"), 50, 20);
        assert_eq!(rows[3], "▌Felix Abernathy", "{rows:#?}");
        let headline = rows[4]
            .strip_prefix('▌')
            .and_then(|r| r.strip_suffix('…'))
            .expect("bar and ellipsis");
        assert!(
            "Software Engineering Intern at Quillfeather Systems".starts_with(headline),
            "{headline:?}"
        );
        assert_eq!(width_of(&rows[4]), send_text_width(50, 20));
    }

    #[test]
    fn a_long_send_filter_shows_its_end() {
        let filter = WIDE.repeat(4);
        let app = sending(0, &filter);
        for (width, height) in [(120, 30), (80, 24), (60, 20)] {
            let buf = buffer(&app, width, height);
            assert_bordered(
                &buf,
                search_popup(width, height),
                &format!("{width}x{height}"),
            );
            let rows = search_rows(&app, width, height);
            let shown = rows[0]
                .strip_prefix("To ")
                .and_then(|r| r.strip_suffix('▏'))
                .expect("label and cursor");
            assert!(filter.ends_with(shown), "{width}x{height}: {shown:?}");
            // `To ` and the cursor take four columns.
            let room = send_text_width(width, height) - 4;
            assert!(
                width_of(shown) <= room && width_of(shown) + 1 >= room,
                "{width}x{height}: {shown:?} should fill {room} columns, less at most one"
            );
        }
    }

    /// The rows of the open thread's last message on Messaging: its author
    /// line, then the body rows, without their indent.
    fn last_message(app: &App, width: u16, height: u16) -> (String, Vec<String>) {
        let body = screen_areas(Rect::new(0, 0, width, height))[1];
        let [_, thread] = Layout::horizontal([
            Constraint::Length(MESSAGING_LIST_WIDTH.min(body.width / 2)),
            Constraint::Min(0),
        ])
        .areas(body);
        let inner = card(" Thread ", false).inner(thread);
        let [_, _, messages, _] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .areas(inner);
        let buf = buffer(app, width, height);
        let rows: Vec<String> = (messages.top()..messages.bottom())
            .map(|y| text_between(&buf, y, messages.left(), messages.right()))
            .map(|r| r.trim_end().to_owned())
            .collect();
        let author = rows
            .iter()
            .rposition(|r| !r.is_empty() && !r.starts_with("  "))
            .expect("a message shows");
        let lines = rows[author + 1..]
            .iter()
            .take_while(|r| !r.is_empty())
            .map(|r| r.strip_prefix("  ").expect("indented body").to_owned())
            .collect();
        (rows[author].clone(), lines)
    }

    #[test]
    fn a_sent_post_shows_on_messaging() {
        let mut app = post_view(0);
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "felix");
        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 30);
        assert!(s.contains(" Post sent "), "{s}");
        assert!(!s.contains(" Send ─"), "the picker closed: {s}");
        assert!(s.contains("╭ Post ─"), "back in the post view: {s}");

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('4'));
        let s = screen(&app, 120, 30);
        let list: Vec<String> = s
            .lines()
            .map(|l| l.chars().take(usize_of(MESSAGING_LIST_WIDTH)).collect())
            .collect();
        let felix = list
            .iter()
            .position(|l| l.contains("Felix Abernathy"))
            .expect("Felix's row");
        assert!(
            list[felix].trim_end().ends_with("now │"),
            "{:?}",
            list[felix]
        );
        assert!(
            list[felix + 1].contains("  You: Shared a post by"),
            "{:?}",
            list[felix + 1]
        );
        assert!(s.contains("4 Messaging (2)"), "the badge stays: {s}");

        // Felix's thread shows it last, wrapped in full.
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        for (width, height) in [(120, 30), (60, 20)] {
            let (author, lines) = last_message(&app, width, height);
            assert_eq!(author, "Jordan Vale · now", "{width}x{height}");
            assert!(lines.len() > 1, "{width}x{height}: wraps: {lines:#?}");
            assert_eq!(lines.join(" "), MAREN_SHARED, "{width}x{height}");
        }
    }

    /// A long post of double-width text, published, so it's first in the feed.
    fn published_wide() -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, &WIDE.repeat(8));
        press(&mut app, KeyCode::Enter);
        app
    }

    /// A long published post of double-width text, with the picker open on it.
    fn sending_a_wide_post() -> App {
        let mut app = published_wide();
        press(&mut app, KeyCode::Char('s'));
        app
    }

    /// Draws each state at every size from 1×1 to 140×40, one thread per
    /// state, and checks that every row of the overlay at `popup(width,
    /// height)` starts and ends with its border and is exactly its width.
    fn assert_overlay_bordered_at_every_size(states: &[(&str, App)], popup: fn(u16, u16) -> Rect) {
        std::thread::scope(|scope| {
            for (name, app) in states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let area = popup(width, height);
                            if area.width < 2 || area.height < 2 {
                                continue;
                            }
                            let buf = terminal.backend().buffer();
                            assert_bordered(buf, area, &format!("{name} at {width}x{height}"));
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn search_stays_inside_its_border_over_a_wide_post() {
        let searching_wide = |query: &str| {
            let mut app = published_wide();
            press(&mut app, KeyCode::Char('/'));
            type_str(&mut app, query);
            app
        };
        let states = [
            ("empty", searching_wide("")),
            ("matching the post", searching_wide("日本語")),
            ("no match", searching_wide("zqzq")),
        ];
        assert_eq!(states[1].1.search_hits("日本語"), [SearchHit::Post(0)]);
        assert_overlay_bordered_at_every_size(&states, search_popup);
    }

    /// Where the composer is on a `width`×`height` screen.
    fn composer_popup(width: u16, height: u16) -> Rect {
        composer_area(screen_areas(Rect::new(0, 0, width, height))[1])
    }

    #[test]
    fn the_composer_stays_inside_its_border_over_a_wide_post() {
        let composing_wide = |draft: &str| {
            let mut app = published_wide();
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, draft);
            app
        };
        let states = [
            ("empty", composing_wide("")),
            ("short draft", composing_wide("Another one")),
            ("wide draft", composing_wide(WIDE)),
        ];
        assert_eq!(states[0].1.mode, Mode::Composer);
        assert_overlay_bordered_at_every_size(&states, composer_popup);
    }

    #[test]
    fn only_the_first_match_in_each_name_is_bold() {
        let inside = search_popup(120, 30).inner(ratatui::layout::Margin::new(1, 1));
        let app = sending(0, "o");
        let buf = buffer(&app, 120, 30);
        // `Okonkwo` matches with its capital: the cell shows the name as it is.
        assert_eq!(bold_runs(&buf, inside), ["o", "o", "O"]);
        // Each one is the first match in its name. The rows inside the border
        // are the filter, the post, the rule, then two per recipient. A name
        // starts after the padding and the selection bar.
        for (row, name) in [(3, "Maren Holt"), (5, "Ravi Tenorio"), (7, "Ines Okonkwo")] {
            let y = inside.y + row;
            let bold: Vec<u16> = (inside.left()..inside.right())
                .filter(|&x| buf[(x, y)].modifier.contains(Modifier::BOLD))
                .collect();
            let at = name.to_lowercase().find('o').expect("o in the name");
            assert_eq!(bold, [inside.x + 2 + u16_of(at)], "{name}");
        }

        // An empty filter bolds nothing, not even the names.
        let buf = buffer(&sending(0, ""), 120, 30);
        assert!(bold_runs(&buf, inside).is_empty());
        // A whole-name match, and the same over the post view.
        let buf = buffer(&sending(0, "FELIX"), 120, 30);
        assert_eq!(bold_runs(&buf, inside), ["Felix"]);
        let mut app = post_view(0);
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "ra");
        let buf = buffer(&app, 120, 30);
        assert_eq!(bold_runs(&buf, inside), ["Ra"]);
    }

    #[test]
    fn the_send_picker_stays_inside_its_border_at_every_size() {
        let long: String = "日本語 send".repeat(375);
        assert_eq!(long.chars().count(), 3_000);
        let post_view_sending = |filter: &str| {
            let mut app = post_view(0);
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('s'));
            type_str(&mut app, filter);
            app
        };
        // The wide post sent to Maren Holt, her thread open on Messaging.
        let mut wide_sent = sending_a_wide_post();
        press(&mut wide_sent, KeyCode::Enter);
        press(&mut wide_sent, KeyCode::Char('4'));
        press(&mut wide_sent, KeyCode::Enter);
        let states = [
            ("feed empty", sending(0, "")),
            ("feed matching", sending(0, "o")),
            ("feed no match", sending(0, "zqzq")),
            ("feed long", sending(0, &long)),
            ("post view matching", post_view_sending("felix")),
            ("post view long", post_view_sending(&long)),
            ("wide post", sending_a_wide_post()),
            ("wide post sent", wide_sent),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let popup = search_popup(width, height);
                            if app.send.is_none() || popup.width < 2 || popup.height < 2 {
                                continue;
                            }
                            let buf = terminal.backend().buffer();
                            assert_bordered(buf, popup, &format!("{name} at {width}x{height}"));
                        }
                    }
                });
            }
        });

        for (name, app) in &states {
            // The header keeps the logo, every tab and every badge.
            let want: Vec<String> = Tab::ALL
                .iter()
                .map(|&t| app.badge(t))
                .filter(|&b| b > 0)
                .map(|b| b.to_string())
                .collect();
            for width in [140, 120, 80, 70, 60] {
                let row = header_row(app, width, 30);
                assert!(row.starts_with("│ in "), "{name} at {width}: {row:?}");
                let (numbers, badges) = tabs_and_badges(&row);
                assert_eq!(numbers, "12345", "{name} at {width}: {row:?}");
                assert_eq!(badges, want, "{name} at {width}: {row:?}");
            }
        }

        // The long filter shows its end, from the feed and the post view.
        for app in [&states[3].1, &states[5].1] {
            let rows = search_rows(app, 120, 30);
            let shown = rows[0]
                .strip_prefix("To ")
                .and_then(|r| r.strip_suffix('▏'))
                .expect("label and cursor");
            assert!(width_of(shown) > 60 && long.ends_with(shown), "{shown:?}");
        }
        // The post view is still underneath, with its comment selected.
        assert_eq!(states[5].1.mode, Mode::PostDetail { comment: 1 });

        // The wide post's first line is cut to fit the row.
        let width = send_text_width(120, 30);
        let post = &search_rows(&states[6].1, 120, 30)[1];
        assert!(post.starts_with("Jordan Vale · a日本語"), "{post:?}");
        assert!(post.ends_with('…'), "{post:?}");
        assert!(
            width_of(post) <= width && width_of(post) + 1 >= width,
            "{post:?}"
        );

        // Sent, the wide post shows in full at the bottom of the thread.
        let app = &states[7].1;
        let message = &app.conversations[0].messages.last().expect("sent").body;
        assert_eq!(
            message,
            &format!("Shared a post by Jordan Vale: {}", WIDE.repeat(8))
        );
        let (author, lines) = last_message(app, 120, 30);
        assert_eq!(author, "Jordan Vale · now");
        // Wrapping splits the wide text anywhere, so compare without spaces.
        assert_eq!(
            lines.concat().replace(' ', ""),
            message.replace(' ', ""),
            "{lines:#?}"
        );
    }

    #[test]
    fn send_hints_and_labels() {
        let footer = |app: &App| {
            screen(app, 80, 24)
                .lines()
                .last()
                .expect("screen has rows")
                .trim()
                .to_owned()
        };
        let feed = App::new();
        let detail = post_view(0);
        let picker = sending(0, "");
        for (app, want) in [
            (
                &feed,
                "j/k move  l like  L react  enter open  r repost  s send  v profile  q quit",
            ),
            (
                &detail,
                "j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit",
            ),
            (&picker, "type filter  ↑/↓ move  enter send  esc cancel"),
        ] {
            assert_eq!(footer(app), want);
            assert!(hints_line(&hints(app)).width() <= 80, "{want}");
            for (key, what) in hints(app) {
                assert_single_width("send hints", key);
                assert_single_width("send hints", what);
            }
        }
        for label in [
            " Send ",
            "To ",
            SEND_PLACEHOLDER,
            NO_MATCHES,
            "Post sent",
            "Shared a post by ",
            " · ",
            "▏",
            "▌",
            "…",
            "─",
        ] {
            assert_single_width("send", label);
        }
    }

    /// The result rows under `heading`, up to the blank row or the end, with
    /// the selection bar taken off.
    fn group(rows: &[String], heading: &str) -> Vec<String> {
        let at = rows
            .iter()
            .position(|r| r == heading)
            .unwrap_or_else(|| panic!("no {heading:?} in {rows:#?}"));
        rows[at + 1..]
            .iter()
            .take_while(|r| !r.is_empty())
            .map(|r| r.trim_start_matches('▌').to_owned())
            .collect()
    }

    /// The headings in the overlay, top to bottom.
    fn headings(rows: &[String]) -> Vec<&str> {
        rows.iter()
            .map(String::as_str)
            .filter(|r| ["People", "Jobs", "Posts", "Comments", "Messages"].contains(r))
            .collect()
    }

    /// The bold runs inside the search overlay at `width`×`height`.
    fn search_bold(app: &App, width: u16, height: u16) -> Vec<String> {
        let buf = buffer(app, width, height);
        let inside = search_popup(width, height).inner(ratatui::layout::Margin::new(1, 1));
        bold_runs(&buf, inside)
    }

    /// The bold runs on the overlay row whose text contains `text`.
    fn bold_on_row(app: &App, width: u16, height: u16, text: &str) -> Vec<String> {
        let buf = buffer(app, width, height);
        let inside = search_popup(width, height).inner(ratatui::layout::Margin::new(1, 1));
        let y = (inside.top()..inside.bottom())
            .find(|&y| text_between(&buf, y, inside.left(), inside.right()).contains(text))
            .unwrap_or_else(|| panic!("no row with {text:?}"));
        bold_runs(
            &buf,
            Rect {
                y,
                height: 1,
                ..inside
            },
        )
    }

    /// Opens conversation `down` on Messaging and sends `text` as a reply.
    fn reply_to(app: &mut App, down: usize, text: &str) {
        press(app, KeyCode::Char('4'));
        for _ in 0..down {
            press(app, KeyCode::Char('j'));
        }
        press(app, KeyCode::Enter);
        type_str(app, text);
        press(app, KeyCode::Enter);
        press(app, KeyCode::Esc);
    }

    #[test]
    fn comments_and_messages_show_under_their_own_headings() {
        let rows = search_rows(&searching("typo"), 120, 30);
        assert!(rows[0].ends_with(" 3 results"), "{rows:#?}");
        assert_eq!(headings(&rows), ["Posts", "Comments", "Messages"]);
        assert_eq!(
            group(&rows, "Comments"),
            [
                "Maren Holt · on Felix Abernathy's post",
                "Welcome aboard. The typo had it coming.",
            ]
        );
        assert_eq!(
            group(&rows, "Messages"),
            ["Felix Abernathy", "On to the next typo."]
        );

        let rows = search_rows(&searching("caching"), 120, 30);
        assert_eq!(headings(&rows), ["Comments", "Messages"]);
        assert_eq!(
            group(&rows, "Comments"),
            [
                "Hana Sorensen · on Maren Holt's post",
                "Would love a write-up of the caching setup.",
            ]
        );
        assert_eq!(
            group(&rows, "Messages"),
            [
                "Maren Holt",
                "Ha. Want to pair on the caching write-up this week?"
            ]
        );

        // Every group at once, in order.
        let mut app = post_view(0);
        comment_on(&mut app, "Brightkettle should copy this");
        reply_to(&mut app, 3, "Did Brightkettle call you back?");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "bright");
        let groups: Vec<&str> = app
            .search_hits("bright")
            .into_iter()
            .map(search_group)
            .collect();
        assert_eq!(
            groups,
            [
                "People", "People", "Jobs", "Posts", "Posts", "Comments", "Messages"
            ]
        );
        // They don't all fit in the box: the end scrolls into view.
        let rows = search_rows(&app, 120, 40);
        assert_eq!(headings(&rows), ["People", "Jobs", "Posts", "Comments"]);
        for _ in 0..6 {
            press(&mut app, KeyCode::Down);
        }
        let rows = search_rows(&app, 120, 40);
        assert_eq!(headings(&rows).last(), Some(&"Messages"));
        assert_eq!(
            group(&rows, "Comments"),
            [
                "Jordan Vale · on Maren Holt's post",
                "Brightkettle should copy this"
            ]
        );
        assert_eq!(
            group(&rows, "Messages"),
            ["Felix Abernathy", "You: Did Brightkettle call you back?"]
        );

        // The new empty prompt.
        let rows = search_rows(&searching(""), 120, 30);
        assert_eq!(
            rows[2],
            "Type to search people, jobs, posts, comments and messages"
        );
        assert_eq!(SEARCH_PROMPT, rows[2]);
    }

    #[test]
    fn a_conversation_shows_its_newest_matching_message() {
        // Ines Okonkwo: both messages match, and your 28h reply is newer.
        let rows = search_rows(&searching("thanks"), 120, 30);
        assert_eq!(headings(&rows), ["Posts", "Messages"]);
        assert_eq!(
            group(&rows, "Messages"),
            [
                "Ines Okonkwo",
                "You: Thanks Ines, I'll keep it in mind.",
                "Felix Abernathy",
                // His only match, not his newest message.
                "Thanks for reviewing my first PR!",
            ]
        );

        // Found by name only: the newest message, with no bold on it.
        let app = searching("felix");
        let rows = search_rows(&app, 120, 30);
        assert_eq!(headings(&rows), ["Posts", "Messages"]);
        assert_eq!(
            group(&rows, "Messages"),
            ["Felix Abernathy", "On to the next typo."]
        );
        assert!(bold_on_row(&app, 120, 30, "On to the next typo.").is_empty());
        assert_eq!(search_bold(&app, 120, 30), ["Felix", "Felix"]);

        // A newer matching reply takes over the row.
        let mut app = App::new();
        reply_to(&mut app, 3, "Thanks again for the review");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "thanks");
        let rows = search_rows(&app, 120, 30);
        assert_eq!(
            group(&rows, "Messages")[2..],
            ["Felix Abernathy", "You: Thanks again for the review"]
        );
    }

    #[test]
    fn bold_marks_only_the_match_in_comment_and_message_rows() {
        let app = searching("typo");
        assert_eq!(search_bold(&app, 120, 30), ["typo"; 3]);
        assert!(bold_on_row(&app, 120, 30, "Maren Holt · on").is_empty());
        assert!(bold_on_row(&app, 120, 30, "Felix Abernathy ").len() <= 1);

        // `You: ` is never bold, even when it would match.
        let mut app = App::new();
        reply_to(&mut app, 3, "See you there");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "you");
        assert_eq!(bold_on_row(&app, 120, 30, "You: See you there"), ["you"]);
        let rows = search_rows(&app, 120, 30);
        assert!(
            group(&rows, "Messages").contains(&"You: See you there".to_owned()),
            "{rows:#?}"
        );
        let app = searching("thanks");
        assert_eq!(
            bold_on_row(&app, 120, 30, "You: Thanks Ines"),
            ["Thanks"],
            "the prefix isn't bold"
        );
        assert_eq!(search_bold(&app, 120, 30), ["thanks", "Thanks", "Thanks"]);

        // The commenter, the label and the post author are never bold.
        let mut app = post_view(0);
        comment_on(&mut app, "Holt's team rocks");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "holt");
        let rows = search_rows(&app, 120, 30);
        assert_eq!(
            group(&rows, "Comments"),
            ["Jordan Vale · on Maren Holt's post", "Holt's team rocks"]
        );
        assert!(bold_on_row(&app, 120, 30, "Jordan Vale · on Maren Holt's post").is_empty());
        assert_eq!(bold_on_row(&app, 120, 30, "Holt's team rocks"), ["Holt"]);
        // The post's author line, the comment body and the conversation name.
        assert_eq!(search_bold(&app, 120, 30), ["Holt"; 3]);
    }

    #[test]
    fn excerpts_for_matches_deep_in_a_long_comment_and_message() {
        let text = format!(
            "Notes from the offsite. {}and last of all zebracorn.",
            "We talked about plans and more plans. ".repeat(6)
        );
        let mut app = post_view(0);
        comment_on(&mut app, &text);
        reply_to(&mut app, 3, &text);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "zebracorn");
        for (width, height) in [(120, 30), (60, 20)] {
            let rows = search_rows(&app, width, height);
            assert_eq!(headings(&rows), ["Comments", "Messages"], "{width}");
            let comment = &group(&rows, "Comments")[1];
            let message = &group(&rows, "Messages")[1];
            let excerpt = comment.strip_prefix('…').expect("an excerpt");
            assert!(excerpt.ends_with("zebracorn."), "{width}: {comment:?}");
            assert!(text.ends_with(excerpt), "{width}: {excerpt:?}");
            assert!(starts_a_word(&text, excerpt), "{width}: {excerpt:?}");
            let excerpt = message.strip_prefix("You: …").expect("prefix, excerpt");
            assert!(excerpt.ends_with("zebracorn."), "{width}: {message:?}");
            assert!(text.ends_with(excerpt), "{width}: {excerpt:?}");
            assert!(starts_a_word(&text, excerpt), "{width}: {excerpt:?}");
            assert_eq!(search_bold(&app, width, height), ["zebracorn"; 2]);
            // Both fill the row, short of at most one word.
            let room = usize_of(search_popup(width, height).width) - 5;
            for row in [comment, message] {
                assert!(
                    width_of(row) <= room && width_of(row) + 6 > room,
                    "{room}: {row:?}"
                );
            }
        }

        // `İ` lowercases longer: the excerpt and the bold stay exact.
        let text = format!(
            "{}İstanbul office opening",
            "We talked about plans and more plans. ".repeat(3)
        );
        let mut app = post_view(0);
        comment_on(&mut app, &text);
        reply_to(&mut app, 3, &text);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "stan");
        for (width, height) in [(120, 30), (60, 20), (40, 20)] {
            let rows = search_rows(&app, width, height);
            assert_eq!(headings(&rows), ["Comments", "Messages"], "{width}");
            let comment = &group(&rows, "Comments")[1];
            let message = &group(&rows, "Messages")[1];
            assert!(comment.starts_with('…'), "{width}: {comment:?}");
            assert!(message.starts_with("You: …"), "{width}: {message:?}");
            for row in [comment, message] {
                assert!(row.contains("İstanbul"), "{width}: {row:?}");
            }
            assert_eq!(search_bold(&app, width, height), ["stan"; 2], "{width}");
        }
    }

    #[test]
    fn a_read_conversation_shows_the_same_row_as_an_unread_one() {
        let cells = |app: &App| {
            let buf = buffer(app, 120, 30);
            let popup = search_popup(120, 30);
            (popup.top()..popup.bottom())
                .flat_map(|y| (popup.left()..popup.right()).map(move |x| (x, y)))
                .map(|xy| buf[xy].clone())
                .collect::<Vec<_>>()
        };
        let mut unread = App::new();
        press(&mut unread, KeyCode::Char('4'));
        press(&mut unread, KeyCode::Char('/'));
        type_str(&mut unread, "ravi");
        assert!(unread.conversations[1].unread);

        let mut read = App::new();
        press(&mut read, KeyCode::Char('4'));
        press(&mut read, KeyCode::Char('j'));
        press(&mut read, KeyCode::Enter);
        press(&mut read, KeyCode::Esc);
        press(&mut read, KeyCode::Char('k'));
        press(&mut read, KeyCode::Char('/'));
        type_str(&mut read, "ravi");
        assert!(!read.conversations[1].unread);
        assert_eq!(cells(&read), cells(&unread));
        let rows = search_rows(&read, 120, 30);
        assert_eq!(
            group(&rows, "Messages"),
            ["Ravi Tenorio", "No agenda, just catching up."]
        );
    }

    #[test]
    fn enter_on_a_comment_far_down_shows_it_selected_at_80x24() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "roadmap");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        let s = screen(&app, 80, 24);
        let row = s
            .lines()
            .find(|l| l.contains("Next quarter's roadmap."))
            .unwrap_or_else(|| panic!("the comment shows:\n{s}"));
        assert!(row.contains("┃ Next quarter's roadmap."), "selected:\n{s}");
        assert!(s.contains("┃ Wendell Achterberg · 4d"), "{s}");

        // It only shows because the view scrolled to it.
        app.mode = Mode::PostDetail { comment: 0 };
        let s = screen(&app, 80, 24);
        assert!(!s.contains("Next quarter's roadmap."), "{s}");
    }

    #[test]
    fn long_comments_and_replies_stay_inside_the_search_border_at_every_size() {
        let long = format!("{}bright終了", "日本語 search ".repeat(272));
        assert_eq!(long.chars().count(), 3_000);
        let mut base = post_view(0);
        comment_on(&mut base, &long);
        reply_to(&mut base, 3, &long);
        assert_eq!(base.posts[0].comments[3].body, long);
        assert_eq!(
            base.conversations[3].messages.last().expect("sent").body,
            long
        );
        let open = |app: &App, keys: &[KeyCode], query: &str, down: usize| {
            let mut app = App {
                posts: app.posts.clone(),
                conversations: app.conversations.clone(),
                ..App::new()
            };
            for &k in keys {
                press(&mut app, k);
            }
            press(&mut app, KeyCode::Char('/'));
            type_str(&mut app, query);
            for _ in 0..down {
                press(&mut app, KeyCode::Down);
            }
            app
        };
        // Felix Abernathy's thread, with the long reply, open on Messaging.
        let thread = [
            KeyCode::Char('4'),
            KeyCode::Char('j'),
            KeyCode::Char('j'),
            KeyCode::Char('j'),
            KeyCode::Enter,
            KeyCode::Esc,
        ];
        let states = [
            ("every group", open(&base, &[], "bright", 0)),
            ("every group, last", open(&base, &[], "bright", 10)),
            ("cjk only", open(&base, &[], "終了", 0)),
            ("cjk only, last", open(&base, &[], "終了", 1)),
            ("cjk word", open(&base, &[], "日本語", 1)),
            (
                "over the post view",
                open(&base, &[KeyCode::Enter], "bright", 6),
            ),
            ("over the thread", open(&base, &thread, "search", 1)),
        ];
        assert_eq!(states[6].1.open_chat, Some(3));
        let kinds = |app: &App, query: &str| {
            let mut groups: Vec<&str> = app
                .search_hits(query)
                .into_iter()
                .map(search_group)
                .collect();
            groups.dedup();
            groups
        };
        assert_eq!(
            kinds(&states[0].1, "bright"),
            ["People", "Jobs", "Posts", "Comments", "Messages"]
        );
        assert_eq!(kinds(&states[2].1, "終了"), ["Comments", "Messages"]);
        assert_overlay_bordered_at_every_size(&states, search_popup);

        // The match near the end shows, bold, in both.
        let app = &states[2].1;
        assert_eq!(search_bold(app, 120, 30), ["終了"; 2]);
        let rows = search_rows(app, 120, 30);
        let comment = &group(&rows, "Comments")[1];
        let message = &group(&rows, "Messages")[1];
        let excerpt = comment.strip_prefix('…').expect("an excerpt");
        assert!(
            long.ends_with(excerpt) && width_of(excerpt) > 60,
            "{comment:?}"
        );
        let excerpt = message.strip_prefix("You: …").expect("prefix, excerpt");
        assert!(
            long.ends_with(excerpt) && width_of(excerpt) > 60,
            "{message:?}"
        );
    }

    #[test]
    fn comment_and_message_labels_are_single_width() {
        for label in [
            SEARCH_PROMPT,
            "Comments",
            "Messages",
            " · on ",
            "'s post",
            "You: ",
        ] {
            assert_single_width("search", label);
        }
    }

    // ------------------------------------------------------------ Profiles

    /// The rows of the body on a `width`×`height` screen, trimmed on the right.
    fn body_rows(app: &App, width: u16, height: u16) -> Vec<String> {
        let s = screen(app, width, height);
        let rows: Vec<String> = s.lines().map(|l| l.trim_end().to_owned()).collect();
        rows[3..rows.len() - 1].to_vec()
    }

    fn footer_at_80(app: &App) -> String {
        screen(app, 80, 24)
            .lines()
            .last()
            .expect("screen has rows")
            .trim()
            .to_owned()
    }

    /// The profile's cards on a `width`×`height` screen.
    fn profile_rects(app: &App, width: u16, height: u16) -> Vec<(Rect, &'static str)> {
        let page = app.profile_page.expect("a profile is open");
        let body = screen_areas(Rect::new(0, 0, width, height))[1];
        profile_cards(app, &page, body)
            .into_iter()
            .map(|c| (c.area, c.title))
            .collect()
    }

    #[test]
    fn a_profile_shows_its_four_cards() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('v'));
        let rows = body_rows(&app, 120, 30);
        let inside = |row: &str| {
            row.trim_start_matches(['│', ' '])
                .trim_end_matches(['│', ' '])
                .to_owned()
        };
        assert!(rows[0].starts_with("╭──"), "{:?}", rows[0]);
        assert_eq!(
            inside(&rows[1]),
            format!("Maren Holt · 1st{}Message", " ".repeat(92))
        );
        assert_eq!(inside(&rows[2]), "Staff Engineer at Quillfeather Systems");
        assert_eq!(inside(&rows[3]), "Lisbon, Portugal · 38 mutual connections");
        assert!(rows[5].starts_with("╭ About ─"), "{:?}", rows[5]);
        assert_eq!(
            inside(&rows[6]),
            "I make build systems fast and boring. Fifteen years of backend work, the last five on Quillfeather's developer"
        );
        assert!(rows[9].starts_with("╭ Experience ─"), "{:?}", rows[9]);
        assert_eq!(
            rows[10..14].iter().map(|r| inside(r)).collect::<Vec<_>>(),
            [
                "Staff Engineer",
                "Quillfeather Systems · 2021 - present",
                "Senior Software Engineer",
                "Ferngrove Analytics · 2015 - 2021",
            ]
        );
        assert!(rows[15].starts_with("╭ Activity ─"), "{:?}", rows[15]);
        assert_eq!(
            inside(&rows[16]),
            "▌I'm happy to share that our team cut the CI queue from 40 minutes to 6."
        );
        assert_eq!(inside(&rows[17]), "▌342 reactions · 3 comments");
        assert!(rows[18].starts_with("╰"), "{:?}", rows[18]);

        // The selected post has the bar and background, and Activity the
        // light blue border, the top card a gray one.
        let buf = buffer(&app, 120, 30);
        assert_eq!(buf[(2, 19)].symbol(), "▌");
        assert_eq!(buf[(3, 19)].bg, HIGHLIGHT_BG);
        assert_eq!(buf[(0, 18)].fg, LIGHT_BLUE);
        assert_eq!(buf[(0, 3)].fg, BORDER);
        // Message is a button, on blue.
        let x = u16_of(column_of(&rows[1], "Message").expect("shown"));
        assert_eq!(buf[(x, 4)].bg, BLUE);
        // The header still shows the tab it was opened from.
        assert!(header_row(&app, 120, 30).contains("1 Home"));
    }

    #[test]
    fn the_action_follows_the_person() {
        let top_row = |app: &App| body_rows(app, 120, 30)[1].clone();
        let invitation = network_profile(1, "");
        let row = top_row(&invitation);
        assert!(row.contains("Baptiste Moreau · 2nd"), "{row:?}");
        assert!(row.ends_with("Ignore   Accept  │"), "{row:?}");
        let rows = body_rows(&invitation, 120, 30);
        assert!(rows[3].contains("Lyon, France · 3 mutual connections"));
        assert!(rows.iter().any(|r| r.contains("No recent posts")));

        // Accepted on the profile: 1st, and a connection you can message.
        let mut accepted = network_profile(1, "a");
        accepted.status = None;
        let row = top_row(&accepted);
        assert!(row.contains("Baptiste Moreau · 1st"), "{row:?}");
        assert!(
            !row.contains("Accept") && !row.contains("Ignore"),
            "{row:?}"
        );
        assert!(row.ends_with(" Message  │"), "{row:?}");

        // Ignored: still 2nd, and no button.
        let row = top_row(&network_profile(0, "x"));
        assert!(row.contains("Noor Haddad · 2nd"), "{row:?}");
        assert!(row.trim_end_matches(['│', ' ']).ends_with("2nd"), "{row:?}");

        // A suggestion: + Connect, then Pending, then + Connect again.
        let row = top_row(&network_profile(3, ""));
        assert!(row.contains("Amara Lindgren · 2nd"), "{row:?}");
        assert!(row.contains("+ Connect"), "{row:?}");
        let row = top_row(&network_profile(3, "c"));
        assert!(
            row.contains("◷ Pending") && !row.contains("Connect"),
            "{row:?}"
        );
        let row = top_row(&network_profile(3, "cc"));
        assert!(row.contains("+ Connect"), "{row:?}");

        // A connection without a conversation: Message, for a new one.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('v'));
        let row = top_row(&app);
        assert!(row.contains("Tobias Ferreira-Lund · 1st"), "{row:?}");
        assert!(row.ends_with(" Message  │"), "{row:?}");
    }

    #[test]
    fn your_own_profile_shows_your_connections_and_posts() {
        let mut app = own_profile(&["hello", "Second post"]);
        let rows = body_rows(&app, 120, 30);
        let text = rows.join("\n");
        assert!(rows[1].contains("│ Jordan Vale "), "{:?}", rows[1]);
        assert!(!rows[1].contains(" · "), "no degree: {:?}", rows[1]);
        assert!(rows[2].contains("Software Engineer at Quillfeather Systems"));
        assert!(rows[3].contains("312 connections"), "{:?}", rows[3]);
        assert!(!text.contains("About") && !text.contains("Experience"));
        assert!(!text.contains("Message") && !text.contains("Connect"));
        assert!(rows[5].starts_with("╭ Activity"), "{:?}", rows[5]);
        assert!(
            rows[6].contains("▌Second post"),
            "newest first: {:?}",
            rows[6]
        );
        assert!(rows[7].contains("▌0 reactions · 0 comments"));
        assert!(rows[8].contains(" hello"), "{:?}", rows[8]);
        press(&mut app, KeyCode::Char('j'));
        let rows = body_rows(&app, 120, 30);
        assert!(rows[8].contains("▌hello"), "{:?}", rows[8]);
        assert!(!rows[6].contains('▌'));

        // The connection count is live.
        let mut app = network_profile(0, "");
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "hi");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('v'));
        assert!(body_rows(&app, 120, 30)[3].contains("313 connections"));
    }

    #[test]
    fn activity_counts_are_live() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('l'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Nice");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('v'));
        let text = body_rows(&app, 120, 30).join("\n");
        assert!(text.contains("343 reactions · 4 comments"), "{text}");
    }

    #[test]
    fn every_profile_shows_all_four_cards_at_80x24() {
        let app = App::new();
        for m in &app.members {
            let mut app = App::new();
            app.profile_page = Some(ProfilePage {
                name: m.name,
                post: 0,
            });
            let titles: Vec<&str> = profile_rects(&app, 80, 24).iter().map(|c| c.1).collect();
            assert_eq!(titles, ["", ABOUT, EXPERIENCE, ACTIVITY], "{}", m.name);
            let text = body_rows(&app, 80, 24).join("\n");
            assert!(text.contains(m.headline), "{}", m.name);
        }
    }

    #[test]
    fn short_screens_drop_about_then_experience_but_keep_the_selection() {
        let app = network_profile(1, "");
        let titles = |app: &App, w, h| -> Vec<&'static str> {
            profile_rects(app, w, h).iter().map(|c| c.1).collect()
        };
        assert_eq!(titles(&app, 60, 20), ["", EXPERIENCE, ACTIVITY]);
        assert_eq!(titles(&app, 30, 16), ["", ACTIVITY]);
        // The top card always comes first, at the top of the body.
        for height in 4..=40 {
            let cards = profile_rects(&app, 60, height);
            assert_eq!(cards[0].0.y, 3, "{height}");
            assert_eq!(cards[0].1, "", "{height}");
        }

        // A member with four posts at 80x24: Activity needs only room for one,
        // so About and Experience stay, and the selected post scrolls into
        // the rows Activity has.
        let mut app = App::new();
        for post in &mut app.posts[1..4] {
            post.author = "Maren Holt";
        }
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.activity("Maren Holt"), [0, 1, 2, 3]);
        assert_eq!(titles(&app, 80, 24), ["", ABOUT, EXPERIENCE, ACTIVITY]);
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        let text = body_rows(&app, 80, 24).join("\n");
        assert!(
            text.contains("▌Five years at Pinecrest Studio today."),
            "{text}"
        );
        assert!(text.contains("╭ About"), "{text}");

        // Twelve posts of yours at 80x24: the last one, selected, is on screen.
        let posts: Vec<String> = (1..=12).map(|i| format!("Post number {i}")).collect();
        let posts: Vec<&str> = posts.iter().map(String::as_str).collect();
        let mut app = own_profile(&posts);
        for _ in 0..11 {
            press(&mut app, KeyCode::Char('j'));
        }
        let rows = body_rows(&app, 80, 24);
        assert!(
            rows.iter().any(|r| r.contains("▌Post number 1 ")),
            "{}",
            rows.join("\n")
        );
        assert!(rows[1].contains("Jordan Vale"));
    }

    #[test]
    fn a_narrow_top_card_puts_the_action_on_its_own_row() {
        let app = network_profile(4, "");
        // `Theo Vasquez-Hart · 2nd` and `+ Connect` need 34 columns inside.
        let rows = body_rows(&app, 38, 20);
        assert!(
            rows[1].contains("Theo Vasquez-Hart · 2nd  + Connect"),
            "{:?}",
            rows[1]
        );
        let rows = body_rows(&app, 37, 20);
        assert_eq!(rows[1], "│ Theo Vasquez-Hart · 2nd           │");
        assert_eq!(rows[4], "│ + Connect                         │");
        // Narrower still, the name is cut and the degree kept.
        let rows = body_rows(&app, 20, 20);
        assert_eq!(rows[1], "│ Theo Vasq… · 2nd │");
    }

    /// Your profile, with a long published post of double-width text.
    fn own_wide() -> App {
        let mut app = published_wide();
        press(&mut app, KeyCode::Char('v'));
        app
    }

    #[test]
    fn profiles_stay_inside_their_borders_at_every_size() {
        let mut states: Vec<(&str, App)> = every_state()
            .into_iter()
            .filter(|(name, _)| name.starts_with("profile"))
            .collect();
        states.push(("profile wide", own_wide()));
        for row in [0, 2, 5] {
            states.push(("profile network", network_profile(row, "")));
        }
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let buf = terminal.backend().buffer();
                            let body = screen_areas(Rect::new(0, 0, width, height))[1];
                            for (area, title) in profile_rects(app, width, height) {
                                assert!(
                                    area.y >= body.y && area.bottom() <= body.bottom(),
                                    "{name} {title:?} at {width}x{height}"
                                );
                                if area.height >= 2 && area.width >= 2 {
                                    assert_bordered(
                                        buf,
                                        area,
                                        &format!("{name} {title:?} at {width}x{height}"),
                                    );
                                }
                            }
                        }
                    }
                });
            }
        });
        // The wide post's first line fills its row to within one column.
        let app = &own_wide();
        let page = app.profile_page.expect("open");
        let body = screen_areas(Rect::new(0, 0, 60, 20))[1];
        let activity = profile_cards(app, &page, body)
            .into_iter()
            .find(|c| c.title == ACTIVITY)
            .expect("Activity shows");
        let buf = buffer(app, 60, 20);
        let inner = card(ACTIVITY, true).inner(activity.area);
        let row = text_between(&buf, inner.y, inner.x + 1, inner.right());
        assert!(row.starts_with("a日本語"), "{row:?}");
        assert!(
            width_of(row.trim_end()) >= usize_of(inner.width) - 2,
            "{row:?}"
        );
        assert!(row.trim_end().ends_with('…'), "{row:?}");
    }

    #[test]
    fn profile_hints_and_labels() {
        let cases = [
            (
                App::new(),
                "j/k move  l like  L react  enter open  r repost  s send  v profile  q quit",
            ),
            (
                every_state().remove(2).1,
                "j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit",
            ),
            (
                {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('2'));
                    app
                },
                "j/k move  a accept  x ignore  c connect  v profile  tab next  1-5 tabs  q quit",
            ),
            (
                {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('4'));
                    app
                },
                "j/k move  enter open  n new  u read  s star  x delete  f filter  q quit",
            ),
            (
                network_profile(0, ""),
                "a accept  x ignore  esc back  1-5 tabs  q quit",
            ),
            (
                network_profile(3, ""),
                "c connect  esc back  1-5 tabs  q quit",
            ),
            (
                {
                    let mut app = network_profile(3, "c");
                    app.status = None;
                    app
                },
                "c withdraw  esc back  1-5 tabs  q quit",
            ),
            (
                {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('v'));
                    app
                },
                "enter open  m message  x remove  esc back  1-5 tabs  q quit",
            ),
            (
                own_profile(&["hello"]),
                "enter open  esc back  1-5 tabs  q quit",
            ),
        ];
        for (app, want) in &cases {
            assert_eq!(footer_at_80(app), *want);
            assert!(hints_line(&hints(app)).width() <= 80, "{want}");
            for (key, what) in hints(app) {
                assert_single_width("profile hints", key);
                assert_single_width("profile hints", what);
            }
        }
        // My Network fills the line exactly; the post view and Home have room.
        assert_eq!(hints_line(&hints(&cases[1].0)).width(), 78);
        assert_eq!(hints_line(&hints(&cases[2].0)).width(), 80);
        assert_eq!(hints_line(&hints(&cases[0].0)).width(), 76);
        for label in [
            ABOUT,
            EXPERIENCE,
            ACTIVITY,
            NO_RECENT_POSTS,
            " Message ",
            "Ignore",
            " Accept ",
            "+ Connect",
            "◷ Pending",
            " · 1st",
            " · 2nd",
            " mutual connections",
            " connections",
        ] {
            assert_single_width("profile", label);
        }
    }

    /// A profile of `name` with exactly `posts` posts (the first ones in
    /// `posts` are given to them, and their own others to Wendell
    /// Achterberg), opened from the Home feed.
    fn profile_with_posts(name: &'static str, posts: usize, keys: &str) -> App {
        let mut app = App::new();
        for (i, post) in app.posts.iter_mut().enumerate() {
            if i < posts {
                post.author = name;
            } else if post.author == name {
                post.author = "Wendell Achterberg";
            }
        }
        app.profile_page = Some(ProfilePage { name, post: 0 });
        type_str(&mut app, keys);
        app.status = None;
        app
    }

    #[test]
    fn profile_footers_name_only_what_works() {
        // (whose, keys typed on the profile, the action's hints)
        let people = [
            ("Noor Haddad", "", "a accept  x ignore  "),
            ("Amara Lindgren", "", "c connect  "),
            ("Amara Lindgren", "c", "c withdraw  "),
            ("Maren Holt", "", "m message  x remove  "),
            ("Tobias Ferreira-Lund", "", "m message  x remove  "),
            ("Noor Haddad", "a", "m message  x remove  "),
            ("Noor Haddad", "x", ""),
            ("Jordan Vale", "", ""),
            // A connection removed (`x`, `y`) is a suggestion again.
            ("Maren Holt", "xy", "c connect  "),
            ("Noor Haddad", "axy", "c connect  "),
        ];
        for (name, keys, action) in people {
            for (posts, moves) in [(0, ""), (1, "enter open  "), (2, "j/k posts  enter open  ")] {
                let app = profile_with_posts(name, posts, keys);
                assert_eq!(app.activity(name).len(), posts, "{name}");
                let want = format!("{moves}{action}esc back  1-5 tabs  q quit");
                assert_eq!(
                    footer_at_80(&app),
                    want,
                    "{name} {keys:?} with {posts} posts"
                );
                assert!(hints_line(&hints(&app)).width() <= 72, "{want}");
            }
        }
        // The widest a profile footer gets: a connection with two posts,
        // one column wider than an invitation with two.
        let app = profile_with_posts("Maren Holt", 2, "");
        assert_eq!(
            footer_at_80(&app),
            "j/k posts  enter open  m message  x remove  esc back  1-5 tabs  q quit"
        );
        assert_eq!(hints_line(&hints(&app)).width(), 72);
        let app = profile_with_posts("Noor Haddad", 2, "");
        assert_eq!(hints_line(&hints(&app)).width(), 71);
    }

    #[test]
    fn the_post_view_footer_names_x_delete_only_for_your_comment() {
        let footer = |app: &App| footer_at_80(app);
        let others = "j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit";
        let yours = "j/k comments  l like  L react  x delete  s send  v profile  esc back  q quit";

        // Maren Holt's post: a seed comment, then yours, then a seed one again.
        let mut app = post_view(0);
        assert_eq!(footer(&app), others);
        comment_on(&mut app, "Nice");
        app.status = None;
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });
        assert_eq!(footer(&app), yours);
        assert_eq!(hints_line(&hints(&app)).width(), 78);
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(footer(&app), others);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('x'));
        app.status = None;
        assert_eq!(footer(&app), others, "deleted, Hana Sorensen's is selected");

        // Lucia Brandt's post: no comments to move between, so no `j/k`.
        let mut app = post_view(7);
        assert_eq!(app.selected_post().map(|p| p.author), Some("Lucia Brandt"));
        assert_eq!(
            footer(&app),
            "l like  L react  r repost  s send  v profile  esc back  q quit"
        );
        comment_on(&mut app, "Thanks");
        app.status = None;
        assert_eq!(
            footer(&app),
            "l like  L react  x delete  s send  v profile  esc back  q quit"
        );
        // A repost card's post view follows the original's comments.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('r'));
        select_first_card(&mut app);
        press(&mut app, KeyCode::Enter);
        assert!(app.feed[app.post_sel].repost);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        assert_eq!(
            footer(&app),
            "l like  L react  x delete  s send  v profile  esc back  q quit"
        );
    }

    fn select_first_card(app: &mut App) {
        while app.post_sel > 0 {
            press(app, KeyCode::Char('k'));
        }
    }

    /// The keys a hint stands for.
    fn hint_keys(key: &str) -> Vec<KeyCode> {
        match key {
            "j/k" => vec![KeyCode::Char('j'), KeyCode::Char('k')],
            "1-5" => ('1'..='5').map(KeyCode::Char).collect(),
            "enter" => vec![KeyCode::Enter],
            "esc" => vec![KeyCode::Esc],
            "tab" => vec![KeyCode::Tab],
            k => vec![KeyCode::Char(k.chars().next().expect("a key"))],
        }
    }

    /// Whether pressing `code` on a fresh `make()` changes the screen or quits.
    /// A toast left from setting the state up is cleared first, since any key
    /// would clear it.
    fn acts(make: &dyn Fn() -> App, code: KeyCode) -> bool {
        let mut app = make();
        app.status = None;
        let before = screen(&app, 120, 30);
        press(&mut app, code);
        app.should_quit || screen(&app, 120, 30) != before
    }

    #[test]
    fn every_key_a_footer_names_does_something() {
        type Make = Box<dyn Fn() -> App>;
        let states: Vec<(&str, Make, &[char])> = vec![
            (
                "Noor, no posts",
                Box::new(|| network_profile(0, "")),
                &['j', 'k', '\n', 'c', 'm'],
            ),
            (
                "Noor, 1 post",
                Box::new(|| profile_with_posts("Noor Haddad", 1, "")),
                &['j', 'k', 'c', 'm'],
            ),
            (
                "Noor, 2 posts",
                Box::new(|| profile_with_posts("Noor Haddad", 2, "")),
                &['c', 'm'],
            ),
            (
                "Amara",
                Box::new(|| network_profile(3, "")),
                &['j', 'k', '\n', 'a', 'x', 'm'],
            ),
            (
                "Amara pending",
                Box::new(|| profile_with_posts("Amara Lindgren", 0, "c")),
                &['j', 'k', '\n', 'a', 'x', 'm'],
            ),
            (
                "Maren",
                Box::new(|| {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('v'));
                    app
                }),
                &['j', 'k', 'a', 'c'],
            ),
            (
                "Maren, 2 posts",
                Box::new(|| profile_with_posts("Maren Holt", 2, "")),
                &['a', 'c'],
            ),
            (
                "Tobias",
                Box::new(|| profile_with_posts("Tobias Ferreira-Lund", 0, "")),
                &['j', 'k', '\n', 'a', 'c'],
            ),
            (
                "Noor accepted",
                Box::new(|| network_profile(0, "a")),
                &['j', 'k', '\n', 'a', 'c'],
            ),
            (
                "Maren, removing",
                Box::new(|| profile_with_posts("Maren Holt", 1, "x")),
                &[],
            ),
            (
                "Maren, removed",
                Box::new(|| profile_with_posts("Maren Holt", 1, "xy")),
                &['j', 'k', 'a', 'x', 'm'],
            ),
            (
                "you, 3 posts",
                Box::new(|| own_profile(&["a", "b", "c"])),
                &['a', 'x', 'c', 'm'],
            ),
            ("post view", Box::new(|| post_view(0)), &[]),
            (
                "post view, yours",
                Box::new(|| {
                    let mut app = post_view(0);
                    comment_on(&mut app, "Nice");
                    app
                }),
                &[],
            ),
            (
                "post view, no comments",
                Box::new(|| post_view(7)),
                &['j', 'k', 'x'],
            ),
            (
                "jobs, no saved jobs",
                Box::new(|| {
                    let mut app = App::new();
                    type_str(&mut app, "3sffff");
                    app
                }),
                &['j', 'k', 's', 'e', 'J', 'K'],
            ),
            (
                "post view, your only comment",
                Box::new(|| {
                    let mut app = post_view(7);
                    comment_on(&mut app, "Thanks");
                    app
                }),
                &['j', 'k'],
            ),
        ];
        for (name, make, inert) in &states {
            let app = make();
            let hinted: Vec<&str> = hints(&app).iter().map(|h| h.0).collect();
            for key in &hinted {
                assert!(
                    hint_keys(key)
                        .into_iter()
                        .any(|code| acts(make.as_ref(), code)),
                    "{name}: {key:?} is in the footer but does nothing"
                );
            }
            for &ch in *inert {
                let code = if ch == '\n' {
                    KeyCode::Enter
                } else {
                    KeyCode::Char(ch)
                };
                let hint = match ch {
                    'j' | 'k' => "j/k".to_owned(),
                    '\n' => "enter".to_owned(),
                    _ => ch.to_string(),
                };
                assert!(
                    !hinted.contains(&hint.as_str()),
                    "{name}: {hint:?} is in the footer"
                );
                assert!(!acts(make.as_ref(), code), "{name}: {ch:?} does something");
            }
        }
    }

    // ---------------------------------------------------------------- Cursor

    #[test]
    fn around_cursor_shows_the_end_the_start_or_the_cursor_a_third_in() {
        // With the cursor at the end it is exactly `tail`, and at the start
        // the start, at every width.
        for text in ["hello world", WIDE, "ab日", "日本語"] {
            for width in 0..=width_of(text) + 2 {
                assert_eq!(
                    around_cursor(text, text.len(), width),
                    (tail(text, width), ""),
                    "{text:?} at {width}"
                );
                assert_eq!(
                    around_cursor(text, 0, width),
                    ("", head(text, width)),
                    "{text:?} at {width}"
                );
            }
        }
        // A text that fits shows whole, wherever the cursor is.
        assert_eq!(around_cursor("abc", 1, 10), ("a", "bc"));
        // The end, while it keeps a third of the width before the cursor.
        assert_eq!(around_cursor("abcdefghij", 8, 6), ("efgh", "ij"));
        assert_eq!(around_cursor("abcdefghij", 6, 6), ("ef", "ghij"));
        // Otherwise the cursor sits a third of the way in.
        assert_eq!(around_cursor("abcdefghij", 5, 6), ("de", "fghi"));
        assert_eq!(around_cursor("abcdefghij", 3, 6), ("bc", "defg"));
        assert_eq!(around_cursor("abcdefghij", 1, 6), ("a", "bcdef"));
        // A double-width character is never split.
        assert_eq!(around_cursor("日本語", 3, 3), ("", "本"));
        assert_eq!(around_cursor("日本語x", 3, 6), ("日", "本語"));
        // A context of one column can't hold `本`, so none shows.
        assert_eq!(around_cursor("日本語x", 6, 4), ("", "語x"));

        // Everywhere: the two parts meet at the cursor and fit the width,
        // and moving the cursor never moves the window the other way.
        for text in ["hello world, and more", WIDE, "a日b本c語d"] {
            let stops: Vec<usize> = text
                .char_indices()
                .map(|(i, _)| i)
                .chain([text.len()])
                .collect();
            for width in 0..=30 {
                let mut last_start = 0;
                for &cursor in &stops {
                    let (before, after) = around_cursor(text, cursor, width);
                    assert!(
                        text[..cursor].ends_with(before),
                        "{text:?} {cursor} {width}"
                    );
                    assert!(
                        text[cursor..].starts_with(after),
                        "{text:?} {cursor} {width}"
                    );
                    assert!(width_of(before) + width_of(after) <= width);
                    let start = cursor - before.len();
                    assert!(
                        start >= last_start,
                        "{text:?} {cursor} {width}: jumped back"
                    );
                    last_start = start;
                }
            }
        }
    }

    #[test]
    fn wrap_with_cursor_finds_the_cursors_row() {
        let at = |text: &str, cursor: usize, width: usize| {
            let mut field = TextField::from(text);
            let mut app = App::new();
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, text);
            press(&mut app, KeyCode::Home);
            for _ in 0..text[..cursor].chars().count() {
                press(&mut app, KeyCode::Right);
            }
            field.clone_from(&app.draft);
            wrap_with_cursor(&field, width)
        };
        let rows = |r: &[&str]| r.iter().map(|&r| r.to_owned()).collect::<Vec<_>>();
        assert_eq!(at("abcdef", 0, 3), (rows(&["▏ab", "cde", "f"]), 0));
        assert_eq!(at("abcdef", 3, 3), (rows(&["abc", "▏de", "f"]), 1));
        assert_eq!(at("abcdef", 6, 3), (rows(&["abc", "def", "▏"]), 2));
        assert_eq!(at("a日本", 1, 3), (rows(&["a▏", "日", "本"]), 0));
        assert_eq!(at("a日本", 4, 3), (rows(&["a日", "▏本"]), 1));
    }

    const COMPOSER: &[KeyCode] = &[KeyCode::Char('p')];
    const COMMENT: &[KeyCode] = &[KeyCode::Enter, KeyCode::Char('c')];
    const REPLY: &[KeyCode] = &[KeyCode::Char('4'), KeyCode::Enter];
    const SEARCH: &[KeyCode] = &[KeyCode::Char('/')];
    const SEND: &[KeyCode] = &[KeyCode::Char('s')];

    /// A box opened on the seed with `open`, `text` typed, then `keys`.
    fn in_box(open: &[KeyCode], text: &str, keys: &[KeyCode]) -> App {
        let mut app = App::new();
        for &code in open {
            press(&mut app, code);
        }
        type_str(&mut app, text);
        for &code in keys {
            press(&mut app, code);
        }
        app
    }

    /// Where a box is on a `width`×`height` screen, if it shows.
    type BoxArea = fn(u16, u16) -> Option<Rect>;

    /// Where the reply box is on a `width`×`height` screen, with a thread open.
    fn reply_box(width: u16, height: u16) -> Option<Rect> {
        let body = screen_areas(Rect::new(0, 0, width, height))[1];
        let [_, thread] = messaging_areas(body);
        let [.., reply] = thread_areas(card(" Thread ", false).inner(thread));
        Some(reply)
    }

    fn composer_box(width: u16, height: u16) -> Option<Rect> {
        Some(composer_popup(width, height))
    }

    fn search_box(width: u16, height: u16) -> Option<Rect> {
        Some(search_popup(width, height))
    }

    /// The text rows inside `area`'s border, from `first` rows below the
    /// top border, trimmed.
    fn rows_in(buf: &Buffer, area: Rect, first: u16) -> Vec<String> {
        (area.top() + first..area.bottom().saturating_sub(1))
            .map(|y| {
                text_between(buf, y, area.left() + 1, area.right() - 1)
                    .trim()
                    .to_owned()
            })
            .collect()
    }

    /// The first text row of a box: the draft's first row in the composer
    /// (below the name and a blank line), the only row elsewhere.
    fn box_row(app: &App, area: Rect, width: u16, height: u16) -> String {
        let first = if app.mode == Mode::Composer { 3 } else { 1 };
        rows_in(&buffer(app, width, height), area, first).swap_remove(0)
    }

    #[test]
    fn the_cursor_shows_in_the_middle_of_every_box() {
        let middle = [KeyCode::Left; 4];
        let (w, h) = (120, 30);
        let row = |open, area: BoxArea| {
            let app = in_box(open, "Nice one", &middle);
            box_row(&app, area(w, h).expect("the box shows"), w, h)
        };
        assert_eq!(row(COMMENT, comment_box), "Nice▏ one");
        assert_eq!(row(REPLY, reply_box), "Nice▏ one");
        assert_eq!(row(COMPOSER, composer_box), "Nice▏ one");
        assert_eq!(row(SEND, search_box), "To Nice▏ one");
        let search = row(SEARCH, search_box);
        assert!(search.starts_with("⌕ Nice▏ one"), "{search:?}");
        // The top bar's search box too.
        let app = in_box(SEARCH, "Nice one", &middle);
        let header = header_row(&app, w, h);
        assert!(header.contains("⌕ Nice▏ one "), "{header:?}");
        // The cursor goes between characters: none is drawn over.
        let app = in_box(COMMENT, "Nice one", &middle);
        let area = comment_box(w, h).expect("the box shows");
        let buf = buffer(&app, w, h);
        let x = area.left() + 2;
        let cells: String = (x..x + 9).map(|x| buf[(x, area.y + 1)].symbol()).collect();
        assert_eq!(cells, "Nice▏ one");
        assert_eq!(buf[(x + 4, area.y + 1)].fg, LIGHT_BLUE);
        assert_eq!(buf[(x + 5, area.y + 1)].fg, buf[(x, area.y + 1)].fg);
    }

    #[test]
    fn a_long_text_shows_its_start_with_the_cursor_there_and_its_end_as_before() {
        let long = format!("Start {}", WIDE.repeat(4));
        let boxes: [(&str, &[KeyCode], BoxArea, &str); 5] = [
            ("comment box", COMMENT, comment_box, ""),
            ("reply box", REPLY, reply_box, ""),
            ("composer", COMPOSER, composer_box, ""),
            ("search", SEARCH, search_box, "⌕ "),
            ("send picker", SEND, search_box, "To "),
        ];
        for (name, open, area, label) in boxes {
            let typed = in_box(open, &long, &[]);
            let start = in_box(open, &long, &[KeyCode::Home]);
            let back = in_box(open, &long, &[KeyCode::Home, KeyCode::End]);
            for (w, h) in [(120, 30), (80, 24), (60, 20)] {
                let area = area(w, h).expect("the box shows");
                // The start, the cursor before it, as much as fits.
                let row = box_row(&start, area, w, h);
                let shown = row
                    .strip_prefix(label)
                    .and_then(|r| r.strip_prefix('▏'))
                    .unwrap_or_else(|| panic!("{name} at {w}x{h}: {row:?}"));
                assert!(shown.starts_with("Start a日"), "{name} at {w}x{h}: {row:?}");
                assert!(
                    long.starts_with(shown.split("  ").next().unwrap_or(shown)),
                    "{name} at {w}x{h}: {row:?}"
                );
                // At the end, exactly what it showed before the cursor moved.
                assert_eq!(
                    screen(&back, w, h),
                    screen(&typed, w, h),
                    "{name} at {w}x{h}"
                );
                if open != COMPOSER {
                    let row = box_row(&typed, area, w, h);
                    assert!(row.contains('▏'), "{name} at {w}x{h}: {row:?}");
                    let end = row.split('▏').next().unwrap_or("");
                    let end = end.strip_prefix(label).unwrap_or(end);
                    assert!(long.ends_with(end), "{name} at {w}x{h}: {row:?}");
                }
            }
            // The top bar shows the start too.
            if open == SEARCH {
                let header = header_row(&start, 120, 30);
                assert!(header.contains("⌕ ▏Start a日"), "{header:?}");
                assert_eq!(header_row(&back, 120, 30), header_row(&typed, 120, 30));
            }
        }
    }

    #[test]
    fn a_composer_draft_taller_than_the_box_shows_the_cursors_row() {
        let draft = format!("First row {}", "and then some more words ".repeat(30));
        let (w, h) = (120, 30);
        let popup = composer_popup(w, h);
        let inner = card(" Create a post ", true).inner(popup);
        let shown = |app: &App| rows_in(&buffer(app, w, h), popup, 3);
        let room = shown(&in_box(COMPOSER, "", &[])).len();
        let wrapped = |cursor: usize| {
            let (before, after) = draft.split_at(cursor);
            hard_wrap(&format!("{before}▏{after}"), usize_of(inner.width))
        };
        assert!(wrapped(0).len() > room + 4, "the draft must not fit");

        // The cursor on the first row: the first rows show.
        let start = in_box(COMPOSER, &draft, &[KeyCode::Home]);
        let rows = shown(&start);
        assert!(rows[0].starts_with("▏First row"), "{rows:#?}");
        let expected: Vec<String> = wrapped(0)
            .iter()
            .take(room)
            .map(|r| r.trim().to_owned())
            .collect();
        assert_eq!(rows, expected);

        // On a middle row, that row shows, at the top.
        let mut middle = in_box(COMPOSER, &draft, &[KeyCode::Home]);
        for _ in 0..200 {
            press(&mut middle, KeyCode::Right);
        }
        let rows = shown(&middle);
        let all = wrapped(200);
        let row = all
            .iter()
            .position(|r| r.contains('▏'))
            .expect("the cursor");
        assert!(row > 0 && row + room < all.len(), "a middle row: {row}");
        assert!(rows[0].contains('▏'), "{rows:#?}");
        assert_eq!(rows[0], all[row].trim());

        // At the end, as before the cursor could move: the last rows.
        let typed = in_box(COMPOSER, &draft, &[]);
        let back = in_box(COMPOSER, &draft, &[KeyCode::Home, KeyCode::End]);
        assert_eq!(screen(&back, w, h), screen(&typed, w, h));
        let rows = shown(&typed);
        assert!(rows.last().is_some_and(|r| r.ends_with('▏')), "{rows:#?}");
    }

    #[test]
    fn every_box_keeps_its_cursor_inside_its_border_at_every_size() {
        let long = "日本語 text".repeat(375);
        let right_1500: Vec<KeyCode> = [KeyCode::Home]
            .into_iter()
            .chain([KeyCode::Right; 1500])
            .collect();
        let positions: [(&str, &str, &[KeyCode]); 6] = [
            ("empty", "", &[]),
            ("start", &long, &[KeyCode::Home]),
            ("middle", &long, &right_1500),
            ("end", &long, &[]),
            ("after a wide char", &long, &[KeyCode::Home, KeyCode::Right]),
            ("before a wide char", &long, &[KeyCode::Left; 8]),
        ];
        let boxes: [(&str, &[KeyCode], BoxArea); 5] = [
            ("composer", COMPOSER, composer_box),
            ("comment box", COMMENT, comment_box),
            ("reply box", REPLY, reply_box),
            ("search", SEARCH, search_box),
            ("send picker", SEND, search_box),
        ];
        let states: Vec<(String, App, BoxArea)> = boxes
            .iter()
            .flat_map(|&(name, open, area)| {
                positions.iter().map(move |&(at, text, keys)| {
                    let app = in_box(open, text, keys);
                    (format!("{name}, {at}"), app, area)
                })
            })
            .collect();
        std::thread::scope(|scope| {
            for (name, app, area) in &states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let what = format!("{name} at {width}x{height}");
                            let buf = terminal.backend().buffer();
                            // The top bar's search box, whenever it shows.
                            let header = screen_areas(Rect::new(0, 0, width, height))[0];
                            if app.search.is_some()
                                && header.height >= 3
                                && header_fit(app, width.saturating_sub(2)).0
                            {
                                let row = text_between(buf, 1, 0, width);
                                assert_eq!(row.matches('▏').count(), 1, "{what}: {row:?}");
                            }
                            let Some(area) = area(width, height) else {
                                continue;
                            };
                            if area.width < 2 || area.height < 2 {
                                continue;
                            }
                            assert_bordered(buf, area, &what);
                            // Wherever the box has room inside its border
                            // and padding, the cursor is there, once.
                            let inside = card("", true).inner(area);
                            if inside.width >= 1 && inside.height >= 1 {
                                let rows = rows_in(buf, area, 1).concat();
                                let cursors = rows.matches('▏').count();
                                assert_eq!(cursors, 1, "{what}: {rows:?}");
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn short_boxes_keep_their_input_row() {
        // The reply box is whole whenever the thread has 3 rows, and is
        // what's left below that; the rows above give way first.
        for height in 0..=40 {
            let inner = Rect::new(0, 0, 20, height);
            let [head, rule, messages, reply] = thread_areas(inner);
            assert_eq!(reply.height, height.min(3), "{height}");
            assert_eq!(reply.bottom(), inner.bottom(), "{height}");
            let above = head.height + rule.height + messages.height;
            assert_eq!(above, height - reply.height, "{height}");
        }
        // The overlays give a lone row to the input row.
        assert_eq!(input_first(Rect::new(0, 0, 9, 1))[0].height, 1);
        // On a 9-row screen the Send picker's inside is one row: the filter,
        // not the post line. Search there shows its query and cursor too. At
        // 12x9 that row is 4 columns: `To ` and the cursor.
        assert_eq!(
            box_row(&in_box(SEND, "fe", &[]), search_popup(12, 9), 12, 9),
            "To ▏"
        );
        let (w, h) = (30, 9);
        let area = search_popup(w, h);
        assert_eq!(card("", true).inner(area).height, 1);
        let send = in_box(SEND, "fe", &[KeyCode::Left]);
        assert_eq!(box_row(&send, area, w, h), "To f▏e");
        let search = in_box(SEARCH, "ty", &[KeyCode::Left]);
        let row = box_row(&search, area, w, h);
        assert!(row.starts_with("⌕ t▏y"), "{row:?}");
        // In a row too narrow for the label, the label gives way, not the
        // cursor.
        let row = |line: Line| {
            line.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        };
        let typo = TextField::from("typo");
        assert_eq!(row(search_input(&typo, 0, 2)), "⌕▏");
        assert_eq!(row(search_input(&typo, 0, 1)), "▏");
        assert_eq!(row(send_input(&typo, 3)), "To▏");
        assert_eq!(row(send_input(&TextField::default(), 1)), "▏");
        // The composer drops its blank line, then its name, before the
        // draft's row. Its inside is 6 rows shorter than the screen.
        let composer = in_box(COMPOSER, "draft", &[]);
        let shown = |h: u16| -> Vec<String> {
            rows_in(&buffer(&composer, 40, h), composer_popup(40, h), 1)
                .into_iter()
                .map(|r| r.split(" ·").next().unwrap_or("").to_owned())
                .collect()
        };
        assert_eq!(shown(9), ["Jordan Vale", "", "draft▏"]);
        assert_eq!(shown(8), ["Jordan Vale", "draft▏"]);
        assert_eq!(shown(7), ["draft▏"]);
    }

    #[test]
    fn text_box_footers_name_the_cursor_keys_once_there_is_text() {
        let footer = |app: &App| {
            screen(app, 80, 24)
                .lines()
                .last()
                .expect("screen has rows")
                .trim()
                .to_owned()
        };
        for (open, empty) in [
            (
                COMPOSER,
                "type write  backspace delete  enter publish  esc discard",
            ),
            (
                COMMENT,
                "type write  backspace delete  enter post  esc cancel",
            ),
            (
                REPLY,
                "type write  backspace delete  enter send  esc back to list",
            ),
            (SEARCH, "type search  ↑/↓ move  enter open  esc close"),
            (SEND, "type filter  ↑/↓ move  enter send  esc cancel"),
        ] {
            let app = in_box(open, "", &[]);
            assert_eq!(footer(&app), empty, "nothing for the arrows to move over");
            let mut app = in_box(open, "Nice one", &[]);
            assert_eq!(footer(&app), format!("{empty}  ←/→ cursor"));
            assert!(hints_line(&hints(&app)).width() <= 80);
            for (key, what) in hints(&app) {
                assert_single_width("text box hints", key);
                assert_single_width("text box hints", what);
            }
            // Both keys do something there.
            let before = screen(&app, 120, 30);
            press(&mut app, KeyCode::Left);
            let moved = screen(&app, 120, 30);
            assert_ne!(moved, before, "← moves the cursor");
            press(&mut app, KeyCode::Right);
            assert_ne!(screen(&app, 120, 30), moved, "→ moves it back");
            assert_eq!(screen(&app, 120, 30), before);
        }
    }

    // ---------------------------------------------------------- Job filters

    /// Jobs after typing `keys` there, with any toast cleared.
    fn jobs_after(keys: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        type_str(&mut app, keys);
        app.status = None;
        app
    }

    /// The five filters, each with the keys that reach it from a fresh Jobs
    /// tab and the jobs it shows in the seed.
    const FILTERS: [(&str, &str, &[&str]); 5] = [
        (
            "",
            "All",
            &[
                "Senior Rust Engineer",
                "Terminal UI Designer",
                "Site Reliability Engineer",
                "Developer Advocate",
                "Data Engineer",
                "Engineering Manager, Build Tools",
            ],
        ),
        (
            "f",
            "Remote",
            &["Senior Rust Engineer", "Developer Advocate"],
        ),
        (
            "ff",
            "Hybrid",
            &["Terminal UI Designer", "Engineering Manager, Build Tools"],
        ),
        (
            "fff",
            "On-site",
            &["Site Reliability Engineer", "Data Engineer"],
        ),
        ("ffff", "Saved", &["Senior Rust Engineer"]),
    ];

    /// The Jobs list card on a `width`×`height` screen.
    fn job_list_card(width: u16, height: u16) -> Rect {
        jobs_areas(screen_areas(Rect::new(0, 0, width, height))[1])[0]
    }

    /// Row `y` of `rect` on `buf`, cell by cell.
    fn rect_row(buf: &Buffer, rect: Rect, y: u16) -> String {
        (rect.left()..rect.right())
            .map(|x| buf[(x, y)].symbol())
            .collect()
    }

    /// The filter row inside the list card's border and padding, trimmed.
    fn filter_text(app: &App, width: u16, height: u16) -> String {
        let card = job_list_card(width, height);
        let row = rect_row(&buffer(app, width, height), card, card.y + 1);
        let inside: String = row.chars().skip(1).take(row.chars().count() - 2).collect();
        inside.trim().to_owned()
    }

    #[test]
    fn the_filter_row_marks_the_active_pill_at_120_and_80() {
        let at_80 = [
            "All  Remote  Hybrid …",
            "All  Remote  Hybrid …",
            "All  Remote  Hybrid …",
            "… Remote  Hybrid  On-site …",
            "… Hybrid  On-site  Saved",
        ];
        for ((keys, label, _), narrow) in FILTERS.iter().zip(at_80) {
            let app = jobs_after(keys);
            assert_eq!(app.job_filter.label(), *label);
            assert_eq!(
                filter_text(&app, 120, 30),
                "All  Remote  Hybrid  On-site  Saved",
                "{label}"
            );
            assert_eq!(filter_text(&app, 80, 24), narrow, "{label}");

            // Exactly the active pill's cells are bold, light blue and
            // underlined; the other pills and the markers are dim.
            for (width, height) in [(120, 30), (80, 24)] {
                let buf = buffer(&app, width, height);
                let card = job_list_card(width, height);
                let y = card.y + 1;
                let row = rect_row(&buf, card, y);
                let start = column_of(&row, &format!(" {label}"))
                    .unwrap_or_else(|| panic!("{label} at {width}: {row:?}"))
                    + 1;
                let marked: Vec<usize> = (0..usize_of(card.width))
                    .filter(|&x| {
                        let cell = &buf[(card.x + u16_of(x), y)];
                        cell.modifier.contains(Modifier::UNDERLINED)
                    })
                    .collect();
                assert_eq!(
                    marked,
                    (start..start + label.len()).collect::<Vec<_>>(),
                    "{label} at {width}: {row:?}"
                );
                for x in marked {
                    let cell = &buf[(card.x + u16_of(x), y)];
                    assert_eq!(cell.fg, LIGHT_BLUE, "{label} at {width}");
                    assert!(cell.modifier.contains(Modifier::BOLD), "{label}");
                }
                for (i, ch) in row.chars().enumerate() {
                    let cell = &buf[(card.x + u16_of(i), y)];
                    if ch.is_alphanumeric() || ch == '…' {
                        let active = (start..start + label.len()).contains(&i);
                        assert_eq!(cell.fg == DIM, !active, "{label} at {width}: {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_filter_lists_its_jobs_below_the_filter_row() {
        for (keys, label, titles) in FILTERS {
            let app = jobs_after(keys);
            let s = screen(&app, 120, 40);
            for job in crate::data::jobs() {
                assert_eq!(
                    s.contains(job.title),
                    titles.contains(&job.title),
                    "{label}: {}\n{s}",
                    job.title
                );
            }
            // In seed order, three rows each, from the row under the pills,
            // the first selected.
            let card = job_list_card(120, 40);
            let buf = buffer(&app, 120, 40);
            for (n, title) in titles.iter().enumerate() {
                let y = card.y + 2 + 3 * u16_of(n);
                let row = rect_row(&buf, card, y);
                let bar = if n == 0 { '▌' } else { ' ' };
                assert!(
                    row.starts_with(&format!("│ {bar}{title}")),
                    "{label} row {n}: {row:?}"
                );
            }
        }
    }

    #[test]
    fn the_list_title_counts_the_jobs_shown() {
        let top = |app: &App, width: u16, height: u16| {
            let card = job_list_card(width, height);
            rect_row(&buffer(app, width, height), card, card.y)
        };
        let want = [
            "╭ Jobs for you ─",
            "╭ Jobs for you · Remote (2) ─",
            "╭ Jobs for you · Hybrid (2) ─",
            "╭ Jobs for you · On-site (2) ─",
            "╭ Jobs for you · Saved (1) ─",
        ];
        for ((keys, label, _), want) in FILTERS.iter().zip(want) {
            let app = jobs_after(keys);
            for (width, height) in [(120, 30), (80, 24)] {
                let row = top(&app, width, height);
                assert!(row.starts_with(want), "{label} at {width}: {row:?}");
            }
        }
        // The empty list counts 0, and a narrow card drops `Jobs for you`.
        let empty = jobs_after("sffff");
        assert!(top(&empty, 120, 30).starts_with("╭ Jobs for you · Saved (0) ─"));
        assert!(top(&jobs_after("f"), 60, 20).starts_with("╭ Remote (2) ─"));
        assert!(top(&jobs_after(""), 60, 20).starts_with("╭ Jobs for you ─"));

        // At every width the title stays between the corners: the long one,
        // the short one, or the short one cut with `…`.
        for (keys, label, titles) in FILTERS.iter().skip(1) {
            let app = jobs_after(keys);
            let long = format!("Jobs for you · {label} ({})", titles.len());
            let short = format!("{label} ({})", titles.len());
            for width in 1..=140 {
                let card = job_list_card(width, 10);
                if card.width < 2 {
                    continue;
                }
                let row = top(&app, width, 10);
                assert!(
                    row.starts_with('╭') && row.ends_with('╮'),
                    "{label} at {width}: {row:?}"
                );
                let title = row.trim_matches(['╭', '╮', '─']).trim();
                assert!(
                    title.is_empty()
                        || title == long
                        || title == short
                        || title.ends_with('…') && short.starts_with(title.trim_end_matches('…')),
                    "{label} at {width}: {row:?}"
                );
                let room = usize_of(card.width) - 2;
                if width_of(&long) + 2 <= room {
                    assert_eq!(title, long, "{label} at {width}");
                } else if width_of(&short) + 2 <= room {
                    assert_eq!(title, short, "{label} at {width}");
                }
            }
        }
    }

    #[test]
    fn an_empty_list_says_so_and_selects_no_job() {
        let app = jobs_after("sffff");
        assert!(app.shown_jobs().is_empty());
        for (width, height) in [(120, 30), (80, 24), (60, 20)] {
            let s = screen(&app, width, height);
            assert!(s.contains("No saved jobs"), "{width}:\n{s}");
            assert!(s.contains("Select a job"), "{width}:\n{s}");
            assert!(!s.contains('▌'), "nothing selected at {width}:\n{s}");
            assert!(!s.contains("Senior Rust"), "no job at {width}:\n{s}");
            assert!(!s.contains("About the job"), "no details at {width}:\n{s}");
            assert!(!s.contains("more "), "nothing to scroll at {width}:\n{s}");
        }
        assert_eq!(job_scroll_max(&app, Size::new(60, 20)), 0);

        // Any other filter with nothing to show says `No jobs match`.
        let mut app = App::new();
        app.jobs
            .retain(|j| j.workplace != crate::data::Workplace::Remote);
        type_str(&mut app, "3f");
        assert!(app.shown_jobs().is_empty());
        let s = screen(&app, 120, 30);
        assert!(
            s.contains("No jobs match") && !s.contains("No saved jobs"),
            "{s}"
        );
        assert!(s.contains("Jobs for you · Remote (0)"), "{s}");
        assert!(s.contains("Select a job"), "{s}");
    }

    #[test]
    fn unsaving_under_saved_empties_the_list_on_screen() {
        let mut app = jobs_after("ffff");
        assert!(screen(&app, 120, 30).contains("Senior Rust Engineer ★"));
        press(&mut app, KeyCode::Char('s'));
        let s = screen(&app, 120, 30);
        assert!(s.contains(" Job unsaved "), "{s}");
        assert!(
            s.contains("No saved jobs") && !s.contains("Senior Rust"),
            "{s}"
        );
        assert!(s.contains("Jobs for you · Saved (0)"), "{s}");
        // The profile card's count follows.
        press(&mut app, KeyCode::Char('1'));
        assert!(screen(&app, 120, 30).contains("Saved jobs         0"));
    }

    #[test]
    fn the_filter_row_keeps_the_active_label_and_fits_at_every_width() {
        let labels: Vec<&str> = JobFilter::ALL.iter().map(|f| f.label()).collect();
        for active in JobFilter::ALL {
            let label = active.label();
            for width in 0..=60 {
                let line = filter_row(active, width);
                let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                assert!(line.width() <= width.max(1), "{label} at {width}: {text:?}");
                if width_of(label) <= width {
                    // Whole pills, in order, holding the active one in full.
                    let words: Vec<&str> = text.split_whitespace().collect();
                    let pills: Vec<&str> = words.iter().copied().filter(|w| *w != "…").collect();
                    assert!(pills.contains(&label), "{label} at {width}: {text:?}");
                    let first = labels
                        .iter()
                        .position(|l| *l == pills[0])
                        .unwrap_or_else(|| panic!("{label} at {width}: {text:?}"));
                    assert_eq!(
                        pills,
                        labels[first..first + pills.len()],
                        "{label} at {width}"
                    );
                    // A `…` exactly where pills are left out.
                    let more_before = first > 0;
                    let more_after = first + pills.len() < labels.len();
                    if words.len() > pills.len() || more_before || more_after {
                        let lone = pills.len() == 1 && words.len() == 1;
                        if !lone {
                            assert_eq!(words[0] == "…", more_before, "{label} at {width}");
                            assert_eq!(
                                words.last() == Some(&"…"),
                                more_after,
                                "{label} at {width}"
                            );
                        }
                    }
                } else if width > 0 {
                    assert!(text.ends_with('…'), "{label} at {width}: {text:?}");
                }
                if width > 35 {
                    assert_eq!(text, " All  Remote  Hybrid  On-site  Saved", "{width}");
                }
            }
        }
    }

    #[test]
    fn the_jobs_list_stays_inside_its_card_at_every_size() {
        let mut no_match = App::new();
        no_match
            .jobs
            .retain(|j| j.workplace != crate::data::Workplace::Remote);
        type_str(&mut no_match, "3f");
        let mut states: Vec<(String, App)> = FILTERS
            .iter()
            .map(|(keys, label, _)| ((*label).to_owned(), jobs_after(keys)))
            .collect();
        states.push(("no saved jobs".to_owned(), jobs_after("sffff")));
        states.push(("no jobs match".to_owned(), no_match));
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let label = app.job_filter.label();
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let card = job_list_card(width, height);
                            if card.width < 2 || card.height < 2 {
                                continue;
                            }
                            let buf = terminal.backend().buffer();
                            for y in card.top()..card.bottom() {
                                let row = rect_row(buf, card, y);
                                let (l, r) = match y {
                                    _ if y == card.top() => ('╭', '╮'),
                                    _ if y + 1 == card.bottom() => ('╰', '╯'),
                                    _ => ('│', '│'),
                                };
                                assert!(
                                    row.starts_with(l) && row.ends_with(r),
                                    "{name} at {width}x{height}, row {y}: {row:?}"
                                );
                            }
                            // The active pill shows whole whenever the inside
                            // of the card has room for it.
                            let inner = usize_of(card.width.saturating_sub(4));
                            if card.height >= 3 && width_of(label) <= inner {
                                let row = rect_row(buf, card, card.y + 1);
                                assert!(row.contains(label), "{name} at {width}x{height}: {row:?}");
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn jobs_footers_name_only_what_works() {
        // Fitted to the screen as the event loop does, at 80×24 (where every
        // seed job's details fit) and at 80×20 (where the Senior Rust
        // Engineer's don't).
        let fitted = |keys: &str, height: u16| {
            let mut app = jobs_after(keys);
            fit(&mut app, 80, height);
            app
        };
        let footer = |app: &App, height: u16| {
            screen(app, 80, height)
                .lines()
                .last()
                .expect("screen has rows")
                .trim()
                .to_owned()
        };
        let cases = [
            (
                "",
                24,
                "j/k move  s save  e easy apply  f filter  1-5 tabs  q quit",
            ),
            (
                "",
                20,
                "j/k move  s save  e easy apply  f filter  1-5 tabs  q quit  J/K scroll",
            ),
            (
                "f",
                20,
                "j/k move  s save  e easy apply  f filter  1-5 tabs  q quit  J/K scroll",
            ),
            (
                "ffff",
                24,
                "s save  e easy apply  f filter  1-5 tabs  q quit",
            ),
            (
                "ffff",
                20,
                "s save  e easy apply  f filter  1-5 tabs  q quit  J/K scroll",
            ),
            ("sffff", 24, "f filter  1-5 tabs  q quit"),
            ("sffff", 20, "f filter  1-5 tabs  q quit"),
        ];
        for (keys, height, want) in cases {
            let app = fitted(keys, height);
            assert_eq!(footer(&app, height), want, "{keys:?} at 80x{height}");
            assert!(hints_line(&hints(&app)).width() <= 80, "{keys:?}");
            // `J/K scroll` is there exactly when `J` moves the details.
            let mut moved = fitted(keys, height);
            let before = screen(&moved, 80, height);
            press(&mut moved, KeyCode::Char('J'));
            fit(&mut moved, 80, height);
            assert_eq!(
                want.contains("J/K"),
                screen(&moved, 80, height) != before,
                "{keys:?} at 80x{height}"
            );
        }
        assert_eq!(hints_line(&hints(&fitted("", 20))).width(), 72);
        // With one job, `j` and `k` have nowhere to go.
        for key in ['j', 'k'] {
            let mut app = jobs_after("ffff");
            let before = screen(&app, 120, 30);
            press(&mut app, KeyCode::Char(key));
            assert_eq!(screen(&app, 120, 30), before, "{key}");
        }
        // No other tab but Messaging, which has its own filters, says
        // `f filter`.
        for tab in ['1', '2', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            assert!(!footer_at_80(&app).contains("filter"), "tab {tab}");
        }
    }

    #[test]
    fn j_scrolls_a_filtered_job_to_its_end_and_no_further() {
        for (keys, label, _) in FILTERS {
            let mut app = jobs_after(keys);
            press(&mut app, KeyCode::Char('j'));
            for _ in 0..30 {
                fit(&mut app, 60, 20);
                press(&mut app, KeyCode::Char('J'));
            }
            fit(&mut app, 60, 20);
            assert!(app.job_scroll_max > 0, "{label} overflows at 60x20");
            assert_eq!(app.job_scroll, app.job_scroll_max, "{label}");
            let (top, rows, bottom) = job_card_rows(&app, 60, 20);
            assert!(
                top.contains("↑ more") && !bottom.contains("↓ more"),
                "{label}"
            );
            assert!(!rows.last().expect("rows").is_empty(), "{label}: {rows:?}");
            // The first `K` moves the text at once.
            press(&mut app, KeyCode::Char('K'));
            let (_, _, bottom) = job_card_rows(&app, 60, 20);
            assert!(bottom.contains("↓ more"), "{label}");
        }
    }

    // --------------------------------------------------------- New message

    /// The Messaging thread card on a `width`×`height` screen.
    fn thread_card(width: u16, height: u16) -> Rect {
        let body = screen_areas(Rect::new(0, 0, width, height))[1];
        messaging_areas(body)[1]
    }

    /// The rows inside the thread card's border, trimmed.
    fn thread_rows(app: &App, width: u16, height: u16) -> Vec<String> {
        rows_in(&buffer(app, width, height), thread_card(width, height), 1)
    }

    /// The conversation rows inside the Messaging list card's border,
    /// trimmed: below the pill row.
    fn list_rows(app: &App, width: u16, height: u16) -> Vec<String> {
        let body = screen_areas(Rect::new(0, 0, width, height))[1];
        rows_in(&buffer(app, width, height), messaging_areas(body)[0], 2)
    }

    #[test]
    fn the_new_message_picker_lists_your_connections() {
        let app = in_box(NEW_MESSAGE, "", &[]);
        let (w, h) = (120, 30);
        let popup = search_popup(w, h);
        let buf = buffer(&app, w, h);
        let top = text_between(&buf, popup.top(), popup.left(), popup.right());
        assert!(top.starts_with("╭ New message ─"), "{top:?}");
        assert_eq!(buf[(popup.left(), popup.top())].fg, LIGHT_BLUE);
        let rows = search_rows(&app, w, h);
        // `To `, the dim placeholder and the cursor, then a rule.
        assert_eq!(rows[0], "To Type a name▏", "{rows:#?}");
        assert_eq!(buf[(popup.left() + 5, popup.top() + 1)].fg, DIM);
        assert!(rows[1].chars().all(|c| c == '─'), "the rule: {rows:#?}");
        // Every connection, name then headline, the first selected.
        assert_eq!(
            rows[2..20],
            [
                "▌Maren Holt",
                "▌Staff Engineer at Quillfeather Systems",
                "Tobias Ferreira-Lund",
                "Product Manager at Brightkettle",
                "Ines Okonkwo",
                "Technical Recruiter at Harborline Talent",
                "Casey Lindqvist",
                "Design Lead at Pinecrest Studio",
                "Ravi Tenorio",
                "Engineering Manager at Quillfeather Systems",
                "Hana Sorensen",
                "Data Scientist at Brightkettle",
                "Felix Abernathy",
                "Software Engineering Intern at Quillfeather Systems",
                "Lucia Brandt",
                "Workplace Experience Manager at Quillfeather Systems",
                "Wendell Achterberg",
                "Founder at Tinderbox Robotics",
            ],
            "{rows:#?}"
        );
        assert!(rows[20..].iter().all(String::is_empty), "{rows:#?}");
        assert_eq!(buf[(popup.left() + 4, popup.top() + 3)].bg, HIGHLIGHT_BG);
        // Messaging is still underneath, with its badge.
        assert!(header_row(&app, w, h).contains("4 Messaging (2)"));

        // A filter: the cursor after it, only the matches, the first match
        // in each name bold, and the selection moved.
        let app = in_box(NEW_MESSAGE, "lu", &[KeyCode::Down]);
        let rows = search_rows(&app, w, h);
        assert_eq!(rows[0], "To lu▏", "{rows:#?}");
        assert_eq!(
            rows[2..6],
            [
                "Tobias Ferreira-Lund",
                "Product Manager at Brightkettle",
                "▌Lucia Brandt",
                "▌Workplace Experience Manager at Quillfeather Systems",
            ],
            "{rows:#?}"
        );
        assert!(rows[6..].iter().all(String::is_empty), "{rows:#?}");
        let inside = card("", true).inner(popup);
        assert_eq!(bold_runs(&buffer(&app, w, h), inside), ["Lu", "Lu"]);

        // Nothing matches.
        let rows = search_rows(&in_box(NEW_MESSAGE, "zqzq", &[]), w, h);
        assert_eq!(rows[0], "To zqzq▏");
        assert_eq!(rows[2], NO_MATCHES, "{rows:#?}");
    }

    #[test]
    fn the_new_message_picker_at_80x24_scrolls_to_the_selection() {
        let (w, h) = (80, 24);
        let rows = search_rows(&in_box(NEW_MESSAGE, "", &[]), w, h);
        assert_eq!(rows[0], "To Type a name▏");
        assert_eq!(rows[2], "▌Maren Holt");
        assert!(!rows.iter().any(|r| r.contains("Wendell")), "{rows:#?}");
        let width = send_text_width(w, h);
        for row in &rows {
            assert!(width_of(row) <= width, "{row:?}");
        }
        // The last connection, selected, scrolls into view at the bottom.
        let rows = search_rows(&in_box(NEW_MESSAGE, "", &[KeyCode::Down; 8]), w, h);
        let n = rows.len();
        assert_eq!(rows[n - 2], "▌Wendell Achterberg", "{rows:#?}");
        assert_eq!(rows[n - 1], "▌Founder at Tinderbox Robotics");
        assert!(!rows.iter().any(|r| r.contains("Maren")), "{rows:#?}");
        assert_eq!(rows[0], "To Type a name▏", "the filter row stays");
    }

    #[test]
    fn a_long_new_message_filter_shows_its_end_and_its_start() {
        let long = format!("Start {}", WIDE.repeat(4));
        let typed = in_box(NEW_MESSAGE, &long, &[]);
        let start = in_box(NEW_MESSAGE, &long, &[KeyCode::Home]);
        let back = in_box(NEW_MESSAGE, &long, &[KeyCode::Home, KeyCode::End]);
        for (w, h) in [(120, 30), (80, 24), (60, 20)] {
            let width = send_text_width(w, h);
            let row = &search_rows(&typed, w, h)[0];
            let end = row
                .strip_prefix("To ")
                .and_then(|r| r.strip_suffix('▏'))
                .unwrap_or_else(|| panic!("{w}x{h}: {row:?}"));
            assert!(long.ends_with(end) && width_of(end) + 6 >= width, "{row:?}");
            assert!(width_of(row) <= width, "{w}x{h}: {row:?}");
            let row = &search_rows(&start, w, h)[0];
            assert!(row.starts_with("To ▏Start a日"), "{w}x{h}: {row:?}");
            assert!(width_of(row) <= width, "{w}x{h}: {row:?}");
            assert_eq!(screen(&back, w, h), screen(&typed, w, h), "{w}x{h}");
        }
    }

    #[test]
    fn an_empty_thread_shows_a_prompt_over_a_focused_reply_box() {
        for (w, h) in [(120, 30), (80, 24)] {
            let app = in_box(NEW_THREAD, "", &[]);
            assert_eq!(app.new_chat, Some("Tobias Ferreira-Lund"));
            let card_area = thread_card(w, h);
            let buf = buffer(&app, w, h);
            let top = text_between(&buf, card_area.top(), card_area.left(), card_area.right());
            assert!(top.starts_with("╭ Tobias Ferreira-Lund ─"), "{top:?}");
            let rows = thread_rows(&app, w, h);
            assert_eq!(rows[0], "Tobias Ferreira-Lund", "{rows:#?}");
            assert_eq!(rows[1], "Product Manager at Brightkettle", "{rows:#?}");
            assert!(rows[2].chars().all(|c| c == '─'), "{rows:#?}");
            // Where the messages go, wrapped to the thread (two rows at 80).
            let prompt: Vec<&str> = rows[3..]
                .iter()
                .take_while(|r| !r.is_empty())
                .map(String::as_str)
                .collect();
            assert_eq!(
                prompt.join(" "),
                "Start a conversation with Tobias Ferreira-Lund",
                "{rows:#?}"
            );
            assert_eq!(prompt.len(), if w == 120 { 1 } else { 2 }, "{rows:#?}");
            let inner = card("", false).inner(card_area);
            assert_eq!(buf[(inner.x, inner.y + 3)].fg, DIM);
            assert!(
                rows[3 + prompt.len()..rows.len() - 3]
                    .iter()
                    .all(String::is_empty)
            );
            // The reply box, focused, with the cursor and its placeholder.
            let reply = reply_box(w, h).expect("the box shows");
            assert_eq!(box_row(&app, reply, w, h), "▏Write a message…");
            assert_eq!(buf[(reply.left(), reply.top())].fg, LIGHT_BLUE);
            // The list is as it was: four rows, no Tobias, Maren selected.
            let list = list_rows(&app, w, h).join("\n");
            assert!(!list.contains("Tobias"), "{list}");
            assert!(list.contains("▌● Maren Holt"), "{list}");
            assert!(header_row(&app, w, h).contains("(2)"));
        }

        // Typed text shows in the box; a narrow thread wraps the prompt.
        let app = in_box(NEW_THREAD, "Hello Tobias", &[]);
        let reply = reply_box(120, 30).expect("the box shows");
        assert_eq!(box_row(&app, reply, 120, 30), "Hello Tobias▏");
        let app = in_box(NEW_THREAD, "", &[]);
        let rows = thread_rows(&app, 60, 20);
        assert_eq!(
            rows[3..5],
            ["Start a conversation with", "Tobias Ferreira-Lund"],
            "{rows:#?}"
        );

        // Over Maren Holt's thread, which shows again after Esc.
        let mut app = in_box(
            &[
                KeyCode::Char('4'),
                KeyCode::Enter,
                KeyCode::Esc,
                KeyCode::Char('n'),
                KeyCode::Down,
                KeyCode::Enter,
            ],
            "Hi",
            &[],
        );
        let rows = thread_rows(&app, 120, 30).join("\n");
        assert!(rows.contains("Start a conversation with Tobias"), "{rows}");
        assert!(!rows.contains("caching write-up"), "{rows}");
        press(&mut app, KeyCode::Esc);
        let rows = thread_rows(&app, 120, 30).join("\n");
        assert!(rows.starts_with("Maren Holt"), "{rows}");
        assert!(rows.contains("caching write-up"), "{rows}");
        assert!(rows.contains("Press enter to reply"), "{rows}");
        // With nothing open before, the prompt to select one comes back.
        let mut app = in_box(NEW_THREAD, "Hi", &[KeyCode::Esc]);
        assert!(screen(&app, 120, 30).contains("Select a conversation"));
        press(&mut app, KeyCode::Char('n'));
        assert!(screen(&app, 120, 30).contains("New message"));
    }

    #[test]
    fn a_started_conversation_tops_the_list_and_shows_its_message() {
        let mut app = in_box(NEW_THREAD, "Hello Tobias", &[KeyCode::Enter]);
        let list = list_rows(&app, 120, 30);
        assert!(list[0].starts_with("▌  Tobias Ferreira-Lund"), "{list:#?}");
        assert!(list[0].ends_with("now"), "{list:#?}");
        assert_eq!(list[1], "▌  You: Hello Tobias", "{list:#?}");
        assert!(list[2].starts_with("● Maren Holt"), "{list:#?}");
        let (author, lines) = last_message(&app, 120, 30);
        assert_eq!(author, "Jordan Vale · now");
        assert_eq!(lines, ["Hello Tobias"]);
        let rows = thread_rows(&app, 120, 30).join("\n");
        assert!(!rows.contains("Start a conversation"), "{rows}");
        let reply = reply_box(120, 30).expect("the box shows");
        assert_eq!(box_row(&app, reply, 120, 30), "▏Write a message…");
        assert!(header_row(&app, 120, 30).contains("4 Messaging (2)"));
        // His profile now offers that conversation.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(
            footer_at_80(&app),
            "enter open  m message  x remove  esc back  1-5 tabs  q quit"
        );
    }

    #[test]
    fn new_message_footers_fit_80_columns() {
        let cases = [
            (
                in_box(&[KeyCode::Char('4')], "", &[]),
                "j/k move  enter open  n new  u read  s star  x delete  f filter  q quit",
            ),
            (
                in_box(NEW_MESSAGE, "", &[]),
                "type filter  ↑/↓ move  enter open  esc cancel",
            ),
            (
                in_box(NEW_MESSAGE, "Casey", &[]),
                "type filter  ↑/↓ move  enter open  esc cancel  ←/→ cursor",
            ),
            (
                in_box(NEW_MESSAGE, "zqzq", &[]),
                "type filter  ↑/↓ move  enter open  esc cancel  ←/→ cursor",
            ),
            (
                in_box(NEW_THREAD, "", &[]),
                "type write  backspace delete  enter send  esc back to list",
            ),
            (
                in_box(NEW_THREAD, "Hi", &[]),
                "type write  backspace delete  enter send  esc back to list  ←/→ cursor",
            ),
            (
                network_profile(1, "a"),
                "m message  x remove  esc back  1-5 tabs  q quit",
            ),
        ];
        for (mut app, want) in cases {
            app.status = None;
            assert_eq!(footer_at_80(&app), want);
            assert!(hints_line(&hints(&app)).width() <= 80, "{want}");
            for (key, what) in hints(&app) {
                assert_single_width("new message hints", key);
                assert_single_width("new message hints", what);
            }
        }
        assert_eq!(
            hints_line(&hints(&in_box(&[KeyCode::Char('4')], "", &[]))).width(),
            73
        );
        // `n new` is only on the Messaging list: not on a thread's reply box,
        // another tab or a profile.
        for app in [
            in_box(&[KeyCode::Char('4'), KeyCode::Enter], "", &[]),
            App::new(),
            in_box(&[KeyCode::Char('2')], "", &[]),
            in_box(&[KeyCode::Char('5')], "", &[]),
            in_box(&[KeyCode::Char('4'), KeyCode::Char('v')], "", &[]),
        ] {
            assert!(!hints(&app).contains(&("n", "new")), "{:?}", hints(&app));
        }
        for label in [" New message ", "Start a conversation with "] {
            assert_single_width("new message", label);
        }
    }

    #[test]
    fn the_new_message_picker_and_empty_thread_stay_inside_their_borders_at_every_size() {
        let long: String = "日本語 name".repeat(375);
        let states = [
            ("picker empty", in_box(NEW_MESSAGE, "", &[])),
            ("picker long", in_box(NEW_MESSAGE, &long, &[])),
            (
                "picker long start",
                in_box(NEW_MESSAGE, &long, &[KeyCode::Home]),
            ),
            ("picker last", in_box(NEW_MESSAGE, "", &[KeyCode::Down; 8])),
            ("thread empty", in_box(NEW_THREAD, "", &[])),
            ("thread long", in_box(NEW_THREAD, &long, &[])),
            (
                "thread long start",
                in_box(NEW_THREAD, &long, &[KeyCode::Home]),
            ),
            ("thread over a wide post", {
                let mut app = published_wide();
                type_str(&mut app, "4n");
                press(&mut app, KeyCode::Down);
                press(&mut app, KeyCode::Enter);
                app
            }),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let what = format!("{name} at {width}x{height}");
                            let buf = terminal.backend().buffer();
                            let area = if app.new_message.is_some() {
                                search_popup(width, height)
                            } else {
                                reply_box(width, height).expect("a box")
                            };
                            if area.width < 2 || area.height < 2 {
                                continue;
                            }
                            assert_bordered(buf, area, &what);
                            let inside = card("", true).inner(area);
                            if inside.width >= 1 && inside.height >= 1 {
                                let rows = rows_in(buf, area, 1).concat();
                                assert_eq!(rows.matches('▏').count(), 1, "{what}: {rows:?}");
                            }
                            if app.new_chat.is_some() {
                                let thread = thread_card(width, height);
                                if thread.width >= 2 && thread.height >= 2 {
                                    assert_bordered(buf, thread, &what);
                                }
                            }
                        }
                    }
                });
            }
        });
    }

    // ------------------------------------------------------ Notifications

    #[test]
    fn notifications_footers_name_only_what_works() {
        let cases = [
            (
                "",
                "j/k move  enter view  x delete  tab next  1-5 tabs  q quit",
            ),
            (
                "j",
                "j/k move  enter view  x delete  tab next  1-5 tabs  q quit",
            ),
            (
                "jj",
                "j/k move  enter view  x delete  tab next  1-5 tabs  q quit",
            ),
            ("jjj", "j/k move  x delete  tab next  1-5 tabs  q quit"),
            (
                "jjjj",
                "j/k move  enter message  x delete  tab next  1-5 tabs  q quit",
            ),
            // Down to Maren Holt's one: nothing to move to.
            (
                "jjjjxxxx",
                "enter view  x delete  tab next  1-5 tabs  q quit",
            ),
            // Down to Casey's.
            (
                "xxxx",
                "enter message  x delete  tab next  1-5 tabs  q quit",
            ),
            // Down to the searches one: nothing to move to or open.
            ("jjjjxkkkxxx", "x delete  tab next  1-5 tabs  q quit"),
            ("xxxxx", "tab next  1-5 tabs  q quit"),
        ];
        for (keys, want) in cases {
            let app = notifications_after(keys);
            assert_eq!(footer_at_80(&app), want, "{keys:?}");
            assert!(hints_line(&hints(&app)).width() <= 80, "{keys:?}");
        }
        assert_eq!(
            notifications_after("jjjjxkkkxxx").notifications[0].text,
            "You appeared in 12 searches this week"
        );
        // The longest, `enter message` with `j/k move`, has room to spare.
        assert_eq!(hints_line(&hints(&notifications_after("jjjj"))).width(), 63);
    }

    #[test]
    fn every_key_the_notifications_footer_names_does_something() {
        type Make = Box<dyn Fn() -> App>;
        let states: Vec<(&str, Make, &[char])> = vec![
            ("yours", Box::new(|| notifications_after("")), &[]),
            ("Ines", Box::new(|| notifications_after("jj")), &[]),
            ("searches", Box::new(|| notifications_after("jjj")), &['\n']),
            ("Casey", Box::new(|| notifications_after("jjjj")), &[]),
            ("one", Box::new(|| notifications_after("xxxx")), &['j', 'k']),
            (
                "only the searches",
                Box::new(|| notifications_after("jjjjxkkkxxx")),
                &['j', 'k', '\n'],
            ),
            (
                "none",
                Box::new(|| notifications_after("xxxxx")),
                &['j', 'k', '\n', 'x'],
            ),
        ];
        for (name, make, inert) in &states {
            let app = make();
            let hinted: Vec<&str> = hints(&app).iter().map(|h| h.0).collect();
            for key in &hinted {
                assert!(
                    hint_keys(key)
                        .into_iter()
                        .any(|code| acts(make.as_ref(), code)),
                    "{name}: {key:?} is in the footer but does nothing"
                );
            }
            for &ch in *inert {
                let (code, hint) = match ch {
                    '\n' => (KeyCode::Enter, "enter".to_owned()),
                    'j' | 'k' => (KeyCode::Char(ch), "j/k".to_owned()),
                    _ => (KeyCode::Char(ch), ch.to_string()),
                };
                assert!(!hinted.contains(&hint.as_str()), "{name}: {hint:?}");
                assert!(!acts(make.as_ref(), code), "{name}: {ch:?} acts");
            }
        }
    }

    #[test]
    fn notifications_show_what_is_left_after_a_delete() {
        // The second one deleted: the Ines one slides under the cursor.
        let app = notifications_after("jx");
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&app, width, height);
            let rows = body_rows(&app, width, height);
            assert!(rows[0].starts_with("╭ Notifications ─"), "{width}:\n{s}");
            assert!(!s.contains("terminal layouts"), "deleted at {width}:\n{s}");
            assert_eq!(s.matches('●').count(), 2, "markers kept at {width}:\n{s}");
            assert!(s.contains("● Maren Holt and 41 others"), "{width}:\n{s}");
            assert!(
                s.contains("▌● Ines Okonkwo viewed your profile"),
                "{width}:\n{s}"
            );
            assert!(s.contains("You appeared in 12 searches"), "{width}:\n{s}");
            assert!(s.contains("Congratulate Casey"), "{width}:\n{s}");
            assert!(!s.contains("Notifications ("), "no badge at {width}:\n{s}");
        }
        // The toast shows until the next key.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('5'));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(footer_at_80(&app), "Notification deleted  z undo");
    }

    #[test]
    fn no_notifications_says_so_under_the_title() {
        let app = notifications_after("xxxxx");
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&app, width, height);
            let rows = body_rows(&app, width, height);
            assert!(rows[0].starts_with("╭ Notifications ─"), "{width}:\n{s}");
            // Where a row's text starts, after its selection bar's column.
            assert!(rows[1].starts_with("│  No notifications"), "{width}:\n{s}");
            assert!(!s.contains('▌'), "nothing selected at {width}:\n{s}");
            assert!(!s.contains('●'), "{width}:\n{s}");
            assert!(!s.contains(" ago"), "{width}:\n{s}");
        }
        let buf = buffer(&app, 80, 24);
        let row = Rect::new(3, 4, 16, 1);
        assert_eq!(
            text_between(&buf, 4, row.left(), row.right()),
            "No notifications"
        );
        assert!(
            (row.left()..row.right()).all(|x| buf[(x, 4)].fg == DIM),
            "dim"
        );
        assert_single_width("notifications", NO_NOTIFICATIONS);
    }

    #[test]
    fn notifications_stay_inside_their_card_at_every_size() {
        let states = [
            ("seed", notifications_after("")),
            ("deleted", notifications_after("jx")),
            ("one", notifications_after("xxxx")),
            ("none", notifications_after("xxxxx")),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    for width in 1..=90 {
                        for height in 1..=30 {
                            let buf = buffer(app, width, height);
                            let body = screen_areas(Rect::new(0, 0, width, height))[1];
                            if body.width >= 2 && body.height >= 2 {
                                assert_bordered(&buf, body, &format!("{name} at {width}x{height}"));
                            }
                        }
                    }
                });
            }
        });
    }

    // ------------------------------------------------------------ Reactions

    /// `L` as a terminal sends it, with Shift held.
    fn shift_l(app: &mut App) {
        app.on_key(KeyEvent::new(KeyCode::Char('L'), KeyModifiers::SHIFT));
    }

    /// Reacts with `reaction` on the selected post through the bar.
    fn react_with(app: &mut App, reaction: Reaction) {
        shift_l(app);
        for _ in 0..Reaction::ALL.len() {
            press(app, KeyCode::Left);
        }
        for _ in 0..reaction.index() {
            press(app, KeyCode::Right);
        }
        press(app, KeyCode::Enter);
        assert_eq!(app.reaction_bar, None);
    }

    /// The bar's text, as a plain string.
    fn bar_text(focus: Reaction, current: Option<Reaction>, width: usize) -> String {
        reaction_bar_line(focus, current, width)
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect()
    }

    /// The row on screen whose text starts with `start` inside the feed
    /// column's border and padding at 120 columns, as its y.
    fn row_starting(buf: &Buffer, x: u16, start: &str) -> Option<u16> {
        (0..buf.area.height).find(|&y| text_between(buf, y, x, buf.area.width).starts_with(start))
    }

    const FULL_BAR: &str = "Like  Celebrate  Support  Love  Insightful  Funny";

    #[test]
    fn the_action_row_shows_your_reaction_in_its_color() {
        let cases = [
            (None, "Like", Color::Gray, false),
            (Some(Reaction::Like), "Liked", LIGHT_BLUE, true),
            (Some(Reaction::Celebrate), "Celebrate", GREEN, true),
            (Some(Reaction::Support), "Support", Color::Magenta, true),
            (Some(Reaction::Love), "Love", RED, true),
            (
                Some(Reaction::Insightful),
                "Insightful",
                Color::Yellow,
                true,
            ),
            (Some(Reaction::Funny), "Funny", Color::Cyan, true),
        ];
        for (reaction, label, color, bold) in cases {
            let make = |detail: bool| {
                let mut app = App::new();
                if let Some(r) = reaction {
                    react_with(&mut app, r);
                }
                if detail {
                    press(&mut app, KeyCode::Enter);
                }
                app
            };
            let want_count = if reaction.is_some() { 343 } else { 342 };
            for (what, app) in [("feed", &make(false)), ("post view", &make(true))] {
                let buf = buffer(app, 120, 30);
                let row = format!("{label}  Comment  Repost  Send");
                let y = row_starting(&buf, 26, &format!("{row} "))
                    .unwrap_or_else(|| panic!("{what}: no {row:?}\n{}", screen(app, 120, 30)));
                for x in 26..26 + u16_of(width_of(label)) {
                    let cell = &buf[(x, y)];
                    assert_eq!(cell.fg, color, "{what} {label} at {x}");
                    assert_eq!(
                        cell.modifier.contains(Modifier::BOLD),
                        bold,
                        "{what} {label}"
                    );
                }
                // The rest of the row is as it was.
                let after = 26 + u16_of(width_of(label));
                assert_eq!(buf[(after + 2, y)].fg, Color::Gray, "{what} Comment");
                assert!(!buf[(after + 2, y)].modifier.contains(Modifier::BOLD));
                let s = screen(app, 120, 30);
                assert!(
                    s.contains(&format!("{want_count} reactions · 3 comments")),
                    "{what}: {s}"
                );
                if label != "Liked" {
                    assert!(!s.contains("Liked"), "{what}: {s}");
                }
            }
        }
    }

    #[test]
    fn switching_reactions_changes_the_label_but_not_the_count() {
        let mut app = App::new();
        react_with(&mut app, Reaction::Like);
        let s = screen(&app, 120, 30);
        assert!(s.contains("343 reactions · 3 comments"), "{s}");
        assert!(s.contains("Liked  Comment  Repost  Send"), "{s}");
        react_with(&mut app, Reaction::Celebrate);
        let s = screen(&app, 120, 30);
        assert!(s.contains("343 reactions · 3 comments"), "{s}");
        assert!(s.contains("Celebrate  Comment  Repost  Send"), "{s}");
        assert!(!s.contains("Liked"), "{s}");
        react_with(&mut app, Reaction::Funny);
        let s = screen(&app, 120, 30);
        assert!(s.contains("343 reactions · 3 comments"), "{s}");
        assert!(s.contains("Funny  Comment  Repost  Send"), "{s}");
        assert!(!s.contains("Celebrate  Comment"), "{s}");
        // l takes it away: back to Like and 342.
        press(&mut app, KeyCode::Char('l'));
        let s = screen(&app, 120, 30);
        assert!(s.contains("342 reactions · 3 comments"), "{s}");
        assert!(s.contains("Like  Comment  Repost  Send"), "{s}");
        assert!(!s.contains("Funny  Comment"), "{s}");
    }

    #[test]
    fn a_reaction_through_a_repost_shows_on_both_cards() {
        let mut app = reposted(0);
        press(&mut app, KeyCode::Char('k'));
        assert!(app.feed[app.post_sel].repost);
        react_with(&mut app, Reaction::Love);
        let buf = buffer(&app, 120, 30);
        let s = screen(&app, 120, 30);
        assert_eq!(s.matches("343 reactions · 3 comments").count(), 2, "{s}");
        assert_eq!(s.matches("Love  Comment  Reposted  Send").count(), 2, "{s}");
        // Both say Love in bold red: rows 14 and 23, as in the repost capture.
        for y in [14, 23] {
            assert_eq!(
                text_between(&buf, y, 26, 55),
                "Love  Comment  Reposted  Send"
            );
            for x in 26..30 {
                assert_eq!(buf[(x, y)].fg, RED, "{x},{y}");
                assert!(buf[(x, y)].modifier.contains(Modifier::BOLD));
            }
        }
        // And through the original's card, Funny shows on both.
        press(&mut app, KeyCode::Char('j'));
        react_with(&mut app, Reaction::Funny);
        let s = screen(&app, 120, 30);
        assert_eq!(
            s.matches("Funny  Comment  Reposted  Send").count(),
            2,
            "{s}"
        );
        assert_eq!(s.matches("343 reactions · 3 comments").count(), 2, "{s}");
    }

    #[test]
    fn the_reaction_bar_replaces_the_selected_cards_action_row() {
        let closed = App::new();
        let mut open = App::new();
        shift_l(&mut open);
        for (width, height) in [(120, 30), (80, 24)] {
            let before = buffer(&closed, width, height);
            let after = buffer(&open, width, height);
            let [_, body, footer] = screen_areas(Rect::new(0, 0, width, height));
            let [_, center, _] = home_columns(body);
            let x = center.x + 2;
            // Maren Holt's card: header, Start a post, then 6 rows to the
            // action row.
            let y = 13;
            assert_eq!(
                text_between(&before, y, x, x + 27),
                "Like  Comment  Repost  Send"
            );
            let row = text_between(&after, y, center.x, center.right());
            let inside = usize_of(center.width) - 4;
            assert_eq!(
                row,
                format!("│ {FULL_BAR}{} │", " ".repeat(inside - 49)),
                "{width}x{height}"
            );
            // The focused name, Like, is white on blue, bold, with no padding.
            assert_eq!(after[(x - 1, y)].bg, before[(x - 1, y)].bg);
            for dx in 0..4 {
                let cell = &after[(x + dx, y)];
                assert_eq!((cell.fg, cell.bg), (Color::White, BLUE), "{dx}");
                assert!(cell.modifier.contains(Modifier::BOLD));
            }
            assert_ne!(after[(x + 4, y)].bg, BLUE, "no padding after it");
            // The other names are gray.
            for dx in 6..u16_of(width_of(FULL_BAR)) {
                let cell = &after[(x + dx, y)];
                if cell.symbol() != " " {
                    assert_eq!(cell.fg, Color::Gray, "{dx}");
                    assert!(!cell.modifier.contains(Modifier::BOLD), "{dx}");
                }
            }
            // Nothing else moved: every other row but the footer is the same,
            // so no card changed height.
            for yy in 0..height {
                if yy == y || yy == footer.y {
                    continue;
                }
                for xx in 0..width {
                    assert_eq!(
                        before[(xx, yy)],
                        after[(xx, yy)],
                        "{xx},{yy} at {width}x{height}"
                    );
                }
            }
            assert_eq!(
                screen(&open, width, height).lines().last().map(str::trim),
                Some("←/→ choose  enter react  esc cancel")
            );
        }
    }

    #[test]
    fn the_bar_marks_your_reaction_and_follows_the_focus() {
        let mut app = App::new();
        react_with(&mut app, Reaction::Celebrate);
        shift_l(&mut app);
        let x = 26;
        let y = 13;
        let at = |app: &App| buffer(app, 120, 30);
        // Focused on Celebrate, your reaction: white on blue.
        let buf = at(&app);
        assert_eq!(text_between(&buf, y, x, x + 49), FULL_BAR);
        for dx in 6..15 {
            assert_eq!(
                (buf[(x + dx, y)].fg, buf[(x + dx, y)].bg),
                (Color::White, BLUE)
            );
        }
        // Move to Funny: Celebrate is bold green, Funny is focused, the row
        // doesn't shift.
        for _ in 0..4 {
            press(&mut app, KeyCode::Right);
        }
        let buf = at(&app);
        assert_eq!(text_between(&buf, y, x, x + 49), FULL_BAR);
        for dx in 6..15 {
            let cell = &buf[(x + dx, y)];
            assert_eq!(cell.fg, GREEN, "{dx}");
            assert!(cell.modifier.contains(Modifier::BOLD));
            assert_ne!(cell.bg, BLUE);
        }
        for dx in 44..49 {
            assert_eq!(
                (buf[(x + dx, y)].fg, buf[(x + dx, y)].bg),
                (Color::White, BLUE)
            );
        }
        for dx in 0..4 {
            assert_eq!(buf[(x + dx, y)].fg, Color::Gray, "Like is gray");
        }
        // With Like yours, it is bold light blue when not focused.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('l'));
        shift_l(&mut app);
        press(&mut app, KeyCode::Right);
        let buf = at(&app);
        for dx in 0..4 {
            let cell = &buf[(x + dx, y)];
            assert_eq!(cell.fg, LIGHT_BLUE);
            assert!(cell.modifier.contains(Modifier::BOLD));
        }
        // Enter shows the new reaction on the action row, Esc the old one.
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            text_between(&at(&app), y, x, x + 27),
            "Liked  Comment  Repost  Sen"
        );
        shift_l(&mut app);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            text_between(&at(&app), y, x, x + 31),
            "Celebrate  Comment  Repost  Sen"
        );
    }

    #[test]
    fn the_bar_replaces_the_action_row_in_the_post_view_and_on_a_repost() {
        // The post view with the second comment selected (with the third the
        // action row has scrolled off at 80×24), a repost card and its post
        // view.
        type Make = fn() -> App;
        let states: [(&str, Make); 3] = [
            ("post view", || {
                let mut app = post_view(0);
                press(&mut app, KeyCode::Char('j'));
                app
            }),
            ("repost", || {
                let mut app = reposted(0);
                press(&mut app, KeyCode::Char('k'));
                app
            }),
            ("repost's post view", || {
                let mut app = reposted(0);
                press(&mut app, KeyCode::Char('k'));
                press(&mut app, KeyCode::Enter);
                app
            }),
        ];
        for (name, make) in states {
            let closed = make();
            let mut open = make();
            shift_l(&mut open);
            for (width, height) in [(120, 30), (80, 24)] {
                let before = buffer(&closed, width, height);
                let after = buffer(&open, width, height);
                let [_, body, footer] = screen_areas(Rect::new(0, 0, width, height));
                let [_, center, _] = home_columns(body);
                let mut changed: Vec<u16> = (0..height)
                    .filter(|&y| y != footer.y)
                    .filter(|&y| (0..width).any(|x| before[(x, y)] != after[(x, y)]))
                    .collect();
                assert_eq!(
                    changed.len(),
                    1,
                    "{name} at {width}x{height}: rows {changed:?}"
                );
                let y = changed.remove(0);
                let x = center.x + 2;
                assert!(
                    text_between(&before, y, x, center.right())
                        .starts_with("Like  Comment  Repost"),
                    "{name}"
                );
                assert!(
                    text_between(&after, y, x, center.right()).starts_with(FULL_BAR),
                    "{name}"
                );
                for xx in 0..width {
                    if !(x..center.right() - 2).contains(&xx) {
                        assert_eq!(before[(xx, y)], after[(xx, y)], "{name} border at {xx}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_narrow_bar_shows_whole_names_around_the_focus() {
        // The examples, drawn exactly.
        assert_eq!(
            bar_text(Reaction::Like, None, 36),
            "Like  Celebrate  Support  Love  …"
        );
        assert_eq!(
            bar_text(Reaction::Funny, None, 36),
            "…  Support  Love  Insightful  Funny"
        );
        // At 26 it extends to Funny, which fits exactly, so no `…` on
        // the right; at 36 focused on Insightful it reaches Funny too.
        assert_eq!(
            bar_text(Reaction::Insightful, None, 26),
            "…  Love  Insightful  Funny"
        );
        assert_eq!(width_of(&bar_text(Reaction::Insightful, None, 26)), 26);
        assert_eq!(
            bar_text(Reaction::Insightful, None, 25),
            "…  Love  Insightful  …"
        );
        assert_eq!(
            bar_text(Reaction::Insightful, None, 36),
            "…  Support  Love  Insightful  Funny"
        );
        assert_eq!(bar_text(Reaction::Like, None, 52), FULL_BAR);
        assert_eq!(bar_text(Reaction::Funny, None, 49), FULL_BAR);
        // Too narrow for the focused name with its markers: alone, cut.
        assert_eq!(bar_text(Reaction::Insightful, None, 12), "Insightful");
        assert_eq!(bar_text(Reaction::Insightful, None, 6), "Insig…");
        assert_eq!(bar_text(Reaction::Celebrate, None, 1), "…");
        assert_eq!(bar_text(Reaction::Celebrate, None, 0), "");

        // On screen, at 50, 40 and 30 columns (46, 36 and 26 inside).
        let at = |width: u16, focus: Reaction| {
            let mut app = App::new();
            shift_l(&mut app);
            for _ in 0..focus.index() {
                press(&mut app, KeyCode::Right);
            }
            let buf = buffer(&app, width, 24);
            text_between(&buf, 13, 0, width)
        };
        assert_eq!(
            at(40, Reaction::Like),
            "│ Like  Celebrate  Support  Love  …    │"
        );
        assert_eq!(
            at(40, Reaction::Funny),
            "│ …  Support  Love  Insightful  Funny  │"
        );
        assert_eq!(
            at(30, Reaction::Insightful),
            "│ …  Love  Insightful  Funny │"
        );
        assert_eq!(
            at(40, Reaction::Insightful),
            "│ …  Support  Love  Insightful  Funny  │"
        );
        assert_eq!(
            at(50, Reaction::Like),
            "│ Like  Celebrate  Support  Love  Insightful  …  │"
        );

        // Every focus, every reaction of yours and every width up to 60.
        for focus in Reaction::ALL {
            for current in std::iter::once(None).chain(Reaction::ALL.map(Some)) {
                for width in 0..=60 {
                    let line = reaction_bar_line(focus, current, width);
                    let text = bar_text(focus, current, width);
                    assert!(line.width() <= width, "{focus:?} at {width}: {text:?}");
                    assert_single_width("reaction bar", &text);
                    if width >= 49 {
                        assert_eq!(text, FULL_BAR, "{width}");
                        continue;
                    }
                    let words: Vec<&str> = text.split("  ").collect();
                    if words.len() == 1 {
                        // The focused name alone, cut only when too wide.
                        let alone = if width == 0 {
                            String::new()
                        } else {
                            truncate(focus.name(), width)
                        };
                        assert_eq!(text, alone, "{focus:?} at {width}");
                        continue;
                    }
                    let names: Vec<&str> = words.iter().copied().filter(|w| *w != "…").collect();
                    let first = Reaction::ALL
                        .iter()
                        .position(|r| r.name() == names[0])
                        .unwrap_or_else(|| panic!("{text:?} starts with a whole name"));
                    let run: Vec<&str> = Reaction::ALL[first..first + names.len()]
                        .iter()
                        .map(|r| r.name())
                        .collect();
                    assert_eq!(names, run, "whole names in order: {text:?}");
                    assert!(names.contains(&focus.name()), "{text:?} holds {focus:?}");
                    assert_eq!(words[0] == "…", first > 0, "{text:?}");
                    assert_eq!(
                        words.last() == Some(&"…"),
                        first + names.len() < Reaction::ALL.len(),
                        "{text:?}"
                    );
                    // It extends as far right as fits.
                    let last = first + names.len() - 1;
                    if last < 5 {
                        let wider: usize = Reaction::ALL[first..=last + 1]
                            .iter()
                            .map(|r| r.name().len() + 2)
                            .sum::<usize>()
                            - 2
                            + if first > 0 { 3 } else { 0 }
                            + if last + 1 < 5 { 3 } else { 0 };
                        assert!(wider > width, "{text:?} could take one more at {width}");
                    }
                    // It starts as early as it can and still hold the focus.
                    if first > 0 {
                        let earlier: usize = Reaction::ALL[first - 1..=focus.index()]
                            .iter()
                            .map(|r| r.name().len() + 2)
                            .sum::<usize>()
                            - 2
                            + if first > 1 { 3 } else { 0 }
                            + if focus.index() < 5 { 3 } else { 0 };
                        assert!(earlier > width, "{text:?} could start earlier at {width}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_home_footer_fits_with_the_bar_open_and_closed() {
        let bar = "←/→ choose  enter react  esc cancel";
        let mut opened = 0;
        for (name, mut app) in every_state() {
            if app.tab != Tab::Home {
                continue;
            }
            app.status = None;
            let closed = footer_at_80(&app);
            assert!(hints_line(&hints(&app)).width() <= 80, "{name}: {closed}");
            assert_eq!(
                hints_line(&hints(&app)).to_string().trim(),
                closed,
                "{name}"
            );
            let can_open = app.search.is_none()
                && app.send.is_none()
                && app.profile_page.is_none()
                && matches!(app.mode, Mode::Browse | Mode::PostDetail { .. });
            if can_open {
                assert!(closed.contains("l like  L react  "), "{name}: {closed}");
            }
            shift_l(&mut app);
            assert_eq!(app.reaction_bar.is_some(), can_open, "{name}");
            if can_open {
                opened += 1;
                assert_eq!(footer_at_80(&app), bar, "{name}");
                assert!(hints_line(&hints(&app)).width() <= 80);
                for _ in 0..6 {
                    press(&mut app, KeyCode::Right);
                    assert_eq!(footer_at_80(&app), bar, "{name}");
                }
            }
        }
        assert!(opened >= 5, "the feed, reposts and post views were checked");
        // The exact sets, and their widths.
        let mut feed = App::new();
        let mut detail = post_view(0);
        assert_eq!(
            footer_at_80(&feed),
            "j/k move  l like  L react  enter open  r repost  s send  v profile  q quit"
        );
        assert_eq!(hints_line(&hints(&feed)).width(), 76);
        assert_eq!(
            footer_at_80(&detail),
            "j/k comments  l like  L react  r repost  s send  v profile  esc back  q quit"
        );
        assert_eq!(hints_line(&hints(&detail)).width(), 78);
        comment_on(&mut detail, "Mine");
        detail.status = None;
        assert_eq!(
            footer_at_80(&detail),
            "j/k comments  l like  L react  x delete  s send  v profile  esc back  q quit"
        );
        assert_eq!(hints_line(&hints(&detail)).width(), 78);
        for app in [&mut feed, &mut detail] {
            shift_l(app);
            assert_eq!(footer_at_80(app), bar);
            assert_eq!(hints_line(&hints(app)).width(), 37);
            for (key, what) in hints(app) {
                assert_single_width("reaction bar hints", key);
                assert_single_width("reaction bar hints", what);
            }
        }
        for r in Reaction::ALL {
            assert_single_width("reaction", r.name());
            assert_single_width("reaction", r.label());
        }
    }

    #[test]
    fn every_key_the_reaction_footers_name_does_something() {
        let feed = || App::new();
        let detail = || post_view(0);
        for make in [&feed as &dyn Fn() -> App, &detail] {
            assert!(acts(make, KeyCode::Char('L')), "L opens the bar");
            let open = || {
                let mut app = make();
                shift_l(&mut app);
                press(&mut app, KeyCode::Right);
                app
            };
            for (key, _) in hints(&open()) {
                let codes = match key {
                    "←/→" => vec![KeyCode::Left, KeyCode::Right],
                    k => hint_keys(k),
                };
                // Moving the focus changes only styles, so compare cells.
                let changes = |code| {
                    let mut app = open();
                    let before = buffer(&app, 120, 30);
                    press(&mut app, code);
                    buffer(&app, 120, 30) != before
                };
                assert!(codes.into_iter().any(changes), "{key}");
            }
        }
    }

    #[test]
    fn the_reaction_bar_stays_inside_its_card_at_every_size() {
        // Feed states, each with the bar closed, then open with the focus
        // moved `n` names right. (The post view scrolls to the bar, so it
        // has its own test.)
        let open = |make: fn() -> App, n: usize| {
            let mut app = make();
            shift_l(&mut app);
            for _ in 0..n {
                press(&mut app, KeyCode::Right);
            }
            (make(), app)
        };
        let states = [
            ("feed on Like", open(App::new, 0)),
            (
                "feed on Funny over Celebrate",
                open(
                    || {
                        let mut app = App::new();
                        press(&mut app, KeyCode::Char('j'));
                        react_with(&mut app, Reaction::Celebrate);
                        app
                    },
                    5,
                ),
            ),
            (
                "repost card on Insightful",
                open(
                    || {
                        let mut app = reposted(0);
                        press(&mut app, KeyCode::Char('k'));
                        app
                    },
                    4,
                ),
            ),
            (
                "wide published post",
                open(
                    || {
                        let mut app = App::new();
                        press(&mut app, KeyCode::Char('p'));
                        type_str(&mut app, &WIDE.repeat(8));
                        press(&mut app, KeyCode::Enter);
                        app
                    },
                    2,
                ),
            ),
        ];
        std::thread::scope(|scope| {
            for (name, (closed, open)) in &states {
                scope.spawn(move || {
                    let mut t_closed =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    let mut t_open =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            t_closed.backend_mut().resize(width, height);
                            t_open.backend_mut().resize(width, height);
                            t_closed
                                .draw(|f| draw(f, closed))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            t_open
                                .draw(|f| draw(f, open))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let before = t_closed.backend().buffer();
                            let after = t_open.backend().buffer();
                            let [_, body, footer] = screen_areas(Rect::new(0, 0, width, height));
                            let [_, center, _] = home_columns(body);
                            // Only the action row's inside, and the footer,
                            // may differ: no card moves and nothing crosses
                            // a border.
                            let mut rows = Vec::new();
                            for y in 0..height {
                                if footer.height > 0 && y == footer.y {
                                    continue;
                                }
                                for x in 0..width {
                                    if before[(x, y)] != after[(x, y)] {
                                        assert!(
                                            x >= center.x + 2 && x + 2 < center.right(),
                                            "{name} at {width}x{height}: {x},{y}"
                                        );
                                        if !rows.contains(&y) {
                                            rows.push(y);
                                        }
                                    }
                                }
                            }
                            assert!(rows.len() <= 1, "{name} at {width}x{height}: rows {rows:?}");
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn the_bar_at_120x30_and_80x24_in_full() {
        // Maren Holt's card with the bar open on Insightful, over Love.
        let mut app = App::new();
        react_with(&mut app, Reaction::Love);
        shift_l(&mut app);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.reaction_bar, Some(Reaction::Insightful));
        let buf = buffer(&app, 80, 24);
        let card: Vec<String> = (6..15).map(|y| text_between(&buf, y, 24, 80)).collect();
        assert_eq!(
            card,
            [
                "╭──────────────────────────────────────────────────────╮",
                "│ Maren Holt · 2h                                      │",
                "│ Staff Engineer at Quillfeather Systems               │",
                "│ I'm happy to share that our team cut the CI queue    │",
                "│ from 40 minutes to 6.                                │",
                "│ No heroics: we cached the dependency build, sp …more │",
                "│ 343 reactions · 3 comments                           │",
                "│ Like  Celebrate  Support  Love  Insightful  Funny    │",
                "╰──────────────────────────────────────────────────────╯",
            ]
        );
        assert_eq!(
            text_between(&buf, 23, 0, 80).trim(),
            "←/→ choose  enter react  esc cancel"
        );
        for x in 52..56 {
            assert_eq!(buf[(x, 13)].fg, RED, "Love is yours");
            assert!(buf[(x, 13)].modifier.contains(Modifier::BOLD));
        }
        for x in 58..68 {
            assert_eq!((buf[(x, 13)].fg, buf[(x, 13)].bg), (Color::White, BLUE));
        }
        // Tobias Ferreira-Lund's card starts where it always did.
        assert!(text_between(&buf, 16, 24, 80).starts_with("│ Tobias Ferreira-Lund · 4h"));

        let buf = buffer(&app, 120, 30);
        assert_eq!(
            text_between(&buf, 13, 24, 90),
            format!("│ {FULL_BAR}{} │", " ".repeat(62 - 49))
        );
        assert_eq!(
            text_between(&buf, 12, 24, 90).trim_end(),
            "│ 343 reactions · 3 comments                                     │"
        );
        for x in 52..56 {
            assert_eq!(buf[(x, 13)].fg, RED);
        }
        for x in 58..68 {
            assert_eq!(buf[(x, 13)].bg, BLUE);
        }
    }

    /// Maren Holt's post view with her third comment selected.
    fn maren_third_comment() -> App {
        let mut app = post_view(0);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        app
    }

    /// The rows of the Post card's inside, as text.
    fn post_card_rows(buf: &Buffer, width: u16, height: u16) -> (Rect, Vec<String>) {
        let [_, body, _] = screen_areas(Rect::new(0, 0, width, height));
        let [_, center, _] = home_columns(body);
        let inner = card(" Post ", true).inner(center);
        let rows = (inner.y..inner.bottom())
            .map(|y| text_between(buf, y, inner.x, inner.right()))
            .collect();
        (inner, rows)
    }

    #[test]
    fn the_post_view_scrolls_to_an_open_bar_and_back() {
        let closed = maren_third_comment();
        let before = buffer(&closed, 80, 24);
        let (_, rows) = post_card_rows(&before, 80, 24);
        assert!(
            !rows.iter().any(|r| r.starts_with("Like  Comment")),
            "the action row has scrolled off: {rows:#?}"
        );
        assert!(rows.iter().any(|r| r.starts_with("┃ Hana Sorensen")));

        let mut open = maren_third_comment();
        shift_l(&mut open);
        let during = buffer(&open, 80, 24);
        let (_, rows) = post_card_rows(&during, 80, 24);
        // Scrolled just far enough: the bar is the top row inside the card.
        assert!(rows[0].starts_with(FULL_BAR), "{rows:#?}");
        assert_eq!(during[(26, 4)].bg, BLUE, "Like focused");
        assert_eq!(
            text_between(&during, 23, 0, 80).trim(),
            "←/→ choose  enter react  esc cancel"
        );
        assert_eq!(open.mode, Mode::PostDetail { comment: 2 });

        // Esc: exactly as before, scroll and selected comment included.
        press(&mut open, KeyCode::Right);
        press(&mut open, KeyCode::Esc);
        assert_eq!(buffer(&open, 80, 24), before);
        assert_eq!(open.mode, Mode::PostDetail { comment: 2 });

        // Enter: as before but for the action row's label. On a liked post,
        // so switching to Celebrate leaves the count alone.
        let liked = || {
            let mut app = post_view(0);
            press(&mut app, KeyCode::Char('l'));
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('j'));
            app
        };
        for (width, height) in [(80, 24), (120, 30), (120, 40)] {
            let before = buffer(&liked(), width, height);
            let mut app = liked();
            shift_l(&mut app);
            press(&mut app, KeyCode::Right);
            press(&mut app, KeyCode::Enter);
            assert_eq!(app.posts[0].reaction, Some(Reaction::Celebrate));
            assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
            let after = buffer(&app, width, height);
            let (inner, rows) = post_card_rows(&before, width, height);
            let label_row = rows
                .iter()
                .position(|r| r.starts_with("Liked  Comment"))
                .map(|i| inner.y + u16_of(i));
            if (width, height) == (80, 24) {
                assert_eq!(label_row, None, "off screen at 80x24");
            } else if height == 40 {
                assert!(label_row.is_some(), "on screen at 120x40");
            }
            for y in 0..height {
                for x in 0..width {
                    if Some(y) != label_row {
                        assert_eq!(before[(x, y)], after[(x, y)], "{x},{y} at {width}x{height}");
                    }
                }
            }
            if let Some(y) = label_row {
                assert!(
                    text_between(&after, y, inner.x, inner.right())
                        .starts_with("Celebrate  Comment  Repost  Send")
                );
            }
        }
    }

    #[test]
    fn a_short_post_view_still_shows_the_bar() {
        // At 80×12 the Post card has 6 rows inside: 3 for the post and
        // comments, 3 for the comment box.
        let closed = maren_third_comment();
        let mut open = maren_third_comment();
        shift_l(&mut open);
        let (_, rows) = post_card_rows(&buffer(&open, 80, 12), 80, 12);
        assert!(rows[0].starts_with(FULL_BAR), "{rows:#?}");
        assert!(
            rows[3].starts_with("╭ Add a comment"),
            "the box stays: {rows:#?}"
        );
        press(&mut open, KeyCode::Esc);
        assert_eq!(buffer(&open, 80, 12), buffer(&closed, 80, 12));

        // At 80×9 the inside is exactly the comment box's 3 rows, which would
        // leave the post none: while the bar is open the box gives way.
        let mut open = maren_third_comment();
        shift_l(&mut open);
        let (inner, rows) = post_card_rows(&buffer(&open, 80, 9), 80, 9);
        assert_eq!(inner.height, 3);
        assert!(rows.iter().any(|r| r.starts_with(FULL_BAR)), "{rows:#?}");
        let (_, closed_rows) = post_card_rows(&buffer(&closed, 80, 9), 80, 9);
        assert!(
            closed_rows[0].starts_with("╭ Add a comment"),
            "{closed_rows:#?}"
        );
        press(&mut open, KeyCode::Esc);
        assert_eq!(buffer(&open, 80, 9), buffer(&closed, 80, 9));

        // A long post with no comments at 40×12: the action row is below
        // the rows shown, so the view scrolls down to the bar.
        let long = || {
            let mut app = App::new();
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, &"word ".repeat(60));
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Enter);
            app
        };
        let mut open = long();
        shift_l(&mut open);
        let (inner, rows) = post_card_rows(&buffer(&open, 40, 12), 40, 12);
        let bar = bar_text(Reaction::Like, None, usize_of(inner.width));
        assert!(rows.iter().any(|r| r.starts_with(&bar)), "{rows:#?}");
        let (_, closed_rows) = post_card_rows(&buffer(&long(), 40, 12), 40, 12);
        assert!(!closed_rows.iter().any(|r| r.starts_with("Like  Comment")));
    }

    #[test]
    fn the_post_view_shows_an_open_bar_at_every_size() {
        // A name, how to build the post view, and how far right to move the
        // focus.
        type Make = fn() -> App;
        let states: [(&str, Make, usize); 6] = [
            ("third comment, Like", maren_third_comment, 0),
            ("first comment, Funny", || post_view(0), 5),
            (
                "repost's post view, Love",
                || {
                    let mut app = reposted(2);
                    press(&mut app, KeyCode::Char('k'));
                    press(&mut app, KeyCode::Enter);
                    app
                },
                3,
            ),
            ("no comments, Celebrate", || post_view(7), 1),
            (
                "long post, no comments, Insightful",
                || {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('p'));
                    type_str(&mut app, &"word ".repeat(60));
                    press(&mut app, KeyCode::Enter);
                    press(&mut app, KeyCode::Enter);
                    app
                },
                4,
            ),
            (
                "wide post, Support",
                || {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('p'));
                    type_str(&mut app, &WIDE.repeat(8));
                    press(&mut app, KeyCode::Enter);
                    press(&mut app, KeyCode::Enter);
                    app
                },
                2,
            ),
        ];
        std::thread::scope(|scope| {
            for &(name, make, n) in &states {
                scope.spawn(move || {
                    let closed = make();
                    let mut open = make();
                    shift_l(&mut open);
                    for _ in 0..n {
                        press(&mut open, KeyCode::Right);
                    }
                    let focus = Reaction::ALL[n];
                    let mut escaped = make();
                    shift_l(&mut escaped);
                    press(&mut escaped, KeyCode::Right);
                    press(&mut escaped, KeyCode::Esc);
                    // One terminal per app: ratatui's diff skips the cell
                    // after a wide character, so a terminal shared between
                    // apps can keep a stale cell there.
                    let terminal = || {
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible")
                    };
                    let mut terminals = [terminal(), terminal(), terminal()];
                    let mut draw_at = |i: usize, app: &App, width, height| {
                        let terminal = &mut terminals[i];
                        terminal.backend_mut().resize(width, height);
                        terminal
                            .draw(|f| draw(f, app))
                            .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                        terminal.backend().buffer().clone()
                    };
                    for width in 1..=140 {
                        for height in 1..=40 {
                            let before = draw_at(0, &closed, width, height);
                            let after = draw_at(1, &open, width, height);
                            assert_eq!(
                                draw_at(2, &escaped, width, height),
                                before,
                                "{name} at {width}x{height}: Esc puts it back"
                            );
                            let [_, body, footer] = screen_areas(Rect::new(0, 0, width, height));
                            let [_, center, _] = home_columns(body);
                            let inside = card(" Post ", true).inner(center);
                            // Only the card's inside and the footer change.
                            for y in 0..height {
                                if footer.height > 0 && y == footer.y {
                                    continue;
                                }
                                for x in 0..width {
                                    if before[(x, y)] != after[(x, y)] {
                                        assert!(
                                            x > center.x
                                                && x + 1 < center.right()
                                                && y > center.y
                                                && y + 1 < center.bottom(),
                                            "{name} at {width}x{height}: {x},{y}"
                                        );
                                    }
                                }
                            }
                            // The bar is on screen whenever the card has a
                            // row inside.
                            let bar = bar_text(focus, None, usize_of(inside.width));
                            if inside.height > 0 && !bar.is_empty() {
                                let (_, rows) = post_card_rows(&after, width, height);
                                assert!(
                                    rows.iter().any(|r| r.starts_with(&bar)),
                                    "{name} at {width}x{height}: no {bar:?} in {rows:#?}"
                                );
                            }
                        }
                    }
                });
            }
        });
    }

    // ---------------------------------------------------------------- Removing a connection

    /// Maren Holt's profile from the feed, after `keys`.
    fn maren_after(keys: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('v'));
        type_str(&mut app, keys);
        app
    }

    /// The number after `label` on the row that first shows it.
    fn number_after(s: &str, label: &str) -> String {
        let line = s
            .lines()
            .find(|l| l.contains(label))
            .unwrap_or_else(|| panic!("missing {label:?} in:\n{s}"));
        line[line.find(label).expect("just found") + label.len()..]
            .trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .expect("split yields at least one item")
            .to_owned()
    }

    /// Every row but the last (the footer), as text.
    fn above_footer(app: &App, width: u16, height: u16) -> Vec<String> {
        let s = screen(app, width, height);
        let mut rows: Vec<String> = s.lines().map(str::to_owned).collect();
        rows.pop();
        rows
    }

    #[test]
    fn the_remove_confirm_footer_is_the_question_then_its_hints() {
        let closed = maren_after("");
        let app = maren_after("x");
        for (width, height) in [(120, 30), (80, 24)] {
            let buf = buffer(&app, width, height);
            let y = height - 1;
            let question = " Remove Maren Holt as a connection? ";
            let hints = " y remove  n cancel ";
            let row = text_between(&buf, y, 0, width);
            assert_eq!(
                row.trim_end(),
                format!("{question}{hints}").trim_end(),
                "{width}x{height}"
            );
            let q = u16::try_from(question.len()).expect("short");
            // The question in the toast style.
            for x in 0..q {
                let cell = &buf[(x, y)];
                assert_eq!(
                    (cell.fg, cell.bg),
                    (Color::White, BLUE),
                    "{width}x{height} {x}"
                );
                assert!(cell.modifier.contains(Modifier::BOLD), "{x}");
            }
            // Then the hints, styled as every footer's.
            let want = hints_line(&[("y", "remove"), ("n", "cancel")]);
            let mut x = q;
            for span in &want.spans {
                for ch in span.content.chars() {
                    let cell = &buf[(x, y)];
                    assert_eq!(cell.symbol(), ch.to_string(), "{x}");
                    assert_eq!(cell.fg, span.style.fg.expect("colored"), "{x}");
                    assert_ne!(cell.bg, BLUE, "{x}: not in the toast");
                    x += 1;
                }
            }
            // The rest of the screen is the profile as it was.
            assert_eq!(
                above_footer(&app, width, height),
                above_footer(&closed, width, height),
                "{width}x{height}"
            );
            assert!(
                screen(&app, width, height).contains("Maren Holt · 1st"),
                "{width}x{height}"
            );
        }
        // n, and Esc, give back the profile's footer.
        for keys in ["xn", "x\u{1b}"] {
            let mut app = maren_after("");
            for ch in keys.chars() {
                press(
                    &mut app,
                    if ch == '\u{1b}' {
                        KeyCode::Esc
                    } else {
                        KeyCode::Char(ch)
                    },
                );
            }
            assert_eq!(screen(&app, 120, 30), screen(&closed, 120, 30), "{keys:?}");
        }
    }

    #[test]
    fn every_remove_confirm_footer_fits_80_columns() {
        // Everyone who can be removed: the nine seed connections and the
        // three invitations once accepted.
        let mut widest = (0, String::new());
        let app = App::new();
        let mut removable: Vec<(&'static str, &str)> = app
            .members
            .iter()
            .filter(|m| m.connected)
            .map(|m| (m.name, ""))
            .collect();
        assert_eq!(removable.len(), 9);
        for p in &app.invitations {
            removable.push((p.name, "a"));
        }
        for (name, keys) in removable {
            let mut app = App::new();
            app.profile_page = Some(ProfilePage { name, post: 0 });
            type_str(&mut app, keys);
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(app.confirm, Some(Confirm::RemoveConnection(name)));
            let footer = footer_at_80(&app);
            assert_eq!(
                footer,
                format!("Remove {name} as a connection?  y remove  n cancel"),
            );
            let width = width_of(&Confirm::RemoveConnection(name).question())
                + 2
                + hints_line(&hints(&app)).width();
            assert!(width <= 80, "{name}: {width}");
            assert_single_width("confirm", &Confirm::RemoveConnection(name).question());
            if width > widest.0 {
                widest = (width, footer);
            }
        }
        assert_eq!(
            widest,
            (
                66,
                "Remove Tobias Ferreira-Lund as a connection?  y remove  n cancel".to_owned()
            )
        );
    }

    #[test]
    fn y_shows_the_removed_connection_as_a_suggestion() {
        let mut app = maren_after("xy");
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&app, width, height);
            assert!(s.contains("Maren Holt · 2nd"), "{s}");
            assert!(s.contains("+ Connect"), "{s}");
            assert!(!s.contains(" Message "), "{s}");
            assert!(
                s.lines()
                    .last()
                    .expect("rows")
                    .starts_with(" Connection removed ")
            );
            // The same Activity post, selected.
            assert!(s.contains("▌I'm happy to share"), "{s}");
        }
        // `+ Connect` where ` Message ` was, on the name row.
        let before = screen(&maren_after(""), 120, 30);
        let after = screen(&app, 120, 30);
        let row = |s: &str| s.lines().nth(4).expect("the name row").to_owned();
        // The column just past `needle` on `row`.
        let end = |row: &str, needle: &str| {
            row.find(needle)
                .map(|b| row[..b].chars().count() + needle.chars().count())
        };
        let connect = row(&after);
        assert!(connect.contains("Maren Holt · 2nd"), "{connect}");
        assert!(!connect.contains(" Message "), "{connect}");
        // Both end in the same column, right-aligned on the name row.
        assert_eq!(end(&row(&before), " Message "), Some(118));
        assert_eq!(end(&connect, "+ Connect"), Some(118));
        app.status = None;
        assert_eq!(
            footer_at_80(&app),
            "enter open  c connect  esc back  1-5 tabs  q quit"
        );
        press(&mut app, KeyCode::Char('c'));
        assert!(screen(&app, 120, 30).contains("◷ Pending"));

        // 311 on the Home card, the My Network card and your own profile.
        let mut app = maren_after("xy");
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(number_after(&screen(&app, 120, 30), "Connections"), "311");
        press(&mut app, KeyCode::Char('2'));
        assert_eq!(number_after(&screen(&app, 120, 30), "Connections"), "311");
        let s = screen(&app, 120, 30);
        assert!(s.contains("People you may know"), "{s}");
        // She is the last suggestion on My Network, with `+ Connect`.
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.network_sel, 7);
        let s = screen(&app, 120, 40);
        let maren = s
            .lines()
            .find(|l| l.contains("▌Maren Holt"))
            .unwrap_or_else(|| panic!("{s}"));
        assert!(maren.contains("+ Connect"), "{maren}");
        app.profile_page = Some(ProfilePage {
            name: "Jordan Vale",
            post: 0,
        });
        assert!(screen(&app, 120, 30).contains("311 connections"));
    }

    #[test]
    fn a_removed_message_target_reads_enter_view() {
        let mut app = App::new();
        app.profile_page = Some(ProfilePage {
            name: "Casey Lindqvist",
            post: 0,
        });
        type_str(&mut app, "xy");
        press(&mut app, KeyCode::Esc);
        type_str(&mut app, "5jjjj");
        assert_eq!(app.notif_sel, 4);
        assert_eq!(
            footer_at_80(&app),
            "j/k move  enter view  x delete  tab next  1-5 tabs  q quit"
        );
        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 30);
        assert!(s.contains("Casey Lindqvist · 2nd"), "{s}");
        assert!(s.contains("+ Connect"), "{s}");
    }

    #[test]
    fn the_remove_confirm_renders_at_every_size() {
        // From the feed and over Notifications, and an accepted invitation's.
        let states: Vec<(&str, App, App)> = vec![
            ("maren", maren_after("x"), maren_after("")),
            (
                "over notifications",
                notifications_after("jj\nx"),
                notifications_after("jj\n"),
            ),
            ("accepted", network_profile(0, "ax"), {
                let mut app = network_profile(0, "a");
                app.status = None;
                app
            }),
        ];
        for (name, app, _) in &states {
            assert!(
                matches!(app.confirm, Some(Confirm::RemoveConnection(_))),
                "{name}"
            );
        }
        std::thread::scope(|scope| {
            for (name, app, closed) in &states {
                scope.spawn(move || {
                    let mut open =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    let mut shut =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            open.backend_mut().resize(width, height);
                            shut.backend_mut().resize(width, height);
                            open.draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            shut.draw(|f| draw(f, closed))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            // Only the footer differs: every card keeps its
                            // border exactly as the profile draws it.
                            let (a, b) = (open.backend().buffer(), shut.backend().buffer());
                            for y in 0..height.saturating_sub(1) {
                                for x in 0..width {
                                    assert_eq!(
                                        a[(x, y)],
                                        b[(x, y)],
                                        "{name} at {width}x{height}: ({x}, {y})"
                                    );
                                }
                            }
                            let footer = text_between(a, height - 1, 0, width);
                            assert_eq!(width_of(&footer), usize_of(width), "{name}");
                            assert!(
                                format!(
                                    " {}  y remove  n cancel ",
                                    app.confirm.expect("open").question()
                                )
                                .starts_with(footer.trim_end()),
                                "{name} at {width}x{height}: {footer:?}"
                            );
                            for cell in a.content() {
                                assert!(Span::raw(cell.symbol()).width() <= 1, "{name}");
                            }
                        }
                    }
                });
            }
        });
    }

    // ---------------------------------------------------------------- Conversation actions

    /// Messaging, with the list focused, after `keys` (`\n` is Enter, `\u{1b}`
    /// Esc). A toast is kept.
    fn messaging_after(keys: &str) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        for ch in keys.chars() {
            press(
                &mut app,
                match ch {
                    '\n' => KeyCode::Enter,
                    '\u{1b}' => KeyCode::Esc,
                    ch => KeyCode::Char(ch),
                },
            );
        }
        app
    }

    /// The same, with the toast cleared, as the next key would clear it.
    fn quiet_messaging_after(keys: &str) -> App {
        let mut app = messaging_after(keys);
        app.status = None;
        app
    }

    #[test]
    fn the_delete_confirm_footer_is_the_question_then_its_hints() {
        let closed = messaging_after("");
        let app = messaging_after("x");
        for (width, height) in [(120, 30), (80, 24)] {
            let buf = buffer(&app, width, height);
            let y = height - 1;
            let question = " Delete conversation with Maren Holt? ";
            let hints = " y delete  n cancel ";
            let row = text_between(&buf, y, 0, width);
            assert_eq!(
                row.trim_end(),
                format!("{question}{hints}").trim_end(),
                "{width}x{height}"
            );
            let q = u16::try_from(question.len()).expect("short");
            // The question in the toast style.
            for x in 0..q {
                let cell = &buf[(x, y)];
                assert_eq!(
                    (cell.fg, cell.bg),
                    (Color::White, BLUE),
                    "{width}x{height} {x}"
                );
                assert!(cell.modifier.contains(Modifier::BOLD), "{x}");
            }
            // Then the hints, styled as every footer's.
            let want = hints_line(&[("y", "delete"), ("n", "cancel")]);
            let mut x = q;
            for span in &want.spans {
                for ch in span.content.chars() {
                    let cell = &buf[(x, y)];
                    assert_eq!(cell.symbol(), ch.to_string(), "{x}");
                    assert_eq!(cell.fg, span.style.fg.expect("colored"), "{x}");
                    assert_ne!(cell.bg, BLUE, "{x}: not in the toast");
                    x += 1;
                }
            }
            // The rest of the screen is Messaging as it was, Maren Holt
            // still listed and selected.
            assert_eq!(
                above_footer(&app, width, height),
                above_footer(&closed, width, height),
                "{width}x{height}"
            );
            assert!(
                screen(&app, width, height).contains("▌● Maren Holt"),
                "{width}x{height}"
            );
        }
        // n, and Esc, give back the list's footer.
        for keys in ["xn", "x\u{1b}"] {
            let app = messaging_after(keys);
            assert_eq!(screen(&app, 120, 30), screen(&closed, 120, 30), "{keys:?}");
        }
    }

    #[test]
    fn messaging_footers_name_only_what_works() {
        let cases = [
            // Maren Holt, unread, under the cursor.
            (
                quiet_messaging_after(""),
                "j/k move  enter open  n new  u read  s star  x delete  f filter  q quit",
                73,
            ),
            // Ines Okonkwo, read.
            (
                quiet_messaging_after("jj"),
                "j/k move  enter open  n new  u unread  s star  x delete  f filter  q quit",
                75,
            ),
            // Maren Holt marked read: the hint follows.
            (
                quiet_messaging_after("u"),
                "j/k move  enter open  n new  u unread  s star  x delete  f filter  q quit",
                75,
            ),
            // One conversation left: nothing to move to.
            (
                quiet_messaging_after("xyxyxy"),
                "enter open  n new  u unread  s star  x delete  f filter  q quit",
                65,
            ),
            // None: only `n` and `f` act on the list.
            (
                quiet_messaging_after("xyxyxyxy"),
                "n new  f filter  1-5 tabs  q quit",
                35,
            ),
        ];
        for (app, want, width) in &cases {
            assert_eq!(footer_at_80(app), *want);
            assert_eq!(hints_line(&hints(app)).width(), *width, "{want}");
            for (key, what) in hints(app) {
                assert_single_width("messaging hints", key);
                assert_single_width("messaging hints", what);
            }
        }
        // `tab next` made room for `u` and `x`; `Tab` still works.
        let mut app = quiet_messaging_after("");
        assert!(!hints(&app).contains(&("tab", "next")));
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.tab, Tab::Notifications);
        // `u` and `x` are only on the list: not on a thread's reply box, an
        // empty thread's, the New message picker, another tab or a profile.
        let elsewhere = [
            quiet_messaging_after("\n"),
            quiet_messaging_after("n"),
            in_box(NEW_THREAD, "", &[]),
            App::new(),
            quiet_messaging_after("v"),
            notifications_after(""),
        ];
        for app in &elsewhere {
            let keys: Vec<&str> = hints(app).iter().map(|h| h.0).collect();
            assert!(!keys.contains(&"u"), "{keys:?}");
            assert!(
                !hints(app).contains(&("x", "delete")) || app.tab == Tab::Notifications,
                "{keys:?}"
            );
        }

        // The confirm, for everyone you can have a conversation with now and
        // a started one.
        let mut widest = (0, String::new());
        let mut apps: Vec<App> = (0..4)
            .map(|row| quiet_messaging_after(&"j".repeat(row)))
            .collect();
        apps.push({
            let mut app = in_box(NEW_THREAD, "Hi", &[KeyCode::Enter, KeyCode::Esc]);
            app.status = None;
            app
        });
        for mut app in apps {
            let name = app.conversations[app.chat_sel].name;
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(app.confirm, Some(Confirm::DeleteConversation(name)));
            let footer = footer_at_80(&app);
            assert_eq!(
                footer,
                format!("Delete conversation with {name}?  y delete  n cancel")
            );
            let width = width_of(&Confirm::DeleteConversation(name).question())
                + 2
                + hints_line(&hints(&app)).width();
            assert!(width <= 80, "{name}: {width}");
            assert_single_width(
                "delete confirm",
                &Confirm::DeleteConversation(name).question(),
            );
            if width > widest.0 {
                widest = (width, footer);
            }
        }
        assert_eq!(
            widest,
            (
                68,
                "Delete conversation with Tobias Ferreira-Lund?  y delete  n cancel".to_owned()
            )
        );
        assert_single_width("messaging", NO_CONVERSATIONS);
    }

    #[test]
    fn every_key_the_messaging_footer_names_does_something() {
        type Make = Box<dyn Fn() -> App>;
        let states: Vec<(&str, Make, &[char])> = vec![
            ("seed", Box::new(|| quiet_messaging_after("")), &[]),
            ("read", Box::new(|| quiet_messaging_after("jj")), &[]),
            (
                "ines open",
                Box::new(|| quiet_messaging_after("jj\n\u{1b}")),
                &[],
            ),
            (
                "one",
                Box::new(|| quiet_messaging_after("xyxyxy")),
                &['j', 'k'],
            ),
            (
                "none",
                Box::new(|| quiet_messaging_after("xyxyxyxy")),
                &['j', 'k', '\n', 'u', 'x', 'v'],
            ),
            ("confirm", Box::new(|| quiet_messaging_after("x")), &[]),
        ];
        for (name, make, inert) in &states {
            let app = make();
            let hinted: Vec<&str> = hints(&app).iter().map(|h| h.0).collect();
            for key in &hinted {
                assert!(
                    hint_keys(key)
                        .into_iter()
                        .any(|code| acts(make.as_ref(), code)),
                    "{name}: {key:?} is in the footer but does nothing"
                );
            }
            for &ch in *inert {
                let code = if ch == '\n' {
                    KeyCode::Enter
                } else {
                    KeyCode::Char(ch)
                };
                let hint = match ch {
                    'j' | 'k' => "j/k".to_owned(),
                    '\n' => "enter".to_owned(),
                    _ => ch.to_string(),
                };
                assert!(
                    !hinted.contains(&hint.as_str()),
                    "{name}: {hint:?} is in the footer"
                );
                assert!(!acts(make.as_ref(), code), "{name}: {ch:?} does something");
            }
        }
    }

    #[test]
    fn u_brings_back_the_dot_and_the_badge() {
        let read = quiet_messaging_after("jj");
        let unread = messaging_after("jju");
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&unread, width, height);
            assert!(s.contains("▌● Ines Okonkwo"), "{width}:\n{s}");
            assert!(header_row(&unread, width, height).contains("(3)"), "{s}");
            assert!(
                s.lines()
                    .last()
                    .expect("rows")
                    .starts_with(" Marked as unread ")
            );
            assert!(screen(&read, width, height).contains("▌  Ines Okonkwo"));
        }
        // Her name is bold and white, as an unread row's is.
        let buf = buffer(&unread, 120, 30);
        let s = screen(&unread, 120, 30);
        let y = s
            .lines()
            .position(|l| l.contains("● Ines Okonkwo"))
            .expect("her row");
        let x = column_of(s.lines().nth(y).expect("row"), "Ines").expect("name");
        let cell = &buf[(u16_of(x), u16_of(y))];
        assert!(cell.modifier.contains(Modifier::BOLD));
        assert_eq!(cell.fg, Color::White);
        // And `u` again takes it away.
        let back = messaging_after("jjuu");
        assert!(screen(&back, 120, 30).contains("▌  Ines Okonkwo"));
        assert!(
            screen(&back, 120, 30)
                .lines()
                .last()
                .expect("rows")
                .starts_with(" Marked as read ")
        );
    }

    #[test]
    fn deleting_a_conversation_shows_what_is_left() {
        // Ines Okonkwo open, then Maren Holt deleted from above her.
        let app = messaging_after("jj\n\u{1b}kkxy");
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&app, width, height);
            assert!(!s.contains("Maren Holt"), "{width}:\n{s}");
            assert!(s.contains("▌● Ravi Tenorio"), "{width}:\n{s}");
            assert!(s.contains("You: Thanks Ines"), "{width}:\n{s}");
            assert!(s.contains("Felix Abernathy"), "{width}:\n{s}");
            assert!(s.contains("╭ Ines Okonkwo "), "her thread:\n{s}");
            assert!(header_row(&app, width, height).contains("(1)"), "{s}");
            assert!(
                s.lines()
                    .last()
                    .expect("rows")
                    .starts_with(" Conversation deleted ")
            );
        }
        // The open thread deleted: "Select a conversation" again.
        let app = messaging_after("jj\n\u{1b}xy");
        let s = screen(&app, 120, 30);
        assert!(!s.contains("Ines Okonkwo"), "{s}");
        assert!(s.contains("Select a conversation"), "{s}");
        assert!(s.contains("▌  Felix Abernathy"), "{s}");
    }

    #[test]
    fn no_conversations_says_so_under_the_title() {
        let app = quiet_messaging_after("jj\n\u{1b}xyxyxyxy");
        assert!(app.conversations.is_empty());
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&app, width, height);
            let rows = body_rows(&app, width, height);
            assert!(rows[0].starts_with("╭ Messaging ─"), "{width}:\n{s}");
            // Under the pill row.
            assert!(
                rows[1].starts_with("│  All  Unread  Starred"),
                "{width}:\n{s}"
            );
            assert!(rows[2].starts_with("│  No conversations"), "{width}:\n{s}");
            assert!(!s.contains('▌'), "nothing selected at {width}:\n{s}");
            assert!(!s.contains('●'), "{width}:\n{s}");
            assert!(s.contains("Select a conversation"), "{width}:\n{s}");
            assert!(!header_row(&app, width, height).contains("Messaging ("));
            assert_eq!(footer_at_80(&app), "n new  f filter  1-5 tabs  q quit");
        }
        let buf = buffer(&app, 80, 24);
        assert_eq!(text_between(&buf, 5, 3, 19), "No conversations");
        assert!((3..19).all(|x| buf[(x, 5)].fg == DIM), "dim");
        // A message sent from the picker fills the list again.
        let mut app = app;
        press(&mut app, KeyCode::Char('n'));
        type_str(&mut app, "ravi");
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "Coffee?");
        press(&mut app, KeyCode::Enter);
        let s = screen(&app, 120, 30);
        assert!(s.contains("▌  Ravi Tenorio"), "{s}");
        assert!(s.contains("You: Coffee?"), "{s}");
        assert!(!s.contains("No conversations"), "{s}");
    }

    #[test]
    fn the_delete_confirm_and_an_empty_list_render_at_every_size() {
        // The confirm, drawn against the list with it closed: only the
        // footer differs.
        let confirms: Vec<(&str, App, App)> = vec![
            ("maren", messaging_after("x"), messaging_after("")),
            (
                "felix under ines's thread",
                messaging_after("jj\n\u{1b}jx"),
                messaging_after("jj\n\u{1b}j"),
            ),
            (
                "tobias",
                {
                    let mut app = in_box(NEW_THREAD, "Hi", &[KeyCode::Enter, KeyCode::Esc]);
                    press(&mut app, KeyCode::Char('x'));
                    app
                },
                in_box(NEW_THREAD, "Hi", &[KeyCode::Enter, KeyCode::Esc]),
            ),
        ];
        for (name, app, _) in &confirms {
            assert!(
                matches!(app.confirm, Some(Confirm::DeleteConversation(_))),
                "{name}"
            );
        }
        let empties = [
            ("none", quiet_messaging_after("xyxyxyxy")),
            ("none, toast", messaging_after("xyxyxyxy")),
            ("one", quiet_messaging_after("xyxyxy")),
            (
                "none, empty thread",
                quiet_messaging_after("xyxyxyxyntob\nHi"),
            ),
        ];
        assert_eq!(empties[3].1.new_chat, Some("Tobias Ferreira-Lund"));
        assert_eq!(empties[3].1.reply.text(), "Hi");
        std::thread::scope(|scope| {
            for (name, app, closed) in &confirms {
                scope.spawn(move || {
                    let mut open =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    let mut shut =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    let question = format!(
                        " {}  y delete  n cancel ",
                        app.confirm.expect("open").question()
                    );
                    for width in 1..=140 {
                        for height in 1..=40 {
                            open.backend_mut().resize(width, height);
                            shut.backend_mut().resize(width, height);
                            open.draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            shut.draw(|f| draw(f, closed))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let (a, b) = (open.backend().buffer(), shut.backend().buffer());
                            for y in 0..height.saturating_sub(1) {
                                for x in 0..width {
                                    assert_eq!(
                                        a[(x, y)],
                                        b[(x, y)],
                                        "{name} at {width}x{height}: ({x}, {y})"
                                    );
                                }
                            }
                            let footer = text_between(a, height - 1, 0, width);
                            assert_eq!(width_of(&footer), usize_of(width), "{name}");
                            assert!(
                                question.starts_with(footer.trim_end()),
                                "{name} at {width}x{height}: {footer:?}"
                            );
                        }
                    }
                });
            }
            for (name, app) in &empties {
                scope.spawn(move || {
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let buf = terminal.backend().buffer();
                            let body = screen_areas(Rect::new(0, 0, width, height))[1];
                            let [list, thread] = messaging_areas(body);
                            for (area, what) in [(list, "list"), (thread, "thread")] {
                                if area.width >= 2 && area.height >= 2 {
                                    assert_bordered(
                                        buf,
                                        area,
                                        &format!("{name} {what} at {width}x{height}"),
                                    );
                                }
                            }
                            for cell in buf.content() {
                                assert!(Span::raw(cell.symbol()).width() <= 1, "{name}");
                            }
                        }
                    }
                });
            }
        });
    }

    // -------------------------------------------------- Messaging filters

    /// The Messaging list card on a `width`×`height` screen.
    fn chat_list_card(width: u16, height: u16) -> Rect {
        messaging_areas(screen_areas(Rect::new(0, 0, width, height))[1])[0]
    }

    /// A conversation started with Tobias Ferreira-Lund (row 0, read), then
    /// starred, with the list focused.
    fn tobias_starred() -> App {
        let mut app = in_box(NEW_THREAD, "Hi", &[KeyCode::Enter, KeyCode::Esc]);
        press(&mut app, KeyCode::Char('s'));
        app.status = None;
        app
    }

    #[test]
    fn a_starred_row_shows_a_star_before_its_age() {
        let plain = quiet_messaging_after("");
        let starred = quiet_messaging_after("s");
        for (width, height) in [(120, 30), (80, 24)] {
            let list = list_rows(&starred, width, height);
            assert!(list[0].starts_with("▌● Maren Holt"), "{list:#?}");
            assert_eq!(list[0], "▌● Maren Holt             ★ 1h", "{list:#?}");
            // The star is light blue, one column before the age.
            let buf = buffer(&starred, width, height);
            let card = chat_list_card(width, height);
            let y = card.y + 2;
            let row = rect_row(&buf, card, y);
            let x = card.x + u16_of(row.chars().position(|c| c == '★').expect("a star"));
            assert_eq!(buf[(x, y)].fg, LIGHT_BLUE);
            // Nothing else on the screen changes but the footer.
            let (a, b) = (
                body_rows(&plain, width, height),
                body_rows(&starred, width, height),
            );
            let changed: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
            assert_eq!(changed, [2], "{width}x{height}: only Maren's name row");
        }
        // Unstarred again, it reads as it did.
        let mut app = quiet_messaging_after("s");
        press(&mut app, KeyCode::Char('s'));
        app.status = None;
        assert_eq!(screen(&app, 120, 30), screen(&plain, 120, 30));

        // A long name is cut sooner, so the star and the age still show.
        let app = tobias_starred();
        let list = list_rows(&app, 120, 30);
        assert!(list[0].starts_with("▌  Tobias Ferreira-Lund"), "{list:#?}");
        assert!(list[0].ends_with("★ now"), "{list:#?}");
        let list = list_rows(&app, 60, 20);
        assert_eq!(list[0], "▌  Tobias Ferreira-… ★ now", "{list:#?}");
        for label in [
            STAR,
            MESSAGING,
            NO_UNREAD_CONVERSATIONS,
            NO_STARRED_CONVERSATIONS,
        ] {
            assert_single_width("messaging filters", label);
        }
    }

    /// The pill row of the Messaging list, trimmed.
    fn chat_pills(app: &App, width: u16, height: u16) -> String {
        let card = chat_list_card(width, height);
        let buf = buffer(app, width, height);
        let row = rect_row(&buf, card, card.y + 1);
        row.trim_matches(|c| c == '│' || c == ' ').to_owned()
    }

    #[test]
    fn the_messaging_pill_row_and_title_at_120_and_80() {
        let cases = [
            ("", "All", " Messaging "),
            ("f", "Unread", " Messaging · Unread (2) "),
            ("ff", "Starred", " Messaging · Starred (0) "),
            ("sjsff", "Starred", " Messaging · Starred (2) "),
        ];
        for (keys, label, title) in cases {
            let app = quiet_messaging_after(keys);
            assert_eq!(app.chat_filter.label(), label);
            for (width, height) in [(120, 30), (80, 24)] {
                let what = format!("{keys:?} at {width}x{height}");
                assert_eq!(
                    chat_pills(&app, width, height),
                    "All  Unread  Starred",
                    "{what}"
                );
                let rows = body_rows(&app, width, height);
                assert!(
                    rows[0].starts_with(&format!("╭{title}─")),
                    "{what}: {}",
                    rows[0]
                );
                // Exactly the active pill is bold, light blue and underlined;
                // the others are dim.
                let buf = buffer(&app, width, height);
                let card = chat_list_card(width, height);
                let y = card.y + 1;
                let row = rect_row(&buf, card, y);
                let start = column_of(&row, &format!(" {label}")).expect("the pill") + 1;
                for (i, ch) in row.chars().enumerate() {
                    let cell = &buf[(card.x + u16_of(i), y)];
                    let active = (start..start + label.len()).contains(&i);
                    assert_eq!(
                        cell.modifier.contains(Modifier::UNDERLINED),
                        active,
                        "{what} {i}"
                    );
                    if active {
                        assert_eq!(cell.fg, LIGHT_BLUE, "{what}");
                        assert!(cell.modifier.contains(Modifier::BOLD), "{what}");
                    } else if ch.is_alphanumeric() {
                        assert_eq!(cell.fg, DIM, "{what} {i}");
                    }
                }
                // The conversations start below it.
                let list = list_rows(&app, width, height);
                let first = app
                    .shown_chats()
                    .first()
                    .map(|&i| app.conversations[i].name);
                if let Some(name) = first {
                    assert!(list[0].contains(name), "{what}: {list:#?}");
                }
            }
        }
        // The same drawing as Jobs': the pill row is `filter_row`.
        for filter in ChatFilter::ALL {
            let line = filter_row(filter, 30);
            let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            assert_eq!(text, " All  Unread  Starred");
        }
    }

    #[test]
    fn the_messaging_title_and_pills_are_cut_like_jobs() {
        for filter in ChatFilter::ALL {
            let label = filter.label();
            for width in 0..=40u16 {
                let title = filtered_title(MESSAGING, filter, 12, width);
                if filter == ChatFilter::All {
                    assert_eq!(title, MESSAGING);
                    continue;
                }
                let room = usize_of(width.saturating_sub(2));
                // A card with no room between its corners draws no title.
                assert!(
                    width_of(&title) <= room.max(1),
                    "{label} at {width}: {title:?}"
                );
                let long = format!(" Messaging · {label} (12) ");
                let short = format!(" {label} (12) ");
                if width_of(&long) <= room {
                    assert_eq!(title, long);
                } else if width_of(&short) <= room {
                    assert_eq!(title, short, "{label} at {width}");
                } else if room > 0 {
                    assert!(title.ends_with('…'), "{label} at {width}: {title:?}");
                }
            }
            for width in 0..=40 {
                let line = filter_row(filter, width);
                let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                assert!(line.width() <= width.max(1), "{label} at {width}: {text:?}");
                if width_of(label) <= width {
                    assert!(
                        text.split_whitespace().any(|w| w == label),
                        "{label} at {width}: {text:?}"
                    );
                }
            }
        }
        // Narrow cards: the run holding the active pill, `…` where pills
        // are left out.
        let narrow = |f: ChatFilter, w: usize| -> String {
            filter_row(f, w)
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect()
        };
        assert_eq!(narrow(ChatFilter::All, 16), " All  Unread …");
        assert_eq!(narrow(ChatFilter::Unread, 16), " All  Unread …");
        assert_eq!(narrow(ChatFilter::Starred, 16), " … Starred");
        // Alone, then without the bar's column, then cut.
        assert_eq!(narrow(ChatFilter::Starred, 8), " Starred");
        assert_eq!(narrow(ChatFilter::Starred, 7), "Starred");
        assert_eq!(narrow(ChatFilter::Starred, 6), "Starr…");
    }

    #[test]
    fn an_empty_filtered_list_says_so() {
        let unread = quiet_messaging_after("jj\n\u{1b}kkujuf");
        let mut none = quiet_messaging_after("xyxyxyxy");
        press(&mut none, KeyCode::Char('f'));
        let cases = [
            (
                "ff",
                quiet_messaging_after("ff"),
                "No starred conversations",
                None,
            ),
            (
                "unread",
                unread,
                "No unread conversations",
                Some("Ines Okonkwo"),
            ),
            ("none, unread", none, "No unread conversations", None),
        ];
        for (what, app, message, open) in cases {
            for (width, height) in [(120, 30), (80, 24)] {
                let s = screen(&app, width, height);
                let rows = body_rows(&app, width, height);
                assert!(
                    rows[1].starts_with("│  All  Unread  Starred"),
                    "{what}:\n{s}"
                );
                assert!(
                    rows[2].starts_with(&format!("│  {message} ")),
                    "{what}:\n{s}"
                );
                let card = chat_list_card(width, height);
                let buf = buffer(&app, width, height);
                let y = card.y + 2;
                let x0 = card.x + 3;
                let x1 = x0 + u16_of(message.len());
                assert_eq!(text_between(&buf, y, x0, x1), message);
                assert!((x0..x1).all(|x| buf[(x, y)].fg == DIM), "{what}: dim");
                // Nothing selected in the list.
                for y in card.top()..card.bottom() {
                    assert!(!rect_row(&buf, card, y).contains('▌'), "{what}:\n{s}");
                }
                // The right side keeps the open thread, if any.
                match open {
                    Some(name) => {
                        assert!(rows[0].contains(&format!("╭ {name} ─")), "{what}:\n{s}");
                    }
                    None => assert!(s.contains("Select a conversation"), "{what}:\n{s}"),
                }
                assert_eq!(
                    footer_at_80(&app),
                    "n new  f filter  1-5 tabs  q quit",
                    "{what}"
                );
            }
        }
    }

    #[test]
    fn the_seed_example_after_the_first_enter() {
        let app = messaging_after("f\n");
        let s = screen(&app, 80, 24);
        let rows = body_rows(&app, 80, 24);
        assert!(rows[0].starts_with("╭ Messaging · Unread (1) ─"), "{s}");
        assert!(rows[0].contains("╭ Maren Holt ─"), "{s}");
        assert_eq!(list_rows(&app, 80, 24)[0], "▌● Ravi Tenorio             5h");
        assert!(list_rows(&app, 80, 24)[2].is_empty(), "{s}");
        assert!(header_row(&app, 80, 24).contains("4 Messaging (1)"), "{s}");
        // The reply box is focused, so the list card's border is gray.
        assert_eq!(
            footer_at_80(&app),
            "type write  backspace delete  enter send  esc back to list"
        );
        let app = messaging_after("f\n\u{1b}\n");
        let rows = body_rows(&app, 80, 24);
        assert!(
            rows[0].starts_with("╭ Messaging · Unread (0) ─"),
            "{}",
            rows[0]
        );
        assert!(
            rows[2].starts_with("│  No unread conversations"),
            "{}",
            rows[2]
        );
        assert!(rows[0].contains("╭ Ravi Tenorio ─"), "{}", rows[0]);
        assert!(!header_row(&app, 80, 24).contains("Messaging ("));
    }

    #[test]
    fn messaging_filter_footers_name_only_what_works() {
        let cases: [(&str, &str, usize); 7] = [
            (
                "f",
                "j/k move  enter open  n new  u read  s star  x delete  f filter  q quit",
                73,
            ),
            (
                "s",
                "j/k move  enter open  n new  u read  s unstar  x delete  f filter  q quit",
                75,
            ),
            // The longest: a read, starred row with others to move to.
            (
                "jjs",
                "j/k move  enter open  n new  u unread  s unstar  x delete  f filter  q quit",
                77,
            ),
            // The hint follows the cursor.
            (
                "sj",
                "j/k move  enter open  n new  u read  s star  x delete  f filter  q quit",
                73,
            ),
            // One shown: nothing to move to.
            (
                "f\n\u{1b}",
                "enter open  n new  u read  s star  x delete  f filter  q quit",
                63,
            ),
            (
                "jjsff",
                "enter open  n new  u unread  s unstar  x delete  f filter  q quit",
                67,
            ),
            // None shown: only `n` and `f` act on the list.
            ("ff", "n new  f filter  1-5 tabs  q quit", 35),
        ];
        for (keys, want, width) in cases {
            let app = quiet_messaging_after(keys);
            assert_eq!(footer_at_80(&app), want, "{keys:?}");
            assert_eq!(hints_line(&hints(&app)).width(), width, "{keys:?}");
            assert!(width <= 80);
            // Every key it names does something.
            let make = || quiet_messaging_after(keys);
            for (key, _) in hints(&app) {
                if key == "q" {
                    continue;
                }
                // `j/k`: one of them moves, whichever end the cursor is at.
                assert!(
                    hint_keys(key).into_iter().any(|code| acts(&make, code)),
                    "{keys:?}: {key} does something"
                );
            }
        }
        // The keys it leaves out on an empty list do nothing.
        let make = || quiet_messaging_after("ff");
        for ch in ['j', 'k', 'u', 's', 'x', 'v'] {
            assert!(!acts(&make, KeyCode::Char(ch)), "{ch}");
        }
        assert!(!acts(&make, KeyCode::Enter));
        // `v` and `1-5` still work on the list, unnamed.
        assert!(acts(&|| quiet_messaging_after(""), KeyCode::Char('v')));
        assert!(acts(&|| quiet_messaging_after(""), KeyCode::Char('2')));
    }

    #[test]
    fn the_messaging_list_stays_inside_its_card_at_every_size() {
        let mut none = quiet_messaging_after("xyxyxyxy");
        press(&mut none, KeyCode::Char('f'));
        let states: Vec<(&str, App)> = vec![
            ("unread", quiet_messaging_after("f")),
            ("starred, empty", quiet_messaging_after("ff")),
            ("starred rows", quiet_messaging_after("sjjjsf")),
            ("unread after enter", messaging_after("f\n")),
            ("unread emptied", messaging_after("f\n\u{1b}\n\u{1b}")),
            ("tobias starred", tobias_starred()),
            ("no conversations, unread", none),
        ];
        std::thread::scope(|scope| {
            for (name, app) in &states {
                scope.spawn(move || {
                    let label = app.chat_filter.label();
                    let mut terminal =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=120 {
                        for height in 1..=30 {
                            terminal.backend_mut().resize(width, height);
                            terminal
                                .draw(|f| draw(f, app))
                                .unwrap_or_else(|e| panic!("{name} at {width}x{height}: {e}"));
                            let card = chat_list_card(width, height);
                            if card.width < 2 || card.height < 2 {
                                continue;
                            }
                            let buf = terminal.backend().buffer();
                            for y in card.top()..card.bottom() {
                                let row = rect_row(buf, card, y);
                                let (l, r) = match y {
                                    _ if y == card.top() => ('╭', '╮'),
                                    _ if y + 1 == card.bottom() => ('╰', '╯'),
                                    _ => ('│', '│'),
                                };
                                assert!(
                                    row.starts_with(l) && row.ends_with(r),
                                    "{name} at {width}x{height}, row {y}: {row:?}"
                                );
                            }
                            let inner = usize_of(card.width.saturating_sub(4));
                            if card.height >= 3 && width_of(label) <= inner {
                                let row = rect_row(buf, card, card.y + 1);
                                assert!(row.contains(label), "{name} at {width}x{height}: {row:?}");
                            }
                        }
                    }
                });
            }
        });
    }

    // ---------------------------------------------------------------- Undo

    /// Each deletion's offer, `(what, the state just before the deleting
    /// key, the key, the toast)`: a notification, your comment, a
    /// conversation in the delete confirm and a connection in the remove
    /// confirm.
    fn offers() -> Vec<(&'static str, App, char, &'static str)> {
        let mut notification = App::new();
        press(&mut notification, KeyCode::Char('5'));
        press(&mut notification, KeyCode::Char('j'));
        let mut comment = post_view(0);
        comment_on(&mut comment, "Posted by mistake");
        comment.status = None;
        vec![
            ("notification", notification, 'x', "Notification deleted"),
            ("comment", comment, 'x', "Comment deleted"),
            (
                "conversation",
                messaging_after("jj\n\u{1b}kkx"),
                'y',
                "Conversation deleted",
            ),
            ("connection", maren_after("x"), 'y', "Connection removed"),
        ]
    }

    fn after(app: &App, key: char) -> App {
        let mut app = app.clone();
        press(&mut app, KeyCode::Char(key));
        app
    }

    #[test]
    fn a_deletions_toast_is_followed_by_z_undo() {
        for (what, before, key, toast) in offers() {
            let app = after(&before, key);
            assert_eq!(app.status, Some(toast), "{what}");
            assert_eq!(footer_at_80(&app), format!("{toast}  z undo"), "{what}");
            for (width, height) in [(120, 30), (80, 24)] {
                let buf = buffer(&app, width, height);
                let y = height - 1;
                let shown = format!(" {toast} ");
                let row = text_between(&buf, y, 0, width);
                assert_eq!(row.trim_end(), format!("{shown} z undo"), "{what}");
                let t = u16_of(width_of(&shown));
                // The toast in the toast style.
                for x in 0..t {
                    let cell = &buf[(x, y)];
                    assert_eq!((cell.fg, cell.bg), (Color::White, BLUE), "{what} {x}");
                    assert!(cell.modifier.contains(Modifier::BOLD), "{what} {x}");
                }
                // Then `z undo`, drawn like any hint.
                let mut x = t;
                for span in &hints_line(&[("z", "undo")]).spans {
                    for ch in span.content.chars() {
                        let cell = &buf[(x, y)];
                        assert_eq!(cell.symbol(), ch.to_string(), "{what} {x}");
                        assert_eq!(cell.fg, span.style.fg.expect("colored"), "{what}");
                        assert_ne!(cell.bg, BLUE, "{what} {x}: not in the toast");
                        x += 1;
                    }
                }
                // Within 80 columns.
                assert!(width_of(row.trim_end()) <= 80, "{what}");
            }
        }
    }

    #[test]
    fn no_other_toast_and_no_other_key_offers_z_undo() {
        for (what, before, key, _) in offers() {
            // Any other key ends the offer: the footer is the hints again,
            // or that key's own toast.
            for other in ['w', 'j', '1'] {
                let mut app = after(&before, key);
                press(&mut app, KeyCode::Char(other));
                let footer = footer_at_80(&app);
                assert!(!footer.contains("z undo"), "{what} {other}: {footer}");
                assert!(app.status.is_none(), "{what} {other}");
            }
            // `z` undoes, and the restored toast has no `z undo`.
            let mut app = after(&before, key);
            press(&mut app, KeyCode::Char('z'));
            let footer = footer_at_80(&app);
            assert!(footer.ends_with("restored"), "{what}: {footer}");
            assert!(!footer.contains("z undo"), "{what}: {footer}");
        }
        // Toasts that aren't a deletion's.
        let mut app = messaging_after("u");
        assert_eq!(footer_at_80(&app), "Marked as read");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(footer_at_80(&app), "Starred");
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('s'));
        assert!(!footer_at_80(&app).contains("z undo"));
    }

    #[test]
    fn undoing_puts_the_screen_back_as_it_was() {
        for (what, before, key, _) in offers() {
            let mut app = after(&before, key);
            press(&mut app, KeyCode::Char('z'));
            // The confirms' screens with the confirm closed, as `z` leaves
            // them.
            let mut was = before.clone();
            was.confirm = None;
            for (width, height) in [(120, 30), (80, 24), (60, 20)] {
                assert_eq!(
                    above_footer(&app, width, height),
                    above_footer(&was, width, height),
                    "{what} {width}x{height}"
                );
            }
            // The next key gives the footer as it was without the confirm.
            press(&mut app, KeyCode::Char('w'));
            assert_eq!(footer_at_80(&app), footer_at_80(&was), "{what}");
        }
    }

    #[test]
    fn an_undone_comment_counts_again_everywhere() {
        let mut app = post_view(0);
        let reactions = app.posts[0].reactions;
        comment_on(&mut app, "Posted by mistake");
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('z'));
        let four = format!("{reactions} reactions · 4 comments");
        let s = screen(&app, 120, 30);
        assert!(s.contains(&four), "post view: {s}");
        assert!(s.contains("┃ Jordan Vale · now"), "selected: {s}");
        assert!(s.contains("Comment restored"), "{s}");
        press(&mut app, KeyCode::Esc);
        assert!(screen(&app, 120, 30).contains(&four), "feed card");

        // The only comment: "No comments yet" goes away again.
        let mut app = post_view(7);
        comment_on(&mut app, "Floor three thanks you");
        press(&mut app, KeyCode::Char('x'));
        assert!(screen(&app, 120, 30).contains("No comments yet"));
        press(&mut app, KeyCode::Char('z'));
        let s = screen(&app, 120, 30);
        assert!(!s.contains("No comments yet"), "{s}");
        assert!(s.contains("Floor three thanks you"), "{s}");
        assert!(s.contains("· 1 comment"), "{s}");
    }

    #[test]
    fn an_undone_conversation_and_connection_show_again() {
        // Maren Holt deleted with Ines Okonkwo's thread open, then undone.
        let mut app = messaging_after("jj\n\u{1b}kkxyz");
        for (width, height) in [(120, 30), (80, 24)] {
            let s = screen(&app, width, height);
            assert!(s.contains("▌● Maren Holt"), "{width}:\n{s}");
            assert!(s.contains("╭ Ines Okonkwo "), "her thread:\n{s}");
            assert!(header_row(&app, width, height).contains("(2)"), "{s}");
            assert!(
                s.lines()
                    .last()
                    .expect("rows")
                    .starts_with(" Conversation restored ")
            );
        }
        press(&mut app, KeyCode::Char('w'));
        assert_eq!(
            footer_at_80(&app),
            "j/k move  enter open  n new  u read  s star  x delete  f filter  q quit"
        );
        // The open thread deleted and undone: its thread is back.
        let app = messaging_after("jj\n\u{1b}xyz");
        let s = screen(&app, 120, 30);
        assert!(s.contains("╭ Ines Okonkwo "), "{s}");
        assert!(!s.contains("Select a conversation"), "{s}");

        // Maren Holt removed and undone: 1st, Message, x remove.
        let mut app = maren_after("xyz");
        let s = screen(&app, 80, 24);
        assert!(s.contains("Maren Holt · 1st"), "{s}");
        assert!(s.contains(" Message "), "{s}");
        assert!(!s.contains("+ Connect"), "{s}");
        press(&mut app, KeyCode::Char('w'));
        assert_eq!(
            footer_at_80(&app),
            "enter open  m message  x remove  esc back  1-5 tabs  q quit"
        );
        press(&mut app, KeyCode::Esc);
        assert!(screen(&app, 120, 30).contains("Connections      312"));
    }

    #[test]
    fn the_undo_offer_renders_at_every_size() {
        std::thread::scope(|scope| {
            for (what, before, key, toast) in offers() {
                scope.spawn(move || {
                    let app = after(&before, key);
                    // The same screen without the offer: only the footer
                    // may differ.
                    let mut plain = app.clone();
                    plain.undo = None;
                    let full = format!(" {toast}  z undo ");
                    let mut open =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    let mut shut =
                        Terminal::new(TestBackend::new(1, 1)).expect("test backend is infallible");
                    for width in 1..=140 {
                        for height in 1..=40 {
                            open.backend_mut().resize(width, height);
                            shut.backend_mut().resize(width, height);
                            open.draw(|f| draw(f, &app))
                                .unwrap_or_else(|e| panic!("{what} at {width}x{height}: {e}"));
                            shut.draw(|f| draw(f, &plain))
                                .unwrap_or_else(|e| panic!("{what} at {width}x{height}: {e}"));
                            let (a, b) = (open.backend().buffer(), shut.backend().buffer());
                            for y in 0..height.saturating_sub(1) {
                                for x in 0..width {
                                    assert_eq!(
                                        a[(x, y)],
                                        b[(x, y)],
                                        "{what} at {width}x{height}: ({x}, {y})"
                                    );
                                }
                            }
                            let footer = text_between(a, height - 1, 0, width);
                            assert_eq!(width_of(&footer), usize_of(width), "{what}");
                            assert!(
                                full.starts_with(footer.trim_end()),
                                "{what} at {width}x{height}: {footer:?}"
                            );
                            // Whole wherever it fits.
                            if usize_of(width) >= width_of(&full) {
                                assert_eq!(
                                    footer.trim_end(),
                                    full.trim_end(),
                                    "{what} at {width}x{height}"
                                );
                            }
                            for cell in a.content() {
                                assert!(Span::raw(cell.symbol()).width() <= 1, "{what}");
                            }
                        }
                    }
                });
            }
        });
    }
}
