use ratatui::crossterm::event::KeyCode;
use ratatui::crossterm::event::KeyEvent;
use ratatui::crossterm::event::KeyModifiers;

use crate::data;
use crate::data::Comment;
use crate::data::Conversation;
use crate::data::Job;
use crate::data::Member;
use crate::data::Message;
use crate::data::News;
use crate::data::Notification;
use crate::data::Person;
use crate::data::Post;
use crate::data::PostId;
use crate::data::Profile;
use crate::data::Reaction;
use crate::data::Suggestion;
use crate::data::Target;
use crate::data::Workplace;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Home,
    Network,
    Jobs,
    Messaging,
    Notifications,
}

impl Tab {
    pub(crate) const ALL: [Tab; 5] = [
        Tab::Home,
        Tab::Network,
        Tab::Jobs,
        Tab::Messaging,
        Tab::Notifications,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::Network => "My Network",
            Tab::Jobs => "Jobs",
            Tab::Messaging => "Messaging",
            Tab::Notifications => "Notifications",
        }
    }

    fn index(self) -> usize {
        Tab::ALL
            .iter()
            .position(|&t| t == self)
            .expect("every tab is listed in Tab::ALL")
    }

    fn cycle(self, forward: bool) -> Tab {
        let n = Tab::ALL.len();
        let i = self.index();
        Tab::ALL[if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        }]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Moving through the current tab's list.
    Browse,
    /// Home: the selected post with its comments. `comment` is the selected
    /// comment.
    PostDetail { comment: usize },
    /// Home: the post view with its "Add a comment" box focused. `comment` is
    /// the comment that was selected, which Esc selects again. Swallows
    /// printable keys.
    CommentBox { comment: usize },
    /// Home: the "Start a post" composer overlay. Swallows printable keys.
    Composer,
    /// Messaging: the reply box under the open thread, or under the empty
    /// thread of `App::new_chat`. Swallows printable keys.
    Reply,
}

/// Editable text with a cursor: what all six text boxes (the composer, the
/// comment box, the reply box, search, the Send picker and the New message
/// picker) edit. `cursor` is
/// a byte index into `text`, always on a `char` boundary, so slicing at it
/// never panics. A step is one `char`, so a double-width character such as
/// `日` is one step and never split.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TextField {
    text: String,
    cursor: usize,
}

/// What a key did to a `TextField`, or the key it leaves to the box's owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    /// The text changed.
    Changed,
    /// The text didn't change. The cursor may have moved.
    Unchanged,
    Enter,
    Esc,
    Up,
    Down,
}

impl TextField {
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The cursor, as a byte index into `text()` on a `char` boundary.
    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Empty text, cursor at 0: how every box opens.
    fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    /// The boundary one `char` before the cursor, or 0.
    fn before(&self) -> usize {
        self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    /// The boundary one `char` after the cursor, or the end.
    fn after(&self) -> usize {
        self.text[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |ch| self.cursor + ch.len_utf8())
    }

    /// Edits the text for one key. A typed key (`KeyCode::Char`, Shift
    /// allowed) goes in at the cursor, which moves past it. `←`/`→` move one
    /// `char` and `Home`/`End` jump to either end. `Backspace` deletes the
    /// `char` before the cursor and `Delete` the one under it, each doing
    /// nothing at its end of the text. Ctrl- and Alt-modified keys, `Tab`,
    /// `BackTab` and every other key do nothing. `Enter`, `Esc`, `↑` and `↓`
    /// are returned for the owner.
    fn on_key(&mut self, key: KeyEvent) -> Edit {
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return Edit::Unchanged;
        }
        match key.code {
            KeyCode::Enter => return Edit::Enter,
            KeyCode::Esc => return Edit::Esc,
            KeyCode::Up => return Edit::Up,
            KeyCode::Down => return Edit::Down,
            KeyCode::Left => self.cursor = self.before(),
            KeyCode::Right => self.cursor = self.after(),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.text.len(),
            KeyCode::Backspace if self.cursor > 0 => {
                let start = self.before();
                self.text.replace_range(start..self.cursor, "");
                self.cursor = start;
                return Edit::Changed;
            }
            KeyCode::Delete if self.cursor < self.text.len() => {
                self.text.replace_range(self.cursor..self.after(), "");
                return Edit::Changed;
            }
            KeyCode::Char(ch) => {
                self.text.insert(self.cursor, ch);
                self.cursor += ch.len_utf8();
                return Edit::Changed;
            }
            _ => {}
        }
        Edit::Unchanged
    }
}

/// The text, with the cursor at its end: a prefilled draft, and tests.
impl From<&str> for TextField {
    fn from(text: &str) -> Self {
        TextField {
            text: text.to_owned(),
            cursor: text.len(),
        }
    }
}

/// A one-line text box over a list: what search, the Send picker and the New
/// message picker share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FilterBox {
    pub query: TextField,
    /// Index into the list the query gives.
    pub selected: usize,
}

/// The keys a `FilterBox` leaves to its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoxKey {
    Enter,
    Esc,
}

impl FilterBox {
    /// Editing the query (`TextField::on_key`) and `↑`/`↓` over a list of
    /// `len` items. A change to the query selects the first item again; a
    /// cursor move, or a `Backspace` or `Delete` that deletes nothing, keeps
    /// the selection. The selection stops at both ends. `Enter` and `Esc` are
    /// returned for the owner to act on.
    fn on_key(&mut self, key: KeyEvent, len: usize) -> Option<BoxKey> {
        match self.query.on_key(key) {
            Edit::Enter => return Some(BoxKey::Enter),
            Edit::Esc => return Some(BoxKey::Esc),
            Edit::Up => self.selected = self.selected.saturating_sub(1),
            Edit::Down => self.selected = (self.selected + 1).min(len.saturating_sub(1)),
            Edit::Changed => self.selected = 0,
            Edit::Unchanged => {}
        }
        None
    }
}

/// The search overlay, open over whatever tab and mode it was opened from.
/// Those stay untouched underneath, so closing it puts everything back.
/// `selected` indexes `App::search_hits`.
pub(crate) type Search = FilterBox;

/// One search result, pointing into the list it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchHit {
    Invitation(usize),
    Suggestion(usize),
    Job(usize),
    Post(usize),
    /// Comment `comment` of post `post`.
    Comment {
        post: usize,
        comment: usize,
    },
    /// Conversation `chat`, showing its message `message`: the newest one
    /// whose body matches, or the newest one when only the name matches.
    /// `None` only for a conversation with no messages.
    Conversation {
        chat: usize,
        message: Option<usize>,
    },
}

/// What a search query matches against: trimmed and lowercased. The same
/// lowercasing goes on every searched field, so case never matters.
pub(crate) fn search_needle(query: &str) -> String {
    query.trim().to_lowercase()
}

/// The Send picker, open over the Home feed or post view it was opened from.
/// Like search, it leaves `tab`, `mode` and every selection untouched
/// underneath, so closing it puts everything back. `query` is the filter, and
/// `selected` indexes `App::send_recipients`.
pub(crate) type SendPicker = FilterBox;

/// The New message picker, open over the Messaging list it was opened from.
/// Like the Send picker, it leaves `tab`, `mode` and every selection untouched
/// underneath, so Esc puts everything back. `query` is the filter, and
/// `selected` indexes `App::connections`.
pub(crate) type NewMessagePicker = FilterBox;

/// A post's first line: what the Send picker shows and what sending shares.
pub(crate) fn first_line(body: &str) -> &str {
    body.lines().next().unwrap_or("")
}

/// One card in the Home feed: post `post`, either as itself or as your repost
/// of it. A repost is a second card for the same post, not a copy, so it always
/// shows the post as it is now. Cards name their post by id, which publishing
/// can't shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Card {
    pub post: PostId,
    pub repost: bool,
}

/// The Jobs tab's filter, one at a time. `f` steps through them in `ALL`'s
/// order, wrapping from `Saved` back to `All`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JobFilter {
    All,
    Remote,
    Hybrid,
    OnSite,
    Saved,
}

impl JobFilter {
    pub(crate) const ALL: [JobFilter; 5] = [
        JobFilter::All,
        JobFilter::Remote,
        JobFilter::Hybrid,
        JobFilter::OnSite,
        JobFilter::Saved,
    ];

    /// The pill's text, and the name the list card's title gives it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            JobFilter::All => "All",
            JobFilter::Remote => Workplace::Remote.label(),
            JobFilter::Hybrid => Workplace::Hybrid.label(),
            JobFilter::OnSite => Workplace::OnSite.label(),
            JobFilter::Saved => "Saved",
        }
    }

    /// Whether the list shows `job` under this filter. `Saved` reads
    /// `job.saved` as it is now.
    pub(crate) fn matches(self, job: &Job) -> bool {
        match self {
            JobFilter::All => true,
            JobFilter::Remote => job.workplace == Workplace::Remote,
            JobFilter::Hybrid => job.workplace == Workplace::Hybrid,
            JobFilter::OnSite => job.workplace == Workplace::OnSite,
            JobFilter::Saved => job.saved,
        }
    }
}

/// A list's filter pills, as Jobs and Messaging have them: one at a time,
/// `all()[0]` being "everything", which `f` steps through in `all()`'s order,
/// wrapping back to the first. `ui` draws any of them with the same pill row
/// and counted title.
pub(crate) trait ListFilter: Copy + Eq + 'static {
    /// Every filter, in pill order. The first shows everything.
    fn all() -> &'static [Self];

    /// The pill's text, and the name the list card's title gives it.
    fn label(self) -> &'static str;

    /// This filter's place in `all()`, its pill's place in the row.
    fn index(self) -> usize {
        Self::all()
            .iter()
            .position(|&f| f == self)
            .expect("every filter is listed in all()")
    }

    /// The filter after this one, as `f` steps.
    fn next(self) -> Self {
        let all = Self::all();
        all[(self.index() + 1) % all.len()]
    }

    /// Whether this is the first filter, the one that shows everything.
    fn is_all(self) -> bool {
        self.index() == 0
    }
}

impl ListFilter for JobFilter {
    fn all() -> &'static [Self] {
        &JobFilter::ALL
    }

    fn label(self) -> &'static str {
        JobFilter::label(self)
    }
}

/// The Messaging list's filter, one at a time, as LinkedIn's pills are. `f`
/// steps through them in `ALL`'s order, wrapping from `Starred` back to `All`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChatFilter {
    All,
    Unread,
    Starred,
}

impl ChatFilter {
    pub(crate) const ALL: [ChatFilter; 3] =
        [ChatFilter::All, ChatFilter::Unread, ChatFilter::Starred];

    /// Whether the list shows `chat` under this filter, reading `unread` and
    /// `starred` as they are now.
    pub(crate) fn matches(self, chat: &Conversation) -> bool {
        match self {
            ChatFilter::All => true,
            ChatFilter::Unread => chat.unread,
            ChatFilter::Starred => chat.starred,
        }
    }
}

impl ListFilter for ChatFilter {
    fn all() -> &'static [Self] {
        &ChatFilter::ALL
    }

    fn label(self) -> &'static str {
        match self {
            ChatFilter::All => "All",
            ChatFilter::Unread => "Unread",
            ChatFilter::Starred => "Starred",
        }
    }
}

/// How far someone is from you in your network, as a profile shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Degree {
    First,
    Second,
}

impl Degree {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Degree::First => "1st",
            Degree::Second => "2nd",
        }
    }
}

/// The action a profile's top card offers, from the current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileAction {
    /// Their pending invitation, `invitations[i]`: Accept / Ignore.
    Invitation(usize),
    /// `suggestions[i]`: + Connect, or Pending once you've sent one.
    Suggestion(usize),
    /// Your conversation with them, `conversations[i]`: Message.
    Message(usize),
    /// A connection you have no conversation with yet: Message, which opens
    /// an empty thread for them.
    NewMessage,
}

/// A profile page, open over whatever tab and mode it was opened from. Like
/// search, it leaves those untouched underneath, so Esc puts everything back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProfilePage {
    /// Whose profile: a member's name, or your own.
    pub name: &'static str,
    /// The selected Activity post, an index into `App::activity(name)`.
    pub post: usize,
}

/// A y/n confirm, asking first before removing a connection or deleting a
/// conversation (which `z` can still undo right after, `Undo`). While
/// one is open it takes every key but Ctrl-C (`App::on_confirm_key`). The
/// variant decides everything that differs between them: the question the
/// footer asks, what the `y` hint calls it, and what `y` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confirm {
    /// "Remove `name` as a connection?", open over `name`'s profile (the
    /// open one). Opened by `x` on a connection's profile; `y` calls
    /// `remove_connection`.
    RemoveConnection(&'static str),
    /// "Delete conversation with `name`?", open over the Messaging list,
    /// `name` being whose conversation (the one under the cursor when `x`
    /// was pressed). A name, not an index, so `chat_sel` and `open_chat`
    /// stay the only stored indexes into `conversations`. `y` calls
    /// `delete_conversation`.
    DeleteConversation(&'static str),
}

impl Confirm {
    /// The question the footer shows in the toast style before the hints:
    /// `Remove Maren Holt as a connection?` or
    /// `Delete conversation with Maren Holt?`.
    pub(crate) fn question(self) -> String {
        match self {
            Confirm::RemoveConnection(name) => format!("Remove {name} as a connection?"),
            Confirm::DeleteConversation(name) => format!("Delete conversation with {name}?"),
        }
    }

    /// What `y` does, as its hint names it: `y remove` or `y delete`.
    pub(crate) fn yes(self) -> &'static str {
        match self {
            Confirm::RemoveConnection(_) => "remove",
            Confirm::DeleteConversation(_) => "delete",
        }
    }
}

/// A deletion that `z` can still undo: what it took away, where from, and
/// the stored indexes it moved, so that undoing puts everything back as it
/// was just before the deleting key. Set by the four deletions together with
/// their toast, and dropped by the next key, whatever it is (`App::on_key`),
/// so the offer lasts exactly as long as that toast shows.
#[derive(Debug, Clone)]
pub(crate) enum Undo {
    /// `notifications[index]`, deleted with `x` while selected
    /// (`notif_sel == index`).
    Notification {
        index: usize,
        notification: Notification,
    },
    /// Comment `index` of post `post`, deleted with `x` while selected in
    /// the post view (`Mode::PostDetail { comment: index }`).
    Comment {
        post: PostId,
        index: usize,
        comment: Comment,
    },
    /// `conversations[index]`, deleted from the Messaging list, with
    /// `chat_sel` and `open_chat` as they were before: the only two stored
    /// indexes into `conversations`, both moved by the deletion.
    Conversation {
        index: usize,
        conversation: Conversation,
        chat_sel: usize,
        open_chat: Option<usize>,
    },
    /// `name`, removed as a connection: `Profile::connections` before, and
    /// whether removing appended them to `suggestions` (always, in practice).
    Connection {
        name: &'static str,
        connections: u32,
        suggested: bool,
    },
}

/// The selected row on My Network, which spans both sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NetworkItem {
    Invitation(usize),
    Suggestion(usize),
}

#[cfg_attr(test, derive(Debug, Clone))]
pub(crate) struct App {
    pub profile: Profile,
    /// Every post once, newest first. Search goes through these.
    pub posts: Vec<Post>,
    /// The Home feed, top to bottom: one card per post, in the order of
    /// `posts`, with your reposts in between.
    pub feed: Vec<Card>,
    pub news: Vec<News>,
    pub invitations: Vec<Person>,
    pub suggestions: Vec<Suggestion>,
    pub jobs: Vec<Job>,
    pub conversations: Vec<Conversation>,
    pub notifications: Vec<Notification>,
    /// One profile per person other than you, by name.
    pub members: Vec<Member>,
    pub tab: Tab,
    pub mode: Mode,
    /// Index into `feed`.
    pub post_sel: usize,
    /// Index into invitations followed by suggestions, as one list.
    pub network_sel: usize,
    /// Index into `jobs`, not into the filtered list, so the selection
    /// follows the job when the filter changes. It is the selected job only
    /// while `job_filter` shows it (`selected_job`); every key that changes
    /// the filter or what it shows moves it onto a shown job, or leaves it
    /// when the list is empty.
    pub job_sel: usize,
    /// Which jobs the Jobs list shows. Kept like a selection.
    pub job_filter: JobFilter,
    /// Lines of the Jobs details card scrolled off the top, at most
    /// `job_scroll_max`. Back to 0 whenever the selected job changes.
    pub job_scroll: usize,
    /// How far the details card can scroll, set by `fit_job_details`.
    pub job_scroll_max: usize,
    /// Index into `conversations`, not into the filtered list, as `job_sel`
    /// is into `jobs`. It is the conversation under the cursor only while
    /// `chat_filter` shows it (`selected_chat`); every key that changes the
    /// filter or what it shows moves it onto a shown conversation, or leaves
    /// it when the list is empty.
    pub chat_sel: usize,
    /// Which conversations the Messaging list shows. Kept like a selection.
    pub chat_filter: ChatFilter,
    pub notif_sel: usize,
    /// The conversation shown on the right of Messaging, opened with Enter.
    /// Kept while an empty thread (`new_chat`) covers it, so Esc there shows
    /// it again. Independent of `chat_filter`: a conversation the filter
    /// hides (one just opened under `Unread`) stays open.
    pub open_chat: Option<usize>,
    /// The connection whose empty thread is open on Messaging: picked in the
    /// New message picker, or `m` on their profile, with no conversation yet.
    /// `Some` only in `Mode::Reply`. The first message sent creates the
    /// conversation; Esc, or leaving the tab, drops it.
    pub new_chat: Option<&'static str>,
    /// Composer text and cursor.
    pub draft: TextField,
    /// Reply box text and cursor.
    pub reply: TextField,
    /// The post view's comment box text and cursor.
    pub comment_draft: TextField,
    /// `Some` while the search overlay is open. Takes every key but Ctrl-C.
    pub search: Option<Search>,
    /// `Some` while the Send picker is open. Takes every key but Ctrl-C.
    pub send: Option<SendPicker>,
    /// `Some` while the New message picker is open. Takes every key but
    /// Ctrl-C.
    pub new_message: Option<NewMessagePicker>,
    /// `Some` while the reaction bar is open over the selected post's action
    /// row, holding the focused reaction. Takes every key but Ctrl-C.
    pub reaction_bar: Option<Reaction>,
    /// `Some` while a profile page is open over the current tab and mode.
    pub profile_page: Option<ProfilePage>,
    /// `Some` while a y/n confirm is open: removing the open profile's
    /// connection, or deleting a conversation from the Messaging list. One
    /// field, so two can never be open at once. Takes every key but Ctrl-C.
    pub confirm: Option<Confirm>,
    pub status: Option<&'static str>,
    /// `Some` while the toast of a deletion shows (`Notification deleted`,
    /// `Comment deleted`, `Conversation deleted`, `Connection removed`):
    /// what `z` puts back. Taken by the next key, so only the most recent
    /// deletion can be undone, and only once.
    pub undo: Option<Undo>,
    pub should_quit: bool,
}

impl App {
    pub(crate) fn new() -> Self {
        let posts = data::posts();
        let feed = posts
            .iter()
            .map(|p| Card {
                post: p.id,
                repost: false,
            })
            .collect();
        App {
            profile: data::profile(),
            posts,
            feed,
            news: data::news(),
            invitations: data::invitations(),
            suggestions: data::suggestions(),
            jobs: data::jobs(),
            conversations: data::conversations(),
            notifications: data::notifications(),
            members: data::members(),
            tab: Tab::Home,
            mode: Mode::Browse,
            post_sel: 0,
            network_sel: 0,
            job_sel: 0,
            job_filter: JobFilter::All,
            job_scroll: 0,
            job_scroll_max: 0,
            chat_sel: 0,
            chat_filter: ChatFilter::All,
            notif_sel: 0,
            open_chat: None,
            new_chat: None,
            draft: TextField::default(),
            reply: TextField::default(),
            comment_draft: TextField::default(),
            search: None,
            send: None,
            new_message: None,
            reaction_bar: None,
            profile_page: None,
            confirm: None,
            status: None,
            undo: None,
            should_quit: false,
        }
    }

    /// The count shown next to a tab label. Zero means no badge.
    pub(crate) fn badge(&self, tab: Tab) -> usize {
        match tab {
            Tab::Home | Tab::Jobs => 0,
            Tab::Network => self.invitations.len(),
            Tab::Messaging => self.conversations.iter().filter(|c| c.unread).count(),
            Tab::Notifications => self.notifications.iter().filter(|n| n.unread).count(),
        }
    }

    /// Tells the app how far the selected job's details can scroll on the
    /// current screen: the lines that don't fit in the card, as
    /// `ui::job_scroll_max` measures them. Only the event loop knows the screen
    /// size, so it calls this before every frame. A screen that grew pulls the
    /// scroll back, so the next `K` moves the text at once.
    pub(crate) fn fit_job_details(&mut self, max: usize) {
        self.job_scroll_max = max;
        self.job_scroll = self.job_scroll.min(max);
    }

    pub(crate) fn saved_jobs(&self) -> usize {
        self.jobs.iter().filter(|j| j.saved).count()
    }

    /// The jobs the Jobs list shows under `job_filter`, as indexes into
    /// `jobs`, in seed order.
    pub(crate) fn shown_jobs(&self) -> Vec<usize> {
        (0..self.jobs.len())
            .filter(|&i| self.job_filter.matches(&self.jobs[i]))
            .collect()
    }

    /// The selected job, as an index into `jobs`: `job_sel` while the list
    /// shows it. `None` only when the list is empty, where `s`, `e`, `j`,
    /// `k`, `J` and `K` do nothing.
    pub(crate) fn selected_job(&self) -> Option<usize> {
        self.jobs
            .get(self.job_sel)
            .is_some_and(|job| self.job_filter.matches(job))
            .then_some(self.job_sel)
    }

    /// Switches the Jobs list to `filter`. The selected job stays selected if
    /// `filter` shows it, otherwise the first job it shows is selected. The
    /// details go back to the top only when that changes the selected job.
    fn set_job_filter(&mut self, filter: JobFilter) {
        let before = self.selected_job();
        self.job_filter = filter;
        let shown = self.shown_jobs();
        match before {
            Some(i) if shown.contains(&i) => {}
            _ => self.job_sel = shown.first().copied().unwrap_or(self.job_sel),
        }
        self.reset_job_scroll_if_moved(before);
    }

    /// The details card starts at the top whenever the selected job changes.
    fn reset_job_scroll_if_moved(&mut self, before: Option<usize>) {
        if self.selected_job() != before {
            self.job_scroll = 0;
        }
    }

    /// The conversations the Messaging list shows under `chat_filter`, as
    /// indexes into `conversations`, in list order.
    pub(crate) fn shown_chats(&self) -> Vec<usize> {
        (0..self.conversations.len())
            .filter(|&i| self.chat_filter.matches(&self.conversations[i]))
            .collect()
    }

    /// The conversation under the cursor, as an index into `conversations`:
    /// `chat_sel` while the list shows it. `None` only when the list is
    /// empty, where `Enter`, `j`, `k`, `v`, `u`, `x` and `s` do nothing.
    pub(crate) fn selected_chat(&self) -> Option<usize> {
        self.conversations
            .get(self.chat_sel)
            .is_some_and(|chat| self.chat_filter.matches(chat))
            .then_some(self.chat_sel)
    }

    /// Switches the Messaging list to `filter`. The conversation under the
    /// cursor stays there if `filter` shows it, otherwise the first one it
    /// shows goes under the cursor. `open_chat` is left alone.
    fn set_chat_filter(&mut self, filter: ChatFilter) {
        let before = self.selected_chat();
        self.chat_filter = filter;
        let shown = self.shown_chats();
        match before {
            Some(i) if shown.contains(&i) => {}
            _ => self.chat_sel = shown.first().copied().unwrap_or(self.chat_sel),
        }
    }

    /// Does `change` to the conversations, then puts the cursor back on the
    /// row of the shown list it was on, clamped: when the conversation under
    /// it left the list (read under `Unread`, unstarred under `Starred`,
    /// deleted), the next one slides under the cursor, or it moves up when
    /// that was the last row, as removing an invitation does on My Network.
    /// When it stayed, the cursor stays on it. An empty list leaves
    /// `chat_sel` where it was, with nothing selected.
    fn keeping_chat_row(&mut self, change: impl FnOnce(&mut Self)) {
        let row = self
            .shown_chats()
            .iter()
            .position(|&i| Some(i) == self.selected_chat())
            .unwrap_or(0);
        change(self);
        let shown = self.shown_chats();
        if let Some(&chat) = shown.get(row.min(shown.len().saturating_sub(1))) {
            self.chat_sel = chat;
        }
    }

    /// The post with id `id`, wherever publishing has moved it in `posts`.
    pub(crate) fn post(&self, id: PostId) -> Option<&Post> {
        self.posts.iter().find(|p| p.id == id)
    }

    /// The post behind the selected card: for a repost, the original.
    pub(crate) fn selected_post(&self) -> Option<&Post> {
        self.feed.get(self.post_sel).and_then(|c| self.post(c.post))
    }

    fn selected_post_mut(&mut self) -> Option<&mut Post> {
        let id = self.feed.get(self.post_sel)?.post;
        self.posts.iter_mut().find(|p| p.id == id)
    }

    /// Whether comment `index` of the selected post is yours, so `x` in the
    /// post view deletes it (and its footer says so).
    pub(crate) fn is_yours(&self, index: usize) -> bool {
        self.selected_post()
            .and_then(|p| p.comments.get(index))
            .is_some_and(|c| c.author == self.profile.name)
    }

    /// Whether you've reposted post `id`. Computed from the feed, never stored.
    pub(crate) fn reposted(&self, id: PostId) -> bool {
        self.feed.contains(&Card {
            post: id,
            repost: true,
        })
    }

    /// The feed index of post `posts[i]`'s own card, not a repost of it.
    fn card_of(&self, i: usize) -> Option<usize> {
        let id = self.posts.get(i)?.id;
        self.feed.iter().position(|&c| {
            c == Card {
                post: id,
                repost: false,
            }
        })
    }

    pub(crate) fn network_item(&self) -> Option<NetworkItem> {
        let i = self.network_sel;
        let n = self.invitations.len();
        if i < n {
            Some(NetworkItem::Invitation(i))
        } else if i - n < self.suggestions.len() {
            Some(NetworkItem::Suggestion(i - n))
        } else {
            None
        }
    }

    /// The profile of `name`, someone other than you.
    pub(crate) fn member(&self, name: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.name == name)
    }

    /// `name`'s posts, newest first, as indexes into `posts`.
    pub(crate) fn activity(&self, name: &str) -> Vec<usize> {
        (0..self.posts.len())
            .filter(|&i| self.posts[i].author == name)
            .collect()
    }

    /// `name`'s degree, from whether they are your connection now. `None` for
    /// you.
    pub(crate) fn degree(&self, name: &str) -> Option<Degree> {
        let member = self.member(name)?;
        Some(if member.connected {
            Degree::First
        } else {
            Degree::Second
        })
    }

    /// `name`'s pending invitation or suggestion on My Network, if any.
    fn network_item_of(&self, name: &str) -> Option<NetworkItem> {
        if let Some(i) = self.invitations.iter().position(|p| p.name == name) {
            return Some(NetworkItem::Invitation(i));
        }
        let i = self
            .suggestions
            .iter()
            .position(|s| s.person.name == name)?;
        Some(NetworkItem::Suggestion(i))
    }

    /// Your conversation with `name`, as an index into `conversations`.
    fn conversation_of(&self, name: &str) -> Option<usize> {
        self.conversations.iter().position(|c| c.name == name)
    }

    /// Whether `name` is your connection now. Never you.
    pub(crate) fn is_connection(&self, name: &str) -> bool {
        self.member(name).is_some_and(|m| m.connected)
    }

    /// What `name`'s top card offers: their invitation, the suggestion to
    /// connect, or, for a connection, your conversation or a new one.
    /// Nothing for you, or for anyone else who isn't a connection, even with
    /// a conversation: only a connection can be messaged.
    pub(crate) fn profile_action(&self, name: &str) -> Option<ProfileAction> {
        if name == self.profile.name {
            return None;
        }
        match self.network_item_of(name) {
            Some(NetworkItem::Invitation(i)) => Some(ProfileAction::Invitation(i)),
            Some(NetworkItem::Suggestion(i)) => Some(ProfileAction::Suggestion(i)),
            None => self.is_connection(name).then(|| {
                self.conversation_of(name)
                    .map_or(ProfileAction::NewMessage, ProfileAction::Message)
            }),
        }
    }

    /// Everything that matches `query`, from the current state: people
    /// (invitations, then suggestions), then jobs, then posts in feed order,
    /// then comments (by post in feed order, then as the post view lists
    /// them), then conversations in Messaging list order. A comment matches
    /// by its body only, and a conversation by its name or any message body,
    /// once however many messages match. A query that is empty once trimmed
    /// matches nothing.
    pub(crate) fn search_hits(&self, query: &str) -> Vec<SearchHit> {
        let needle = search_needle(query);
        if needle.is_empty() {
            return Vec::new();
        }
        let found = |fields: &[&str]| fields.iter().any(|f| f.to_lowercase().contains(&needle));
        let mut hits = Vec::new();
        for (i, p) in self.invitations.iter().enumerate() {
            if found(&[p.name, p.headline]) {
                hits.push(SearchHit::Invitation(i));
            }
        }
        for (i, s) in self.suggestions.iter().enumerate() {
            if found(&[s.person.name, s.person.headline]) {
                hits.push(SearchHit::Suggestion(i));
            }
        }
        for (i, job) in self.jobs.iter().enumerate() {
            if found(&[job.title, job.company, job.location]) {
                hits.push(SearchHit::Job(i));
            }
        }
        for (i, post) in self.posts.iter().enumerate() {
            if found(&[post.author, post.headline, &post.body]) {
                hits.push(SearchHit::Post(i));
            }
        }
        for (post, p) in self.posts.iter().enumerate() {
            for (comment, c) in p.comments.iter().enumerate() {
                if found(&[&c.body]) {
                    hits.push(SearchHit::Comment { post, comment });
                }
            }
        }
        for (chat, c) in self.conversations.iter().enumerate() {
            let newest_match = c.messages.iter().rposition(|m| found(&[&m.body]));
            if newest_match.is_some() || found(&[c.name]) {
                let message = newest_match.or_else(|| c.messages.len().checked_sub(1));
                hits.push(SearchHit::Conversation { chat, message });
            }
        }
        hits
    }

    /// The conversations the Send picker offers for `filter`, as indexes into
    /// `conversations`, in Messaging list order. Only names are matched, the
    /// way search matches a field. A filter that is empty once trimmed lists
    /// every conversation.
    pub(crate) fn send_recipients(&self, filter: &str) -> Vec<usize> {
        let needle = search_needle(filter);
        self.conversations
            .iter()
            .enumerate()
            .filter(|(_, c)| c.name.to_lowercase().contains(&needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// The people the New message picker offers for `filter`, as indexes into
    /// `members`: every connection now, in `members` order, whose name
    /// matches the way the Send picker matches one. You are never a member,
    /// so never listed. A filter that is empty once trimmed lists them all.
    pub(crate) fn connections(&self, filter: &str) -> Vec<usize> {
        let needle = search_needle(filter);
        self.members
            .iter()
            .enumerate()
            .filter(|(_, m)| m.connected && m.name.to_lowercase().contains(&needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// The selected notification's target as it stands now: what `Enter`
    /// on Notifications opens, and what its footer names. The seed's target,
    /// except that a message to someone who is no longer a connection opens
    /// their profile instead, since they can't be messaged. `None` on one
    /// about nothing, or with no notifications.
    pub(crate) fn notification_target(&self) -> Option<Target> {
        match self.notifications.get(self.notif_sel)?.target? {
            Target::Message { name, .. } if !self.is_connection(name) => {
                Some(Target::Profile(name))
            }
            target => Some(target),
        }
    }

    fn network_len(&self) -> usize {
        self.invitations.len() + self.suggestions.len()
    }

    /// Switching tabs closes the post view, the profile page and an empty
    /// thread. Opening Notifications marks them all
    /// read, which clears the badge, but the ones that were unread stay marked
    /// as new until you leave the tab.
    fn set_tab(&mut self, tab: Tab) {
        let entering = tab == Tab::Notifications && self.tab != Tab::Notifications;
        let leaving = self.tab == Tab::Notifications && tab != Tab::Notifications;
        self.tab = tab;
        self.mode = Mode::Browse;
        self.profile_page = None;
        self.new_chat = None;
        for n in &mut self.notifications {
            if entering {
                n.is_new = n.unread;
                n.unread = false;
            } else if leaving {
                n.is_new = false;
            }
        }
    }

    fn move_selection(&mut self, delta: isize) {
        fn step(sel: &mut usize, len: usize, delta: isize) {
            *sel = sel.saturating_add_signed(delta).min(len.saturating_sub(1));
        }
        match (self.tab, self.mode) {
            (Tab::Home, Mode::PostDetail { comment }) => {
                let len = self.selected_post().map_or(0, |p| p.comments.len());
                let mut comment = comment;
                step(&mut comment, len, delta);
                self.mode = Mode::PostDetail { comment };
            }
            (Tab::Home, _) => step(&mut self.post_sel, self.feed.len(), delta),
            (Tab::Network, _) => {
                let len = self.network_len();
                step(&mut self.network_sel, len, delta);
            }
            (Tab::Jobs, _) => {
                // Through the shown jobs only. With none, nothing moves.
                let shown = self.shown_jobs();
                let before = self.selected_job();
                let Some(mut row) = shown.iter().position(|&i| Some(i) == before) else {
                    return;
                };
                step(&mut row, shown.len(), delta);
                self.job_sel = shown[row];
                self.reset_job_scroll_if_moved(before);
            }
            (Tab::Messaging, _) => {
                // Through the shown conversations only. With none, nothing
                // moves.
                let shown = self.shown_chats();
                let Some(mut row) = shown.iter().position(|&i| Some(i) == self.selected_chat())
                else {
                    return;
                };
                step(&mut row, shown.len(), delta);
                self.chat_sel = shown[row];
            }
            (Tab::Notifications, _) => step(&mut self.notif_sel, self.notifications.len(), delta),
        }
    }

    pub(crate) fn on_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.should_quit = true;
            return;
        }
        self.status = None;
        // The offer to undo lasts until this key: `z` takes it, and any
        // other key drops it and does what it always does. Nothing that can
        // be showing the offer (Notifications, the post view, the Messaging
        // list, a profile) does anything with `z`, and no text box has focus.
        if let Some(undo) = self.undo.take()
            && key.code == KeyCode::Char('z')
            && key.modifiers.is_empty()
        {
            self.restore(undo);
            return;
        }
        if self.search.is_some() {
            self.on_search_key(key);
            return;
        }
        if self.send.is_some() {
            self.on_send_key(key);
            return;
        }
        if self.new_message.is_some() {
            self.on_new_message_key(key);
            return;
        }
        if let Some(focus) = self.reaction_bar {
            self.on_reaction_key(key, focus);
            return;
        }
        if let Some(confirm) = self.confirm {
            self.on_confirm_key(key, confirm);
            return;
        }
        if self.profile_page.is_some() {
            self.on_profile_key(key.code);
            return;
        }
        match self.mode {
            Mode::Composer => self.on_composer_key(key),
            Mode::Reply => self.on_reply_key(key),
            Mode::CommentBox { comment } => self.on_comment_key(key, comment),
            Mode::Browse | Mode::PostDetail { .. } => self.on_browse_key(key.code),
        }
    }

    fn on_browse_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char(ch @ '1'..='5') => self.set_tab(Tab::ALL[usize::from(ch as u8 - b'1')]),
            KeyCode::Tab => self.set_tab(self.tab.cycle(true)),
            KeyCode::BackTab => self.set_tab(self.tab.cycle(false)),
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::Esc => self.mode = Mode::Browse,
            KeyCode::Char('/') => self.search = Some(Search::default()),
            _ => match self.tab {
                Tab::Home => self.on_home_key(code),
                Tab::Network => self.on_network_key(code),
                Tab::Jobs => self.on_jobs_key(code),
                Tab::Messaging => self.on_messaging_key(code),
                Tab::Notifications => self.on_notifications_key(code),
            },
        }
    }

    /// The search box is a text box, like the composer, except that Ctrl- and
    /// Alt-modified keys do nothing at all.
    fn on_search_key(&mut self, key: KeyEvent) {
        let hits = match &self.search {
            Some(search) => self.search_hits(search.query.text()),
            None => return,
        };
        let Some(search) = self.search.as_mut() else {
            return;
        };
        match search.on_key(key, hits.len()) {
            Some(BoxKey::Esc) => self.search = None,
            Some(BoxKey::Enter) => match hits.get(search.selected) {
                Some(&hit) => self.open_hit(hit),
                None => self.status = Some("No results"),
            },
            None => {}
        }
    }

    /// Closes search and goes to `hit`, switching tabs the way `1`-`5` do.
    fn open_hit(&mut self, hit: SearchHit) {
        self.search = None;
        match hit {
            SearchHit::Invitation(i) => {
                self.set_tab(Tab::Network);
                self.network_sel = i;
            }
            SearchHit::Suggestion(i) => {
                self.set_tab(Tab::Network);
                self.network_sel = self.invitations.len() + i;
            }
            SearchHit::Job(i) => {
                self.set_tab(Tab::Jobs);
                // Search ignores the filter, so the job may be hidden: then
                // the list goes back to all jobs, so the jump shows it.
                if !self.jobs.get(i).is_some_and(|j| self.job_filter.matches(j)) {
                    self.job_filter = JobFilter::All;
                }
                self.job_sel = i;
                self.job_scroll = 0;
            }
            SearchHit::Post(i) => self.go_to_post(i, Mode::Browse),
            SearchHit::Comment { post, comment } => {
                self.go_to_post(post, Mode::PostDetail { comment });
            }
            SearchHit::Conversation { chat, .. } => self.go_to_conversation(chat),
        }
    }

    /// Home, on post `posts[i]`'s own card (never a repost of it), in `mode`.
    fn go_to_post(&mut self, i: usize, mode: Mode) {
        self.set_tab(Tab::Home);
        self.post_sel = self.card_of(i).unwrap_or(self.post_sel);
        self.mode = mode;
    }

    /// Messaging, with conversation `chat` opened as Enter on it opens it
    /// and under the cursor. If the list's filter wouldn't show it once it
    /// is open, the filter goes back to `All` first: under `Unread` always,
    /// since opening marks it read, and under `Starred` when it isn't
    /// starred.
    fn go_to_conversation(&mut self, chat: usize) {
        self.set_tab(Tab::Messaging);
        let shown_once_open = self
            .conversations
            .get(chat)
            .is_some_and(|c| self.chat_filter != ChatFilter::Unread && self.chat_filter.matches(c));
        if !shown_once_open {
            self.chat_filter = ChatFilter::All;
        }
        self.chat_sel = chat;
        self.open_conversation();
    }

    /// Messaging with a thread for `name`, a connection, open and the reply
    /// box focused: your conversation with them, opened as Enter on it opens
    /// it, or, with none, an empty thread (`new_chat`) that the first
    /// message turns into one. Anyone else (an invitation, a suggestion, a
    /// removed connection even with a conversation, you) gets nothing. What
    /// `Enter` in the New message picker, `m` on a profile and `Enter` on a
    /// notification that is a message (which then prefills the reply box)
    /// do.
    fn message(&mut self, name: &'static str) {
        if !self.is_connection(name) {
            return;
        }
        if let Some(chat) = self.conversation_of(name) {
            self.go_to_conversation(chat);
        } else {
            self.set_tab(Tab::Messaging);
            self.reply.clear();
            self.new_chat = Some(name);
            self.mode = Mode::Reply;
        }
    }

    /// Opens `name`'s profile page over the current tab and mode, with its
    /// first Activity post selected.
    fn open_profile(&mut self, name: &'static str) {
        if name == self.profile.name || self.member(name).is_some() {
            self.profile_page = Some(ProfilePage { name, post: 0 });
        }
    }

    /// Keys on a profile page. Like the browse keys, except that `j`/`k` move
    /// through Activity, and `a`, `x`, `c` and `m` act on the person. `x` on
    /// a connection asks first (`Confirm::RemoveConnection`); on an invitation it
    /// ignores it.
    fn on_profile_key(&mut self, code: KeyCode) {
        let Some(page) = self.profile_page else {
            return;
        };
        let posts = self.activity(page.name);
        let mut step = |delta: isize| {
            let post = page
                .post
                .saturating_add_signed(delta)
                .min(posts.len().saturating_sub(1));
            self.profile_page = Some(ProfilePage { post, ..page });
        };
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char(ch @ '1'..='5') => self.set_tab(Tab::ALL[usize::from(ch as u8 - b'1')]),
            KeyCode::Tab => self.set_tab(self.tab.cycle(true)),
            KeyCode::BackTab => self.set_tab(self.tab.cycle(false)),
            KeyCode::Char('j') | KeyCode::Down => step(1),
            KeyCode::Char('k') | KeyCode::Up => step(-1),
            KeyCode::Esc => self.profile_page = None,
            KeyCode::Char('/') => self.search = Some(Search::default()),
            KeyCode::Enter => {
                if let Some(&i) = posts.get(page.post) {
                    self.go_to_post(i, Mode::PostDetail { comment: 0 });
                }
            }
            KeyCode::Char('x') if self.is_connection(page.name) => {
                self.confirm = Some(Confirm::RemoveConnection(page.name));
            }
            KeyCode::Char('a' | 'x' | 'c') => {
                self.act_on_network_item(code, self.network_item_of(page.name));
            }
            KeyCode::Char('m') => self.message(page.name),
            _ => {}
        }
    }

    /// Keys in the open y/n confirm, either kind. `y` closes it and does
    /// what `confirm` asks (`remove_connection` or `delete_conversation`),
    /// `n` and `Esc` close it and change nothing. Every other key, and every
    /// Ctrl- or Alt-modified one, does nothing, so the screen underneath
    /// stays exactly as it was.
    fn on_confirm_key(&mut self, key: KeyEvent, confirm: Confirm) {
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return;
        }
        match key.code {
            KeyCode::Char('y') => {
                self.confirm = None;
                match confirm {
                    Confirm::RemoveConnection(name) => self.remove_connection(name),
                    Confirm::DeleteConversation(name) => self.delete_conversation(name),
                }
            }
            KeyCode::Char('n') | KeyCode::Esc => self.confirm = None,
            _ => {}
        }
    }

    /// Removes `name` from your connections, as LinkedIn's "Remove
    /// connection" does: they aren't told, they become 2nd-degree, your
    /// count drops by one, and they join the end of "People you may know"
    /// (not pending), so their profile offers `+ Connect` again. Appending
    /// leaves every My Network row where it was, so `network_sel` stays on
    /// the same row. A conversation with them stays, but `message` no longer
    /// starts or opens one from their profile, a picker or a notification.
    fn remove_connection(&mut self, name: &'static str) {
        let Some(m) = self.members.iter_mut().find(|m| m.name == name) else {
            return;
        };
        if !m.connected {
            return;
        }
        m.connected = false;
        let person = Person {
            name: m.name,
            headline: m.headline,
            mutual: m.mutual,
        };
        let connections = self.profile.connections;
        self.profile.connections = connections.saturating_sub(1);
        let suggested = self.network_item_of(name).is_none();
        if suggested {
            self.suggestions.push(Suggestion {
                person,
                pending: false,
            });
        }
        self.status = Some("Connection removed");
        self.undo = Some(Undo::Connection {
            name,
            connections,
            suggested,
        });
    }

    /// Puts back what `undo` took away, exactly where it was, with the
    /// selection on it as just before the deleting key (`x`, or `y` in a
    /// confirm, which stays closed), and toasts what came back. Only one key
    /// has passed since the deletion, and it was this `z`, so nothing else
    /// has moved: the indexes it saved are still right.
    fn restore(&mut self, undo: Undo) {
        match undo {
            Undo::Notification {
                index,
                notification,
            } => {
                let index = index.min(self.notifications.len());
                self.notifications.insert(index, notification);
                self.notif_sel = index;
                self.status = Some("Notification restored");
            }
            Undo::Comment {
                post,
                index,
                comment,
            } => {
                let Some(p) = self.posts.iter_mut().find(|p| p.id == post) else {
                    return;
                };
                let index = index.min(p.comments.len());
                p.comments.insert(index, comment);
                self.mode = Mode::PostDetail { comment: index };
                self.status = Some("Comment restored");
            }
            Undo::Conversation {
                index,
                conversation,
                chat_sel,
                open_chat,
            } => {
                let index = index.min(self.conversations.len());
                self.conversations.insert(index, conversation);
                self.chat_sel = chat_sel;
                self.open_chat = open_chat;
                self.status = Some("Conversation restored");
            }
            Undo::Connection {
                name,
                connections,
                suggested,
            } => {
                let Some(m) = self.members.iter_mut().find(|m| m.name == name) else {
                    return;
                };
                m.connected = true;
                self.profile.connections = connections;
                if suggested
                    && let Some(i) = self.suggestions.iter().rposition(|s| s.person.name == name)
                {
                    // The last row, so no row above it moves: `network_sel`
                    // stays on the row it was on before the removal.
                    self.suggestions.remove(i);
                }
                self.status = Some("Connection restored");
            }
        }
    }

    fn on_home_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('s') if self.selected_post().is_some() => {
                self.send = Some(SendPicker::default());
            }
            // With no reaction, Like; with any reaction, none, as clicking
            // the button does on LinkedIn.
            KeyCode::Char('l') => {
                if let Some(post) = self.selected_post_mut() {
                    if post.reaction.take().is_some() {
                        post.reactions -= 1;
                    } else {
                        post.reaction = Some(Reaction::Like);
                        post.reactions += 1;
                    }
                }
            }
            KeyCode::Char('L') => {
                if let Some(post) = self.selected_post() {
                    self.reaction_bar = Some(post.reaction.unwrap_or(Reaction::Like));
                }
            }
            KeyCode::Enter if self.mode == Mode::Browse && self.selected_post().is_some() => {
                self.mode = Mode::PostDetail { comment: 0 };
            }
            KeyCode::Char('p') if self.mode == Mode::Browse => self.mode = Mode::Composer,
            KeyCode::Char('c') => {
                if let Mode::PostDetail { comment } = self.mode {
                    self.comment_draft.clear();
                    self.mode = Mode::CommentBox { comment };
                }
            }
            KeyCode::Char('x') => {
                if let Mode::PostDetail { comment } = self.mode {
                    self.delete_comment(comment);
                }
            }
            KeyCode::Char('r') => self.repost(),
            KeyCode::Char('v') => {
                if let Some(author) = self.selected_post().map(|p| p.author) {
                    self.open_profile(author);
                }
            }
            _ => {}
        }
    }

    /// Keys in the reaction bar, which is open over the selected post with
    /// `focus` focused. `←`/`→` move the focus, stopping at both ends,
    /// `Enter` reacts and closes it, `Esc` closes it. Every other key, and
    /// every Ctrl- or Alt-modified one, does nothing. `mode` and every
    /// selection are left alone, so closing it puts back the feed or the
    /// post view exactly as it was.
    fn on_reaction_key(&mut self, key: KeyEvent, focus: Reaction) {
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return;
        }
        let i = focus.index();
        match key.code {
            KeyCode::Left => self.reaction_bar = Some(Reaction::ALL[i.saturating_sub(1)]),
            KeyCode::Right => {
                self.reaction_bar = Some(Reaction::ALL[(i + 1).min(Reaction::ALL.len() - 1)]);
            }
            KeyCode::Enter => {
                self.reaction_bar = None;
                self.react(focus);
            }
            KeyCode::Esc => self.reaction_bar = None,
            _ => {}
        }
    }

    /// Makes `reaction` yours on the selected post. From none it counts you
    /// (+1); from another reaction it only switches, since you were counted
    /// already. No toast, as with `l`.
    fn react(&mut self, reaction: Reaction) {
        if let Some(post) = self.selected_post_mut()
            && post.reaction.replace(reaction).is_none()
        {
            post.reactions += 1;
        }
    }

    /// Puts a repost card for the selected post at the top of the feed. The
    /// selection moves down with the card it was on, so the feed and the post
    /// view stay on the same post. A repost card stands for its original, so
    /// reposting it reposts the original, and each post is reposted at most
    /// once.
    fn repost(&mut self) {
        let Some(&Card { post, .. }) = self.feed.get(self.post_sel) else {
            return;
        };
        if self.reposted(post) {
            self.status = Some("Already reposted");
            return;
        }
        self.feed.insert(0, Card { post, repost: true });
        self.post_sel += 1;
        self.status = Some("Reposted");
    }

    /// The Send picker is a text box, like search: Ctrl- and Alt-modified keys
    /// do nothing at all.
    fn on_send_key(&mut self, key: KeyEvent) {
        let recipients = match &self.send {
            Some(picker) => self.send_recipients(picker.query.text()),
            None => return,
        };
        let Some(picker) = self.send.as_mut() else {
            return;
        };
        match picker.on_key(key, recipients.len()) {
            Some(BoxKey::Esc) => self.send = None,
            Some(BoxKey::Enter) => match recipients.get(picker.selected) {
                Some(&chat) => self.send_post(chat),
                None => self.status = Some("No matches"),
            },
            None => {}
        }
    }

    /// Closes the picker and appends the selected post to conversation `chat`
    /// as a message from you. Nothing else changes: not `unread`, the order of
    /// the conversations, the Messaging selection, the open thread or the
    /// reply draft.
    fn send_post(&mut self, chat: usize) {
        self.send = None;
        let Some(post) = self.selected_post() else {
            return;
        };
        let body = format!(
            "Shared a post by {}: {}",
            post.author,
            first_line(&post.body)
        );
        let Some(chat) = self.conversations.get_mut(chat) else {
            return;
        };
        chat.messages.push(Message {
            from_me: true,
            body,
            hours_ago: 0,
        });
        self.status = Some("Post sent");
    }

    /// Removes comment `index` of the open post if it's yours. The selection
    /// keeps its index, clamped to the list, so the next comment slides under
    /// the cursor, or the cursor moves up when the last one goes. Anyone
    /// else's comment, or no comment at all, is left alone without a toast.
    fn delete_comment(&mut self, index: usize) {
        if !self.is_yours(index) {
            return;
        }
        let Some(post) = self.selected_post_mut() else {
            return;
        };
        let comment = post.comments.remove(index);
        let id = post.id;
        self.mode = Mode::PostDetail {
            comment: index.min(post.comments.len().saturating_sub(1)),
        };
        self.status = Some("Comment deleted");
        self.undo = Some(Undo::Comment {
            post: id,
            index,
            comment,
        });
    }

    /// The comment box is a text box, like search (`TextField::on_key`).
    /// `comment` is the comment selected before `c`.
    fn on_comment_key(&mut self, key: KeyEvent, comment: usize) {
        match self.comment_draft.on_key(key) {
            Edit::Esc => {
                self.comment_draft.clear();
                self.mode = Mode::PostDetail { comment };
            }
            Edit::Enter => self.post_comment(),
            Edit::Changed | Edit::Unchanged | Edit::Up | Edit::Down => {}
        }
    }

    /// Appends the comment box text to the open post as the newest comment,
    /// and selects it.
    fn post_comment(&mut self) {
        let body = self.comment_draft.text().trim();
        if body.is_empty() {
            self.status = Some("Write something first");
            return;
        }
        let (author, headline) = (self.profile.name, self.profile.headline);
        let body = body.to_owned();
        let Some(post) = self.selected_post_mut() else {
            return;
        };
        post.comments.push(Comment {
            author,
            headline,
            hours_ago: 0,
            body,
        });
        self.mode = Mode::PostDetail {
            comment: post.comments.len() - 1,
        };
        self.comment_draft.clear();
        self.status = Some("Comment posted");
    }

    /// The composer is a text box, like search (`TextField::on_key`).
    fn on_composer_key(&mut self, key: KeyEvent) {
        match self.draft.on_key(key) {
            Edit::Esc => {
                self.draft.clear();
                self.mode = Mode::Browse;
            }
            Edit::Enter => self.publish(),
            Edit::Changed | Edit::Unchanged | Edit::Up | Edit::Down => {}
        }
    }

    fn publish(&mut self) {
        let body = self.draft.text().trim();
        if body.is_empty() {
            self.status = Some("Write something first");
            return;
        }
        // One past the highest id, so it can't be any other post's.
        let id = PostId(self.posts.iter().map(|p| p.id.0 + 1).max().unwrap_or(0));
        self.posts.insert(
            0,
            Post {
                id,
                author: self.profile.name,
                headline: self.profile.headline,
                hours_ago: 0,
                body: body.to_owned(),
                reactions: 0,
                comments: Vec::new(),
                reaction: None,
            },
        );
        self.feed.insert(
            0,
            Card {
                post: id,
                repost: false,
            },
        );
        self.draft.clear();
        self.post_sel = 0;
        self.mode = Mode::Browse;
        self.status = Some("Post published");
    }

    fn on_network_key(&mut self, code: KeyCode) {
        let item = self.network_item();
        match (code, item) {
            (KeyCode::Char('v') | KeyCode::Enter, Some(NetworkItem::Invitation(i))) => {
                self.open_profile(self.invitations[i].name);
            }
            (KeyCode::Char('v') | KeyCode::Enter, Some(NetworkItem::Suggestion(i))) => {
                self.open_profile(self.suggestions[i].person.name);
            }
            _ => self.act_on_network_item(code, item),
        }
    }

    /// `a`, `x` or `c` on `item`, from My Network or the person's profile:
    /// accept or ignore an invitation, or connect to or withdraw from a
    /// suggestion. Anything else on either does nothing. Afterwards the My
    /// Network selection is clamped to the list.
    fn act_on_network_item(&mut self, code: KeyCode, item: Option<NetworkItem>) {
        match (code, item) {
            (KeyCode::Char('a'), Some(NetworkItem::Invitation(i))) => {
                let person = self.invitations.remove(i);
                self.profile.connections += 1;
                if let Some(m) = self.members.iter_mut().find(|m| m.name == person.name) {
                    m.connected = true;
                }
                self.status = Some("Invitation accepted");
            }
            (KeyCode::Char('x'), Some(NetworkItem::Invitation(i))) => {
                self.invitations.remove(i);
                self.status = Some("Invitation ignored");
            }
            (KeyCode::Char('c'), Some(NetworkItem::Suggestion(i))) => {
                let s = &mut self.suggestions[i];
                s.pending = !s.pending;
                self.status = Some(if s.pending {
                    "Invitation sent"
                } else {
                    "Invitation withdrawn"
                });
            }
            _ => {}
        }
        // The removed row's successor slides into place under the cursor.
        self.network_sel = self.network_sel.min(self.network_len().saturating_sub(1));
    }

    fn on_jobs_key(&mut self, code: KeyCode) {
        if code == KeyCode::Char('f') {
            self.set_job_filter(self.job_filter.next());
            return;
        }
        // An empty list has no selected job, so the rest do nothing.
        let Some(i) = self.selected_job() else {
            return;
        };
        let job = &mut self.jobs[i];
        match code {
            KeyCode::Char('J') => self.job_scroll = (self.job_scroll + 1).min(self.job_scroll_max),
            KeyCode::Char('K') => self.job_scroll = self.job_scroll.saturating_sub(1),
            KeyCode::Char('s') => {
                job.saved = !job.saved;
                self.status = Some(if job.saved {
                    "Job saved"
                } else {
                    "Job unsaved"
                });
                self.drop_unsaved_job(i);
            }
            KeyCode::Char('e') if job.applied => self.status = Some("Already applied"),
            KeyCode::Char('e') => {
                job.applied = true;
                self.status = Some("Application sent");
            }
            _ => {}
        }
    }

    /// After `s` on `jobs[i]`: under `Saved`, an unsaved job leaves the list
    /// at once, and the selection keeps its row, clamped to the list, as
    /// removing an invitation keeps `network_sel`. The next job slides under
    /// the cursor, or the cursor moves up when the last one goes. Under any
    /// other filter the list doesn't change, so neither does the selection.
    fn drop_unsaved_job(&mut self, i: usize) {
        if self.job_filter != JobFilter::Saved || self.jobs[i].saved {
            return;
        }
        // The row it had, counting the jobs before it that are still shown.
        let row = (0..i)
            .filter(|&j| self.job_filter.matches(&self.jobs[j]))
            .count();
        let shown = self.shown_jobs();
        if let Some(&next) = shown.get(row.min(shown.len().saturating_sub(1))) {
            self.job_sel = next;
        }
        self.reset_job_scroll_if_moved(Some(i));
    }

    /// `Enter` opens what the selected notification is about, and `x`
    /// deletes it. Neither touches `is_new`: a profile opens over the tab, so
    /// the visit goes on until something leaves the tab, and a message
    /// leaves it through `set_tab` like any other route. With no
    /// notifications both do nothing.
    fn on_notifications_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter => match self.notification_target() {
                Some(Target::Profile(name)) => self.open_profile(name),
                Some(Target::Message { name, draft }) => {
                    self.message(name);
                    // `message` opened a thread with an empty reply box; the
                    // draft goes in as if typed, cursor at its end.
                    if self.mode == Mode::Reply {
                        self.reply = TextField::from(draft);
                    }
                }
                None => {}
            },
            KeyCode::Char('x') if self.notif_sel < self.notifications.len() => {
                let index = self.notif_sel;
                let notification = self.notifications.remove(index);
                // The next one slides under the cursor, or the cursor moves
                // up when the last one goes, as on My Network.
                self.notif_sel = index.min(self.notifications.len().saturating_sub(1));
                self.status = Some("Notification deleted");
                self.undo = Some(Undo::Notification {
                    index,
                    notification,
                });
            }
            _ => {}
        }
    }

    /// Keys on the Messaging list. `Enter`, `v`, `u`, `x` and `s` act on the
    /// conversation under the cursor (`selected_chat`), not the open thread,
    /// and do nothing when the list shows none; `n` always opens the picker
    /// and `f` always steps the filter. A conversation that `Enter`, `u` or
    /// `s` takes out of the filtered list leaves it at once, and the next
    /// one slides under the cursor (`keeping_chat_row`).
    fn on_messaging_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('n') => {
                self.new_message = Some(NewMessagePicker::default());
                return;
            }
            KeyCode::Char('f') => {
                self.set_chat_filter(self.chat_filter.next());
                return;
            }
            _ => {}
        }
        let Some(chat) = self.selected_chat() else {
            return;
        };
        let name = self.conversations[chat].name;
        match code {
            KeyCode::Enter => self.keeping_chat_row(Self::open_conversation),
            KeyCode::Char('v') => self.open_profile(name),
            KeyCode::Char('u') => self.keeping_chat_row(Self::toggle_unread),
            KeyCode::Char('s') => self.keeping_chat_row(Self::toggle_starred),
            KeyCode::Char('x') => self.confirm = Some(Confirm::DeleteConversation(name)),
            _ => {}
        }
    }

    /// Marks the conversation under the cursor unread, or read, as
    /// LinkedIn's "Mark as unread" does. Only its `unread` changes, so the
    /// badge follows: not the order, `open_chat`, its messages or the reply
    /// draft. Marking the open thread unread leaves it open. (Under `Unread`
    /// the row then leaves the list; `on_messaging_key` moves the cursor.)
    fn toggle_unread(&mut self) {
        if let Some(chat) = self.selected_chat() {
            let chat = &mut self.conversations[chat];
            chat.unread = !chat.unread;
            self.status = Some(if chat.unread {
                "Marked as unread"
            } else {
                "Marked as read"
            });
        }
    }

    /// Stars the conversation under the cursor, or unstars it, as LinkedIn's
    /// "Star" does. Only its `starred` changes: not the order, `unread` (so
    /// not the badge), `open_chat`, its messages or the reply draft. (Under
    /// `Starred` an unstarred row then leaves the list; `on_messaging_key`
    /// moves the cursor.)
    fn toggle_starred(&mut self) {
        if let Some(chat) = self.selected_chat() {
            let chat = &mut self.conversations[chat];
            chat.starred = !chat.starred;
            self.status = Some(if chat.starred { "Starred" } else { "Unstarred" });
        }
    }

    /// Deletes your conversation with `name`, after the confirm. Every row
    /// below it moves up one, so the two stored indexes into
    /// `conversations` are fixed up: the cursor keeps its row in the shown
    /// list, clamped (the next row slides under it, or it moves up when the
    /// last row goes, as deleting a notification does), and `open_chat`
    /// keeps naming the same conversation, one less when it was below the
    /// deleted row, or `None` when it was the deleted one.
    /// Everything else that names a conversation by index is computed when
    /// asked. `new_chat` is `None` here (the list has focus), and the
    /// person stays a connection, so `message` gives them an empty thread.
    fn delete_conversation(&mut self, name: &'static str) {
        let Some(chat) = self.conversation_of(name) else {
            return;
        };
        let (chat_sel, open_chat) = (self.chat_sel, self.open_chat);
        let mut removed = None;
        self.keeping_chat_row(|app| {
            removed = Some(app.conversations.remove(chat));
        });
        // With none left, 0, as before filters.
        if self.conversations.is_empty() {
            self.chat_sel = 0;
        } else if self.chat_sel >= self.conversations.len() {
            // An emptied filtered list leaves `chat_sel` where it was, which
            // may now be past the end.
            self.chat_sel = self.conversations.len() - 1;
        }
        self.open_chat = match self.open_chat {
            Some(open) if open == chat => None,
            Some(open) if open > chat => Some(open - 1),
            open => open,
        };
        self.status = Some("Conversation deleted");
        self.undo = removed.map(|conversation| Undo::Conversation {
            index: chat,
            conversation,
            chat_sel,
            open_chat,
        });
    }

    /// The New message picker is a text box, like the Send picker: Ctrl- and
    /// Alt-modified keys do nothing at all.
    fn on_new_message_key(&mut self, key: KeyEvent) {
        let people = match &self.new_message {
            Some(picker) => self.connections(picker.query.text()),
            None => return,
        };
        let Some(picker) = self.new_message.as_mut() else {
            return;
        };
        match picker.on_key(key, people.len()) {
            Some(BoxKey::Esc) => self.new_message = None,
            Some(BoxKey::Enter) => match people.get(picker.selected) {
                Some(&i) => {
                    self.new_message = None;
                    self.message(self.members[i].name);
                }
                None => self.status = Some("No matches"),
            },
            None => {}
        }
    }

    /// Opens the selected conversation on the right of Messaging: marks it
    /// read, clears the reply draft and focuses the reply box. Under
    /// `Unread` it then leaves the list but stays open; `on_messaging_key`
    /// moves the cursor, and the other routes set the filter first.
    fn open_conversation(&mut self) {
        if let Some(i) = self.selected_chat() {
            self.conversations[i].unread = false;
            self.open_chat = Some(i);
            self.new_chat = None;
            self.reply.clear();
            self.mode = Mode::Reply;
        }
    }

    /// The reply box is a text box, like search (`TextField::on_key`). Esc
    /// drops an empty thread too, uncovering the thread that was open before.
    fn on_reply_key(&mut self, key: KeyEvent) {
        match self.reply.on_key(key) {
            Edit::Esc => {
                self.reply.clear();
                self.new_chat = None;
                self.mode = Mode::Browse;
            }
            Edit::Enter => {
                let body = self.reply.text().trim();
                if body.is_empty() {
                    return;
                }
                let message = Message {
                    from_me: true,
                    body: body.to_owned(),
                    hours_ago: 0,
                };
                if let Some(name) = self.new_chat {
                    self.start_conversation(name, message);
                } else if let Some(chat) =
                    self.open_chat.and_then(|i| self.conversations.get_mut(i))
                {
                    chat.messages.push(message);
                } else {
                    return;
                }
                self.reply.clear();
            }
            Edit::Changed | Edit::Unchanged | Edit::Up | Edit::Down => {}
        }
    }

    /// Turns the empty thread for `name` into a conversation holding
    /// `message`, read and unstarred, at the top of the list, and makes it
    /// the selected and open one. Under `Unread` or `Starred`, which can't
    /// show it, the filter goes back to `All` so that it is under the
    /// cursor. Every other conversation moves down a row. `chat_sel`
    /// and `open_chat` are the only stored indexes into `conversations` (the
    /// Send picker and search, whose selections index lists built from it,
    /// can't be open while the reply box has focus, and the delete confirm
    /// holds a name), and both now point at the new conversation.
    fn start_conversation(&mut self, name: &'static str, message: Message) {
        let headline = self.member(name).map_or("", |m| m.headline);
        self.conversations.insert(
            0,
            Conversation {
                name,
                headline,
                messages: vec![message],
                unread: false,
                starred: false,
            },
        );
        if !self.chat_filter.matches(&self.conversations[0]) {
            self.chat_filter = ChatFilter::All;
        }
        self.new_chat = None;
        self.chat_sel = 0;
        self.open_chat = Some(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn type_str(app: &mut App, s: &str) {
        for ch in s.chars() {
            press(app, KeyCode::Char(ch));
        }
    }

    fn query(app: &App) -> Option<&str> {
        app.search.as_ref().map(|s| s.query.text())
    }

    fn selected_hit(app: &App) -> usize {
        app.search.as_ref().expect("search is open").selected
    }

    /// Everything that `/` then `Esc` must leave as it was.
    type Snapshot = (Tab, Mode, [usize; 5], Option<usize>, Vec<bool>);

    fn snapshot(app: &App) -> Snapshot {
        (
            app.tab,
            app.mode,
            [
                app.post_sel,
                app.network_sel,
                app.job_sel,
                app.chat_sel,
                app.notif_sel,
            ],
            app.open_chat,
            app.notifications.iter().map(|n| n.is_new).collect(),
        )
    }

    /// The kind and name of each hit, to compare against the seed.
    fn named_hits(app: &App, query: &str) -> Vec<(&'static str, String)> {
        app.search_hits(query)
            .into_iter()
            .map(|hit| match hit {
                SearchHit::Invitation(i) => ("invitation", app.invitations[i].name.to_owned()),
                SearchHit::Suggestion(i) => {
                    ("suggestion", app.suggestions[i].person.name.to_owned())
                }
                SearchHit::Job(i) => (
                    "job",
                    format!("{} at {}", app.jobs[i].title, app.jobs[i].company),
                ),
                SearchHit::Post(i) => ("post", app.posts[i].author.to_owned()),
                SearchHit::Comment { post, comment } => (
                    "comment",
                    format!(
                        "{} on {}",
                        app.posts[post].comments[comment].author, app.posts[post].author
                    ),
                ),
                SearchHit::Conversation { chat, .. } => {
                    ("conversation", app.conversations[chat].name.to_owned())
                }
            })
            .collect()
    }

    /// Opens the post view of Maren Holt's post, the first in the feed.
    fn maren_post_view() -> App {
        let mut app = App::new();
        assert_eq!(app.posts[0].author, "Maren Holt");
        press(&mut app, KeyCode::Enter);
        app
    }

    #[test]
    fn c_focuses_the_comment_box_only_in_the_post_view() {
        // The feed: nothing.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.mode, Mode::Browse);
        assert_eq!(app.post_sel, 1);
        assert!(app.status.is_none());
        assert!(app.comment_draft.is_empty());

        // My Network: still Connect / Pending.
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('c'));
        assert!(app.suggestions[0].pending);
        assert_eq!(app.status, Some("Invitation sent"));
        assert_eq!(app.mode, Mode::Browse);
        press(&mut app, KeyCode::Char('c'));
        assert!(!app.suggestions[0].pending);
        assert_eq!(app.status, Some("Invitation withdrawn"));

        // The post view, with the third comment selected.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.mode, Mode::CommentBox { comment: 2 });
        assert!(app.status.is_none());

        // Esc discards the draft and selects the same comment again.
        let n = app.posts[0].comments.len();
        type_str(&mut app, "never mind");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        assert!(app.comment_draft.is_empty());
        assert_eq!(app.posts[0].comments.len(), n);

        // Every visit starts empty.
        press(&mut app, KeyCode::Char('c'));
        assert!(app.comment_draft.is_empty());
    }

    #[test]
    fn the_comment_box_types_keys_instead_of_acting_on_them() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('c'));
        let before = snapshot(&app);
        let reactions = app.posts[0].reactions;
        let comments = app.posts[0].comments.len();

        type_str(&mut app, "q1jklcp/ 5");
        assert_eq!(app.comment_draft.text(), "q1jklcp/ 5");
        assert!(!app.should_quit, "q is typed, not quit");
        assert_eq!(snapshot(&app), before, "1, 5, j and k are typed");
        assert_eq!(app.mode, Mode::CommentBox { comment: 1 });
        assert_eq!(app.posts[0].reactions, reactions, "l is typed, not a like");
        assert_eq!(app.posts[0].reaction, None);
        assert!(app.search.is_none(), "/ is typed, not search");
        assert!(app.draft.is_empty(), "p is typed, not the composer");
        assert_eq!(app.posts[0].comments.len(), comments);
        assert!(app.status.is_none());

        // Shift is fine.
        app.on_key(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT));
        assert_eq!(app.comment_draft.text(), "q1jklcp/ 5Q");

        // `←`/`→` move the cursor and change nothing else.
        press(&mut app, KeyCode::Left);
        assert_eq!(app.comment_draft.cursor(), 10, "before the Q");
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.comment_draft.cursor(), 10);
        assert_eq!(app.comment_draft.text(), "q1jklcp/ 5Q");
        assert_eq!(snapshot(&app), before, "no comment moved");
        press(&mut app, KeyCode::Right);
        assert_eq!(app.comment_draft.cursor(), 11, "back at the end");

        // Tab, BackTab, `↑`/`↓` and Ctrl- or Alt-modified keys do nothing.
        for code in [KeyCode::Tab, KeyCode::BackTab, KeyCode::Up, KeyCode::Down] {
            press(&mut app, code);
        }
        for (code, modifiers) in [
            (KeyCode::Char('a'), KeyModifiers::CONTROL),
            (KeyCode::Char('l'), KeyModifiers::ALT),
            (KeyCode::Backspace, KeyModifiers::CONTROL),
            (KeyCode::Backspace, KeyModifiers::ALT),
            (KeyCode::Enter, KeyModifiers::CONTROL),
            (KeyCode::Enter, KeyModifiers::ALT),
            (KeyCode::Esc, KeyModifiers::CONTROL),
            (KeyCode::Char('1'), KeyModifiers::ALT),
            (KeyCode::Left, KeyModifiers::CONTROL),
            (KeyCode::Home, KeyModifiers::ALT),
        ] {
            app.on_key(KeyEvent::new(code, modifiers));
        }
        assert_eq!(app.comment_draft.text(), "q1jklcp/ 5Q");
        assert_eq!(app.comment_draft.cursor(), 11);
        assert_eq!(snapshot(&app), before);
        assert_eq!(app.posts[0].comments.len(), comments);
        assert!(app.status.is_none());

        // Backspace deletes, and on an empty draft keeps focus.
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.comment_draft.text(), "q1jklcp/ 5");
        for _ in 0..20 {
            press(&mut app, KeyCode::Backspace);
        }
        assert!(app.comment_draft.is_empty());
        assert_eq!(app.mode, Mode::CommentBox { comment: 1 }, "still focused");

        // Ctrl-C still quits.
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
    }

    #[test]
    fn posting_a_comment_appends_it_and_selects_it() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        let reactions = app.posts[0].reactions;
        let others: Vec<usize> = app.posts.iter().map(|p| p.comments.len()).collect();
        assert_eq!(app.posts[0].comments.len(), 3);
        let before = snapshot(&app);

        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "  Great write-up,  thanks! q1/  ");
        press(&mut app, KeyCode::Enter);

        let post = &app.posts[0];
        assert_eq!(post.comments.len(), 4);
        let mine = post.comments.last().expect("just posted");
        assert_eq!(mine.author, "Jordan Vale");
        assert_eq!(mine.headline, app.profile.headline);
        assert_eq!(mine.hours_ago, 0);
        assert_eq!(mine.body, "Great write-up,  thanks! q1/", "trimmed only");
        // The seed comments are untouched, oldest first.
        assert_eq!(post.comments[0].author, data::posts()[0].comments[0].author);
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });
        assert!(app.comment_draft.is_empty());
        assert_eq!(app.status, Some("Comment posted"));

        // Nothing else moved.
        assert_eq!(post.reactions, reactions);
        assert_eq!(post.reaction, None);
        assert_eq!(app.post_sel, 0);
        let (tab, _, sels, open_chat, new) = snapshot(&app);
        assert_eq!(
            (tab, sels, open_chat, new),
            (before.0, before.2, before.3, before.4)
        );
        for (i, p) in app.posts.iter().enumerate().skip(1) {
            assert_eq!(p.comments.len(), others[i], "post {i}");
        }

        // Search opens from the post view and Esc puts back the new selection.
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "maren");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });
    }

    /// Everything deleting a comment must leave alone: every post's
    /// reactions and like state, and `post_sel`.
    fn untouched(app: &App) -> (Vec<(u32, Option<Reaction>)>, usize) {
        let posts = app
            .posts
            .iter()
            .map(|p| (p.reactions, p.reaction))
            .collect();
        (posts, app.post_sel)
    }

    fn bodies(app: &App, post: usize) -> Vec<String> {
        app.posts[post]
            .comments
            .iter()
            .map(|c| c.body.clone())
            .collect()
    }

    #[test]
    fn x_deletes_your_comment_and_keeps_the_index() {
        let mut app = maren_post_view();
        let seed = bodies(&app, 0);
        let others: Vec<usize> = app.posts.iter().map(|p| p.comments.len()).collect();
        for text in ["first", "second", "third"] {
            press(&mut app, KeyCode::Char('c'));
            type_str(&mut app, text);
            press(&mut app, KeyCode::Enter);
        }
        let before = untouched(&app);

        // In the middle: the next comment slides under the cursor.
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 4 });
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert_eq!(app.mode, Mode::PostDetail { comment: 4 });
        let mut want = seed.clone();
        want.extend(["first".to_owned(), "third".to_owned()]);
        assert_eq!(bodies(&app, 0), want);

        // At the end: the cursor moves up.
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });
        want.pop();
        assert_eq!(bodies(&app, 0), want);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        assert_eq!(bodies(&app, 0), seed);

        // Now on a seed comment: nothing, not even a toast.
        press(&mut app, KeyCode::Char('x'));
        assert!(app.status.is_none());
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        assert_eq!(bodies(&app, 0), seed);

        assert_eq!(untouched(&app), before);
        for (i, p) in app.posts.iter().enumerate().skip(1) {
            assert_eq!(p.comments.len(), others[i], "post {i}");
        }
    }

    #[test]
    fn x_deletes_the_only_comment() {
        let mut app = App::new();
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.posts[7].author, "Lucia Brandt");
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Floor three thanks you");
        press(&mut app, KeyCode::Enter);
        let before = untouched(&app);

        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert!(app.posts[7].comments.is_empty());
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        assert_eq!(untouched(&app), before);

        // With no comments left, x does nothing.
        press(&mut app, KeyCode::Char('x'));
        assert!(app.status.is_none());
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
    }

    #[test]
    fn x_leaves_seed_comments_and_empty_posts_alone() {
        let mut app = App::new();
        // The seed has no comment of yours.
        assert!(
            app.posts
                .iter()
                .flat_map(|p| &p.comments)
                .all(|c| c.author != app.profile.name)
        );
        // In the feed, x does nothing.
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.mode, Mode::Browse);
        assert!(app.status.is_none());

        press(&mut app, KeyCode::Enter);
        for comment in 0..3 {
            assert_eq!(app.mode, Mode::PostDetail { comment });
            press(&mut app, KeyCode::Char('x'));
            assert!(app.status.is_none(), "comment {comment}");
            assert_eq!(app.posts[0].comments.len(), 3);
            assert_eq!(app.mode, Mode::PostDetail { comment });
            press(&mut app, KeyCode::Char('j'));
        }

        // A post with no comments.
        let mut app = App::new();
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        let before = untouched(&app);
        press(&mut app, KeyCode::Char('x'));
        assert!(app.status.is_none());
        assert!(app.posts[7].comments.is_empty());
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        assert_eq!(untouched(&app), before);
    }

    #[test]
    fn x_is_typed_in_the_comment_box() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "mine");
        press(&mut app, KeyCode::Enter);
        // Your own comment is selected, and x still only types.
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "x-ray");
        assert_eq!(app.comment_draft.text(), "x-ray");
        assert_eq!(app.mode, Mode::CommentBox { comment: 3 });
        assert_eq!(app.posts[0].comments.len(), 4);
        assert!(app.status.is_none());
    }

    #[test]
    fn empty_and_blank_comments_are_rejected() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Write something first"));
        assert_eq!(app.mode, Mode::CommentBox { comment: 0 });

        type_str(&mut app, "   ");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Write something first"));
        assert_eq!(app.mode, Mode::CommentBox { comment: 0 }, "keeps focus");
        assert_eq!(app.comment_draft.text(), "   ", "and the draft");
        assert_eq!(app.posts[0].comments.len(), 3);

        // The toast clears on the next key, which is typed.
        type_str(&mut app, "ok");
        assert!(app.status.is_none());
        assert_eq!(app.comment_draft.text(), "   ok");
    }

    #[test]
    fn a_comment_survives_leaving_the_post_and_is_searched() {
        let mut app = App::new();
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.posts[7].author, "Lucia Brandt");
        assert!(app.posts[7].comments.is_empty());
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "zebra crossing");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(
            (app.tab, app.mode, app.post_sel),
            (Tab::Home, Mode::Browse, 7)
        );
        press(&mut app, KeyCode::Enter);
        let comments = &app.posts[7].comments;
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].body, "zebra crossing");

        // The comment is a result, and doesn't make its post one.
        assert_eq!(
            app.search_hits("zebra"),
            [SearchHit::Comment {
                post: 7,
                comment: 0
            }]
        );
    }

    #[test]
    fn like_toggles_reactions() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        let before = app.posts[1].reactions;

        press(&mut app, KeyCode::Char('l'));
        assert_eq!(app.posts[1].reaction, Some(Reaction::Like));
        assert_eq!(app.posts[1].reactions, before + 1);

        press(&mut app, KeyCode::Char('l'));
        assert_eq!(app.posts[1].reaction, None);
        assert_eq!(app.posts[1].reactions, before);
    }

    #[test]
    fn post_detail_opens_and_esc_keeps_selection() {
        let mut app = App::new();
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });

        // j/k walk the comments, not the feed, and stop at the last one.
        let comments = app.posts[2].comments.len();
        for _ in 0..10 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(
            app.mode,
            Mode::PostDetail {
                comment: comments.saturating_sub(1)
            }
        );
        assert_eq!(app.post_sel, 2);

        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Browse);
        assert_eq!(app.post_sel, 2, "Esc returns to the same post");
    }

    #[test]
    fn composer_swallows_keys() {
        let mut app = App::new();
        let reactions = app.posts[0].reactions;
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(app.mode, Mode::Composer);

        type_str(&mut app, "q1jl axcse");
        assert_eq!(app.draft.text(), "q1jl axcse");
        assert!(!app.should_quit, "q is typed, not quit");
        assert_eq!(app.tab, Tab::Home, "1 is typed, not a tab switch");
        assert_eq!(app.post_sel, 0, "j is typed, not a move");
        assert_eq!(app.posts[0].reactions, reactions, "l is typed, not a like");
        assert_eq!(app.posts[0].reaction, None);

        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.draft.text(), "q1jl axcs");

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.tab, Tab::Home, "Tab doesn't switch tabs while typing");
        assert_eq!(app.mode, Mode::Composer);
    }

    #[test]
    fn composer_esc_discards_draft() {
        let mut app = App::new();
        let n = app.posts.len();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "half a thought");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Browse);
        assert!(app.draft.is_empty());
        assert_eq!(app.posts.len(), n);

        press(&mut app, KeyCode::Char('p'));
        assert!(app.draft.is_empty(), "reopening starts from scratch");
    }

    #[test]
    fn composer_rejects_empty_and_whitespace_posts() {
        let mut app = App::new();
        let n = app.posts.len();
        press(&mut app, KeyCode::Char('p'));

        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Write something first"));
        assert_eq!(app.mode, Mode::Composer);

        type_str(&mut app, "   ");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Write something first"));
        assert_eq!(app.mode, Mode::Composer, "composer stays open");
        assert_eq!(app.posts.len(), n);
    }

    #[test]
    fn publishing_puts_post_first_and_selects_it() {
        let mut app = App::new();
        let n = app.posts.len();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "Hello WorkedIn");
        press(&mut app, KeyCode::Enter);

        assert_eq!(app.posts.len(), n + 1);
        assert_eq!(app.posts[0].body, "Hello WorkedIn");
        assert_eq!(app.posts[0].author, app.profile.name);
        assert_eq!(app.posts[0].hours_ago, 0);
        assert_eq!(app.post_sel, 0);
        assert_eq!(app.mode, Mode::Browse);
        assert!(app.draft.is_empty());
        assert_eq!(app.status, Some("Post published"));
    }

    #[test]
    fn accept_and_ignore_invitations() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        let connections = app.profile.connections;
        assert_eq!(app.badge(Tab::Network), 3);

        let first = app.invitations[0].name;
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.status, Some("Invitation accepted"));
        assert_eq!(app.profile.connections, connections + 1);
        assert_eq!(app.badge(Tab::Network), 2);
        assert!(app.invitations.iter().all(|p| p.name != first));

        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Invitation ignored"));
        assert_eq!(
            app.profile.connections,
            connections + 1,
            "ignore doesn't connect"
        );
        assert_eq!(app.badge(Tab::Network), 1);
    }

    #[test]
    fn removal_keeps_selection_in_bounds() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.network_item(), Some(NetworkItem::Invitation(2)));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(
            app.network_item(),
            Some(NetworkItem::Suggestion(0)),
            "the next row slides under the cursor"
        );

        // With no suggestions, removing the last row moves the cursor up.
        let mut app = App::new();
        app.suggestions.clear();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.network_sel, 1);
        assert_eq!(app.network_item(), Some(NetworkItem::Invitation(1)));
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('a'));
        assert!(app.invitations.is_empty());
        assert_eq!(app.network_sel, 0);
        assert_eq!(app.network_item(), None);
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.network_sel, 0, "an empty list doesn't move");
    }

    #[test]
    fn network_keys_only_act_on_their_section() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('c'));
        assert!(app.status.is_none(), "c on an invitation does nothing");
        assert!(app.suggestions.iter().all(|s| !s.pending));

        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(0)));
        let connections = app.profile.connections;
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.invitations.len(), 3);
        assert_eq!(app.suggestions.len(), 4);
        assert_eq!(app.profile.connections, connections);
        assert!(app.status.is_none(), "a/x on a suggestion do nothing");
    }

    #[test]
    fn connect_toggles_pending() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(1)));
        press(&mut app, KeyCode::Char('c'));
        assert!(app.suggestions[1].pending);
        assert_eq!(app.status, Some("Invitation sent"));
        press(&mut app, KeyCode::Char('c'));
        assert!(!app.suggestions[1].pending);
        assert_eq!(app.status, Some("Invitation withdrawn"));
    }

    #[test]
    fn easy_apply_twice_is_a_no_op() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('e'));
        assert!(app.jobs[1].applied);
        assert_eq!(app.status, Some("Application sent"));

        let before: Vec<(bool, bool)> = app.jobs.iter().map(|j| (j.saved, j.applied)).collect();
        press(&mut app, KeyCode::Char('e'));
        assert_eq!(app.status, Some("Already applied"));
        let after: Vec<(bool, bool)> = app.jobs.iter().map(|j| (j.saved, j.applied)).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn saving_a_job_updates_the_count() {
        let mut app = App::new();
        let saved = app.saved_jobs();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('s'));
        assert!(app.jobs[1].saved);
        assert_eq!(app.saved_jobs(), saved + 1);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.saved_jobs(), saved);
    }

    #[test]
    fn opening_a_conversation_marks_it_read() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert!(app.conversations[0].unread);

        press(&mut app, KeyCode::Enter);
        assert!(!app.conversations[0].unread);
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(app.open_chat, Some(0));
        assert_eq!(app.mode, Mode::Reply);
    }

    #[test]
    fn replies_append_and_swallow_keys() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        let n = app.conversations[1].messages.len();

        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "  ");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.conversations[1].messages.len(),
            n,
            "empty reply does nothing"
        );

        type_str(&mut app, "Thursday 2pm works; see you q5");
        assert_eq!(
            app.tab,
            Tab::Messaging,
            "digits are typed, not tab switches"
        );
        assert!(!app.should_quit);
        press(&mut app, KeyCode::Enter);
        let chat = &app.conversations[1];
        assert_eq!(chat.messages.len(), n + 1);
        let last = chat.messages.last().expect("just appended");
        assert!(last.from_me);
        assert_eq!(last.body, "Thursday 2pm works; see you q5");
        assert!(app.reply.is_empty());
        assert_eq!(app.mode, Mode::Reply, "the reply box keeps focus");

        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::Browse);
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(app.tab, Tab::Home);
    }

    #[test]
    fn opening_notifications_clears_badge() {
        let mut app = App::new();
        assert_eq!(app.badge(Tab::Notifications), 3);
        press(&mut app, KeyCode::Char('5'));
        assert_eq!(app.badge(Tab::Notifications), 0);

        let mut app = App::new();
        press(&mut app, KeyCode::BackTab);
        assert_eq!(app.tab, Tab::Notifications);
        assert_eq!(
            app.badge(Tab::Notifications),
            0,
            "any way of opening it counts"
        );
    }

    #[test]
    fn notifications_stay_new_for_one_visit() {
        let mut app = App::new();
        let new = |app: &App| -> Vec<bool> { app.notifications.iter().map(|n| n.is_new).collect() };
        let unread: Vec<bool> = app.notifications.iter().map(|n| n.unread).collect();
        assert_eq!(unread.iter().filter(|&&u| u).count(), 3);
        assert!(
            new(&app).iter().all(|&n| !n),
            "nothing is new before a visit"
        );

        press(&mut app, KeyCode::Char('5'));
        assert_eq!(app.badge(Tab::Notifications), 0, "the badge clears at once");
        assert_eq!(new(&app), unread, "this visit marks the unread ones as new");

        // Moving around, or pressing 5 again, is still the same visit.
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('5'));
        assert_eq!(new(&app), unread);

        press(&mut app, KeyCode::Char('1'));
        assert!(new(&app).iter().all(|&n| !n), "leaving clears the markers");
        press(&mut app, KeyCode::Char('5'));
        assert!(
            new(&app).iter().all(|&n| !n),
            "nothing is new on the next visit"
        );
        assert_eq!(app.badge(Tab::Notifications), 0);

        // Leaving with Tab (which wraps to Home) counts too.
        let mut app = App::new();
        press(&mut app, KeyCode::BackTab);
        assert_eq!(new(&app), unread);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.tab, Tab::Home);
        assert!(new(&app).iter().all(|&n| !n));
    }

    #[test]
    fn tab_and_backtab_wrap() {
        let mut app = App::new();
        press(&mut app, KeyCode::BackTab);
        assert_eq!(app.tab, Tab::Notifications);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.tab, Tab::Home);
        for want in [
            Tab::Network,
            Tab::Jobs,
            Tab::Messaging,
            Tab::Notifications,
            Tab::Home,
        ] {
            press(&mut app, KeyCode::Tab);
            assert_eq!(app.tab, want);
        }
    }

    #[test]
    fn switching_tabs_closes_post_detail() {
        let mut app = App::new();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('3'));
        assert_eq!(app.mode, Mode::Browse);
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(app.mode, Mode::Browse);
    }

    #[test]
    fn q_quits_but_esc_does_not() {
        let mut app = App::new();
        press(&mut app, KeyCode::Esc);
        assert!(!app.should_quit);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn toast_clears_on_next_key() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('e'));
        assert!(app.status.is_some());
        press(&mut app, KeyCode::Char('j'));
        assert!(app.status.is_none());
    }

    #[test]
    fn slash_opens_search_everywhere_and_esc_restores_everything() {
        // Every tab in Browse mode, each with a selection moved off 0.
        for tab in ['1', '2', '3', '4', '5'] {
            let mut app = App::new();
            for k in ['1', '2', '3', '4', '5'] {
                press(&mut app, KeyCode::Char(k));
                press(&mut app, KeyCode::Char('j'));
            }
            press(&mut app, KeyCode::Char('4'));
            press(&mut app, KeyCode::Enter);
            press(&mut app, KeyCode::Esc);
            press(&mut app, KeyCode::Char(tab));
            let before = snapshot(&app);

            press(&mut app, KeyCode::Char('/'));
            assert_eq!(query(&app), Some(""), "tab {tab}");
            type_str(&mut app, "ana");
            press(&mut app, KeyCode::Down);
            assert_eq!(app.tab, before.0, "the tab stays underneath");
            press(&mut app, KeyCode::Esc);
            assert!(app.search.is_none(), "tab {tab}");
            assert_eq!(snapshot(&app), before, "tab {tab}");

            // Reopening starts from an empty query.
            press(&mut app, KeyCode::Char('/'));
            assert_eq!(query(&app), Some(""));
        }

        // The post view, with its selected comment.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
        let before = snapshot(&app);
        press(&mut app, KeyCode::Char('/'));
        assert!(app.search.is_some());
        type_str(&mut app, "hana");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Esc);
        assert!(app.search.is_none());
        assert_eq!(snapshot(&app), before);
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
    }

    #[test]
    fn slash_is_typed_in_the_composer_and_reply_box() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "a/b");
        assert_eq!(app.draft.text(), "a/b");
        assert!(app.search.is_none());
        assert_eq!(app.mode, Mode::Composer);

        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "and/or");
        assert_eq!(app.reply.text(), "and/or");
        assert!(app.search.is_none());
        assert_eq!(app.mode, Mode::Reply);
    }

    #[test]
    fn search_box_types_keys_instead_of_acting_on_them() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        let before = snapshot(&app);
        let connections = app.profile.connections;
        press(&mut app, KeyCode::Char('/'));

        type_str(&mut app, "q1jlpaxcse5/");
        assert_eq!(query(&app), Some("q1jlpaxcse5/"));
        assert!(!app.should_quit, "q is typed, not quit");
        assert_eq!(snapshot(&app), before, "1, 5 and j are typed");
        assert_eq!(app.invitations.len(), 3, "a and x are typed");
        assert_eq!(app.profile.connections, connections);
        assert!(app.suggestions.iter().all(|s| !s.pending), "c is typed");
        assert!(app.status.is_none());

        // Shift is fine: capitals and symbols are typed.
        app.on_key(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT));
        assert_eq!(query(&app), Some("q1jlpaxcse5/Q"));

        // Tab, BackTab and Ctrl- or Alt-modified keys do nothing.
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::BackTab);
        for (code, modifiers) in [
            (KeyCode::Char('a'), KeyModifiers::CONTROL),
            (KeyCode::Char('x'), KeyModifiers::ALT),
            (KeyCode::Backspace, KeyModifiers::CONTROL),
            (KeyCode::Enter, KeyModifiers::ALT),
            (KeyCode::Esc, KeyModifiers::CONTROL),
            (KeyCode::Down, KeyModifiers::ALT),
        ] {
            app.on_key(KeyEvent::new(code, modifiers));
        }
        assert_eq!(query(&app), Some("q1jlpaxcse5/Q"));
        assert_eq!(snapshot(&app), before);
        assert!(app.status.is_none());

        // Backspace deletes, and on an empty query keeps search open.
        press(&mut app, KeyCode::Backspace);
        assert_eq!(query(&app), Some("q1jlpaxcse5/"));
        for _ in 0..20 {
            press(&mut app, KeyCode::Backspace);
        }
        assert_eq!(query(&app), Some(""), "still open");

        // Ctrl-C still quits.
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
    }

    #[test]
    fn bright_finds_people_jobs_and_posts() {
        let mut app = App::new();
        let want = [
            ("invitation", "Baptiste Moreau"),
            ("suggestion", "Mateo Achebe"),
            ("job", "Developer Advocate at Brightkettle"),
            ("post", "Tobias Ferreira-Lund"),
            ("post", "Hana Sorensen"),
        ]
        .map(|(kind, name)| (kind, name.to_owned()));
        assert_eq!(named_hits(&app, "BRIGHT"), want);
        assert_eq!(named_hits(&app, "brightkettle"), want);
        assert_eq!(named_hits(&app, "  bRiGhT "), want, "trimmed, any case");

        // Through the keys, too.
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "BRIGHT");
        assert_eq!(named_hits(&app, query(&app).expect("open")), want);

        // Other fields: a headline, a body, a job location.
        assert_eq!(named_hits(&app, "recruiter")[0].1, "Ines Okonkwo");
        assert!(named_hits(&app, "CI queue").contains(&("post", "Maren Holt".to_owned())));
        assert!(!named_hits(&app, "lisbon").is_empty());
        // Comments are searched; notifications and news aren't.
        assert_eq!(
            named_hits(&app, "Number 5 is the real secret"),
            [(
                "comment",
                "Tobias Ferreira-Lund on Casey Lindqvist".to_owned()
            )]
        );
        assert!(named_hits(&app, "standing desks").is_empty());
        // An empty or blank query matches nothing.
        assert!(app.search_hits("").is_empty());
        assert!(app.search_hits("   ").is_empty());
    }

    #[test]
    fn results_follow_the_current_state() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.invitations[1].name, "Baptiste Moreau");
        press(&mut app, KeyCode::Char('a'));
        let people: Vec<_> = named_hits(&app, "bright")
            .into_iter()
            .filter(|(kind, _)| kind.ends_with("ion"))
            .collect();
        assert_eq!(people, [("suggestion", "Mateo Achebe".to_owned())]);

        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "Rust meetup at Brightkettle");
        press(&mut app, KeyCode::Enter);
        let hits = app.search_hits("bright");
        let first_post = hits
            .iter()
            .find(|h| matches!(h, SearchHit::Post(_)))
            .expect("posts match");
        assert_eq!(*first_post, SearchHit::Post(0));
        assert_eq!(app.posts[0].body, "Rust meetup at Brightkettle");

        // Connecting to a suggestion is seen too (the overlay draws it as
        // Pending; see the ui tests).
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..10 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.search_hits("mateo"), [SearchHit::Suggestion(3)]);
        assert!(app.suggestions[3].pending);
    }

    #[test]
    fn enter_jumps_to_the_selected_result() {
        let open = |app: &mut App, down: usize| {
            press(app, KeyCode::Char('/'));
            type_str(app, "bright");
            for _ in 0..down {
                press(app, KeyCode::Down);
            }
            press(app, KeyCode::Enter);
            assert!(app.search.is_none(), "Enter closes search");
            assert!(app.status.is_none());
        };

        // Invitation 1.
        let mut app = App::new();
        open(&mut app, 0);
        assert_eq!((app.tab, app.mode), (Tab::Network, Mode::Browse));
        assert_eq!(app.network_item(), Some(NetworkItem::Invitation(1)));

        // Suggestion 3 sits after the three invitations.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        open(&mut app, 1);
        assert_eq!(app.tab, Tab::Network);
        assert_eq!(app.network_sel, 6);
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(3)));

        // The job.
        let mut app = App::new();
        open(&mut app, 2);
        assert_eq!(app.tab, Tab::Jobs);
        assert_eq!(app.jobs[app.job_sel].company, "Brightkettle");

        // A post, from the post view of another one: lands in the feed.
        let mut app = App::new();
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        open(&mut app, 4);
        assert_eq!((app.tab, app.mode), (Tab::Home, Mode::Browse));
        assert_eq!(app.posts[app.post_sel].author, "Hana Sorensen");

        // And from another tab.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        open(&mut app, 3);
        assert_eq!((app.tab, app.mode), (Tab::Home, Mode::Browse));
        assert_eq!(app.post_sel, 1);

        // Reopening starts from an empty query.
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(query(&app), Some(""));
    }

    #[test]
    fn enter_without_results_toasts_and_stays_open() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No results"));
        assert_eq!(query(&app), Some(""));

        type_str(&mut app, "zqzq");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No results"));
        assert_eq!(query(&app), Some("zqzq"), "the query is kept");
        assert_eq!(app.tab, Tab::Jobs);

        type_str(&mut app, "x");
        assert!(app.status.is_none(), "the toast clears on the next key");
    }

    #[test]
    fn selection_clamps_and_resets_when_the_query_changes() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        // Moving with no results stays at 0.
        press(&mut app, KeyCode::Down);
        assert_eq!(selected_hit(&app), 0);

        type_str(&mut app, "bright");
        press(&mut app, KeyCode::Up);
        assert_eq!(selected_hit(&app), 0, "clamps at the top");
        for _ in 0..10 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(selected_hit(&app), 4, "clamps at the bottom");
        press(&mut app, KeyCode::Up);
        assert_eq!(selected_hit(&app), 3);

        press(&mut app, KeyCode::Char('k'));
        assert_eq!(selected_hit(&app), 0, "typing resets the selection");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(selected_hit(&app), 0, "so does deleting");
        assert_eq!(query(&app), Some("bright"));
    }

    #[test]
    fn jumping_from_notifications_ends_the_visit() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('5'));
        let new = |app: &App| app.notifications.iter().filter(|n| n.is_new).count();
        assert_eq!(new(&app), 3);

        // Esc is still the same visit.
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "bright");
        press(&mut app, KeyCode::Esc);
        assert_eq!(new(&app), 3);

        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "bright");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.tab, Tab::Network);
        assert_eq!(new(&app), 0, "leaving by a jump clears the markers");
        assert_eq!(app.badge(Tab::Notifications), 0);
    }

    fn filter(app: &App) -> Option<&str> {
        app.send.as_ref().map(|p| p.query.text())
    }

    fn selected_recipient(app: &App) -> usize {
        app.send.as_ref().expect("the picker is open").selected
    }

    fn recipient_names(app: &App, filter: &str) -> Vec<&'static str> {
        app.send_recipients(filter)
            .into_iter()
            .map(|i| app.conversations[i].name)
            .collect()
    }

    /// Every conversation's messages, to compare before and after sending.
    fn messages(app: &App) -> Vec<Vec<(bool, String, u32)>> {
        app.conversations
            .iter()
            .map(|c| {
                c.messages
                    .iter()
                    .map(|m| (m.from_me, m.body.clone(), m.hours_ago))
                    .collect()
            })
            .collect()
    }

    /// Everything sending must leave alone besides the recipient's messages:
    /// the conversations' order and `unread` flags, the Messaging badge, the
    /// reply draft, and every post's reactions, like state and comments.
    type Unsent = (
        Vec<(&'static str, bool)>,
        usize,
        TextField,
        Vec<(u32, Option<Reaction>, Vec<String>)>,
    );

    fn unsent(app: &App) -> Unsent {
        (
            app.conversations
                .iter()
                .map(|c| (c.name, c.unread))
                .collect(),
            app.badge(Tab::Messaging),
            app.reply.clone(),
            app.posts
                .iter()
                .map(|p| {
                    let comments = p.comments.iter().map(|c| c.body.clone()).collect();
                    (p.reactions, p.reaction, comments)
                })
                .collect(),
        )
    }

    const MAREN_SHARED: &str = "Shared a post by Maren Holt: I'm happy to share that our \
                                team cut the CI queue from 40 minutes to 6.";

    #[test]
    fn s_opens_the_send_picker_from_the_feed_and_the_post_view() {
        // The feed, with the second post selected.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        let before = snapshot(&app);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(filter(&app), Some(""));
        assert_eq!(selected_recipient(&app), 0);
        assert_eq!(snapshot(&app), before, "the feed stays underneath");
        assert!(app.status.is_none());
        type_str(&mut app, "ravi");
        press(&mut app, KeyCode::Esc);
        assert!(app.send.is_none());
        assert_eq!(snapshot(&app), before);
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 1));
        // Reopening starts from an empty filter.
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(filter(&app), Some(""));

        // The post view, with the third comment selected.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        let before = snapshot(&app);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(filter(&app), Some(""));
        type_str(&mut app, "felix");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Esc);
        assert!(app.send.is_none());
        assert_eq!(snapshot(&app), before);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        assert_eq!(messages(&app), messages(&App::new()), "Esc sends nothing");

        // Search still opens from the post view, and Esc keeps the comment.
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(query(&app), Some(""));
        assert!(app.send.is_none());
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
    }

    #[test]
    fn s_does_nothing_elsewhere_and_is_typed_in_text_boxes() {
        // Jobs: still save and unsave.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        let saved = app.jobs[0].saved;
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.jobs[0].saved, !saved);
        assert!(app.send.is_none());
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.jobs[0].saved, saved);
        assert!(app.send.is_none());

        // My Network and Notifications: nothing at all. (Messaging stars
        // with `s` now; see `s_stars_and_unstars_the_row_under_the_cursor`.)
        for tab in ['2', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            let before = snapshot(&app);
            let kept = unsent(&app);
            press(&mut app, KeyCode::Char('s'));
            assert!(app.send.is_none(), "tab {tab}");
            assert!(app.status.is_none(), "tab {tab}");
            assert_eq!(snapshot(&app), before, "tab {tab}");
            assert_eq!(unsent(&app), kept, "tab {tab}");
            assert_eq!(app.invitations.len(), 3);
            assert!(app.suggestions.iter().all(|s| !s.pending));
        }

        // Typed in the composer, the comment box, the reply box and search.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "s");
        assert_eq!((app.draft.text(), app.mode), ("s", Mode::Composer));
        assert!(app.send.is_none());

        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "s");
        assert_eq!(app.comment_draft.text(), "s");
        assert_eq!(app.mode, Mode::CommentBox { comment: 0 });
        assert!(app.send.is_none());

        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "s");
        assert_eq!((app.reply.text(), app.mode), ("s", Mode::Reply));
        assert!(app.send.is_none());

        let mut app = App::new();
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "s");
        assert_eq!(query(&app), Some("s"));
        assert!(app.send.is_none(), "the picker can't open from search");
    }

    #[test]
    fn the_send_picker_types_keys_instead_of_acting_on_them() {
        // Your own comment is selected, so `x` could delete it.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "mine");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });
        let before = snapshot(&app);
        let kept = unsent(&app);
        let sent = messages(&app);
        press(&mut app, KeyCode::Char('s'));

        type_str(&mut app, "q1jklcxps/");
        assert_eq!(filter(&app), Some("q1jklcxps/"));
        assert!(!app.should_quit, "q is typed, not quit");
        assert_eq!(snapshot(&app), before, "1, j and k are typed");
        assert_eq!(
            app.mode,
            Mode::PostDetail { comment: 3 },
            "c is typed, not the comment box"
        );
        assert_eq!(unsent(&app), kept, "l is typed, not a like; x not a delete");
        assert_eq!(app.posts[0].comments.len(), 4);
        assert!(app.draft.is_empty(), "p is typed, not the composer");
        assert!(app.search.is_none(), "/ is typed, not search");
        assert!(app.status.is_none());

        // Shift is fine.
        app.on_key(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT));
        assert_eq!(filter(&app), Some("q1jklcxps/Q"));

        // Tab, BackTab and Ctrl- or Alt-modified keys do nothing.
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::BackTab);
        for (code, modifiers) in [
            (KeyCode::Char('a'), KeyModifiers::CONTROL),
            (KeyCode::Char('l'), KeyModifiers::ALT),
            (KeyCode::Char('1'), KeyModifiers::ALT),
            (KeyCode::Backspace, KeyModifiers::CONTROL),
            (KeyCode::Backspace, KeyModifiers::ALT),
            (KeyCode::Enter, KeyModifiers::CONTROL),
            (KeyCode::Enter, KeyModifiers::ALT),
            (KeyCode::Esc, KeyModifiers::CONTROL),
            (KeyCode::Down, KeyModifiers::ALT),
        ] {
            app.on_key(KeyEvent::new(code, modifiers));
        }
        assert_eq!(filter(&app), Some("q1jklcxps/Q"));
        assert_eq!(snapshot(&app), before);
        assert_eq!(unsent(&app), kept);
        assert_eq!(messages(&app), sent, "nothing was sent");
        assert!(app.status.is_none());

        // Backspace deletes, and on an empty filter keeps the picker open.
        press(&mut app, KeyCode::Backspace);
        assert_eq!(filter(&app), Some("q1jklcxps/"));
        for _ in 0..20 {
            press(&mut app, KeyCode::Backspace);
        }
        assert_eq!(filter(&app), Some(""), "still open");
        assert_eq!(snapshot(&app), before);

        // In the feed too, p and l are typed.
        let mut app = App::new();
        let kept = unsent(&app);
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "pl");
        assert_eq!(filter(&app), Some("pl"));
        assert_eq!(app.mode, Mode::Browse, "not the composer");
        assert_eq!(unsent(&app), kept, "not a like");

        // Ctrl-C still quits.
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
    }

    #[test]
    fn the_send_filter_matches_names_only() {
        let mut app = App::new();
        let all = [
            "Maren Holt",
            "Ravi Tenorio",
            "Ines Okonkwo",
            "Felix Abernathy",
        ];
        assert_eq!(recipient_names(&app, ""), all);
        assert_eq!(recipient_names(&app, "   "), all, "blank lists everyone");
        assert_eq!(recipient_names(&app, "  MAREN "), ["Maren Holt"]);
        assert_eq!(
            recipient_names(&app, "o"),
            ["Maren Holt", "Ravi Tenorio", "Ines Okonkwo"]
        );
        // Headlines and messages don't match.
        assert!(recipient_names(&app, "Quillfeather").is_empty());
        assert!(recipient_names(&app, "recruiter").is_empty());
        assert!(recipient_names(&app, "coffee chat").is_empty());

        // Through the keys, too.
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "  MAREN ");
        let typed = filter(&app).expect("open").to_owned();
        assert_eq!(recipient_names(&app, &typed), ["Maren Holt"]);
    }

    #[test]
    fn send_selection_clamps_and_resets_when_the_filter_changes() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('s'));
        press(&mut app, KeyCode::Up);
        assert_eq!(selected_recipient(&app), 0, "clamps at the top");
        for _ in 0..10 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(selected_recipient(&app), 3, "clamps at the bottom");
        press(&mut app, KeyCode::Up);
        assert_eq!(selected_recipient(&app), 2);

        type_str(&mut app, "o");
        assert_eq!(selected_recipient(&app), 0, "typing resets the selection");
        for _ in 0..10 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(selected_recipient(&app), 2, "three matches");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(selected_recipient(&app), 0, "so does deleting");
        assert_eq!(filter(&app), Some(""));

        // Moving with no matches stays at 0.
        type_str(&mut app, "zqzq");
        press(&mut app, KeyCode::Down);
        assert_eq!(selected_recipient(&app), 0);
    }

    #[test]
    fn sending_maren_holts_post_to_felix() {
        // Ines Okonkwo's thread open on Messaging, and half a reply.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('1'));
        app.reply = TextField::from("half a reply");
        assert_eq!((app.chat_sel, app.open_chat), (2, Some(2)));
        assert_eq!(app.badge(Tab::Messaging), 2);

        // Maren Holt's post view, with the second comment selected.
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
        let before = snapshot(&app);
        let kept = unsent(&app);
        let sent = messages(&app);

        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "felix");
        assert_eq!(recipient_names(&app, "felix"), ["Felix Abernathy"]);
        press(&mut app, KeyCode::Enter);

        assert!(app.send.is_none(), "Enter closes the picker");
        assert_eq!(app.status, Some("Post sent"));
        assert_eq!(snapshot(&app), before, "back where you were");
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
        assert_eq!(unsent(&app), kept);
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert_eq!(app.reply.text(), "half a reply");
        let after = messages(&app);
        assert_eq!(app.conversations[3].name, "Felix Abernathy");
        for (i, (was, now)) in sent.iter().zip(&after).enumerate() {
            if i == 3 {
                let mut want = was.clone();
                want.push((true, MAREN_SHARED.to_owned(), 0));
                assert_eq!(now, &want, "appended to Felix's conversation");
            } else {
                assert_eq!(now, was, "conversation {i}");
            }
        }

        // Sending it again sends a second message.
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "felix");
        press(&mut app, KeyCode::Enter);
        let felix = &messages(&app)[3];
        assert_eq!(felix.len(), sent[3].len() + 2);
        assert_eq!(felix[felix.len() - 2], felix[felix.len() - 1]);
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });

        // Felix's conversation now matches, once.
        assert_eq!(
            app.search_hits("Shared a post"),
            [SearchHit::Conversation {
                chat: 3,
                message: Some(4)
            }]
        );
    }

    #[test]
    fn sending_from_the_feed_returns_to_the_feed() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        let before = snapshot(&app);
        let post = &app.posts[2];
        let want = format!(
            "Shared a post by {}: {}",
            post.author,
            first_line(&post.body)
        );
        assert!(want.starts_with("Shared a post by Ines Okonkwo: We're hiring!"));

        press(&mut app, KeyCode::Char('s'));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        assert_eq!(snapshot(&app), before);
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 2));
        let ravi = &app.conversations[1];
        assert_eq!(ravi.name, "Ravi Tenorio");
        let last = ravi.messages.last().expect("just sent");
        assert_eq!(
            (last.from_me, last.body.as_str(), last.hours_ago),
            (true, want.as_str(), 0)
        );
    }

    #[test]
    fn sending_to_an_unread_conversation_keeps_it_unread() {
        let mut app = App::new();
        assert!(app.conversations[0].unread);
        assert_eq!(app.badge(Tab::Messaging), 2);
        press(&mut app, KeyCode::Char('s'));
        // An empty filter lists everyone, Maren Holt first.
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        let maren = &app.conversations[0];
        assert_eq!(maren.name, "Maren Holt");
        assert_eq!(maren.messages.last().expect("sent").body, MAREN_SHARED);
        assert!(maren.unread, "still unread");
        assert!(app.conversations[1].unread);
        assert_eq!(app.badge(Tab::Messaging), 2);
    }

    #[test]
    fn enter_without_matches_toasts_and_keeps_the_picker() {
        let mut app = App::new();
        let sent = messages(&app);
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "zqzq");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No matches"));
        assert_eq!(filter(&app), Some("zqzq"), "open, with the filter");
        assert_eq!(messages(&app), sent);
        assert_eq!(app.mode, Mode::Browse);

        type_str(&mut app, "x");
        assert!(app.status.is_none(), "the toast clears on the next key");
        assert_eq!(filter(&app), Some("zqzqx"));
    }

    #[test]
    fn a_published_post_is_sent_under_your_name() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "  Shipping the Send action today  ");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.post_sel, 0);
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "ines");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        let ines = &app.conversations[2];
        assert_eq!(
            ines.messages.last().expect("sent").body,
            "Shared a post by Jordan Vale: Shipping the Send action today"
        );
    }

    fn named(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        pairs
            .iter()
            .map(|&(kind, name)| (kind, name.to_owned()))
            .collect()
    }

    #[test]
    fn comments_and_conversations_are_found_in_order() {
        let app = App::new();
        assert_eq!(
            named_hits(&app, "typo"),
            named(&[
                ("post", "Felix Abernathy"),
                ("comment", "Maren Holt on Felix Abernathy"),
                ("conversation", "Felix Abernathy"),
            ])
        );
        assert_eq!(
            app.search_hits("typo"),
            [
                SearchHit::Post(6),
                SearchHit::Comment {
                    post: 6,
                    comment: 0
                },
                SearchHit::Conversation {
                    chat: 3,
                    message: Some(2)
                },
            ]
        );
        // Maren Holt's post says "cached", so only the comment and the
        // message match.
        assert_eq!(
            named_hits(&app, "caching"),
            named(&[
                ("comment", "Hana Sorensen on Maren Holt"),
                ("conversation", "Maren Holt"),
            ])
        );
        // Felix wrote two comments, but a comment's author isn't searched.
        assert_eq!(
            named_hits(&app, "felix"),
            named(&[
                ("post", "Felix Abernathy"),
                ("conversation", "Felix Abernathy"),
            ])
        );
        // Ines Okonkwo has two matching messages and is one result.
        assert_eq!(
            named_hits(&app, "thanks"),
            named(&[
                ("post", "Wendell Achterberg"),
                ("conversation", "Ines Okonkwo"),
                ("conversation", "Felix Abernathy"),
            ])
        );
        assert_eq!(
            app.conversations[2]
                .messages
                .iter()
                .filter(|m| m.body.to_lowercase().contains("thanks"))
                .count(),
            2
        );
        // The message each conversation result shows, chosen here: the
        // newest matching one (Ines Okonkwo's is your 28h reply, not her
        // older message; Felix Abernathy's is his only match, not his newest
        // message), or the newest one when only the name matches.
        let conversations = |query: &str| -> Vec<(usize, Option<usize>)> {
            app.search_hits(query)
                .into_iter()
                .filter_map(|h| match h {
                    SearchHit::Conversation { chat, message } => Some((chat, message)),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(conversations("thanks"), [(2, Some(1)), (3, Some(0))]);
        assert_eq!(
            app.conversations[2].messages[1].body,
            "Thanks Ines, I'll keep it in mind."
        );
        assert!(app.conversations[2].messages[1].from_me);
        assert_eq!(
            app.conversations[3].messages[0].body,
            "Thanks for reviewing my first PR!"
        );
        assert_eq!(app.conversations[3].messages.len(), 3);
        assert_eq!(conversations("felix"), [(3, Some(2))]);
        assert_eq!(
            app.conversations[3].messages[2].body,
            "On to the next typo."
        );
        // `bright` is unchanged.
        assert_eq!(
            named_hits(&app, "bright"),
            named(&[
                ("invitation", "Baptiste Moreau"),
                ("suggestion", "Mateo Achebe"),
                ("job", "Developer Advocate at Brightkettle"),
                ("post", "Tobias Ferreira-Lund"),
                ("post", "Hana Sorensen"),
            ])
        );
        // Comments by post in feed order, then as the post view lists them.
        assert_eq!(
            app.search_hits("the")
                .into_iter()
                .filter_map(|h| match h {
                    SearchHit::Comment { post, comment } => Some((post, comment)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            [
                (0, 1),
                (0, 2),
                (1, 0),
                (2, 0),
                (3, 0),
                (4, 0),
                (5, 1),
                (6, 0),
                (8, 1)
            ]
        );
        // Trimmed and any case, as before.
        assert_eq!(named_hits(&app, "  TyPo "), named_hits(&app, "typo"));
    }

    #[test]
    fn authors_headlines_news_and_notifications_dont_match() {
        let app = App::new();
        let kinds = |query: &str| -> Vec<&'static str> {
            named_hits(&app, query)
                .into_iter()
                .map(|(k, _)| k)
                .collect()
        };
        // Noor Haddad commented on Ines Okonkwo's post: only the person.
        assert_eq!(kinds("noor haddad"), ["invitation"]);
        // Every comment headline and conversation headline says
        // Quillfeather, and no comment body or message does.
        assert!(
            app.posts
                .iter()
                .flat_map(|p| &p.comments)
                .any(|c| c.headline.contains("Quillfeather"))
        );
        let hits = kinds("quillfeather");
        assert!(!hits.is_empty());
        assert!(
            hits.iter().all(|&k| k != "comment" && k != "conversation"),
            "{hits:?}"
        );
        assert!(
            kinds("Technical Recruiter")
                .iter()
                .all(|&k| k != "conversation")
        );
        // News and notifications.
        assert!(app.search_hits("standing desks").is_empty());
        assert!(app.search_hits("impressions").is_empty());
        assert!(app.search_hits("").is_empty());
        assert!(app.search_hits("   ").is_empty());
    }

    /// Opens search, types `query`, moves down `down` results and presses
    /// Enter.
    fn jump(app: &mut App, query: &str, down: usize) {
        press(app, KeyCode::Char('/'));
        type_str(app, query);
        for _ in 0..down {
            press(app, KeyCode::Down);
        }
        press(app, KeyCode::Enter);
        assert!(app.search.is_none(), "Enter closes search");
    }

    #[test]
    fn enter_on_a_comment_opens_its_post_with_the_comment_selected() {
        // From the post view of another post, with another comment selected.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        jump(&mut app, "typo", 1);
        assert_eq!(app.tab, Tab::Home);
        assert_eq!(app.posts[app.post_sel].author, "Felix Abernathy");
        assert_eq!(app.post_sel, 6);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        let post = app.selected_post().expect("a post");
        assert_eq!(post.comments[0].author, "Maren Holt");
        assert_eq!(
            post.comments[0].body,
            "Welcome aboard. The typo had it coming."
        );
        assert!(app.status.is_none());
        // Esc goes back to the feed, on Felix's post.
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            (app.tab, app.mode, app.post_sel),
            (Tab::Home, Mode::Browse, 6)
        );

        // From another tab, a comment that isn't the first: j/k carry on
        // from it.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        jump(&mut app, "roadmap", 0);
        assert_eq!(app.tab, Tab::Home);
        assert_eq!(app.posts[app.post_sel].author, "Wendell Achterberg");
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
        assert_eq!(app.post_sel, 8);
    }

    #[test]
    fn enter_on_a_conversation_opens_it_like_messaging_does() {
        let mut app = App::new();
        app.reply = TextField::from("a stale draft");
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert!(app.conversations[1].unread);
        assert_eq!(
            named_hits(&app, "agenda"),
            named(&[
                ("post", "Ravi Tenorio"),
                ("comment", "Felix Abernathy on Ravi Tenorio"),
                ("conversation", "Ravi Tenorio"),
            ])
        );
        jump(&mut app, "agenda", 2);
        assert_eq!(app.tab, Tab::Messaging);
        assert_eq!(app.chat_sel, 1);
        assert_eq!(app.open_chat, Some(1));
        assert!(!app.conversations[1].unread, "marked read");
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert!(app.reply.is_empty());
        assert_eq!(app.mode, Mode::Reply);
        // The reply box has focus: keys are typed and Enter sends.
        type_str(&mut app, "Thursday works");
        press(&mut app, KeyCode::Enter);
        let last = app.conversations[1].messages.last().expect("sent");
        assert!(last.from_me);
        assert_eq!(last.body, "Thursday works");

        // The same as Enter on it in Messaging.
        let mut by_hand = App::new();
        by_hand.reply = TextField::from("a stale draft");
        press(&mut by_hand, KeyCode::Char('4'));
        press(&mut by_hand, KeyCode::Char('j'));
        press(&mut by_hand, KeyCode::Enter);
        let mut found = App::new();
        found.reply = TextField::from("a stale draft");
        jump(&mut found, "agenda", 2);
        assert_eq!(snapshot(&found), snapshot(&by_hand));
        assert_eq!(found.reply, by_hand.reply);
        assert_eq!(
            found
                .conversations
                .iter()
                .map(|c| c.unread)
                .collect::<Vec<_>>(),
            by_hand
                .conversations
                .iter()
                .map(|c| c.unread)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn jumping_to_a_comment_or_conversation_from_notifications_ends_the_visit() {
        let new = |app: &App| app.notifications.iter().filter(|n| n.is_new).count();
        for (down, tab) in [(1, Tab::Home), (2, Tab::Messaging)] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char('5'));
            assert_eq!(new(&app), 3);
            jump(&mut app, "typo", down);
            assert_eq!(app.tab, tab);
            assert_eq!(new(&app), 0, "leaving by a jump clears the markers");
            assert_eq!(app.badge(Tab::Notifications), 0);
        }
    }

    #[test]
    fn comments_you_post_or_delete_are_found_or_not() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Zebracorn approved");
        press(&mut app, KeyCode::Enter);
        let hit = SearchHit::Comment {
            post: 0,
            comment: 3,
        };
        assert_eq!(app.search_hits("zebracorn"), [hit]);
        // Your own name doesn't make it a result: authors aren't searched.
        assert!(!app.search_hits("jordan").contains(&hit));

        // Publishing a post moves it down the feed, and the hit follows.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "New post");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.search_hits("zebracorn"),
            [SearchHit::Comment {
                post: 1,
                comment: 3
            }]
        );
        jump(&mut app, "zebracorn", 0);
        assert_eq!(app.post_sel, 1);
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });

        // Deleted, it's gone.
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert!(app.search_hits("zebracorn").is_empty());
    }

    #[test]
    fn replies_and_shared_posts_make_their_conversation_match() {
        let mut app = App::new();
        assert!(app.search_hits("zebracorn").is_empty());
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "A zebracorn walked in");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.search_hits("zebracorn"),
            [SearchHit::Conversation {
                chat: 2,
                message: Some(2)
            }]
        );

        // Maren Holt's post shared to Felix with `s`.
        let mut app = App::new();
        assert!(app.search_hits("shared a post").is_empty());
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "felix");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        assert_eq!(
            named_hits(&app, "shared a post"),
            named(&[("conversation", "Felix Abernathy")])
        );
        jump(&mut app, "shared a post", 0);
        assert_eq!((app.tab, app.open_chat), (Tab::Messaging, Some(3)));
    }

    // ------------------------------------------------- Job details scroll

    /// `J` or `K` as the terminal sends it, with Shift held.
    fn shift(app: &mut App, ch: char) {
        app.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::SHIFT));
    }

    /// Jobs, with the selected job's details `max` lines longer than the
    /// card, as the event loop would report for a short terminal.
    fn jobs_overflowing(max: usize) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        app.fit_job_details(max);
        app
    }

    /// Everything a scroll key must leave alone: every selection, the tab and
    /// mode, the open thread, the jobs' saved and applied flags, every
    /// post's reactions and like state, the people lists, the drafts, the
    /// overlays and the toast.
    type Unscrolled = (
        Snapshot,
        Vec<(bool, bool)>,
        Unsent,
        (usize, usize),
        (TextField, TextField),
        (bool, bool, Option<&'static str>, bool),
    );

    fn unscrolled(app: &App) -> Unscrolled {
        (
            snapshot(app),
            app.jobs.iter().map(|j| (j.saved, j.applied)).collect(),
            unsent(app),
            (
                app.invitations.len(),
                app.suggestions.iter().filter(|s| s.pending).count(),
            ),
            (app.draft.clone(), app.comment_draft.clone()),
            (
                app.search.is_some(),
                app.send.is_some(),
                app.status,
                app.should_quit,
            ),
        )
    }

    #[test]
    fn shift_j_and_k_scroll_the_details_one_line_and_stop_at_the_end() {
        let mut app = jobs_overflowing(3);
        let before = unscrolled(&app);
        for want in [1, 2, 3, 3] {
            shift(&mut app, 'J');
            assert_eq!(app.job_scroll, want);
        }
        for want in [2, 1, 0, 0] {
            shift(&mut app, 'K');
            assert_eq!(app.job_scroll, want);
        }
        assert_eq!(unscrolled(&app), before, "only the scroll moves");
    }

    #[test]
    fn k_at_the_top_changes_nothing() {
        let mut app = jobs_overflowing(3);
        let before = unscrolled(&app);
        shift(&mut app, 'K');
        assert_eq!(app.job_scroll, 0);
        assert_eq!(unscrolled(&app), before);
    }

    #[test]
    fn shift_j_and_k_do_nothing_on_other_tabs() {
        for keys in [&['1'][..], &['2'], &['4'], &['5'], &['5', '5']] {
            let mut app = jobs_overflowing(5);
            shift(&mut app, 'J');
            for &key in keys {
                press(&mut app, KeyCode::Char(key));
            }
            let before = unscrolled(&app);
            for ch in "JJKJ".chars() {
                shift(&mut app, ch);
                assert_eq!(app.job_scroll, 1, "{keys:?}");
                assert_eq!(unscrolled(&app), before, "{keys:?}");
            }
            press(&mut app, KeyCode::Char('3'));
            assert_eq!(app.job_scroll, 1, "{keys:?}: kept for Jobs");
        }

        // The post view and an open thread too.
        let mut app = maren_post_view();
        app.fit_job_details(5);
        press(&mut app, KeyCode::Char('j'));
        let before = unscrolled(&app);
        shift(&mut app, 'J');
        shift(&mut app, 'K');
        assert_eq!((app.job_scroll, unscrolled(&app)), (0, before));

        let mut app = App::new();
        app.fit_job_details(5);
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        let before = unscrolled(&app);
        shift(&mut app, 'J');
        assert_eq!((app.job_scroll, unscrolled(&app)), (0, before));
    }

    #[test]
    fn the_first_k_after_overscrolling_moves_the_text() {
        let mut app = jobs_overflowing(4);
        for _ in 0..14 {
            shift(&mut app, 'J');
        }
        assert_eq!(app.job_scroll, 4, "J stops at the end");
        shift(&mut app, 'K');
        assert_eq!(app.job_scroll, 3, "one line up at once");
    }

    #[test]
    fn the_first_k_after_the_screen_grows_moves_the_text() {
        let mut app = jobs_overflowing(6);
        for _ in 0..8 {
            shift(&mut app, 'J');
        }
        assert_eq!(app.job_scroll, 6);
        // The terminal grows: only two lines are hidden now.
        app.fit_job_details(2);
        assert_eq!(app.job_scroll, 2, "pulled back to the new end");
        shift(&mut app, 'K');
        assert_eq!(app.job_scroll, 1);
        shift(&mut app, 'J');
        shift(&mut app, 'J');
        assert_eq!(app.job_scroll, 2);

        // Big enough for everything: back to the top, and J does nothing.
        app.fit_job_details(0);
        assert_eq!(app.job_scroll, 0);
        shift(&mut app, 'J');
        assert_eq!(app.job_scroll, 0);

        // Shrinking keeps the line the card starts on.
        let mut app = jobs_overflowing(3);
        shift(&mut app, 'J');
        app.fit_job_details(9);
        assert_eq!(app.job_scroll, 1);
    }

    #[test]
    fn moving_through_the_jobs_starts_each_at_the_top() {
        for (key, start) in [
            (KeyCode::Char('j'), 0),
            (KeyCode::Down, 0),
            (KeyCode::Char('k'), 2),
            (KeyCode::Up, 2),
        ] {
            let mut app = jobs_overflowing(5);
            while app.job_sel < start {
                press(&mut app, KeyCode::Char('j'));
            }
            shift(&mut app, 'J');
            shift(&mut app, 'J');
            press(&mut app, key);
            assert_ne!(app.job_sel, start, "{key:?}");
            assert_eq!(app.job_scroll, 0, "{key:?}");
        }

        // `j` on the last job and `k` on the first don't change `job_sel`, so
        // they keep the scroll.
        let mut app = jobs_overflowing(5);
        shift(&mut app, 'J');
        press(&mut app, KeyCode::Char('k'));
        assert_eq!((app.job_sel, app.job_scroll), (0, 1));
        while app.job_sel + 1 < app.jobs.len() {
            press(&mut app, KeyCode::Char('j'));
        }
        shift(&mut app, 'J');
        press(&mut app, KeyCode::Char('j'));
        assert_eq!((app.job_sel, app.job_scroll), (app.jobs.len() - 1, 1));
    }

    #[test]
    fn a_search_jump_to_a_job_starts_at_the_top() {
        // From another job on Jobs: `lisbon` is the Senior Rust Engineer.
        let mut app = jobs_overflowing(5);
        press(&mut app, KeyCode::Char('j'));
        shift(&mut app, 'J');
        jump(&mut app, "lisbon", 0);
        assert_eq!((app.tab, app.job_sel, app.job_scroll), (Tab::Jobs, 0, 0));

        // From the same job, and from another tab.
        let mut app = jobs_overflowing(5);
        shift(&mut app, 'J');
        jump(&mut app, "lisbon", 0);
        assert_eq!((app.job_sel, app.job_scroll), (0, 0));

        let mut app = jobs_overflowing(5);
        shift(&mut app, 'J');
        press(&mut app, KeyCode::Char('1'));
        jump(&mut app, "lisbon", 0);
        assert_eq!((app.tab, app.job_sel, app.job_scroll), (Tab::Jobs, 0, 0));

        // A jump anywhere else leaves the Jobs scroll alone.
        let mut app = jobs_overflowing(5);
        shift(&mut app, 'J');
        jump(&mut app, "typo", 0);
        assert_eq!((app.tab, app.job_scroll), (Tab::Home, 1));
    }

    #[test]
    fn the_scroll_survives_tabs_search_saving_and_applying() {
        let mut app = jobs_overflowing(5);
        shift(&mut app, 'J');
        shift(&mut app, 'J');

        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('3'));
        assert_eq!((app.job_sel, app.job_scroll), (0, 2), "3 then 1 then 3");
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::BackTab);
        assert_eq!(app.job_scroll, 2, "Tab then BackTab");

        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "rust");
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.tab, app.job_scroll), (Tab::Jobs, 2), "/ then Esc");

        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job unsaved"));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job saved"));
        press(&mut app, KeyCode::Char('e'));
        assert_eq!(app.status, Some("Application sent"));
        press(&mut app, KeyCode::Char('e'));
        assert_eq!(app.status, Some("Already applied"));
        assert_eq!((app.job_sel, app.job_scroll), (0, 2), "s and e");
        shift(&mut app, 'K');
        assert_eq!(app.job_scroll, 1, "and K still moves it");
    }

    #[test]
    fn shift_j_and_k_are_typed_in_every_text_box() {
        // Each box opened with the Jobs details scrolled one line.
        let scrolled = || {
            let mut app = jobs_overflowing(5);
            shift(&mut app, 'J');
            app
        };
        let type_jk = |app: &mut App| {
            shift(app, 'J');
            shift(app, 'K');
            assert_eq!(app.job_scroll, 1);
        };

        for tab in ['1', '2', '3', '4', '5'] {
            let mut app = scrolled();
            press(&mut app, KeyCode::Char(tab));
            press(&mut app, KeyCode::Char('/'));
            let before = snapshot(&app);
            type_jk(&mut app);
            assert_eq!(query(&app), Some("JK"), "search on {tab}");
            assert_eq!(snapshot(&app), before, "search on {tab}");
        }

        let mut app = scrolled();
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('p'));
        type_jk(&mut app);
        assert_eq!((app.draft.text(), app.mode), ("JK", Mode::Composer));

        let mut app = scrolled();
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('c'));
        type_jk(&mut app);
        assert_eq!(app.comment_draft.text(), "JK");
        assert_eq!(app.mode, Mode::CommentBox { comment: 0 });

        for keys in [&[][..], &[KeyCode::Enter]] {
            let mut app = scrolled();
            press(&mut app, KeyCode::Char('1'));
            for &key in keys {
                press(&mut app, key);
            }
            press(&mut app, KeyCode::Char('s'));
            type_jk(&mut app);
            assert_eq!(filter(&app), Some("JK"), "picker after {keys:?}");
        }

        let mut app = scrolled();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_jk(&mut app);
        assert_eq!((app.reply.text(), app.mode), ("JK", Mode::Reply));
    }

    /// The author of the post behind each feed card, `+` marking a repost.
    fn feed_authors(app: &App) -> Vec<String> {
        app.feed
            .iter()
            .map(|card| {
                let author = app.post(card.post).expect("every card has its post").author;
                format!("{}{author}", if card.repost { "+" } else { "" })
            })
            .collect()
    }

    /// Each post's reactions, your reaction and its comment count.
    type PostStates = Vec<(u32, Option<Reaction>, usize)>;

    /// Everything that `r` must leave alone when it does nothing.
    fn unreposted(app: &App) -> (Snapshot, Vec<Card>, PostStates) {
        (
            snapshot(app),
            app.feed.clone(),
            app.posts
                .iter()
                .map(|p| (p.reactions, p.reaction, p.comments.len()))
                .collect(),
        )
    }

    fn select_card(app: &mut App, author: &str, repost: bool) {
        let i = app
            .feed
            .iter()
            .position(|c| c.repost == repost && app.post(c.post).map(|p| p.author) == Some(author))
            .unwrap_or_else(|| panic!("{author} is in the feed: {:?}", feed_authors(app)));
        while app.post_sel > i {
            press(app, KeyCode::Char('k'));
        }
        while app.post_sel < i {
            press(app, KeyCode::Char('j'));
        }
    }

    /// What keeps `feed` and `posts` in step: every post has exactly one card
    /// of its own, those cards come in `posts` order, and every repost card
    /// names a post in `posts`, at most one repost card per post.
    fn assert_feed_matches_posts(app: &App) {
        let own: Vec<PostId> = app
            .feed
            .iter()
            .filter(|c| !c.repost)
            .map(|c| c.post)
            .collect();
        let ids: Vec<PostId> = app.posts.iter().map(|p| p.id).collect();
        assert_eq!(own, ids, "one own card per post, in order");
        let mut reposts: Vec<PostId> = Vec::new();
        for card in app.feed.iter().filter(|c| c.repost) {
            assert!(ids.contains(&card.post), "{card:?} names a post");
            assert!(!reposts.contains(&card.post), "{card:?} is the only repost");
            reposts.push(card.post);
        }
    }

    #[test]
    fn post_ids_are_unique() {
        let unique = |app: &App| {
            let ids: Vec<PostId> = app.posts.iter().map(|p| p.id).collect();
            for (i, id) in ids.iter().enumerate() {
                assert!(!ids[..i].contains(id), "{id:?} twice in {ids:?}");
            }
            ids.len()
        };
        let mut app = App::new();
        assert_eq!(unique(&app), 9);
        for body in ["hello", "hello again"] {
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, body);
            press(&mut app, KeyCode::Enter);
            assert_eq!(app.status, Some("Post published"));
        }
        assert_eq!(unique(&app), 11);
        assert_eq!(app.posts[0].body, "hello again");
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn r_reposts_to_the_top_and_keeps_the_selection_in_the_feed() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        let posts = app.posts.len();
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Reposted"));
        assert_eq!(
            app.feed[0],
            Card {
                post: app.posts[1].id,
                repost: true
            }
        );
        assert_eq!(
            &feed_authors(&app)[..3],
            [
                "+Tobias Ferreira-Lund",
                "Maren Holt",
                "Tobias Ferreira-Lund"
            ]
        );
        // The same post, one card lower, and still its own card.
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 2));
        assert!(!app.feed[app.post_sel].repost);
        assert_eq!(
            app.selected_post().map(|p| p.author),
            Some("Tobias Ferreira-Lund")
        );
        assert_eq!(app.posts.len(), posts, "a repost is not a new post");
        assert!(app.reposted(app.posts[1].id));
        assert!(!app.reposted(app.posts[0].id));
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn r_in_the_post_view_keeps_the_post_and_comment() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Reposted"));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        assert_eq!(app.post_sel, 1);
        assert_eq!(app.selected_post().map(|p| p.author), Some("Maren Holt"));
        assert_eq!(&feed_authors(&app)[..2], ["+Maren Holt", "Maren Holt"]);
        // `k` carries on from the same comment, and Esc lands on the original.
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 1));
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn r_does_nothing_on_other_tabs() {
        for tab in ['2', '3', '4', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            let before = unreposted(&app);
            let jobs: Vec<(bool, bool)> = app.jobs.iter().map(|j| (j.saved, j.applied)).collect();
            let people = (app.invitations.len(), app.profile.connections);
            press(&mut app, KeyCode::Char('r'));
            assert_eq!(unreposted(&app), before, "r on {tab}");
            assert_eq!(app.status, None, "r on {tab}");
            assert_eq!(
                app.jobs
                    .iter()
                    .map(|j| (j.saved, j.applied))
                    .collect::<Vec<_>>(),
                jobs
            );
            assert_eq!((app.invitations.len(), app.profile.connections), people);
            assert_eq!(app.job_scroll, 0);
            assert_feed_matches_posts(&app);
        }
    }

    #[test]
    fn a_post_is_reposted_once() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('r'));
        let before = unreposted(&app);
        // Again on the original.
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Already reposted"));
        assert_eq!(unreposted(&app), before);
        // On the repost, which stands for the original.
        press(&mut app, KeyCode::Char('k'));
        let before = unreposted(&app);
        assert_eq!(app.post_sel, 0);
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Already reposted"));
        assert_eq!(unreposted(&app), before);
        // And from the repost's post view.
        press(&mut app, KeyCode::Enter);
        let before = unreposted(&app);
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Already reposted"));
        assert_eq!(unreposted(&app), before);
        assert_eq!(app.feed.iter().filter(|c| c.repost).count(), 1);
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn your_own_post_can_be_reposted() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "hello");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Reposted"));
        assert_eq!(
            &feed_authors(&app)[..3],
            ["+Jordan Vale", "Jordan Vale", "Maren Holt"]
        );
        assert_eq!(app.post_sel, 1);
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn likes_and_comments_from_a_repost_change_the_original() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Char('k'));
        assert!(app.feed[app.post_sel].repost);

        press(&mut app, KeyCode::Char('l'));
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Like))
        );
        // Unliking from the original undoes it.
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('l'));
        assert_eq!((app.posts[0].reactions, app.posts[0].reaction), (342, None));
        press(&mut app, KeyCode::Char('l'));
        press(&mut app, KeyCode::Char('k'));

        // Comment from the repost's post view.
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "From the repost");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Comment posted"));
        assert_eq!(app.posts[0].comments.len(), 4);
        assert_eq!(app.posts[0].comments[3].body, "From the repost");
        assert_eq!(app.mode, Mode::PostDetail { comment: 3 });
        assert_eq!(app.selected_post().map(|p| p.comments.len()), Some(4));
        // The original's post view has it too.
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            (app.mode, app.post_sel),
            (Mode::Browse, 0),
            "back on the repost"
        );
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.selected_post().map(|p| p.comments.len()), Some(4));
        press(&mut app, KeyCode::Esc);

        // Delete it from the repost's post view.
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Enter);
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert_eq!(app.posts[0].comments.len(), 3);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        // Nothing else moved: still one repost, still liked.
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Like))
        );
        assert_eq!(&feed_authors(&app)[..2], ["+Maren Holt", "Maren Holt"]);
        assert_eq!(
            app.posts
                .iter()
                .skip(1)
                .map(|p| p.comments.len())
                .collect::<Vec<_>>(),
            App::new()
                .posts
                .iter()
                .skip(1)
                .map(|p| p.comments.len())
                .collect::<Vec<_>>()
        );
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn reposts_keep_their_original_when_cards_go_in_above() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "hello");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.post_sel, 0);
        assert_feed_matches_posts(&app);
        select_card(&mut app, "Lucia Brandt", false);
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.status, Some("Reposted"));
        assert_eq!(app.selected_post().map(|p| p.author), Some("Lucia Brandt"));
        assert!(!app.feed[app.post_sel].repost);
        assert_eq!(
            feed_authors(&app),
            [
                "+Lucia Brandt",
                "Jordan Vale",
                "+Maren Holt",
                "Maren Holt",
                "Tobias Ferreira-Lund",
                "Ines Okonkwo",
                "Casey Lindqvist",
                "Ravi Tenorio",
                "Hana Sorensen",
                "Felix Abernathy",
                "Lucia Brandt",
                "Wendell Achterberg",
            ]
        );
        // Each repost is the very post, not one at the index it once had.
        let id = |author: &str| app.posts.iter().find(|p| p.author == author).map(|p| p.id);
        assert_eq!(Some(app.feed[0].post), id("Lucia Brandt"));
        assert_eq!(Some(app.feed[2].post), id("Maren Holt"));
        assert!(app.reposted(app.feed[3].post) && !app.reposted(app.feed[1].post));
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn search_finds_a_reposted_post_once_and_lands_on_the_original() {
        let mut app = App::new();
        select_card(&mut app, "Felix Abernathy", false);
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.post_sel, 7);
        // The original is post 6 still, its card 7.
        assert_eq!(
            app.search_hits("typo"),
            [
                SearchHit::Post(6),
                SearchHit::Comment {
                    post: 6,
                    comment: 0
                },
                SearchHit::Conversation {
                    chat: 3,
                    message: Some(2)
                },
            ]
        );
        assert_eq!(
            named_hits(&app, "typo"),
            named(&[
                ("post", "Felix Abernathy"),
                ("comment", "Maren Holt on Felix Abernathy"),
                ("conversation", "Felix Abernathy"),
            ])
        );

        // From the top of the feed, the post jump lands on the original card.
        select_card(&mut app, "Maren Holt", false);
        jump(&mut app, "typo", 0);
        assert_eq!(
            (app.tab, app.mode, app.post_sel),
            (Tab::Home, Mode::Browse, 7)
        );
        assert!(!app.feed[7].repost);
        assert_eq!(
            app.selected_post().map(|p| p.author),
            Some("Felix Abernathy")
        );

        // So does the comment jump, from the repost's post view.
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('1'));
        select_card(&mut app, "Felix Abernathy", true);
        press(&mut app, KeyCode::Enter);
        jump(&mut app, "typo", 1);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        assert_eq!(app.post_sel, 7);
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 7));
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn s_on_a_repost_sends_the_original() {
        let send_to_felix = |app: &mut App| {
            press(app, KeyCode::Char('s'));
            type_str(app, "felix");
            press(app, KeyCode::Enter);
            assert_eq!(app.status, Some("Post sent"));
            app.conversations[3]
                .messages
                .last()
                .expect("sent")
                .body
                .clone()
        };
        let mut app = App::new();
        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Char('k'));
        assert!(app.feed[app.post_sel].repost);
        assert_eq!(send_to_felix(&mut app), MAREN_SHARED);
        assert_eq!(app.post_sel, 0, "back on the repost");
        // From the repost's post view too, and the same as from the original.
        press(&mut app, KeyCode::Enter);
        assert_eq!(send_to_felix(&mut app), MAREN_SHARED);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(send_to_felix(&mut app), MAREN_SHARED);
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn r_is_typed_in_every_text_box() {
        let reposted = |app: &App| app.feed.iter().any(|c| c.repost);

        for tab in ['1', '2', '3', '4', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            press(&mut app, KeyCode::Char('/'));
            let before = unreposted(&app);
            press(&mut app, KeyCode::Char('r'));
            assert_eq!(query(&app), Some("r"), "search on {tab}");
            assert_eq!(unreposted(&app), before, "search on {tab}");
            assert_eq!(app.status, None);
            assert_feed_matches_posts(&app);
        }
        // Over the post view too.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('/'));
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(query(&app), Some("r"));
        assert!(!reposted(&app));
        assert_feed_matches_posts(&app);

        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        press(&mut app, KeyCode::Char('r'));
        assert_eq!((app.draft.text(), app.mode), ("r", Mode::Composer));
        assert!(!reposted(&app));
        assert_feed_matches_posts(&app);

        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        press(&mut app, KeyCode::Char('r'));
        assert_eq!(app.comment_draft.text(), "r");
        assert_eq!(app.mode, Mode::CommentBox { comment: 0 });
        assert!(!reposted(&app));
        assert_feed_matches_posts(&app);

        for keys in [&[][..], &[KeyCode::Enter]] {
            let mut app = App::new();
            for &key in keys {
                press(&mut app, key);
            }
            press(&mut app, KeyCode::Char('s'));
            press(&mut app, KeyCode::Char('r'));
            assert_eq!(filter(&app), Some("r"), "picker after {keys:?}");
            assert!(!reposted(&app));
            assert_feed_matches_posts(&app);
            assert_eq!(app.status, None);
            assert_feed_matches_posts(&app);
        }

        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        assert_eq!((app.reply.text(), app.mode), ("r", Mode::Reply));
        assert!(!reposted(&app));
        assert_feed_matches_posts(&app);
    }

    // ------------------------------------------------------------ Profiles

    /// Whose profile is open, if any.
    fn viewing(app: &App) -> Option<&'static str> {
        app.profile_page.map(|p| p.name)
    }

    /// Everything a profile must not touch underneath, besides `snapshot`:
    /// the feed, every post's reactions, like state and comments, jobs,
    /// invitations, suggestions, connections, conversations and drafts.
    type World = (
        Snapshot,
        Vec<Card>,
        Vec<(u32, Option<Reaction>, usize)>,
        Vec<(bool, bool)>,
        Vec<&'static str>,
        Vec<bool>,
        u32,
        Vec<(bool, usize)>,
        [TextField; 3],
    );

    fn world(app: &App) -> World {
        (
            snapshot(app),
            app.feed.clone(),
            app.posts
                .iter()
                .map(|p| (p.reactions, p.reaction, p.comments.len()))
                .collect(),
            app.jobs.iter().map(|j| (j.saved, j.applied)).collect(),
            app.invitations.iter().map(|p| p.name).collect(),
            app.suggestions.iter().map(|s| s.pending).collect(),
            app.profile.connections,
            app.conversations
                .iter()
                .map(|c| (c.unread, c.messages.len()))
                .collect(),
            [
                app.draft.clone(),
                app.reply.clone(),
                app.comment_draft.clone(),
            ],
        )
    }

    /// Opens My Network with row `row` selected, then the profile with `v`.
    fn network_profile(row: usize) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..row {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('v'));
        app
    }

    #[test]
    fn v_opens_the_profile_under_the_selection_everywhere() {
        // Home feed: the selected post's author, with nothing else changed.
        let mut app = App::new();
        let before = world(&app);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Maren Holt"));
        assert_eq!(app.profile_page.map(|p| p.post), Some(0));
        assert_eq!(world(&app), before, "the profile sits on top");
        assert!(app.status.is_none());

        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Tobias Ferreira-Lund"));

        // The post view: the post's author, whichever comment is selected.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        let before = world(&app);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Maren Holt"));
        assert_eq!(world(&app), before);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });

        // My Network: invitations and suggestions, with `v` and with Enter.
        for (row, name) in [
            (0, "Noor Haddad"),
            (2, "Yuki Tanabe"),
            (3, "Amara Lindgren"),
            (6, "Mateo Achebe"),
        ] {
            let app = network_profile(row);
            assert_eq!(viewing(&app), Some(name), "v on row {row}");
            assert_eq!(app.network_sel, row);

            let mut app = App::new();
            press(&mut app, KeyCode::Char('2'));
            for _ in 0..row {
                press(&mut app, KeyCode::Char('j'));
            }
            let before = world(&app);
            press(&mut app, KeyCode::Enter);
            assert_eq!(viewing(&app), Some(name), "Enter on row {row}");
            assert_eq!(world(&app), before);
        }

        // Messaging: the selected conversation's person, not the open one.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        let before = world(&app);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Ines Okonkwo"));
        assert_eq!(world(&app), before, "nothing is opened or marked read");
        assert_eq!(app.open_chat, Some(0));

        // Jobs and Notifications: nothing.
        for tab in ['3', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            let before = world(&app);
            press(&mut app, KeyCode::Char('v'));
            assert_eq!(viewing(&app), None, "tab {tab}");
            assert_eq!(world(&app), before, "tab {tab}");
            assert!(app.status.is_none());
        }
    }

    #[test]
    fn v_on_a_repost_card_opens_the_originals_author() {
        let mut app = App::new();
        select_card(&mut app, "Tobias Ferreira-Lund", false);
        press(&mut app, KeyCode::Char('r'));
        select_card(&mut app, "Tobias Ferreira-Lund", true);
        assert_eq!(app.post_sel, 0);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Tobias Ferreira-Lund"));
        assert_eq!(app.post_sel, 0, "still on the repost card");

        // And from the repost's post view.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Tobias Ferreira-Lund"));

        // A repost of your own post opens your profile.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "hello");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('r'));
        assert!(app.feed[0].repost);
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Jordan Vale"));
        assert_feed_matches_posts(&app);
    }

    #[test]
    fn esc_returns_to_exactly_where_the_profile_was_opened() {
        let mut thread = App::new();
        press(&mut thread, KeyCode::Char('4'));
        press(&mut thread, KeyCode::Char('j'));
        press(&mut thread, KeyCode::Enter);
        press(&mut thread, KeyCode::Esc);
        let mut reposted = App::new();
        press(&mut reposted, KeyCode::Char('r'));
        press(&mut reposted, KeyCode::Char('k'));
        let mut detail = maren_post_view();
        press(&mut detail, KeyCode::Char('j'));
        press(&mut detail, KeyCode::Char('j'));
        let mut feed = App::new();
        for _ in 0..3 {
            press(&mut feed, KeyCode::Char('j'));
        }
        for (name, mut app) in [
            ("feed", feed),
            ("post view", detail),
            ("repost", reposted),
            ("network", network_profile(4)),
            ("messaging", thread),
        ] {
            if app.profile_page.is_some() {
                press(&mut app, KeyCode::Esc);
            }
            let before = world(&app);
            press(&mut app, KeyCode::Char('v'));
            assert!(app.profile_page.is_some(), "{name}");
            // Moving through Activity, an unknown key and a search opened and
            // closed again change nothing underneath.
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('k'));
            press(&mut app, KeyCode::Char('z'));
            press(&mut app, KeyCode::Char('/'));
            type_str(&mut app, "bright");
            press(&mut app, KeyCode::Esc);
            assert!(app.search.is_none(), "{name}");
            assert!(app.profile_page.is_some(), "{name}: back to the profile");
            press(&mut app, KeyCode::Esc);
            assert_eq!(viewing(&app), None, "{name}");
            assert_eq!(world(&app), before, "{name}");
            assert!(!app.should_quit, "{name}");
        }
    }

    #[test]
    fn keys_on_a_profile_dont_act_on_the_tab_below() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('v'));
        let before = world(&app);
        for code in [
            KeyCode::Char('l'),
            KeyCode::Char('r'),
            KeyCode::Char('s'),
            KeyCode::Char('p'),
            KeyCode::Char('c'),
            KeyCode::Char('a'),
            KeyCode::Char('e'),
            KeyCode::Char('v'),
            KeyCode::Char('J'),
            KeyCode::Char('K'),
            KeyCode::Backspace,
        ] {
            // (`x` asks to remove her: see `x_on_a_connections_profile_asks_first`.)
            press(&mut app, code);
            assert_eq!(world(&app), before, "{code:?}");
            assert_eq!(viewing(&app), Some("Maren Holt"), "{code:?}");
            assert!(app.send.is_none() && app.status.is_none(), "{code:?}");
        }

        // Ctrl-C quits from a profile, and so does q.
        let mut app = network_profile(0);
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
        let mut app = network_profile(0);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn switching_tabs_closes_the_profile() {
        for (code, tab) in [
            (KeyCode::Char('1'), Tab::Home),
            (KeyCode::Char('2'), Tab::Network),
            (KeyCode::Char('3'), Tab::Jobs),
            (KeyCode::Char('4'), Tab::Messaging),
            (KeyCode::Char('5'), Tab::Notifications),
            (KeyCode::Tab, Tab::Network),
            (KeyCode::BackTab, Tab::Notifications),
        ] {
            let mut app = maren_post_view();
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('v'));
            press(&mut app, code);
            assert_eq!(viewing(&app), None, "{code:?}");
            assert_eq!((app.tab, app.mode), (tab, Mode::Browse), "{code:?}");
            assert_eq!(app.post_sel, 0, "{code:?}");
            // Coming back to Home shows the feed on the same post.
            press(&mut app, KeyCode::Char('1'));
            assert_eq!((app.mode, app.post_sel), (Mode::Browse, 0), "{code:?}");
            assert_eq!(viewing(&app), None, "{code:?}");
        }

        // A search jump from a profile goes where it points and closes it.
        let mut app = network_profile(0);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "lisbon");
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.tab, app.job_sel), (Tab::Jobs, 0));
        assert_eq!(viewing(&app), None);
    }

    #[test]
    fn accepting_on_a_profile_makes_them_first_degree() {
        let mut app = network_profile(1);
        assert_eq!(viewing(&app), Some("Baptiste Moreau"));
        assert_eq!(app.degree("Baptiste Moreau"), Some(Degree::Second));
        assert_eq!(
            app.profile_action("Baptiste Moreau"),
            Some(ProfileAction::Invitation(1))
        );
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.status, Some("Invitation accepted"));
        assert_eq!(app.profile.connections, 313);
        assert_eq!(app.badge(Tab::Network), 2);
        assert_eq!(viewing(&app), Some("Baptiste Moreau"), "the profile stays");
        assert_eq!(app.degree("Baptiste Moreau"), Some(Degree::First));
        assert_eq!(
            app.profile_action("Baptiste Moreau"),
            Some(ProfileAction::NewMessage)
        );

        // No longer an invitation: a and c do nothing, without a toast. (x,
        // on a connection, asks to remove him: see
        // `an_invitation_accepted_then_removed_is_a_suggestion`.)
        let after = world(&app);
        for ch in ['a', 'c'] {
            press(&mut app, KeyCode::Char(ch));
            assert_eq!(world(&app), after, "{ch}");
            assert!(app.status.is_none(), "{ch}");
            assert_eq!(viewing(&app), Some("Baptiste Moreau"));
        }
        assert_eq!(app.confirm, None);

        // The same as `a` on the row in My Network, selection included.
        press(&mut app, KeyCode::Esc);
        let mut by_hand = App::new();
        press(&mut by_hand, KeyCode::Char('2'));
        press(&mut by_hand, KeyCode::Char('j'));
        press(&mut by_hand, KeyCode::Char('a'));
        by_hand.status = None;
        assert_eq!(world(&app), world(&by_hand));
        assert_eq!(app.network_item(), Some(NetworkItem::Invitation(1)));
        assert_eq!(app.invitations[1].name, "Yuki Tanabe");
    }

    #[test]
    fn ignoring_on_a_profile_leaves_them_second_degree() {
        let mut app = network_profile(0);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Invitation ignored"));
        assert_eq!(app.profile.connections, 312);
        assert_eq!(app.badge(Tab::Network), 2);
        assert_eq!(viewing(&app), Some("Noor Haddad"));
        assert_eq!(app.degree("Noor Haddad"), Some(Degree::Second));
        assert_eq!(app.profile_action("Noor Haddad"), None);
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.profile.connections, 312, "nothing left to accept");
        assert!(app.status.is_none());
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.tab, app.mode), (Tab::Network, Mode::Browse));
        assert_eq!(app.network_item(), Some(NetworkItem::Invitation(0)));
        assert_eq!(app.invitations[0].name, "Baptiste Moreau");
    }

    #[test]
    fn removing_the_last_row_from_a_profile_clamps_the_selection() {
        // As on the list: with no suggestions, the cursor moves up.
        for key in ['a', 'x'] {
            let mut app = App::new();
            app.suggestions.clear();
            press(&mut app, KeyCode::Char('2'));
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('j'));
            press(&mut app, KeyCode::Char('v'));
            assert_eq!(viewing(&app), Some("Yuki Tanabe"));
            press(&mut app, KeyCode::Char(key));
            assert_eq!(app.network_sel, 1, "{key}: clamped at once");
            press(&mut app, KeyCode::Esc);
            assert_eq!(
                app.network_item(),
                Some(NetworkItem::Invitation(1)),
                "{key}"
            );

            let mut by_hand = App::new();
            by_hand.suggestions.clear();
            press(&mut by_hand, KeyCode::Char('2'));
            press(&mut by_hand, KeyCode::Char('j'));
            press(&mut by_hand, KeyCode::Char('j'));
            press(&mut by_hand, KeyCode::Char(key));
            by_hand.status = None;
            assert_eq!(world(&app), world(&by_hand), "{key}");
        }

        // With suggestions after it, the first suggestion slides under it.
        let mut app = network_profile(2);
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(0)));
    }

    #[test]
    fn c_on_a_suggestions_profile_connects_and_withdraws() {
        let mut app = network_profile(3);
        assert_eq!(viewing(&app), Some("Amara Lindgren"));
        assert_eq!(
            app.profile_action("Amara Lindgren"),
            Some(ProfileAction::Suggestion(0))
        );
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Invitation sent"));
        assert!(app.suggestions[0].pending);
        assert_eq!(viewing(&app), Some("Amara Lindgren"));
        assert_eq!(app.degree("Amara Lindgren"), Some(Degree::Second));
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Invitation withdrawn"));
        assert!(!app.suggestions[0].pending);

        // a and x on a suggestion, and c on an invitation, do nothing.
        let before = world(&app);
        for ch in ['a', 'x', 'm'] {
            press(&mut app, KeyCode::Char(ch));
            assert_eq!(world(&app), before, "{ch}");
            assert!(app.status.is_none(), "{ch}");
        }
        let mut app = network_profile(0);
        let before = world(&app);
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(world(&app), before);
        assert!(app.status.is_none());

        // On a connection's profile a and c do nothing, and x only asks
        // first (the confirm), changing nothing yet.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('v'));
        let before = world(&app);
        for ch in ['a', 'c', 'x'] {
            press(&mut app, KeyCode::Char(ch));
            assert_eq!(world(&app), before, "{ch}");
            assert!(app.status.is_none(), "{ch}");
            assert_eq!(viewing(&app), Some("Maren Holt"));
        }
        assert_eq!(app.confirm, Some(Confirm::RemoveConnection("Maren Holt")));
    }

    #[test]
    fn m_opens_the_conversation_like_messaging_does() {
        let mut app = App::new();
        app.reply = TextField::from("a stale draft");
        select_card(&mut app, "Ravi Tenorio", false);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(
            app.profile_action("Ravi Tenorio"),
            Some(ProfileAction::Message(1))
        );
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(viewing(&app), None);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!((app.chat_sel, app.open_chat), (1, Some(1)));
        assert!(!app.conversations[1].unread);
        assert_eq!(app.badge(Tab::Messaging), 1);

        let mut by_hand = App::new();
        by_hand.reply = TextField::from("a stale draft");
        select_card(&mut by_hand, "Ravi Tenorio", false);
        press(&mut by_hand, KeyCode::Char('4'));
        press(&mut by_hand, KeyCode::Char('j'));
        press(&mut by_hand, KeyCode::Enter);
        assert_eq!(world(&app), world(&by_hand));

        // From Messaging, on someone else's thread.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!((app.chat_sel, app.open_chat), (3, Some(3)));
        assert_eq!(app.mode, Mode::Reply);

        // Not a connection, so no conversation to open or start: nothing,
        // the profile stays. (A connection without one gets an empty thread;
        // see `m_on_a_connection_without_a_conversation_opens_an_empty_thread`.)
        let (mut app, name) = (network_profile(5), "Saoirse Kimura");
        assert_eq!(viewing(&app), Some(name));
        let before = world(&app);
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(world(&app), before, "{name}");
        assert_eq!(viewing(&app), Some(name));
        assert!(app.status.is_none());
    }

    #[test]
    fn enter_on_activity_opens_the_post_on_its_own_card() {
        // From Messaging: Ines Okonkwo's post, the third in the feed.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.activity("Ines Okonkwo"), [2]);
        press(&mut app, KeyCode::Enter);
        assert_eq!(viewing(&app), None);
        assert_eq!(app.tab, Tab::Home);
        assert_eq!(app.post_sel, 2);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        assert_eq!(app.selected_post().map(|p| p.author), Some("Ines Okonkwo"));
        // Esc goes back to the feed on her post, as from a comment jump.
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 2));

        // The same route as search's comment jump to her post's comment.
        let mut found = App::new();
        press(&mut found, KeyCode::Char('4'));
        press(&mut found, KeyCode::Char('/'));
        type_str(&mut found, "canal view is a strong");
        press(&mut found, KeyCode::Enter);
        let mut via_profile = App::new();
        press(&mut via_profile, KeyCode::Char('4'));
        press(&mut via_profile, KeyCode::Char('j'));
        press(&mut via_profile, KeyCode::Char('j'));
        press(&mut via_profile, KeyCode::Char('v'));
        press(&mut via_profile, KeyCode::Enter);
        assert_eq!(snapshot(&found).0, snapshot(&via_profile).0);
        assert_eq!(found.mode, via_profile.mode);
        assert_eq!(found.post_sel, via_profile.post_sel);

        // From a repost card: its post's own card, not the repost.
        let mut app = App::new();
        select_card(&mut app, "Hana Sorensen", false);
        press(&mut app, KeyCode::Char('r'));
        select_card(&mut app, "Hana Sorensen", true);
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Enter);
        assert!(!app.feed[app.post_sel].repost);
        assert_eq!(app.post_sel, 6);
        assert_eq!(app.selected_post().map(|p| p.author), Some("Hana Sorensen"));
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });

        // Enter with no Activity does nothing.
        let mut app = network_profile(0);
        let before = world(&app);
        press(&mut app, KeyCode::Enter);
        assert_eq!(world(&app), before);
        assert_eq!(viewing(&app), Some("Noor Haddad"));
    }

    #[test]
    fn your_own_profile_lists_your_posts_newest_first() {
        let mut app = App::new();
        for text in ["first post", "second post"] {
            press(&mut app, KeyCode::Char('p'));
            type_str(&mut app, text);
            press(&mut app, KeyCode::Enter);
        }
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some("Jordan Vale"));
        assert_eq!(app.activity("Jordan Vale"), [0, 1]);
        assert_eq!(app.posts[0].body, "second post");
        assert_eq!(app.degree("Jordan Vale"), None);
        assert_eq!(app.profile_action("Jordan Vale"), None);
        assert!(app.member("Jordan Vale").is_none());

        // j and k move through Activity and stop at both ends.
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.profile_page.map(|p| p.post), Some(1));
        press(&mut app, KeyCode::Down);
        assert_eq!(app.profile_page.map(|p| p.post), Some(1));
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Up);
        assert_eq!(app.profile_page.map(|p| p.post), Some(0));
        press(&mut app, KeyCode::Char('j'));

        // a, x, c and m do nothing.
        let before = world(&app);
        for ch in ['a', 'x', 'c', 'm'] {
            press(&mut app, KeyCode::Char(ch));
            assert_eq!(world(&app), before, "{ch}");
            assert!(app.status.is_none(), "{ch}");
        }

        // Enter opens the older post on its own card.
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            (app.post_sel, app.mode),
            (1, Mode::PostDetail { comment: 0 })
        );
        assert_eq!(
            app.selected_post().map(|p| p.body.as_str()),
            Some("first post")
        );

        // Seed authors have one post each; invitations and suggestions none.
        let app = App::new();
        assert_eq!(app.activity("Felix Abernathy"), [6]);
        assert!(app.activity("Noor Haddad").is_empty());
        assert!(app.activity("Jordan Vale").is_empty());
    }

    #[test]
    fn v_and_m_are_typed_in_every_text_box() {
        // The composer.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "vm");
        assert_eq!(app.draft.text(), "vm");
        assert_eq!(viewing(&app), None);

        // The comment box.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "vm");
        assert_eq!(app.comment_draft.text(), "vm");
        assert_eq!(viewing(&app), None);

        // The reply box.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "vm");
        assert_eq!(app.reply.text(), "vm");
        assert_eq!((viewing(&app), app.tab), (None, Tab::Messaging));

        // Search, on every tab, over the post view and over a profile.
        for keys in [
            &[KeyCode::Char('1')][..],
            &[KeyCode::Char('2')],
            &[KeyCode::Char('3')],
            &[KeyCode::Char('4')],
            &[KeyCode::Char('5')],
            &[KeyCode::Enter],
            &[KeyCode::Char('v')],
        ] {
            let mut app = App::new();
            for &k in keys {
                press(&mut app, k);
            }
            let before = world(&app);
            let open = viewing(&app);
            press(&mut app, KeyCode::Char('/'));
            type_str(&mut app, "vm");
            assert_eq!(query(&app), Some("vm"), "{keys:?}");
            assert_eq!(viewing(&app), open, "{keys:?}");
            assert_eq!(world(&app), before, "{keys:?}");
        }

        // The Send picker, from the feed and the post view.
        for mut app in [App::new(), maren_post_view()] {
            press(&mut app, KeyCode::Char('s'));
            let before = world(&app);
            type_str(&mut app, "vm");
            assert_eq!(filter(&app), Some("vm"));
            assert_eq!(viewing(&app), None);
            assert_eq!(world(&app), before);
        }
    }

    /// Every name that appears with a headline, and where.
    fn people_shown(app: &App) -> Vec<(&'static str, &'static str, &'static str)> {
        let mut people = Vec::new();
        for post in &app.posts {
            people.push(("post", post.author, post.headline));
            for c in &post.comments {
                people.push(("comment", c.author, c.headline));
            }
        }
        for p in &app.invitations {
            people.push(("invitation", p.name, p.headline));
        }
        for s in &app.suggestions {
            people.push(("suggestion", s.person.name, s.person.headline));
        }
        for c in &app.conversations {
            people.push(("conversation", c.name, c.headline));
        }
        people
    }

    #[test]
    fn everyone_has_one_profile_with_the_headline_shown_everywhere() {
        let app = App::new();
        let me = app.profile.name;
        for (place, name, headline) in people_shown(&app) {
            if name == me {
                assert_eq!(headline, app.profile.headline, "{place}");
                continue;
            }
            let profiles: Vec<&Member> = app.members.iter().filter(|m| m.name == name).collect();
            assert_eq!(profiles.len(), 1, "{place} {name}: exactly one profile");
            assert_eq!(profiles[0].headline, headline, "{place} {name}");
        }
        // Every profile is someone the app shows, and none is you.
        let shown: Vec<&str> = people_shown(&app).iter().map(|p| p.1).collect();
        for m in &app.members {
            assert!(shown.contains(&m.name), "{}", m.name);
            assert_ne!(m.name, me);
        }
        assert_eq!(app.members.len(), 16);

        for m in &app.members {
            // The current role is the headline, and there's an earlier one.
            let current = &m.experience[0];
            assert_eq!(
                format!("{} at {}", current.title, current.company),
                m.headline,
                "{}",
                m.name
            );
            assert!(current.years.ends_with("present"), "{}", m.name);
            assert!(m.experience.len() >= 2, "{}", m.name);
            assert!(m.location.contains(", "), "{}", m.name);
            assert!(
                m.about.split(". ").count() >= 2,
                "{}: a few sentences",
                m.name
            );
        }

        // Invitations and suggestions agree on mutual counts and aren't
        // connections yet. Everyone who posts or messages you is.
        for p in app
            .invitations
            .iter()
            .chain(app.suggestions.iter().map(|s| &s.person))
        {
            let m = app.member(p.name).expect("has a profile");
            assert_eq!(m.mutual, p.mutual, "{}", p.name);
            assert_eq!(app.degree(p.name), Some(Degree::Second), "{}", p.name);
        }
        for name in app
            .posts
            .iter()
            .map(|p| p.author)
            .chain(app.conversations.iter().map(|c| c.name))
        {
            assert_eq!(app.degree(name), Some(Degree::First), "{name}");
        }
    }

    // ------------------------------------------------------------ Text boxes

    fn edit(field: &mut TextField, code: KeyCode) -> Edit {
        field.on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn at(field: &TextField) -> (&str, usize) {
        (field.text(), field.cursor())
    }

    #[test]
    fn a_text_field_edits_at_the_cursor() {
        let mut f = TextField::default();
        assert_eq!(at(&f), ("", 0));
        for ch in "helo".chars() {
            assert_eq!(edit(&mut f, KeyCode::Char(ch)), Edit::Changed);
        }
        assert_eq!(at(&f), ("helo", 4));
        assert_eq!(edit(&mut f, KeyCode::Left), Edit::Unchanged);
        assert_eq!(edit(&mut f, KeyCode::Char('l')), Edit::Changed);
        assert_eq!(at(&f), ("hello", 4), "typed before the o, cursor past it");
        edit(&mut f, KeyCode::Home);
        for ch in "Oh, ".chars() {
            edit(&mut f, KeyCode::Char(ch));
        }
        assert_eq!(at(&f), ("Oh, hello", 4));
        edit(&mut f, KeyCode::End);
        assert_eq!(at(&f), ("Oh, hello", 9));

        // Backspace and Delete in the middle.
        let mut f = TextField::from("abcdef");
        assert_eq!(at(&f), ("abcdef", 6), "from() puts the cursor at the end");
        edit(&mut f, KeyCode::Home);
        for _ in 0..3 {
            edit(&mut f, KeyCode::Right);
        }
        assert_eq!(edit(&mut f, KeyCode::Backspace), Edit::Changed);
        assert_eq!(at(&f), ("abdef", 2));
        assert_eq!(edit(&mut f, KeyCode::Delete), Edit::Changed);
        assert_eq!(at(&f), ("abef", 2));

        // Nothing to delete or move to past either end.
        edit(&mut f, KeyCode::Home);
        assert_eq!(edit(&mut f, KeyCode::Backspace), Edit::Unchanged);
        assert_eq!(edit(&mut f, KeyCode::Left), Edit::Unchanged);
        assert_eq!(at(&f), ("abef", 0));
        edit(&mut f, KeyCode::End);
        assert_eq!(edit(&mut f, KeyCode::Delete), Edit::Unchanged);
        assert_eq!(edit(&mut f, KeyCode::Right), Edit::Unchanged);
        assert_eq!(at(&f), ("abef", 4));

        // The owner's keys come back untouched.
        for (code, back) in [
            (KeyCode::Enter, Edit::Enter),
            (KeyCode::Esc, Edit::Esc),
            (KeyCode::Up, Edit::Up),
            (KeyCode::Down, Edit::Down),
            (KeyCode::Tab, Edit::Unchanged),
            (KeyCode::BackTab, Edit::Unchanged),
        ] {
            assert_eq!(edit(&mut f, code), back, "{code:?}");
            assert_eq!(at(&f), ("abef", 4), "{code:?}");
        }

        // Ctrl- and Alt-modified keys do nothing, the arrows included.
        edit(&mut f, KeyCode::Left);
        for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for code in [
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Home,
                KeyCode::End,
                KeyCode::Delete,
                KeyCode::Backspace,
                KeyCode::Char('x'),
                KeyCode::Enter,
                KeyCode::Esc,
                KeyCode::Up,
            ] {
                assert_eq!(
                    f.on_key(KeyEvent::new(code, modifiers)),
                    Edit::Unchanged,
                    "{modifiers:?} {code:?}"
                );
                assert_eq!(at(&f), ("abef", 3), "{modifiers:?} {code:?}");
            }
        }
        // Shift is fine.
        f.on_key(KeyEvent::new(KeyCode::Char('X'), KeyModifiers::SHIFT));
        assert_eq!(at(&f), ("abeXf", 4));
    }

    #[test]
    fn a_double_width_character_is_one_step() {
        let mut f = TextField::from("a日b");
        edit(&mut f, KeyCode::Home);
        edit(&mut f, KeyCode::Right);
        assert_eq!(at(&f), ("a日b", 1));
        edit(&mut f, KeyCode::Right);
        assert_eq!(at(&f), ("a日b", 4), "over 日 in one step");
        edit(&mut f, KeyCode::Left);
        assert_eq!(at(&f), ("a日b", 1), "and back");
        edit(&mut f, KeyCode::Delete);
        assert_eq!(at(&f), ("ab", 1), "日 deleted whole");
        edit(&mut f, KeyCode::Char('日'));
        assert_eq!(at(&f), ("a日b", 4));
        edit(&mut f, KeyCode::Backspace);
        assert_eq!(at(&f), ("ab", 1), "日 deleted whole");

        // Every key from every cursor position over characters of 1 to 4
        // bytes keeps the cursor on a `char` boundary, without panicking.
        let text = "日a本é語b\u{1D11E}";
        let chars = text.chars().count();
        for start in 0..=chars {
            for code in [
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Home,
                KeyCode::End,
                KeyCode::Backspace,
                KeyCode::Delete,
                KeyCode::Char('x'),
                KeyCode::Char('字'),
            ] {
                let mut f = TextField::from(text);
                edit(&mut f, KeyCode::Home);
                for _ in 0..start {
                    edit(&mut f, KeyCode::Right);
                }
                assert_eq!(f.text()[..f.cursor()].chars().count(), start);
                edit(&mut f, code);
                assert!(
                    f.cursor() <= f.text().len() && f.text().is_char_boundary(f.cursor()),
                    "{code:?} from {start}: {} in {:?}",
                    f.cursor(),
                    f.text()
                );
            }
        }
    }

    fn draft_of(app: &App) -> &TextField {
        &app.draft
    }

    fn comment_draft_of(app: &App) -> &TextField {
        &app.comment_draft
    }

    fn reply_of(app: &App) -> &TextField {
        &app.reply
    }

    fn query_of(app: &App) -> &TextField {
        &app.search.as_ref().expect("search is open").query
    }

    fn filter_of(app: &App) -> &TextField {
        &app.send.as_ref().expect("the picker is open").query
    }

    /// The five text boxes, each just opened on the seed: its name, the app,
    /// how to read its field, and whether `↑`/`↓` move a list under it.
    type TextBox = (&'static str, App, fn(&App) -> &TextField, bool);

    fn text_boxes() -> Vec<TextBox> {
        let open = |keys: &[KeyCode]| {
            let mut app = App::new();
            for &code in keys {
                press(&mut app, code);
            }
            app
        };
        vec![
            ("composer", open(&[KeyCode::Char('p')]), draft_of, false),
            (
                "comment box",
                open(&[KeyCode::Enter, KeyCode::Char('c')]),
                comment_draft_of,
                false,
            ),
            (
                "reply box",
                open(&[KeyCode::Char('4'), KeyCode::Enter]),
                reply_of,
                false,
            ),
            ("search", open(&[KeyCode::Char('/')]), query_of, true),
            ("send picker", open(&[KeyCode::Char('s')]), filter_of, true),
        ]
    }

    #[test]
    fn every_text_box_moves_the_cursor_and_edits_in_the_middle() {
        for (name, mut app, field, _) in text_boxes() {
            let before = snapshot(&app);
            let mode = app.mode;
            let at = |app: &App| (field(app).text().to_owned(), field(app).cursor());
            let is = |text: &str, cursor: usize| (text.to_owned(), cursor);
            assert_eq!(at(&app), is("", 0), "{name} opens empty");

            // `←` then typing inserts in the middle.
            type_str(&mut app, "helo");
            press(&mut app, KeyCode::Left);
            type_str(&mut app, "l");
            assert_eq!(at(&app), is("hello", 4), "{name}");
            // `Home` then typing inserts at the start, `End` goes back.
            press(&mut app, KeyCode::Home);
            type_str(&mut app, "Oh, ");
            assert_eq!(at(&app), is("Oh, hello", 4), "{name}");
            press(&mut app, KeyCode::End);
            assert_eq!(at(&app), is("Oh, hello", 9), "{name}");

            // `Backspace` and `Delete` in the middle.
            press(&mut app, KeyCode::Home);
            for _ in 0..3 {
                press(&mut app, KeyCode::Right);
            }
            press(&mut app, KeyCode::Backspace);
            assert_eq!(at(&app), is("Oh hello", 2), "{name}: the comma");
            press(&mut app, KeyCode::Delete);
            assert_eq!(at(&app), is("Ohhello", 2), "{name}: the space");

            // At the start, `Backspace` and `←` change nothing; at the end,
            // `Delete` and `→` don't.
            press(&mut app, KeyCode::Home);
            press(&mut app, KeyCode::Backspace);
            press(&mut app, KeyCode::Left);
            assert_eq!(at(&app), is("Ohhello", 0), "{name}");
            press(&mut app, KeyCode::End);
            press(&mut app, KeyCode::Delete);
            press(&mut app, KeyCode::Right);
            assert_eq!(at(&app), is("Ohhello", 7), "{name}");

            // `日` is one step, and deleted whole either way.
            press(&mut app, KeyCode::Home);
            type_str(&mut app, "日");
            assert_eq!(at(&app), is("日Ohhello", 3), "{name}");
            press(&mut app, KeyCode::Left);
            assert_eq!(at(&app), is("日Ohhello", 0), "{name}");
            press(&mut app, KeyCode::Right);
            assert_eq!(at(&app), is("日Ohhello", 3), "{name}");
            press(&mut app, KeyCode::Backspace);
            assert_eq!(at(&app), is("Ohhello", 0), "{name}");
            type_str(&mut app, "日");
            press(&mut app, KeyCode::Home);
            press(&mut app, KeyCode::Delete);
            assert_eq!(at(&app), is("Ohhello", 0), "{name}");

            // Ctrl- and Alt-modified editing keys, `Tab` and `BackTab` do
            // nothing.
            press(&mut app, KeyCode::Right);
            for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
                for code in [
                    KeyCode::Left,
                    KeyCode::Right,
                    KeyCode::Home,
                    KeyCode::End,
                    KeyCode::Delete,
                    KeyCode::Backspace,
                ] {
                    app.on_key(KeyEvent::new(code, modifiers));
                }
            }
            press(&mut app, KeyCode::Tab);
            press(&mut app, KeyCode::BackTab);
            assert_eq!(at(&app), is("Ohhello", 1), "{name}");

            assert_eq!(snapshot(&app), before, "{name}: nothing else moved");
            assert_eq!(app.mode, mode, "{name}");
            assert!(app.status.is_none() && !app.should_quit, "{name}");
        }
    }

    #[test]
    fn up_and_down_do_nothing_in_the_composer_comment_and_reply_boxes() {
        for (name, mut app, field, lists) in text_boxes() {
            if lists {
                continue;
            }
            type_str(&mut app, "abc");
            press(&mut app, KeyCode::Left);
            let before = (snapshot(&app), field(&app).clone());
            press(&mut app, KeyCode::Up);
            press(&mut app, KeyCode::Down);
            assert_eq!((snapshot(&app), field(&app).clone()), before, "{name}");
        }
    }

    #[test]
    fn edits_in_the_middle_are_what_gets_submitted() {
        // The composer publishes the edited draft.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        type_str(&mut app, "Helo world");
        for _ in 0..7 {
            press(&mut app, KeyCode::Left);
        }
        type_str(&mut app, "l");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.posts[0].body, "Hello world");
        assert_eq!(app.posts[0].author, "Jordan Vale");
        assert_eq!(app.status, Some("Post published"));

        // The comment box posts the edited comment.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Grat post ");
        press(&mut app, KeyCode::Home);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        type_str(&mut app, "e");
        press(&mut app, KeyCode::Enter);
        let mine = app.posts[0].comments.last().expect("just posted");
        assert_eq!(mine.body, "Great post", "edited, then trimmed");
        assert_eq!(app.status, Some("Comment posted"));

        // The reply box sends the edited reply.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "See yo there");
        for _ in 0..6 {
            press(&mut app, KeyCode::Left);
        }
        type_str(&mut app, "u");
        press(&mut app, KeyCode::Enter);
        let last = app.conversations[0].messages.last().expect("just sent");
        assert!(last.from_me);
        assert_eq!(last.body, "See you there");

        // Search opens the result of the edited query.
        let mut typed = App::new();
        press(&mut typed, KeyCode::Char('/'));
        type_str(&mut typed, "lisbon");
        let mut edited = App::new();
        press(&mut edited, KeyCode::Char('/'));
        type_str(&mut edited, "lisbn");
        press(&mut edited, KeyCode::Left);
        type_str(&mut edited, "o");
        assert_eq!(query(&edited), Some("lisbon"));
        press(&mut typed, KeyCode::Enter);
        press(&mut edited, KeyCode::Enter);
        assert_eq!(edited.tab, Tab::Jobs);
        assert_eq!(snapshot(&edited), snapshot(&typed));

        // The Send picker sends to the recipient the edited filter selects.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "flix");
        press(&mut app, KeyCode::Home);
        press(&mut app, KeyCode::Right);
        type_str(&mut app, "e");
        assert_eq!(filter(&app), Some("felix"));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        let felix = app
            .conversations
            .iter()
            .find(|c| c.name == "Felix Abernathy")
            .expect("Felix is in the seed");
        let last = felix.messages.last().expect("just sent");
        assert!(last.body.starts_with("Shared a post by Maren Holt: "));
    }

    #[test]
    fn only_a_real_change_to_the_query_selects_the_first_result_again() {
        let boxes = [
            ('/', "bright", selected_hit as fn(&App) -> usize),
            ('s', "o", selected_recipient),
        ];
        for (open, text, selected) in boxes {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(open));
            type_str(&mut app, text);
            press(&mut app, KeyCode::Down);
            press(&mut app, KeyCode::Down);
            assert_eq!(selected(&app), 2, "{text}");

            // Moving the cursor, and deleting nothing, keep the selection.
            for code in [
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Home,
                KeyCode::Backspace,
                KeyCode::Left,
                KeyCode::End,
                KeyCode::Delete,
                KeyCode::Right,
            ] {
                press(&mut app, code);
                assert_eq!(selected(&app), 2, "{text}: {code:?}");
            }

            // An edit in the middle selects the first result again.
            press(&mut app, KeyCode::Left);
            type_str(&mut app, "x");
            assert_eq!(selected(&app), 0, "{text}: typed in the middle");
            press(&mut app, KeyCode::Backspace);
            assert_eq!(selected(&app), 0);
            press(&mut app, KeyCode::Down);
            press(&mut app, KeyCode::Down);
            assert_eq!(selected(&app), 2);
            press(&mut app, KeyCode::Home);
            press(&mut app, KeyCode::Delete);
            assert_eq!(selected(&app), 0, "{text}: deleted at the start");
            press(&mut app, KeyCode::Down);
            press(&mut app, KeyCode::Backspace);
            assert_eq!(selected(&app), 1, "{text}: nothing before the cursor");
        }
    }

    #[test]
    fn every_box_opens_empty_with_the_cursor_at_0() {
        let fresh = TextField::default();
        let half = |app: &mut App| {
            type_str(app, "half");
            press(app, KeyCode::Left);
            press(app, KeyCode::Left);
        };

        // The composer, after Esc, on reopening and after publishing.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('p'));
        half(&mut app);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.draft, fresh);
        press(&mut app, KeyCode::Char('p'));
        assert_eq!(app.draft, fresh);
        half(&mut app);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post published"));
        assert_eq!(app.draft, fresh);

        // The comment box.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        half(&mut app);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.comment_draft, fresh);
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.comment_draft, fresh);
        half(&mut app);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Comment posted"));
        assert_eq!(app.comment_draft, fresh);

        // The reply box, also when a conversation opens over a stale draft,
        // from Messaging and from search.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        half(&mut app);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.reply, fresh);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.reply, fresh);
        half(&mut app);
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.conversations[0]
                .messages
                .last()
                .map(|m| m.body.as_str()),
            Some("half")
        );
        assert_eq!(app.reply, fresh);
        press(&mut app, KeyCode::Esc);
        app.reply = TextField::from("a stale draft");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.reply, fresh);
        press(&mut app, KeyCode::Esc);
        app.reply = TextField::from("a stale draft");
        press(&mut app, KeyCode::Char('/'));
        // Ravi Tenorio's conversation is `agenda`'s third result.
        type_str(&mut app, "agenda");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.mode, app.open_chat), (Mode::Reply, Some(1)));
        assert_eq!(app.reply, fresh);

        // Search and the Send picker, after Esc and after Enter.
        for open in ['/', 's'] {
            let picker = |app: &App| {
                if open == '/' {
                    app.search.as_ref().map(|s| s.query.clone())
                } else {
                    app.send.as_ref().map(|p| p.query.clone())
                }
            };
            let mut app = App::new();
            press(&mut app, KeyCode::Char(open));
            assert_eq!(picker(&app), Some(fresh.clone()));
            type_str(&mut app, "maren");
            press(&mut app, KeyCode::Left);
            press(&mut app, KeyCode::Esc);
            assert_eq!(picker(&app), None);
            press(&mut app, KeyCode::Char(open));
            assert_eq!(picker(&app), Some(fresh.clone()), "{open}: reopened");
            type_str(&mut app, "maren");
            press(&mut app, KeyCode::Left);
            press(&mut app, KeyCode::Enter);
            assert_eq!(picker(&app), None, "{open}: Enter closes it");
            press(&mut app, KeyCode::Char('1'));
            press(&mut app, KeyCode::Esc);
            press(&mut app, KeyCode::Char(open));
            assert_eq!(picker(&app), Some(fresh.clone()), "{open}: after Enter");
        }
    }

    #[test]
    fn left_right_home_end_and_delete_do_nothing_outside_the_text_boxes() {
        let at = |keys: &[KeyCode]| {
            let mut app = App::new();
            for &code in keys {
                press(&mut app, code);
            }
            app
        };
        let states = [
            ("home", at(&[KeyCode::Char('j')])),
            (
                "post view",
                at(&[KeyCode::Enter, KeyCode::Char('j'), KeyCode::Char('j')]),
            ),
            ("network", at(&[KeyCode::Char('2'), KeyCode::Char('j')])),
            ("jobs", at(&[KeyCode::Char('3'), KeyCode::Char('j')])),
            ("messaging", at(&[KeyCode::Char('4'), KeyCode::Char('j')])),
            (
                "messaging, thread open",
                at(&[KeyCode::Char('4'), KeyCode::Enter, KeyCode::Esc]),
            ),
            ("notifications", at(&[KeyCode::Char('5')])),
            ("profile", at(&[KeyCode::Char('v')])),
            ("own profile", {
                let mut app = at(&[KeyCode::Char('p')]);
                type_str(&mut app, "hello");
                press(&mut app, KeyCode::Enter);
                press(&mut app, KeyCode::Char('v'));
                app
            }),
        ];
        for (name, mut app) in states {
            app.status = None;
            let before = (world(&app), app.profile_page);
            for code in [
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Home,
                KeyCode::End,
                KeyCode::Delete,
            ] {
                press(&mut app, code);
                assert_eq!((world(&app), app.profile_page), before, "{name}: {code:?}");
                assert!(app.search.is_none() && app.send.is_none(), "{name}");
                assert!(app.status.is_none() && !app.should_quit, "{name}");
            }
        }
    }

    // ------------------------------------------------------------ Job filters

    /// A fresh app on the Jobs tab.
    fn jobs_tab() -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('3'));
        app
    }

    fn shown_titles(app: &App) -> Vec<&'static str> {
        app.shown_jobs()
            .iter()
            .map(|&i| app.jobs[i].title)
            .collect()
    }

    fn selected_title(app: &App) -> Option<&'static str> {
        app.selected_job().map(|i| app.jobs[i].title)
    }

    // The seed's jobs, by index.
    const RUST: &str = "Senior Rust Engineer";
    const DESIGNER: &str = "Terminal UI Designer";
    const SRE: &str = "Site Reliability Engineer";
    const ADVOCATE: &str = "Developer Advocate";
    const DATA: &str = "Data Engineer";
    const MANAGER: &str = "Engineering Manager, Build Tools";

    #[test]
    fn f_cycles_through_the_filters_and_wraps() {
        let mut app = jobs_tab();
        assert_eq!(app.job_filter, JobFilter::All);
        assert_eq!(
            shown_titles(&app),
            [RUST, DESIGNER, SRE, ADVOCATE, DATA, MANAGER]
        );
        for (filter, titles) in [
            (JobFilter::Remote, &[RUST, ADVOCATE][..]),
            (JobFilter::Hybrid, &[DESIGNER, MANAGER]),
            (JobFilter::OnSite, &[SRE, DATA]),
            (JobFilter::Saved, &[RUST]),
            (
                JobFilter::All,
                &[RUST, DESIGNER, SRE, ADVOCATE, DATA, MANAGER],
            ),
        ] {
            press(&mut app, KeyCode::Char('f'));
            assert_eq!(app.job_filter, filter);
            assert_eq!(shown_titles(&app), titles, "{filter:?}");
            assert_eq!(app.status, None, "{filter:?}: no toast");
            assert_eq!((app.tab, app.mode), (Tab::Jobs, Mode::Browse));
        }
        assert_eq!(
            JobFilter::ALL.map(JobFilter::label),
            ["All", "Remote", "Hybrid", "On-site", "Saved"]
        );
    }

    #[test]
    fn the_filter_keeps_the_selected_job_or_moves_to_the_first_match() {
        // Developer Advocate, scrolled two lines.
        let mut app = jobs_overflowing(5);
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('j'));
        }
        shift(&mut app, 'J');
        shift(&mut app, 'J');
        assert_eq!((selected_title(&app), app.job_scroll), (Some(ADVOCATE), 2));

        let steps = [
            // Remote still shows him: same job, same scroll.
            (JobFilter::Remote, ADVOCATE, 2),
            // Hybrid doesn't: its first job, from the top.
            (JobFilter::Hybrid, DESIGNER, 0),
            (JobFilter::OnSite, SRE, 0),
            (JobFilter::Saved, RUST, 0),
            // All shows the Senior Rust Engineer too: kept, scroll and all.
            (JobFilter::All, RUST, 1),
        ];
        for (filter, title, scroll) in steps {
            press(&mut app, KeyCode::Char('f'));
            assert_eq!(app.job_filter, filter);
            assert_eq!(selected_title(&app), Some(title), "{filter:?}");
            assert_eq!(app.job_sel, app.selected_job().expect("a job"));
            assert_eq!(app.job_scroll, scroll, "{filter:?}");
            // Scroll one line, to see whether the next `f` keeps it.
            if filter == JobFilter::Saved {
                shift(&mut app, 'J');
            }
        }
    }

    #[test]
    fn j_and_k_stop_at_both_ends_of_a_filtered_list() {
        let mut app = jobs_overflowing(5);
        type_str(&mut app, "ff");
        assert_eq!(selected_title(&app), Some(DESIGNER));
        shift(&mut app, 'J');
        for code in [KeyCode::Char('k'), KeyCode::Up] {
            press(&mut app, code);
            assert_eq!(selected_title(&app), Some(DESIGNER), "{code:?} at the top");
            assert_eq!(app.job_scroll, 1, "{code:?} keeps the scroll");
        }
        // Down skips the jobs Hybrid hides.
        press(&mut app, KeyCode::Char('j'));
        assert_eq!((selected_title(&app), app.job_scroll), (Some(MANAGER), 0));
        shift(&mut app, 'J');
        for code in [KeyCode::Char('j'), KeyCode::Down] {
            press(&mut app, code);
            assert_eq!(selected_title(&app), Some(MANAGER), "{code:?} at the end");
            assert_eq!(app.job_scroll, 1, "{code:?} keeps the scroll");
        }
        press(&mut app, KeyCode::Up);
        assert_eq!((selected_title(&app), app.job_scroll), (Some(DESIGNER), 0));

        // One job: neither moves.
        let mut app = jobs_tab();
        type_str(&mut app, "ffff");
        for code in [KeyCode::Char('j'), KeyCode::Char('k')] {
            press(&mut app, code);
            assert_eq!(selected_title(&app), Some(RUST), "{code:?}");
        }
    }

    #[test]
    fn an_empty_saved_list_ignores_every_job_key() {
        let mut app = jobs_overflowing(5);
        press(&mut app, KeyCode::Char('s'));
        type_str(&mut app, "ffff");
        assert_eq!(app.job_filter, JobFilter::Saved);
        assert!(app.shown_jobs().is_empty());
        assert_eq!(app.selected_job(), None);
        assert_eq!(app.saved_jobs(), 0);
        app.status = None;

        let before = (unscrolled(&app), app.job_scroll, app.job_filter);
        for ch in "sejkJK".chars() {
            if ch.is_uppercase() {
                shift(&mut app, ch);
            } else {
                press(&mut app, KeyCode::Char(ch));
            }
            assert_eq!(
                (unscrolled(&app), app.job_scroll, app.job_filter),
                before,
                "{ch}"
            );
        }
        for code in [
            KeyCode::Down,
            KeyCode::Up,
            KeyCode::Enter,
            KeyCode::Char('v'),
        ] {
            press(&mut app, code);
            assert_eq!(
                (unscrolled(&app), app.job_scroll, app.job_filter),
                before,
                "{code:?}"
            );
        }

        // `f` still works.
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.job_filter, JobFilter::All);
        assert_eq!(selected_title(&app), Some(RUST));
    }

    #[test]
    fn leaving_an_empty_list_selects_the_first_match() {
        // Data Engineer saved too, then both unsaved under Saved, the Senior
        // Rust Engineer first, so `job_sel` is left on the Data Engineer.
        let mut app = jobs_tab();
        type_str(&mut app, "jjjjs");
        type_str(&mut app, "ffff");
        assert_eq!(shown_titles(&app), [RUST, DATA]);
        // Remote moved the selection off him, so Saved starts on its first.
        assert_eq!(selected_title(&app), Some(RUST));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(selected_title(&app), Some(DATA));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.selected_job(), None);
        // Nothing was selected, so `All` selects its first job.
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(
            (app.job_filter, selected_title(&app)),
            (JobFilter::All, Some(RUST))
        );
    }

    /// Jobs on Saved with three saved jobs, the Senior Rust Engineer (the
    /// seed's), the Site Reliability Engineer and the Data Engineer, the last
    /// selected and scrolled a line.
    fn three_saved() -> App {
        let mut app = jobs_overflowing(5);
        type_str(&mut app, "jjsjjs");
        type_str(&mut app, "ffff");
        assert_eq!(app.job_filter, JobFilter::Saved);
        assert_eq!(shown_titles(&app), [RUST, SRE, DATA]);
        // On-site left the Site Reliability Engineer selected, and Saved
        // keeps him.
        assert_eq!(selected_title(&app), Some(SRE));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(selected_title(&app), Some(DATA));
        shift(&mut app, 'J');
        app
    }

    #[test]
    fn unsaving_under_saved_moves_to_the_next_job() {
        // The first row: the next job slides under the cursor.
        let mut app = three_saved();
        type_str(&mut app, "kk");
        shift(&mut app, 'J');
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job unsaved"));
        assert_eq!(shown_titles(&app), [SRE, DATA]);
        assert_eq!((selected_title(&app), app.job_scroll), (Some(SRE), 0));
        assert_eq!(app.saved_jobs(), 2);

        // A middle row: the same.
        let mut app = three_saved();
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job unsaved"));
        assert_eq!(shown_titles(&app), [RUST, DATA]);
        assert_eq!(selected_title(&app), Some(DATA));

        // The last row: the cursor moves up to the new last job.
        let mut app = three_saved();
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job unsaved"));
        assert_eq!(shown_titles(&app), [RUST, SRE]);
        assert_eq!((selected_title(&app), app.job_scroll), (Some(SRE), 0));

        // Down to none, each with its toast.
        for left in [1, 0] {
            press(&mut app, KeyCode::Char('s'));
            assert_eq!(app.status, Some("Job unsaved"));
            assert_eq!(app.shown_jobs().len(), left);
        }
        assert_eq!((app.selected_job(), app.saved_jobs()), (None, 0));
        // The jobs are still there for the other filters.
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.shown_jobs().len(), 6);
    }

    #[test]
    fn saving_under_other_filters_keeps_the_selection() {
        let mut app = jobs_overflowing(5);
        press(&mut app, KeyCode::Char('j'));
        shift(&mut app, 'J');
        for want in ["Job saved", "Job unsaved"] {
            press(&mut app, KeyCode::Char('s'));
            assert_eq!(app.status, Some(want));
            assert_eq!((selected_title(&app), app.job_scroll), (Some(DESIGNER), 1));
            assert_eq!(app.shown_jobs().len(), 6);
        }

        // Unsaving under Remote leaves the job in the Remote list.
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(selected_title(&app), Some(RUST));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job unsaved"));
        assert_eq!(selected_title(&app), Some(RUST));
        assert_eq!(shown_titles(&app), [RUST, ADVOCATE]);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Job saved"));
        assert_eq!(selected_title(&app), Some(ADVOCATE));
        assert_eq!(app.saved_jobs(), 1);

        // Saved now lists him alone, and keeps him selected.
        type_str(&mut app, "fff");
        assert_eq!(shown_titles(&app), [ADVOCATE]);
        assert_eq!(selected_title(&app), Some(ADVOCATE));
    }

    /// Opens search, types `query` and presses Enter on the job result
    /// titled `title`.
    fn jump_to_job(app: &mut App, query: &str, title: &str) {
        let down = app
            .search_hits(query)
            .iter()
            .position(|&hit| matches!(hit, SearchHit::Job(i) if app.jobs[i].title == title))
            .unwrap_or_else(|| panic!("{query:?} finds {title}"));
        jump(app, query, down);
    }

    #[test]
    fn a_search_jump_shows_the_job_even_when_the_filter_hides_it() {
        // Hidden by Hybrid: back to All.
        let mut app = jobs_overflowing(5);
        type_str(&mut app, "ff");
        shift(&mut app, 'J');
        jump_to_job(&mut app, "lisbon", RUST);
        assert_eq!(app.tab, Tab::Jobs);
        assert_eq!(app.job_filter, JobFilter::All);
        assert_eq!((selected_title(&app), app.job_scroll), (Some(RUST), 0));

        // Shown by Remote: the filter stays.
        let mut app = jobs_overflowing(5);
        press(&mut app, KeyCode::Char('f'));
        shift(&mut app, 'J');
        jump_to_job(&mut app, "brightkettle", ADVOCATE);
        assert_eq!(app.job_filter, JobFilter::Remote);
        assert_eq!((selected_title(&app), app.job_scroll), (Some(ADVOCATE), 0));

        // From another tab, under Saved, to a job that isn't saved.
        let mut app = jobs_tab();
        type_str(&mut app, "ffff");
        press(&mut app, KeyCode::Char('1'));
        jump_to_job(&mut app, "robotics", DATA);
        assert_eq!((app.tab, app.job_filter), (Tab::Jobs, JobFilter::All));
        assert_eq!(selected_title(&app), Some(DATA));

        // From an empty Saved list.
        let mut app = jobs_tab();
        type_str(&mut app, "sffff");
        assert!(app.shown_jobs().is_empty());
        jump_to_job(&mut app, "lisbon", RUST);
        assert_eq!(app.job_filter, JobFilter::All);
        assert_eq!(selected_title(&app), Some(RUST));
    }

    #[test]
    fn search_finds_every_job_whatever_the_filter() {
        let jobs = |app: &App| -> Vec<&'static str> {
            app.search_hits("engineer")
                .into_iter()
                .filter_map(|hit| match hit {
                    SearchHit::Job(i) => Some(app.jobs[i].title),
                    _ => None,
                })
                .collect()
        };
        let mut app = jobs_tab();
        let all = jobs(&app);
        assert_eq!(all, [RUST, SRE, DATA, MANAGER]);
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('f'));
            assert_eq!(jobs(&app), all, "{:?}", app.job_filter);
        }
    }

    #[test]
    fn the_filter_is_kept_like_a_selection() {
        let mut app = jobs_overflowing(5);
        type_str(&mut app, "fffj");
        let kept = (JobFilter::OnSite, 4);
        assert_eq!(selected_title(&app), Some(DATA));
        let check = |app: &App, what: &str| {
            assert_eq!((app.job_filter, app.job_sel), kept, "{what}");
        };

        type_str(&mut app, "13");
        check(&app, "1 then 3");
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::BackTab);
        check(&app, "Tab then BackTab");
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "rust");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.tab, Tab::Jobs);
        check(&app, "/ then Esc");

        // A profile, opened on Home, closed with Esc and with a tab switch.
        type_str(&mut app, "1v");
        assert!(app.profile_page.is_some());
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('3'));
        check(&app, "a profile then Esc");
        type_str(&mut app, "1v3");
        assert!(app.profile_page.is_none());
        check(&app, "a profile then 3");

        type_str(&mut app, "ssee");
        check(&app, "s and e");
        shift(&mut app, 'J');
        shift(&mut app, 'K');
        check(&app, "J and K");

        // A search jump anywhere but to a job leaves it alone.
        jump(&mut app, "typo", 0);
        assert_eq!(app.tab, Tab::Home);
        press(&mut app, KeyCode::Char('3'));
        check(&app, "a jump to a post");
    }

    #[test]
    fn f_does_nothing_off_jobs() {
        // Messaging's list has its own filters now (see
        // `f_on_messaging_steps_its_own_filter_not_the_jobs_one`); a profile
        // opened from it is still checked here.
        let routes: [&[KeyCode]; 7] = [
            &[KeyCode::Char('1')],
            &[KeyCode::Char('1'), KeyCode::Enter],
            &[KeyCode::Char('1'), KeyCode::Char('v')],
            &[KeyCode::Char('2')],
            &[KeyCode::Char('2'), KeyCode::Char('v')],
            &[KeyCode::Char('4'), KeyCode::Char('v')],
            &[KeyCode::Char('5')],
        ];
        for route in routes {
            // With the filter on Remote, to see it isn't stepped.
            let mut app = jobs_tab();
            press(&mut app, KeyCode::Char('f'));
            for &key in route {
                press(&mut app, key);
            }
            let before = (world(&app), app.profile_page, app.job_filter);
            press(&mut app, KeyCode::Char('f'));
            assert_eq!(
                (world(&app), app.profile_page, app.job_filter),
                before,
                "{route:?}"
            );
            assert_eq!(app.status, None, "{route:?}: no toast");
            assert_eq!(app.job_filter, JobFilter::Remote, "{route:?}");
        }
    }

    #[test]
    fn f_is_typed_in_every_text_box() {
        // Each box opened with the filter on Remote.
        let remote = || {
            let mut app = jobs_tab();
            press(&mut app, KeyCode::Char('f'));
            app
        };

        for tab in ['1', '2', '3', '4', '5'] {
            let mut app = remote();
            press(&mut app, KeyCode::Char(tab));
            press(&mut app, KeyCode::Char('/'));
            let before = snapshot(&app);
            type_str(&mut app, "ff");
            assert_eq!(query(&app), Some("ff"), "search on {tab}");
            assert_eq!(snapshot(&app), before, "search on {tab}");
            assert_eq!(app.job_filter, JobFilter::Remote, "search on {tab}");
        }

        let mut app = remote();
        type_str(&mut app, "1p");
        type_str(&mut app, "ff");
        assert_eq!((app.draft.text(), app.mode), ("ff", Mode::Composer));
        assert_eq!(app.job_filter, JobFilter::Remote, "composer");

        let mut app = remote();
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "ff");
        assert_eq!(app.comment_draft.text(), "ff");
        assert_eq!(app.job_filter, JobFilter::Remote, "comment box");

        for keys in [&[][..], &[KeyCode::Enter]] {
            let mut app = remote();
            press(&mut app, KeyCode::Char('1'));
            for &key in keys {
                press(&mut app, key);
            }
            press(&mut app, KeyCode::Char('s'));
            type_str(&mut app, "ff");
            assert_eq!(filter(&app), Some("ff"), "picker after {keys:?}");
            assert_eq!(app.job_filter, JobFilter::Remote, "picker after {keys:?}");
        }

        let mut app = remote();
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "ff");
        assert_eq!((app.reply.text(), app.mode), ("ff", Mode::Reply));
        assert_eq!(app.job_filter, JobFilter::Remote, "reply box");
    }

    // --------------------------------------------------------- New message

    /// Your nine connections in the seed, in `members()` order.
    const CONNECTIONS: [&str; 9] = [
        "Maren Holt",
        "Tobias Ferreira-Lund",
        "Ines Okonkwo",
        "Casey Lindqvist",
        "Ravi Tenorio",
        "Hana Sorensen",
        "Felix Abernathy",
        "Lucia Brandt",
        "Wendell Achterberg",
    ];

    /// The four seed conversations, in list order.
    const SEED_CHATS: [&str; 4] = [
        "Maren Holt",
        "Ravi Tenorio",
        "Ines Okonkwo",
        "Felix Abernathy",
    ];

    fn to_filter(app: &App) -> Option<&str> {
        app.new_message.as_ref().map(|p| p.query.text())
    }

    fn picked(app: &App) -> usize {
        app.new_message
            .as_ref()
            .expect("the picker is open")
            .selected
    }

    fn connection_names(app: &App, filter: &str) -> Vec<&'static str> {
        app.connections(filter)
            .into_iter()
            .map(|i| app.members[i].name)
            .collect()
    }

    fn chat_names(app: &App) -> Vec<&'static str> {
        app.conversations.iter().map(|c| c.name).collect()
    }

    /// Messaging, with the list focused, after `keys`, then `n`.
    fn new_message_after(keys: &[KeyCode]) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        for &k in keys {
            press(&mut app, k);
        }
        press(&mut app, KeyCode::Char('n'));
        app
    }

    /// Picks `name` in the open picker by typing it and pressing Enter.
    fn pick(app: &mut App, name: &str) {
        type_str(app, name);
        assert_eq!(connection_names(app, name), [name], "{name} is one match");
        press(app, KeyCode::Enter);
    }

    #[test]
    fn n_opens_the_new_message_picker_listing_your_connections() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('4'));
        let before = world(&app);
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(to_filter(&app), Some(""));
        assert_eq!(picked(&app), 0);
        assert_eq!(connection_names(&app, ""), CONNECTIONS);
        assert_eq!(connection_names(&app, "   "), CONNECTIONS);
        assert!(!connection_names(&app, "").contains(&"Jordan Vale"));
        assert!(app.status.is_none());
        assert_eq!(world(&app), before, "opening changes nothing underneath");

        // Esc closes it, discards the filter and changes nothing else.
        type_str(&mut app, "ma");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.new_message, None);
        assert_eq!(world(&app), before);
        assert_eq!(app.new_chat, None);
        assert!(app.status.is_none());
        press(&mut app, KeyCode::Char('n'));
        assert_eq!(to_filter(&app), Some(""), "reopened empty");
        assert_eq!(app.new_message.as_ref().map(|p| p.query.cursor()), Some(0));

        // Also with a thread open and the list focused: Esc keeps the thread.
        let mut app = new_message_after(&[KeyCode::Enter, KeyCode::Esc, KeyCode::Char('j')]);
        assert!(app.new_message.is_some());
        let before = world(&app);
        assert_eq!(before.0.3, Some(0), "Maren Holt's thread is open");
        press(&mut app, KeyCode::Esc);
        assert_eq!(world(&app), before);
    }

    #[test]
    fn the_new_message_filter_matches_names_only() {
        let app = new_message_after(&[]);
        assert_eq!(connection_names(&app, "  MAREN "), ["Maren Holt"]);
        assert_eq!(
            connection_names(&app, "o"),
            [
                "Maren Holt",
                "Tobias Ferreira-Lund",
                "Ines Okonkwo",
                "Ravi Tenorio",
                "Hana Sorensen",
            ]
        );
        // Headlines, invitations, suggestions and you aren't listed.
        for filter in [
            "Brightkettle",
            "engineer",
            "noor",
            "amara",
            "jordan",
            "zqzq",
        ] {
            assert!(connection_names(&app, filter).is_empty(), "{filter}");
        }
    }

    #[test]
    fn new_message_selection_clamps_and_resets_when_the_filter_changes() {
        let mut app = new_message_after(&[]);
        press(&mut app, KeyCode::Up);
        assert_eq!(picked(&app), 0, "stops at the top");
        for _ in 0..20 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(picked(&app), 8, "stops at the bottom");
        press(&mut app, KeyCode::Up);
        assert_eq!(picked(&app), 7);
        type_str(&mut app, "o");
        assert_eq!(picked(&app), 0, "typing selects the first again");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        for code in [KeyCode::Left, KeyCode::Right, KeyCode::Home, KeyCode::End] {
            press(&mut app, code);
            assert_eq!(picked(&app), 2, "{code:?} keeps the selection");
        }
        for _ in 0..20 {
            press(&mut app, KeyCode::Down);
        }
        assert_eq!(picked(&app), 4, "the last of five matches");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(picked(&app), 0, "deleting selects the first again");
        // Enter opens the selected one: the third connection, Ines Okonkwo.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.new_message, None);
        assert_eq!((app.chat_sel, app.open_chat), (2, Some(2)));
        assert_eq!(app.conversations[2].name, "Ines Okonkwo");
    }

    #[test]
    fn enter_without_matching_connections_toasts_and_keeps_the_picker() {
        let mut app = new_message_after(&[]);
        let before = world(&app);
        type_str(&mut app, "zqzq");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No matches"));
        assert_eq!(to_filter(&app), Some("zqzq"));
        assert_eq!(app.new_chat, None);
        assert_eq!(world(&app), before);
        // An invitation's name matches nobody either.
        let mut app = new_message_after(&[]);
        type_str(&mut app, "Noor Haddad");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No matches"));
        assert_eq!(to_filter(&app), Some("Noor Haddad"));
    }

    #[test]
    fn the_new_message_picker_types_keys_instead_of_acting_on_them() {
        let mut app = new_message_after(&[KeyCode::Char('j')]);
        let before = world(&app);
        let typed = "q1jknmv/5axcsefrpJKl ";
        type_str(&mut app, typed);
        assert_eq!(to_filter(&app), Some(typed));
        assert!(!app.should_quit && app.status.is_none());
        assert_eq!(viewing(&app), None);
        assert!(app.search.is_none() && app.send.is_none());
        assert_eq!(world(&app), before, "no tab switch, move or anything else");
        // Shift is fine.
        app.on_key(KeyEvent::new(KeyCode::Char('Z'), KeyModifiers::SHIFT));
        assert_eq!(to_filter(&app), Some(format!("{typed}Z").as_str()));

        // Tab, BackTab and Ctrl/Alt keys do nothing.
        let filter = app.new_message.clone();
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::BackTab);
        for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for code in [
                KeyCode::Char('a'),
                KeyCode::Char('q'),
                KeyCode::Enter,
                KeyCode::Esc,
                KeyCode::Backspace,
                KeyCode::Left,
                KeyCode::Down,
            ] {
                app.on_key(KeyEvent::new(code, modifiers));
            }
        }
        assert_eq!(app.new_message, filter);
        assert_eq!(world(&app), before);
        assert!(app.status.is_none() && !app.should_quit);

        // Backspace on an empty filter keeps it open.
        let mut app = new_message_after(&[]);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(to_filter(&app), Some(""));

        // Ctrl-C quits.
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit);
    }

    #[test]
    fn the_new_message_filter_edits_like_every_text_box() {
        let mut app = new_message_after(&[]);
        let field = |app: &App| {
            let q = &app.new_message.as_ref().expect("open").query;
            (q.text().to_owned(), q.cursor())
        };
        let is = |text: &str, cursor: usize| (text.to_owned(), cursor);
        type_str(&mut app, "helo");
        press(&mut app, KeyCode::Left);
        type_str(&mut app, "l");
        assert_eq!(field(&app), is("hello", 4));
        press(&mut app, KeyCode::Home);
        type_str(&mut app, "日");
        assert_eq!(field(&app), is("日hello", 3));
        press(&mut app, KeyCode::Left);
        assert_eq!(field(&app), is("日hello", 0));
        press(&mut app, KeyCode::Delete);
        assert_eq!(field(&app), is("hello", 0), "the wide character, whole");
        press(&mut app, KeyCode::End);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(field(&app), is("hell", 4));
        for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for code in [KeyCode::Left, KeyCode::Home, KeyCode::Backspace] {
                app.on_key(KeyEvent::new(code, modifiers));
            }
        }
        assert_eq!(field(&app), is("hell", 4));
    }

    #[test]
    fn an_accepted_invitation_is_offered_by_the_picker() {
        let mut app = App::new();
        // Accept Baptiste Moreau, ignore Noor Haddad.
        type_str(&mut app, "2jax");
        assert_eq!(app.invitations.len(), 1);
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('n'));
        let mut want = CONNECTIONS.to_vec();
        want.push("Baptiste Moreau");
        assert_eq!(connection_names(&app, ""), want, "in members() order");
        assert!(connection_names(&app, "noor").is_empty(), "ignored");
        pick(&mut app, "Baptiste Moreau");
        assert_eq!(app.new_chat, Some("Baptiste Moreau"));
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
    }

    #[test]
    fn picking_someone_you_talk_to_opens_that_conversation() {
        let mut app = new_message_after(&[]);
        app.reply = TextField::from("a stale draft");
        pick(&mut app, "Ravi Tenorio");
        assert_eq!(app.new_message, None);
        assert_eq!(app.new_chat, None);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!((app.chat_sel, app.open_chat), (1, Some(1)));
        assert!(!app.conversations[1].unread, "marked read");
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(app.reply, TextField::default());
        assert_eq!(chat_names(&app), SEED_CHATS, "no conversation added");

        // Exactly as Enter on its row.
        let mut by_hand = App::new();
        by_hand.reply = TextField::from("a stale draft");
        type_str(&mut by_hand, "4j");
        press(&mut by_hand, KeyCode::Enter);
        assert_eq!(world(&app), world(&by_hand));
        assert_eq!(messages(&app), messages(&by_hand));
    }

    #[test]
    fn picking_someone_new_opens_an_empty_thread_that_esc_drops() {
        // Maren Holt's thread open, the list focused, Ravi Tenorio under the
        // cursor.
        let mut app = new_message_after(&[KeyCode::Enter, KeyCode::Esc, KeyCode::Char('j')]);
        let before = world(&app);
        let chats = messages(&app);
        pick(&mut app, "Tobias Ferreira-Lund");
        assert_eq!(app.new_message, None);
        assert_eq!(app.new_chat, Some("Tobias Ferreira-Lund"));
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!(app.reply, TextField::default());
        // Nothing is added until a message is sent.
        assert_eq!((app.chat_sel, app.open_chat), (1, Some(0)));
        assert_eq!(chat_names(&app), SEED_CHATS);
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(recipient_names(&app, ""), SEED_CHATS);
        assert!(
            !app.search_hits("tobias")
                .iter()
                .any(|h| matches!(h, SearchHit::Conversation { .. }))
        );

        // A blank reply does nothing.
        type_str(&mut app, "   ");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.new_chat, Some("Tobias Ferreira-Lund"));
        assert_eq!(app.reply.text(), "   ");
        assert_eq!(messages(&app), chats);

        // Esc drops the draft and the thread: Maren Holt's shows again.
        type_str(&mut app, "Hi");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.new_chat, None);
        assert_eq!(app.reply, TextField::default());
        assert_eq!(world(&app), before);
        assert_eq!(messages(&app), chats, "no empty conversation is left");
        assert_eq!(
            app.profile_action("Tobias Ferreira-Lund"),
            Some(ProfileAction::NewMessage)
        );

        // With no thread open before, none is open after.
        let mut app = new_message_after(&[]);
        let before = world(&app);
        pick(&mut app, "Casey Lindqvist");
        assert_eq!(app.open_chat, None);
        press(&mut app, KeyCode::Esc);
        assert_eq!(world(&app), before);
        assert_eq!(app.new_chat, None);

        // Leaving the tab another way drops it too: the picker and a profile
        // can reach Messaging only through `set_tab`.
        let mut app = new_message_after(&[]);
        pick(&mut app, "Casey Lindqvist");
        app.set_tab(Tab::Home);
        assert_eq!(app.new_chat, None);
    }

    /// Every conversation's messages, as `messages` reads them.
    type Messages = Vec<Vec<(bool, String, u32)>>;

    /// Hana Sorensen's new conversation, started from the picker with
    /// Ines Okonkwo's thread open.
    fn started_with_hana() -> (App, Messages, Vec<bool>) {
        let mut app = new_message_after(&[
            KeyCode::Char('j'),
            KeyCode::Char('j'),
            KeyCode::Enter,
            KeyCode::Esc,
        ]);
        let chats = messages(&app);
        let unread = app.conversations.iter().map(|c| c.unread).collect();
        pick(&mut app, "Hana Sorensen");
        type_str(&mut app, "  Coffee  next week?  ");
        press(&mut app, KeyCode::Enter);
        (app, chats, unread)
    }

    #[test]
    fn the_first_message_creates_the_conversation_at_the_top() {
        let (mut app, chats, unread) = started_with_hana();
        assert_eq!(app.conversations.len(), 5);
        let hana = &app.conversations[0];
        assert_eq!(hana.name, "Hana Sorensen");
        assert_eq!(hana.headline, "Data Scientist at Brightkettle");
        assert!(!hana.unread);
        assert_eq!(
            messages(&app)[0],
            [(true, "Coffee  next week?".to_owned(), 0)]
        );
        // The others moved down a row, intact.
        assert_eq!(chat_names(&app)[1..], SEED_CHATS);
        assert_eq!(messages(&app)[1..], chats[..]);
        let after: Vec<bool> = app.conversations[1..].iter().map(|c| c.unread).collect();
        assert_eq!(after, unread);
        assert_eq!(app.badge(Tab::Messaging), 2, "Maren and Ravi still unread");
        // It is the selected, open thread, and the box keeps focus, empty.
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
        assert_eq!(app.new_chat, None);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!(app.reply, TextField::default());

        // A second reply appends to it.
        type_str(&mut app, "Or Thursday");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.conversations.len(), 5);
        assert_eq!(
            messages(&app)[0],
            [
                (true, "Coffee  next week?".to_owned(), 0),
                (true, "Or Thursday".to_owned(), 0)
            ]
        );
        assert_eq!(messages(&app)[1..], chats[..]);

        // Back on the list it is an ordinary row: Ines Okonkwo, open before,
        // is now row 3, and Enter there opens her.
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            (app.mode, app.chat_sel, app.open_chat),
            (Mode::Browse, 0, Some(0))
        );
        type_str(&mut app, "jjj");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.open_chat, Some(3));
        assert_eq!(app.conversations[3].name, "Ines Okonkwo");
        // And `n` then her name opens the new one, without adding another.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('n'));
        pick(&mut app, "Hana Sorensen");
        assert_eq!(
            (app.chat_sel, app.open_chat, app.new_chat),
            (0, Some(0), None)
        );
        assert_eq!(app.conversations.len(), 5);
    }

    #[test]
    fn a_new_conversation_is_searched_sent_to_and_messaged_like_any_other() {
        let (app, _, _) = started_with_hana();

        // Search finds its message, and the jump opens it.
        let mut found = app;
        assert_eq!(
            found.search_hits("coffee  next"),
            [SearchHit::Conversation {
                chat: 0,
                message: Some(0)
            }]
        );
        press(&mut found, KeyCode::Esc);
        press(&mut found, KeyCode::Char('1'));
        press(&mut found, KeyCode::Char('/'));
        type_str(&mut found, "coffee  next");
        press(&mut found, KeyCode::Enter);
        assert_eq!((found.tab, found.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!((found.chat_sel, found.open_chat), (0, Some(0)));

        // The Send picker offers it, first, and sending appends to it.
        let mut app = started_with_hana().0;
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(recipient_names(&app, "")[0], "Hana Sorensen");
        assert_eq!(recipient_names(&app, "hana"), ["Hana Sorensen"]);
        type_str(&mut app, "hana");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        assert_eq!(app.conversations[0].messages.len(), 2);
        assert!(
            app.conversations[0].messages[1]
                .body
                .starts_with("Shared a post by Maren Holt")
        );

        // Her profile offers it, and `m` opens it.
        select_card(&mut app, "Hana Sorensen", false);
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(
            app.profile_action("Hana Sorensen"),
            Some(ProfileAction::Message(0))
        );
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(viewing(&app), None);
        assert_eq!(
            (app.chat_sel, app.open_chat, app.new_chat),
            (0, Some(0), None)
        );
        assert_eq!(app.mode, Mode::Reply);
    }

    #[test]
    fn m_on_a_connection_without_a_conversation_opens_an_empty_thread() {
        // From Home, with Ines Okonkwo's thread open on Messaging.
        let mut app = App::new();
        type_str(&mut app, "4jj");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        app.reply = TextField::from("a stale draft");
        type_str(&mut app, "1jv");
        assert_eq!(viewing(&app), Some("Tobias Ferreira-Lund"));
        assert_eq!(
            app.profile_action("Tobias Ferreira-Lund"),
            Some(ProfileAction::NewMessage)
        );
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(viewing(&app), None);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!(app.new_chat, Some("Tobias Ferreira-Lund"));
        assert_eq!((app.chat_sel, app.open_chat), (2, Some(2)));
        assert_eq!(chat_names(&app), SEED_CHATS);

        // Exactly as picking him in the New message picker.
        let mut by_hand = App::new();
        type_str(&mut by_hand, "4jj");
        press(&mut by_hand, KeyCode::Enter);
        press(&mut by_hand, KeyCode::Esc);
        by_hand.reply = TextField::from("a stale draft");
        type_str(&mut by_hand, "1j4n");
        pick(&mut by_hand, "Tobias Ferreira-Lund");
        assert_eq!(world(&app), world(&by_hand));
        assert_eq!(app.new_chat, by_hand.new_chat);

        // Esc there goes back to the list with Ines Okonkwo's thread.
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            (app.tab, app.mode, app.open_chat),
            (Tab::Messaging, Mode::Browse, Some(2))
        );
        assert_eq!(app.new_chat, None);

        // An invitation accepted on the profile: Message, then a thread.
        let mut app = network_profile(1);
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(viewing(&app), None);
        assert_eq!(app.new_chat, Some("Baptiste Moreau"));
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        type_str(&mut app, "Welcome aboard");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.conversations[0].name, "Baptiste Moreau");
        assert_eq!(
            app.conversations[0].headline,
            "Frontend Engineer at Brightkettle"
        );
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
    }

    #[test]
    fn m_does_nothing_where_there_is_no_one_to_message() {
        let cases = [
            ("pending invitation", network_profile(0), "Noor Haddad"),
            (
                "ignored invitation",
                {
                    let mut app = network_profile(0);
                    press(&mut app, KeyCode::Char('x'));
                    app.status = None;
                    app
                },
                "Noor Haddad",
            ),
            ("suggestion", network_profile(3), "Amara Lindgren"),
            (
                "pending suggestion",
                {
                    let mut app = network_profile(3);
                    press(&mut app, KeyCode::Char('c'));
                    app.status = None;
                    app
                },
                "Amara Lindgren",
            ),
            (
                "you",
                {
                    let mut app = App::new();
                    press(&mut app, KeyCode::Char('p'));
                    type_str(&mut app, "hello");
                    press(&mut app, KeyCode::Enter);
                    press(&mut app, KeyCode::Char('v'));
                    app.status = None;
                    app
                },
                "Jordan Vale",
            ),
        ];
        for (what, mut app, name) in cases {
            assert_eq!(viewing(&app), Some(name), "{what}");
            assert!(
                !matches!(
                    app.profile_action(name),
                    Some(ProfileAction::Message(_) | ProfileAction::NewMessage)
                ),
                "{what}"
            );
            let before = world(&app);
            press(&mut app, KeyCode::Char('m'));
            assert_eq!(world(&app), before, "{what}");
            assert_eq!(viewing(&app), Some(name), "{what}");
            assert_eq!(app.new_chat, None, "{what}");
            assert!(app.status.is_none(), "{what}");
        }
    }

    #[test]
    fn n_does_nothing_off_the_messaging_list() {
        let states: [(&str, &[KeyCode]); 9] = [
            ("home", &[]),
            ("post view", &[KeyCode::Enter]),
            ("network", &[KeyCode::Char('2')]),
            ("jobs", &[KeyCode::Char('3')]),
            ("notifications", &[KeyCode::Char('5')]),
            ("profile from home", &[KeyCode::Char('v')]),
            (
                "profile from network",
                &[KeyCode::Char('2'), KeyCode::Char('v')],
            ),
            (
                "profile from messaging",
                &[KeyCode::Char('4'), KeyCode::Char('v')],
            ),
            (
                "own profile",
                &[
                    KeyCode::Char('p'),
                    KeyCode::Char('x'),
                    KeyCode::Enter,
                    KeyCode::Char('v'),
                ],
            ),
        ];
        for (what, keys) in states {
            let mut app = App::new();
            for &k in keys {
                press(&mut app, k);
            }
            app.status = None;
            let before = world(&app);
            let open = viewing(&app);
            press(&mut app, KeyCode::Char('n'));
            assert_eq!(world(&app), before, "{what}");
            assert_eq!(viewing(&app), open, "{what}");
            assert!(
                app.new_message.is_none() && app.new_chat.is_none(),
                "{what}"
            );
            assert!(app.status.is_none(), "{what}");
        }
    }

    #[test]
    fn n_is_typed_in_every_text_box() {
        let mut boxes = text_boxes();
        boxes.push((
            "new message picker",
            new_message_after(&[]),
            |app| &app.new_message.as_ref().expect("the picker is open").query,
            true,
        ));
        let mut empty_thread = new_message_after(&[]);
        pick(&mut empty_thread, "Lucia Brandt");
        boxes.push(("empty thread", empty_thread, reply_of, false));
        let mut search = App::new();
        press(&mut search, KeyCode::Char('4'));
        press(&mut search, KeyCode::Char('/'));
        boxes.push(("search over messaging", search, query_of, true));
        for (name, mut app, field, _) in boxes {
            let before = world(&app);
            let picker = app.new_message.clone().map(|_| ());
            let thread = app.new_chat;
            type_str(&mut app, "nn");
            assert_eq!(field(&app).text(), "nn", "{name}");
            assert_eq!(app.new_message.clone().map(|_| ()), picker, "{name}");
            assert_eq!(app.new_chat, thread, "{name}");
            assert!(app.status.is_none(), "{name}");
            // Only the box's own text changed.
            let after = world(&app);
            assert_eq!(
                (after.0, after.1, after.7),
                (before.0, before.1, before.7),
                "{name}"
            );
        }
    }

    // ------------------------------------------------------ Notifications

    const CASEY: &str = "Casey Lindqvist";
    const CONGRATULATIONS: &str = "Congratulations on 5 years, Casey!";

    /// Notifications, opened with `5`, with notification `row` selected.
    fn notifications_at(row: usize) -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('5'));
        for _ in 0..row {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.notif_sel, row);
        app
    }

    fn markers(app: &App) -> Vec<bool> {
        app.notifications.iter().map(|n| n.is_new).collect()
    }

    fn texts(app: &App) -> Vec<&'static str> {
        app.notifications.iter().map(|n| n.text).collect()
    }

    /// The markers a visit from the seed shows: the three unread ones.
    const SEED_MARKERS: [bool; 5] = [true, true, true, false, false];

    #[test]
    fn every_notification_has_its_target_in_the_seed() {
        let app = App::new();
        let seed: Vec<_> = app
            .notifications
            .iter()
            .map(|n| (n.text, n.hours_ago, n.unread, n.is_new, n.target))
            .collect();
        let you = Some(Target::Profile("Jordan Vale"));
        assert_eq!(
            seed,
            [
                (
                    "Maren Holt and 41 others reacted to your post",
                    1,
                    true,
                    false,
                    you
                ),
                (
                    "Your post on terminal layouts passed 1,000 impressions",
                    3,
                    true,
                    false,
                    you
                ),
                (
                    "Ines Okonkwo viewed your profile",
                    5,
                    true,
                    false,
                    Some(Target::Profile("Ines Okonkwo"))
                ),
                (
                    "You appeared in 12 searches this week",
                    26,
                    false,
                    false,
                    None
                ),
                (
                    "Congratulate Casey Lindqvist on 5 years at Pinecrest Studio",
                    48,
                    false,
                    false,
                    Some(Target::Message {
                        name: CASEY,
                        draft: CONGRATULATIONS
                    })
                ),
            ]
        );
        assert_eq!(app.profile.name, "Jordan Vale", "your own profile");
        assert!(app.is_connection(CASEY), "Casey can be messaged");
        assert_eq!(app.conversation_of(CASEY), None, "but has no conversation");
    }

    #[test]
    fn enter_on_a_profile_notification_opens_that_profile() {
        for (row, name) in [(0, "Jordan Vale"), (1, "Jordan Vale"), (2, "Ines Okonkwo")] {
            let mut app = notifications_at(row);
            press(&mut app, KeyCode::Enter);
            assert_eq!(
                app.profile_page,
                Some(ProfilePage { name, post: 0 }),
                "row {row}"
            );
            assert_eq!(app.tab, Tab::Notifications, "row {row}: still the tab");
            assert_eq!(app.mode, Mode::Browse);
            assert_eq!(app.status, None, "row {row}: no toast");
            assert_eq!(markers(&app), SEED_MARKERS, "row {row}: the visit goes on");
        }
        // Ines's profile works as `v` opens it: `j`/`k` stay on her one post.
        let mut app = notifications_at(2);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.activity("Ines Okonkwo").len(), 1);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.profile_page.map(|p| p.post), Some(0));
    }

    #[test]
    fn enter_on_a_notification_about_nothing_does_nothing() {
        let mut app = notifications_at(3);
        assert_eq!(app.notification_target(), None);
        let before = snapshot(&app);
        press(&mut app, KeyCode::Enter);
        assert_eq!(snapshot(&app), before);
        assert_eq!(app.status, None, "not even a toast");
        assert_eq!(app.profile_page, None);
        assert_eq!(app.new_chat, None);
        assert!(app.reply.is_empty());
        assert_eq!(texts(&App::new()), texts(&app), "nothing deleted");
    }

    #[test]
    fn esc_from_a_profile_over_notifications_keeps_the_visit_and_selection() {
        let mut app = notifications_at(2);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(markers(&app), SEED_MARKERS, "kept while it is open");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.profile_page, None);
        assert_eq!(app.tab, Tab::Notifications);
        assert_eq!(app.notif_sel, 2, "the same selection");
        assert_eq!(markers(&app), SEED_MARKERS, "and the same markers");
        assert_eq!(app.badge(Tab::Notifications), 0);

        // Your own profile too.
        let mut app = notifications_at(1);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.notif_sel, 1);
        assert_eq!(markers(&app), SEED_MARKERS);
    }

    #[test]
    fn five_on_a_profile_over_notifications_closes_it_and_the_visit_goes_on() {
        let mut app = notifications_at(2);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('5'));
        assert_eq!(app.profile_page, None);
        assert_eq!(app.tab, Tab::Notifications);
        assert_eq!(app.notif_sel, 2);
        assert_eq!(markers(&app), SEED_MARKERS);
    }

    #[test]
    fn leaving_from_a_profile_over_notifications_ends_the_visit() {
        type Leave = fn(&mut App);
        let routes: [(&str, Leave); 6] = [
            ("2", |app| press(app, KeyCode::Char('2'))),
            ("Tab", |app| press(app, KeyCode::Tab)),
            ("Shift-Tab", |app| press(app, KeyCode::BackTab)),
            ("m", |app| press(app, KeyCode::Char('m'))),
            ("Enter on Activity", |app| press(app, KeyCode::Enter)),
            ("search jump", |app| {
                press(app, KeyCode::Char('/'));
                type_str(app, "typo");
                press(app, KeyCode::Enter);
            }),
        ];
        for (route, leave) in routes {
            let mut app = notifications_at(2);
            press(&mut app, KeyCode::Enter);
            leave(&mut app);
            assert_ne!(app.tab, Tab::Notifications, "{route}");
            assert_eq!(app.profile_page, None, "{route}");
            assert!(markers(&app).iter().all(|&n| !n), "{route}: visit ended");
            press(&mut app, KeyCode::Esc);
            press(&mut app, KeyCode::Char('5'));
            assert!(markers(&app).iter().all(|&n| !n), "{route}: none next time");
        }

        // `m` on Ines's profile opens her conversation, as it always has.
        let mut app = notifications_at(2);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('m'));
        let ines = app.conversation_of("Ines Okonkwo");
        assert_eq!(app.tab, Tab::Messaging);
        assert_eq!(app.open_chat, ines);
        assert_eq!(app.mode, Mode::Reply);
        assert!(app.reply.is_empty(), "no prefill from a profile");
    }

    #[test]
    fn congratulating_casey_opens_his_empty_thread_with_the_draft() {
        let mut app = notifications_at(4);
        let conversations = app.conversations.len();
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.tab, Tab::Messaging);
        assert_eq!(app.mode, Mode::Reply, "the reply box is focused");
        assert_eq!(app.new_chat, Some(CASEY), "his empty thread");
        assert_eq!(app.reply.text(), CONGRATULATIONS);
        assert_eq!(
            app.reply.cursor(),
            CONGRATULATIONS.len(),
            "cursor at the end"
        );
        assert_eq!(app.profile_page, None);
        assert_eq!(app.status, None);
        assert_eq!(app.conversations.len(), conversations, "nothing added yet");
        assert_eq!((app.chat_sel, app.open_chat), (0, None));
        assert!(markers(&app).iter().all(|&n| !n), "the visit ended");
        assert_eq!(texts(&app), texts(&App::new()), "the notification stays");

        // An ordinary draft: it edits like any reply.
        press(&mut app, KeyCode::Backspace);
        type_str(&mut app, " Well deserved x");
        press(&mut app, KeyCode::Home);
        type_str(&mut app, "Hi! ");
        assert_eq!(
            app.reply.text(),
            "Hi! Congratulations on 5 years, Casey Well deserved x"
        );
    }

    #[test]
    fn sending_the_congratulations_creates_the_conversation_and_enter_opens_it() {
        let mut app = notifications_at(4);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        let chat = &app.conversations[0];
        assert_eq!(chat.name, CASEY, "at the top of the list");
        assert_eq!(chat.messages.len(), 1);
        assert_eq!(chat.messages[0].body, CONGRATULATIONS);
        assert!(chat.messages[0].from_me);
        assert_eq!(app.conversations.len(), 5);
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
        assert_eq!(app.new_chat, None);
        assert!(app.reply.is_empty());

        // Back on Notifications, the same notification opens that
        // conversation, marked read, with the draft prefilled again.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('j'));
        app.conversations[0].unread = true;
        press(&mut app, KeyCode::Char('5'));
        assert_eq!(app.notif_sel, 4, "the selection was kept");
        assert_eq!(app.notifications.len(), 5);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.tab, Tab::Messaging);
        assert_eq!(app.new_chat, None, "no empty thread this time");
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
        assert!(!app.conversations[0].unread, "marked read");
        assert_eq!(app.mode, Mode::Reply);
        assert_eq!(app.reply.text(), CONGRATULATIONS);
        assert_eq!(app.reply.cursor(), CONGRATULATIONS.len());
        assert_eq!(app.conversations.len(), 5, "nothing added");

        // Sending again appends to it.
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.conversations[0].messages.len(), 2);
        assert_eq!(app.conversations.len(), 5);
    }

    #[test]
    fn esc_discards_the_congratulations_and_the_empty_thread() {
        let mut app = notifications_at(4);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.tab, Tab::Messaging);
        assert_eq!(app.mode, Mode::Browse);
        assert_eq!(app.new_chat, None);
        assert!(app.reply.is_empty());
        assert_eq!(app.open_chat, None, "\"Select a conversation\" again");
        assert_eq!(app.conversation_of(CASEY), None, "no conversation added");
        assert_eq!(app.conversations.len(), 4);
    }

    #[test]
    fn the_congratulations_replace_a_draft_in_the_reply_box() {
        for with_conversation in [false, true] {
            let mut app = notifications_at(4);
            if with_conversation {
                press(&mut app, KeyCode::Enter);
                press(&mut app, KeyCode::Enter);
                press(&mut app, KeyCode::Esc);
                press(&mut app, KeyCode::Char('5'));
            }
            app.reply = TextField::from("half a reply");
            press(&mut app, KeyCode::Enter);
            assert_eq!(app.reply.text(), CONGRATULATIONS, "{with_conversation}");
            assert_eq!(app.reply.cursor(), CONGRATULATIONS.len());
        }
    }

    #[test]
    fn x_and_enter_are_typed_in_the_prefilled_reply_box() {
        let mut app = notifications_at(4);
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, " x5");
        assert_eq!(app.reply.text(), format!("{CONGRATULATIONS} x5"));
        assert_eq!(app.tab, Tab::Messaging, "5 is typed, not a tab switch");
        assert_eq!(texts(&app).len(), 5, "x deleted no notification");
    }

    #[test]
    fn x_deletes_the_selected_notification_and_keeps_the_index() {
        let seed = texts(&App::new());
        let mut app = notifications_at(1);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Notification deleted"));
        assert_eq!(
            texts(&app),
            [seed[0], seed[2], seed[3], seed[4]],
            "the second one is gone"
        );
        assert_eq!(app.notif_sel, 1, "the next one is under the cursor");
        assert_eq!(markers(&app), [true, true, false, false], "markers kept");
        assert_eq!(app.badge(Tab::Notifications), 0, "the badge doesn't change");
        assert_eq!(app.tab, Tab::Notifications);

        // From the end, the selection moves to the new last one.
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.notif_sel, 3);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(texts(&app), [seed[0], seed[2], seed[3]]);
        assert_eq!(app.notif_sel, 2);
        assert_eq!(markers(&app), [true, true, false]);

        // Still gone after leaving and coming back, with no markers left.
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('5'));
        assert_eq!(texts(&app), [seed[0], seed[2], seed[3]]);
        assert_eq!(markers(&app), [false, false, false]);
        assert_eq!(app.notif_sel, 2);
    }

    #[test]
    fn deleting_every_notification_leaves_keys_that_do_nothing() {
        let mut app = notifications_at(2);
        for left in (0..5).rev() {
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(app.status, Some("Notification deleted"));
            assert_eq!(app.notifications.len(), left);
            assert_eq!(app.notif_sel, 2.min(left.saturating_sub(1)));
        }
        assert_eq!(app.notification_target(), None);
        let before = snapshot(&app);
        for code in [
            KeyCode::Char('x'),
            KeyCode::Enter,
            KeyCode::Char('j'),
            KeyCode::Char('k'),
        ] {
            press(&mut app, code);
            assert_eq!(app.status, None, "{code:?}: not even a toast");
            assert_eq!(snapshot(&app), before, "{code:?}");
            assert_eq!(app.profile_page, None, "{code:?}");
        }
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('5'));
        assert!(app.notifications.is_empty(), "still none");
        assert_eq!(app.badge(Tab::Notifications), 0);
    }

    #[test]
    fn other_keys_do_nothing_on_notifications() {
        for ch in ['v', 'n', 'f', 's', 'e', 'l', 'r', 'p', 'a', 'c'] {
            let mut app = notifications_at(4);
            let before = snapshot(&app);
            press(&mut app, KeyCode::Char(ch));
            assert_eq!(snapshot(&app), before, "{ch:?}");
            assert_eq!(app.status, None, "{ch:?}");
            assert_eq!(app.profile_page, None, "{ch:?}");
            assert!(
                app.search.is_none() && app.send.is_none() && app.new_message.is_none(),
                "{ch:?}"
            );
            assert_eq!(app.notifications.len(), 5, "{ch:?}");
            assert!(app.reply.is_empty() && app.draft.is_empty(), "{ch:?}");
        }
    }

    #[test]
    fn x_and_enter_still_belong_to_search_over_notifications() {
        let mut app = notifications_at(2);
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "x");
        assert_eq!(query(&app), Some("x"), "x is typed");
        assert_eq!(app.notifications.len(), 5);
        // A notification's own words find nothing: they aren't searched.
        press(&mut app, KeyCode::Backspace);
        type_str(&mut app, "viewed your profile");
        assert!(app.search_hits("viewed your profile").is_empty());
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No results"), "Enter is search's");
        assert_eq!(app.profile_page, None);
    }

    #[test]
    fn x_elsewhere_does_what_it_did() {
        // My Network: ignore the selected invitation.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Invitation ignored"));
        assert_eq!(app.invitations.len(), 2);
        assert_eq!(app.notifications.len(), 5);

        // The post view: delete your own comment.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Mine");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Comment deleted"));
        assert_eq!(app.posts[0].comments.len(), 3);
        assert_eq!(app.notifications.len(), 5);

        // A profile: ignore their invitation.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('v'));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Invitation ignored"));
        assert_eq!(app.invitations.len(), 2);
        assert!(app.profile_page.is_some(), "the profile stays open");
        assert_eq!(app.notifications.len(), 5);

        // The feed: nothing.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.status, None);
        assert_eq!(app.notifications.len(), 5);
    }

    // ------------------------------------------------------------ Reactions

    /// `L` as a terminal sends it, with Shift held.
    fn shift_l(app: &mut App) {
        app.on_key(KeyEvent::new(KeyCode::Char('L'), KeyModifiers::SHIFT));
    }

    /// Opens the reaction bar, moves the focus to `reaction` and reacts.
    fn react_with(app: &mut App, reaction: Reaction) {
        shift_l(app);
        while app
            .reaction_bar
            .is_some_and(|f| f.index() > reaction.index())
        {
            press(app, KeyCode::Left);
        }
        while app
            .reaction_bar
            .is_some_and(|f| f.index() < reaction.index())
        {
            press(app, KeyCode::Right);
        }
        assert_eq!(app.reaction_bar, Some(reaction));
        press(app, KeyCode::Enter);
        assert_eq!(app.reaction_bar, None, "Enter closes the bar");
    }

    #[test]
    fn shift_l_then_enter_likes_the_post_as_l_does() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        let mut by_l = App::new();
        press(&mut by_l, KeyCode::Char('j'));
        assert_eq!(app.posts[1].reaction, None);

        shift_l(&mut app);
        assert_eq!(app.reaction_bar, Some(Reaction::Like), "Like with none yet");
        assert_eq!(world(&app), world(&by_l), "opening it changes nothing");
        press(&mut app, KeyCode::Enter);
        press(&mut by_l, KeyCode::Char('l'));

        assert_eq!(app.posts[1].reaction, Some(Reaction::Like));
        assert_eq!(app.posts[1].reactions, 1205);
        assert_eq!(app.reaction_bar, None);
        assert_eq!(app.status, None, "no toast, as with l");
        assert_eq!(world(&app), world(&by_l));
    }

    #[test]
    fn enter_switches_your_reaction_without_counting_you_twice() {
        let mut app = App::new();
        react_with(&mut app, Reaction::Like);
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Like))
        );

        shift_l(&mut app);
        assert_eq!(app.reaction_bar, Some(Reaction::Like));
        press(&mut app, KeyCode::Right);
        assert_eq!(app.reaction_bar, Some(Reaction::Celebrate));
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Celebrate))
        );
        assert_eq!(app.status, None);

        react_with(&mut app, Reaction::Funny);
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Funny))
        );
        assert_eq!(
            (app.tab, app.mode, app.post_sel),
            (Tab::Home, Mode::Browse, 0)
        );
        // Every other post is untouched.
        for (i, p) in app.posts.iter().enumerate().skip(1) {
            assert_eq!(p.reaction, None, "post {i}");
            assert_eq!(p.reactions, data::posts()[i].reactions, "post {i}");
        }
    }

    #[test]
    fn enter_on_the_reaction_you_have_changes_nothing() {
        let mut app = App::new();
        react_with(&mut app, Reaction::Celebrate);
        let before = world(&app);
        react_with(&mut app, Reaction::Celebrate);
        assert_eq!(world(&app), before);
        assert_eq!(app.posts[0].reaction, Some(Reaction::Celebrate));
        assert_eq!(app.posts[0].reactions, 343);
        assert_eq!(app.status, None);
    }

    #[test]
    fn l_removes_any_reaction() {
        let mut app = App::new();
        react_with(&mut app, Reaction::Celebrate);
        assert_eq!(app.posts[0].reactions, 343);
        press(&mut app, KeyCode::Char('l'));
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (342, None),
            "l takes Celebrate away, as clicking the button does"
        );
        press(&mut app, KeyCode::Char('l'));
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Like)),
            "and with none it likes, as before"
        );
        // In the post view too.
        press(&mut app, KeyCode::Enter);
        react_with(&mut app, Reaction::Insightful);
        assert_eq!(app.posts[0].reactions, 343);
        press(&mut app, KeyCode::Char('l'));
        assert_eq!((app.posts[0].reactions, app.posts[0].reaction), (342, None));
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
    }

    #[test]
    fn esc_closes_the_bar_and_leaves_the_post_view_open() {
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 });
        let before = world(&app);

        shift_l(&mut app);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.reaction_bar, Some(Reaction::Support));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.reaction_bar, None);
        assert_eq!(app.mode, Mode::PostDetail { comment: 2 }, "still open");
        assert_eq!(world(&app), before, "nothing changed");
        assert_eq!(app.status, None);

        // From the feed it goes back to the same card.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        let before = world(&app);
        shift_l(&mut app);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Esc);
        assert_eq!(world(&app), before);
        assert_eq!((app.mode, app.post_sel), (Mode::Browse, 2));

        // Enter from the post view keeps the comment too.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('j'));
        react_with(&mut app, Reaction::Love);
        assert_eq!(app.mode, Mode::PostDetail { comment: 1 });
        assert_eq!(app.post_sel, 0);
        assert_eq!(app.posts[0].reaction, Some(Reaction::Love));
    }

    #[test]
    fn the_bar_opens_on_your_reaction_and_stops_at_both_ends() {
        let mut app = App::new();
        shift_l(&mut app);
        assert_eq!(app.reaction_bar, Some(Reaction::Like));
        press(&mut app, KeyCode::Left);
        assert_eq!(app.reaction_bar, Some(Reaction::Like), "stops at Like");
        let mut seen = vec![Reaction::Like];
        for _ in 0..10 {
            press(&mut app, KeyCode::Right);
            if let Some(f) = app.reaction_bar
                && seen.last() != Some(&f)
            {
                seen.push(f);
            }
        }
        assert_eq!(seen, Reaction::ALL, "one name at a time, in order");
        assert_eq!(app.reaction_bar, Some(Reaction::Funny), "stops at Funny");
        press(&mut app, KeyCode::Left);
        assert_eq!(app.reaction_bar, Some(Reaction::Insightful));
        // Shift is fine, as in a text box.
        app.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT));
        assert_eq!(app.reaction_bar, Some(Reaction::Love));
        press(&mut app, KeyCode::Esc);

        for reaction in Reaction::ALL {
            react_with(&mut app, reaction);
            shift_l(&mut app);
            assert_eq!(app.reaction_bar, Some(reaction), "opens on yours");
            press(&mut app, KeyCode::Esc);
        }
        // l takes it away, and the bar opens on Like again.
        press(&mut app, KeyCode::Char('l'));
        shift_l(&mut app);
        assert_eq!(app.reaction_bar, Some(Reaction::Like));
    }

    #[test]
    fn a_reaction_through_a_repost_card_changes_the_original() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('r'));
        select_card(&mut app, "Maren Holt", true);
        assert!(app.feed[app.post_sel].repost);

        react_with(&mut app, Reaction::Love);
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Love))
        );
        assert_eq!(app.post_sel, 0, "still on the repost card");
        assert_eq!(app.posts.len(), 9);
        assert_feed_matches_posts(&app);

        // The original's own card opens on Love and switches the same post.
        select_card(&mut app, "Maren Holt", false);
        shift_l(&mut app);
        assert_eq!(app.reaction_bar, Some(Reaction::Love));
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Insightful))
        );
        // And from the repost's post view.
        select_card(&mut app, "Maren Holt", true);
        press(&mut app, KeyCode::Enter);
        react_with(&mut app, Reaction::Support);
        assert_eq!(
            (app.posts[0].reactions, app.posts[0].reaction),
            (343, Some(Reaction::Support))
        );
        press(&mut app, KeyCode::Char('l'));
        assert_eq!((app.posts[0].reactions, app.posts[0].reaction), (342, None));
    }

    #[test]
    fn the_bar_swallows_every_other_key() {
        let mods = |code, modifiers| KeyEvent::new(code, modifiers);
        let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let mut keys: Vec<KeyEvent> = "q12345jklLpcxrsvn/fJKae m"
            .chars()
            .map(|ch| plain(KeyCode::Char(ch)))
            .collect();
        keys.extend([
            mods(KeyCode::Char('L'), KeyModifiers::SHIFT),
            plain(KeyCode::Tab),
            mods(KeyCode::BackTab, KeyModifiers::SHIFT),
            plain(KeyCode::Down),
            plain(KeyCode::Up),
            plain(KeyCode::Home),
            plain(KeyCode::End),
            plain(KeyCode::Backspace),
            plain(KeyCode::Delete),
            mods(KeyCode::Left, KeyModifiers::CONTROL),
            mods(KeyCode::Right, KeyModifiers::CONTROL),
            mods(KeyCode::Left, KeyModifiers::ALT),
            mods(KeyCode::Right, KeyModifiers::ALT),
            mods(KeyCode::Enter, KeyModifiers::CONTROL),
            mods(KeyCode::Enter, KeyModifiers::ALT),
            mods(KeyCode::Esc, KeyModifiers::CONTROL),
            mods(KeyCode::Esc, KeyModifiers::ALT),
            mods(KeyCode::Char('q'), KeyModifiers::CONTROL),
            mods(KeyCode::Char('l'), KeyModifiers::ALT),
        ]);

        // From the feed, on a repost card, and from the post view with the
        // third comment selected.
        let mut feed = App::new();
        press(&mut feed, KeyCode::Char('j'));
        let mut repost = App::new();
        press(&mut repost, KeyCode::Char('r'));
        press(&mut repost, KeyCode::Char('k'));
        let mut detail = maren_post_view();
        press(&mut detail, KeyCode::Char('j'));
        press(&mut detail, KeyCode::Char('j'));
        for (name, mut app) in [("feed", feed), ("repost", repost), ("post view", detail)] {
            app.status = None;
            shift_l(&mut app);
            press(&mut app, KeyCode::Right);
            press(&mut app, KeyCode::Right);
            let before = world(&app);
            for &key in &keys {
                app.on_key(key);
                assert_eq!(app.reaction_bar, Some(Reaction::Support), "{name}: {key:?}");
                assert_eq!(world(&app), before, "{name}: {key:?}");
                assert!(!app.should_quit, "{name}: {key:?}");
                assert_eq!(app.status, None, "{name}: {key:?}");
                assert!(
                    app.search.is_none()
                        && app.send.is_none()
                        && app.new_message.is_none()
                        && app.profile_page.is_none(),
                    "{name}: {key:?} opened something"
                );
            }
            app.on_key(mods(KeyCode::Char('c'), KeyModifiers::CONTROL));
            assert!(app.should_quit, "{name}: Ctrl-C still quits");
        }
    }

    #[test]
    fn shift_l_does_nothing_off_home() {
        let mut apps: Vec<(&str, App)> = Vec::new();
        for tab in ['2', '3', '4', '5'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            apps.push(("tab", app));
        }
        let mut thread = App::new();
        press(&mut thread, KeyCode::Char('4'));
        press(&mut thread, KeyCode::Enter);
        press(&mut thread, KeyCode::Esc);
        apps.push(("messaging after a thread", thread));
        let mut jobs = App::new();
        press(&mut jobs, KeyCode::Char('3'));
        jobs.fit_job_details(4);
        press(&mut jobs, KeyCode::Char('J'));
        apps.push(("scrolled jobs", jobs));
        for down in [0, 1] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char('j'));
            if down == 1 {
                press(&mut app, KeyCode::Enter);
            }
            press(&mut app, KeyCode::Char('v'));
            apps.push(("profile from home", app));
        }
        let mut own = App::new();
        press(&mut own, KeyCode::Char('p'));
        type_str(&mut own, "hello");
        press(&mut own, KeyCode::Enter);
        press(&mut own, KeyCode::Char('v'));
        apps.push(("your profile", own));
        let mut network = App::new();
        press(&mut network, KeyCode::Char('2'));
        press(&mut network, KeyCode::Char('v'));
        apps.push(("profile from my network", network));

        for (name, mut app) in apps {
            app.status = None;
            let (before, page, scroll) = (world(&app), app.profile_page, app.job_scroll);
            shift_l(&mut app);
            press(&mut app, KeyCode::Char('L'));
            assert_eq!(app.reaction_bar, None, "{name}");
            assert_eq!(world(&app), before, "{name}");
            assert_eq!(app.profile_page, page, "{name}");
            assert_eq!(app.job_scroll, scroll, "{name}");
            assert_eq!(app.status, None, "{name}: not even a toast");
            assert!(app.search.is_none() && app.send.is_none() && app.new_message.is_none());
        }
    }

    #[test]
    fn shift_l_is_typed_in_every_text_box() {
        let check = |name: &str, mut app: App, text: fn(&App) -> String| {
            let reactions: Vec<_> = app
                .posts
                .iter()
                .map(|p| (p.reactions, p.reaction))
                .collect();
            shift_l(&mut app);
            press(&mut app, KeyCode::Char('L'));
            assert!(text(&app).ends_with("LL"), "{name}: {:?}", text(&app));
            assert_eq!(app.reaction_bar, None, "{name}");
            assert_eq!(
                app.posts
                    .iter()
                    .map(|p| (p.reactions, p.reaction))
                    .collect::<Vec<_>>(),
                reactions,
                "{name}"
            );
        };
        let mut composer = App::new();
        press(&mut composer, KeyCode::Char('p'));
        check("composer", composer, |a| a.draft.text().to_owned());

        let mut comment = maren_post_view();
        press(&mut comment, KeyCode::Char('c'));
        check("comment box", comment, |a| {
            a.comment_draft.text().to_owned()
        });

        let mut reply = App::new();
        press(&mut reply, KeyCode::Char('4'));
        press(&mut reply, KeyCode::Enter);
        check("reply box", reply, |a| a.reply.text().to_owned());

        for keys in ["/", "\n/"] {
            let mut search = App::new();
            for ch in keys.chars() {
                press(
                    &mut search,
                    if ch == '\n' {
                        KeyCode::Enter
                    } else {
                        KeyCode::Char(ch)
                    },
                );
            }
            check("search", search, |a| {
                query(a).unwrap_or_default().to_owned()
            });
        }

        for keys in ["s", "\ns"] {
            let mut send = App::new();
            for ch in keys.chars() {
                press(
                    &mut send,
                    if ch == '\n' {
                        KeyCode::Enter
                    } else {
                        KeyCode::Char(ch)
                    },
                );
            }
            check("send picker", send, |a| {
                a.send
                    .as_ref()
                    .map(|p| p.query.text().to_owned())
                    .unwrap_or_default()
            });
        }

        let mut new_message = App::new();
        press(&mut new_message, KeyCode::Char('4'));
        press(&mut new_message, KeyCode::Char('n'));
        check("new message picker", new_message, |a| {
            a.new_message
                .as_ref()
                .map(|p| p.query.text().to_owned())
                .unwrap_or_default()
        });
    }

    // ------------------------------------------------------------ Removing a connection

    const MAREN: &str = "Maren Holt";

    /// Maren Holt's profile from the feed, the first post's author.
    fn maren_profile() -> App {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some(MAREN));
        app
    }

    fn ctrl(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::CONTROL));
    }

    fn suggestion_names(app: &App) -> Vec<&'static str> {
        app.suggestions.iter().map(|s| s.person.name).collect()
    }

    /// The seed invariants from "Data model", on the current state: one
    /// member per person shown, every headline the member's, every
    /// invitation's and suggestion's mutual count the member's, nobody both
    /// on My Network and a connection, and nobody on it twice.
    fn assert_one_member_per_person(app: &App) {
        for (place, name, headline) in people_shown(app) {
            if name == app.profile.name {
                continue;
            }
            let profiles: Vec<&Member> = app.members.iter().filter(|m| m.name == name).collect();
            assert_eq!(profiles.len(), 1, "{place} {name}: exactly one profile");
            assert_eq!(profiles[0].headline, headline, "{place} {name}");
        }
        let mut on_network = Vec::new();
        for p in app
            .invitations
            .iter()
            .chain(app.suggestions.iter().map(|s| &s.person))
        {
            let m = app.member(p.name).expect("has a profile");
            assert_eq!(m.mutual, p.mutual, "{}", p.name);
            assert_eq!(app.degree(p.name), Some(Degree::Second), "{}", p.name);
            assert!(!on_network.contains(&p.name), "{} twice", p.name);
            on_network.push(p.name);
        }
    }

    #[test]
    fn x_on_a_connections_profile_asks_first() {
        let mut app = maren_profile();
        let before = world(&app);
        let suggestions = suggestion_names(&app);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.confirm, Some(Confirm::RemoveConnection(MAREN)));
        assert_eq!(world(&app), before, "nothing changes yet");
        assert_eq!(suggestion_names(&app), suggestions);
        assert_eq!(
            app.profile_page,
            Some(ProfilePage {
                name: MAREN,
                post: 0
            })
        );
        assert_eq!(app.degree(MAREN), Some(Degree::First));
        assert_eq!(app.profile.connections, 312);
        assert_eq!(app.profile_action(MAREN), Some(ProfileAction::Message(0)));
        assert!(app.status.is_none(), "no toast");
    }

    #[test]
    fn y_removes_the_connection_and_keeps_the_profile_open() {
        let mut app = maren_profile();
        // A second post of hers, selected, to show the selection stays.
        app.posts[1].author = MAREN;
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(
            app.profile_page,
            Some(ProfilePage {
                name: MAREN,
                post: 1
            })
        );
        let snap = snapshot(&app);
        let invitations: Vec<&str> = app.invitations.iter().map(|p| p.name).collect();
        let seed_suggestions = app.suggestions.clone();
        let conversations = messages(&app);
        let posts: Vec<_> = app
            .posts
            .iter()
            .map(|p| (p.author, p.reactions, p.reaction, p.comments.len()))
            .collect();

        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.confirm, None, "the confirm closes");
        assert_eq!(app.status, Some("Connection removed"));
        assert_eq!(
            app.profile_page,
            Some(ProfilePage {
                name: MAREN,
                post: 1
            })
        );
        assert_eq!(app.degree(MAREN), Some(Degree::Second));
        assert!(!app.is_connection(MAREN));
        assert_eq!(app.profile.connections, 311);

        // The last suggestion, not pending, with her headline and mutuals.
        let member = app.member(MAREN).expect("still a member").clone();
        assert_eq!(app.suggestions.len(), 5);
        let last = &app.suggestions[4];
        assert_eq!(
            (last.person.name, last.person.headline, last.person.mutual),
            (MAREN, member.headline, member.mutual)
        );
        assert_eq!(member.mutual, 38, "her mutual count doesn't change");
        assert!(!last.pending);
        for (old, new) in seed_suggestions.iter().zip(&app.suggestions) {
            assert_eq!(
                (old.person.name, old.pending),
                (new.person.name, new.pending)
            );
        }
        assert_eq!(
            app.profile_action(MAREN),
            Some(ProfileAction::Suggestion(4))
        );

        // Nothing else: tab, mode, selections (network_sel too), invitations,
        // conversations, posts, reactions and comments.
        assert_eq!(snapshot(&app), snap);
        assert_eq!(
            app.invitations.iter().map(|p| p.name).collect::<Vec<_>>(),
            invitations
        );
        assert_eq!(messages(&app), conversations);
        let after: Vec<_> = app
            .posts
            .iter()
            .map(|p| (p.author, p.reactions, p.reaction, p.comments.len()))
            .collect();
        assert_eq!(after, posts);

        // The seed invariants still hold (on an untouched seed this time).
        let mut app = maren_profile();
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_one_member_per_person(&app);
        assert_eq!(app.members.len(), 16);
    }

    #[test]
    fn removing_keeps_the_my_network_selection_on_its_row() {
        // Opened from My Network on the third suggestion, then Maren removed
        // over it via search: the row under the cursor is still Saoirse.
        let mut app = App::new();
        press(&mut app, KeyCode::Char('2'));
        for _ in 0..5 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(2)));
        app.profile_page = Some(ProfilePage {
            name: MAREN,
            post: 0,
        });
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        press(&mut app, KeyCode::Esc);
        assert_eq!(viewing(&app), None);
        assert_eq!(app.network_sel, 5);
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(2)));
        assert_eq!(app.suggestions[2].person.name, "Saoirse Kimura");
    }

    #[test]
    fn n_and_esc_close_the_confirm_and_change_nothing() {
        for code in [KeyCode::Char('n'), KeyCode::Esc] {
            let mut app = maren_profile();
            let before = world(&app);
            let suggestions = suggestion_names(&app);
            press(&mut app, KeyCode::Char('x'));
            press(&mut app, code);
            assert_eq!(app.confirm, None, "{code:?}");
            assert_eq!(world(&app), before, "{code:?}");
            assert_eq!(suggestion_names(&app), suggestions, "{code:?}");
            assert_eq!(
                app.profile_page,
                Some(ProfilePage {
                    name: MAREN,
                    post: 0
                }),
                "{code:?}: the profile stays open"
            );
            assert_eq!(app.degree(MAREN), Some(Degree::First), "{code:?}");
            assert!(app.status.is_none(), "{code:?}: no toast");
            // Asking again works, and the profile keys are back.
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(
                app.confirm,
                Some(Confirm::RemoveConnection(MAREN)),
                "{code:?}"
            );
            press(&mut app, code);
            press(&mut app, KeyCode::Esc);
            assert_eq!(viewing(&app), None, "{code:?}: Esc closes the profile now");
        }
    }

    #[test]
    fn the_confirm_swallows_every_other_key() {
        let mut app = maren_profile();
        app.reply = TextField::from("half a reply");
        press(&mut app, KeyCode::Char('x'));
        let before = world(&app);
        let plain = [
            KeyCode::Char('q'),
            KeyCode::Char('x'),
            KeyCode::Char('m'),
            KeyCode::Char('c'),
            KeyCode::Char('a'),
            KeyCode::Char('j'),
            KeyCode::Char('k'),
            KeyCode::Down,
            KeyCode::Up,
            KeyCode::Enter,
            KeyCode::Char('/'),
            KeyCode::Char('1'),
            KeyCode::Char('2'),
            KeyCode::Char('3'),
            KeyCode::Char('4'),
            KeyCode::Char('5'),
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Char('v'),
            KeyCode::Char('l'),
            KeyCode::Char('L'),
            KeyCode::Char('s'),
            KeyCode::Char('Y'),
            KeyCode::Char('N'),
            KeyCode::Char(' '),
            KeyCode::Backspace,
            KeyCode::Left,
            KeyCode::Home,
        ];
        for code in plain {
            press(&mut app, code);
            assert_eq!(
                app.confirm,
                Some(Confirm::RemoveConnection(MAREN)),
                "{code:?}"
            );
            assert_eq!(world(&app), before, "{code:?}");
            assert_eq!(
                app.profile_page,
                Some(ProfilePage {
                    name: MAREN,
                    post: 0
                }),
                "{code:?}"
            );
            assert!(!app.should_quit, "{code:?}");
            assert!(
                app.search.is_none() && app.send.is_none() && app.new_message.is_none(),
                "{code:?}"
            );
            assert!(app.status.is_none(), "{code:?}");
        }
        for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for code in [
                KeyCode::Char('y'),
                KeyCode::Char('n'),
                KeyCode::Esc,
                KeyCode::Char('q'),
                KeyCode::Enter,
            ] {
                app.on_key(KeyEvent::new(code, modifiers));
                assert_eq!(
                    app.confirm,
                    Some(Confirm::RemoveConnection(MAREN)),
                    "{modifiers:?} {code:?}"
                );
                assert_eq!(world(&app), before, "{modifiers:?} {code:?}");
                assert!(viewing(&app).is_some(), "{modifiers:?} {code:?}");
                assert!(!app.should_quit, "{modifiers:?} {code:?}");
                assert!(app.status.is_none(), "{modifiers:?} {code:?}");
            }
        }
        assert_eq!(app.degree(MAREN), Some(Degree::First));
        ctrl(&mut app, KeyCode::Char('c'));
        assert!(app.should_quit, "Ctrl-C still quits");
    }

    #[test]
    fn a_removed_connection_cant_be_messaged_but_is_a_suggestion() {
        let mut app = maren_profile();
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));

        // Gone from the New message picker: the other eight are left.
        let names = connection_names(&app, "");
        assert_eq!(names.len(), 8);
        assert!(!names.contains(&MAREN));
        assert!(connection_names(&app, "maren").is_empty());

        // `m` on her profile does nothing, though she has a conversation.
        app.status = None;
        let before = world(&app);
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(world(&app), before);
        assert_eq!(viewing(&app), Some(MAREN));
        assert!(app.status.is_none() && app.new_chat.is_none());

        // `c` sends an invitation, as for any suggestion, and withdraws it.
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Invitation sent"));
        assert!(app.suggestions[4].pending);
        assert_eq!(app.degree(MAREN), Some(Degree::Second), "still 2nd");
        assert_eq!(app.profile.connections, 311);
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Invitation withdrawn"));
        assert!(!app.suggestions[4].pending);

        // Search finds her as a suggestion, and the jump lands on her row.
        assert!(
            named_hits(&app, "maren").contains(&("suggestion", MAREN.to_owned())),
            "{:?}",
            named_hits(&app, "maren")
        );
        press(&mut app, KeyCode::Char('/'));
        type_str(&mut app, "maren holt");
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.tab, viewing(&app)), (Tab::Network, None));
        assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(4)));
        assert_eq!(app.network_sel, 7);

        // The New message picker finds no Maren.
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('n'));
        type_str(&mut app, "maren");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("No matches"));
        press(&mut app, KeyCode::Esc);

        // Her conversation stays, opens and takes a reply.
        assert_eq!(app.conversations[0].name, MAREN);
        assert_eq!(app.chat_sel, 0);
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.mode, app.open_chat), (Mode::Reply, Some(0)));
        let len = app.conversations[0].messages.len();
        type_str(&mut app, "Still here");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.conversations[0].messages.len(), len + 1);
        assert_eq!(
            app.conversations[0]
                .messages
                .last()
                .map(|m| m.body.as_str()),
            Some("Still here")
        );
        assert_eq!(app.conversations.len(), 4);
    }

    #[test]
    fn removing_casey_turns_his_notification_into_a_profile_link() {
        let mut app = App::new();
        app.profile_page = Some(ProfilePage {
            name: CASEY,
            post: 0,
        });
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.degree(CASEY), Some(Degree::Second));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('5'));
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.notif_sel, 4);
        // The seed keeps the message target; what it opens is decided now.
        assert_eq!(
            app.notifications[4].target,
            Some(Target::Message {
                name: CASEY,
                draft: CONGRATULATIONS
            })
        );
        assert_eq!(app.notification_target(), Some(Target::Profile(CASEY)));
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.profile_page,
            Some(ProfilePage {
                name: CASEY,
                post: 0
            })
        );
        assert_eq!((app.tab, app.mode), (Tab::Notifications, Mode::Browse));
        assert_eq!(app.new_chat, None);
        assert!(app.reply.is_empty());
        assert_eq!(markers(&app), SEED_MARKERS, "the visit goes on");
        assert_eq!(
            app.profile_action(CASEY),
            Some(ProfileAction::Suggestion(4))
        );
        // Esc goes back to the list with his row selected.
        press(&mut app, KeyCode::Esc);
        assert_eq!((viewing(&app), app.notif_sel), (None, 4));
    }

    #[test]
    fn an_invitation_accepted_then_removed_is_a_suggestion() {
        let mut app = network_profile(1);
        assert_eq!(viewing(&app), Some("Baptiste Moreau"));
        press(&mut app, KeyCode::Char('a'));
        assert_eq!(app.profile.connections, 313);
        assert_eq!(app.status, Some("Invitation accepted"));
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(
            app.confirm,
            Some(Confirm::RemoveConnection("Baptiste Moreau"))
        );
        assert_eq!(app.profile.connections, 313, "not yet");
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.status, Some("Connection removed"));
        assert_eq!(app.profile.connections, 312);
        assert_eq!(app.degree("Baptiste Moreau"), Some(Degree::Second));
        assert_eq!(viewing(&app), Some("Baptiste Moreau"));
        let last = app.suggestions.last().expect("a suggestion");
        assert_eq!(
            (
                last.person.name,
                last.person.headline,
                last.person.mutual,
                last.pending
            ),
            (
                "Baptiste Moreau",
                "Frontend Engineer at Brightkettle",
                3,
                false
            )
        );
        assert_eq!(
            app.invitations.iter().map(|p| p.name).collect::<Vec<_>>(),
            ["Noor Haddad", "Yuki Tanabe"],
            "he doesn't come back as an invitation"
        );
        assert_eq!(app.badge(Tab::Network), 2);
        assert_eq!(
            app.profile_action("Baptiste Moreau"),
            Some(ProfileAction::Suggestion(4))
        );
        assert_one_member_per_person(&app);
        // Connecting again only reaches Pending.
        press(&mut app, KeyCode::Char('c'));
        assert_eq!(app.status, Some("Invitation sent"));
        assert_eq!(app.degree("Baptiste Moreau"), Some(Degree::Second));
        assert_eq!(app.profile.connections, 312);
    }

    #[test]
    fn x_does_nothing_where_there_is_no_connection_to_remove() {
        let quiet = |mut app: App, name: &str| {
            app.status = None;
            let before = world(&app);
            let suggestions = suggestion_names(&app);
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(app.confirm, None, "{name}");
            assert_eq!(world(&app), before, "{name}");
            assert_eq!(suggestion_names(&app), suggestions, "{name}");
            assert!(app.status.is_none(), "{name}: no toast");
            assert_eq!(viewing(&app), Some(name));
        };
        // A suggestion (connect and pending).
        quiet(network_profile(3), "Amara Lindgren");
        let mut pending = network_profile(3);
        press(&mut pending, KeyCode::Char('c'));
        quiet(pending, "Amara Lindgren");
        // An ignored invitation.
        let mut ignored = network_profile(0);
        press(&mut ignored, KeyCode::Char('x'));
        assert_eq!(ignored.status, Some("Invitation ignored"));
        quiet(ignored, "Noor Haddad");
        // Your own profile.
        let mut me = App::new();
        me.profile_page = Some(ProfilePage {
            name: "Jordan Vale",
            post: 0,
        });
        quiet(me, "Jordan Vale");
        // A connection already removed.
        let mut removed = maren_profile();
        press(&mut removed, KeyCode::Char('x'));
        press(&mut removed, KeyCode::Char('y'));
        quiet(removed, MAREN);

        // A pending invitation is still ignored, with no confirm.
        let mut app = network_profile(0);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.confirm, None);
        assert_eq!(app.status, Some("Invitation ignored"));
        assert_eq!(app.profile.connections, 312);
        assert_eq!(viewing(&app), Some("Noor Haddad"));
    }

    #[test]
    fn x_y_and_n_are_typed_in_every_text_box() {
        let mut boxes: Vec<TextBox> = text_boxes();
        let mut picker = App::new();
        press(&mut picker, KeyCode::Char('4'));
        press(&mut picker, KeyCode::Char('n'));
        boxes.push((
            "new message picker",
            picker,
            |app: &App| &app.new_message.as_ref().expect("the picker is open").query,
            true,
        ));
        // Search over a connection's profile, where `x` would ask.
        let mut over_profile = maren_profile();
        press(&mut over_profile, KeyCode::Char('/'));
        boxes.push(("search over a profile", over_profile, query_of, true));
        for (name, mut app, field, _) in boxes {
            let before = world(&app);
            type_str(&mut app, "xyn");
            assert_eq!(field(&app).text(), "xyn", "{name}");
            assert_eq!(app.confirm, None, "{name}");
            assert_eq!(app.profile.connections, 312, "{name}");
            assert_eq!(app.degree(MAREN), Some(Degree::First), "{name}");
            assert_eq!(snapshot(&app), before.0, "{name}");
        }
    }

    // ------------------------------------------------------------ Conversation actions

    /// Messaging, with the list focused, after `keys` typed there.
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

    fn unread_flags(app: &App) -> Vec<bool> {
        app.conversations.iter().map(|c| c.unread).collect()
    }

    /// Everything `u` must leave alone besides one `unread` flag: the
    /// snapshot (tab, mode, selections, `open_chat`), the order, every
    /// message and the three drafts.
    type Unmarked = (
        Snapshot,
        Vec<&'static str>,
        Vec<Vec<(bool, String, u32)>>,
        [TextField; 3],
    );

    fn unmarked(app: &App) -> Unmarked {
        (
            snapshot(app),
            chat_names(app),
            messages(app),
            [
                app.draft.clone(),
                app.reply.clone(),
                app.comment_draft.clone(),
            ],
        )
    }

    #[test]
    fn u_marks_a_read_conversation_unread_and_back() {
        // Ines Okonkwo, row 2, is read.
        let mut app = messaging_after("jj");
        assert_eq!(app.chat_sel, 2);
        assert_eq!(unread_flags(&app), [true, true, false, false]);
        let before = unmarked(&app);
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(unread_flags(&app), [true, true, true, false]);
        assert_eq!(app.badge(Tab::Messaging), 3);
        assert_eq!(app.status, Some("Marked as unread"));
        assert_eq!(unmarked(&app), before, "only the flag changed");
        assert_eq!((app.chat_sel, app.open_chat), (2, None));
        // And back, without opening it.
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(unread_flags(&app), [true, true, false, false]);
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert_eq!(app.status, Some("Marked as read"));
        assert_eq!(unmarked(&app), before);
    }

    #[test]
    fn u_marks_an_unread_conversation_read_without_opening_it() {
        // Ines Okonkwo's thread open, the cursor back on Maren Holt (unread).
        let mut app = messaging_after("jj\n\u{1b}kk");
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(2)));
        assert_eq!(app.mode, Mode::Browse);
        let before = unmarked(&app);
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(unread_flags(&app), [false, true, false, false]);
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(app.status, Some("Marked as read"));
        assert_eq!(
            unmarked(&app),
            before,
            "Ines's thread is still the one open"
        );
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(2)));
        assert_eq!(app.mode, Mode::Browse, "nothing was opened");
    }

    #[test]
    fn u_on_the_open_thread_leaves_it_open() {
        let mut app = messaging_after("jj\n\u{1b}");
        assert_eq!(app.open_chat, Some(2));
        let before = unmarked(&app);
        press(&mut app, KeyCode::Char('u'));
        assert!(app.conversations[2].unread);
        assert_eq!(app.badge(Tab::Messaging), 3);
        assert_eq!(app.status, Some("Marked as unread"));
        assert_eq!(unmarked(&app), before);
        assert_eq!(app.open_chat, Some(2), "still open");
        // Enter opens it, and opening marks it read, as always.
        press(&mut app, KeyCode::Enter);
        assert!(!app.conversations[2].unread);
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert_eq!((app.open_chat, app.mode), (Some(2), Mode::Reply));
    }

    #[test]
    fn x_asks_before_deleting_a_conversation() {
        let mut app = messaging_after("");
        let before = world(&app);
        let all = messages(&app);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.confirm, Some(Confirm::DeleteConversation(MAREN)));
        assert_eq!(world(&app), before, "nothing changes yet");
        assert_eq!(messages(&app), all);
        assert_eq!(chat_names(&app).len(), 4);
        assert_eq!(app.status, None);
        // On another row, it asks about that one.
        let mut app = messaging_after("jjj");
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(
            app.confirm,
            Some(Confirm::DeleteConversation("Felix Abernathy"))
        );
    }

    #[test]
    fn n_and_esc_close_the_delete_confirm_and_change_nothing() {
        for code in [KeyCode::Char('n'), KeyCode::Esc] {
            let mut app = messaging_after("jj\n\u{1b}j");
            let before = world(&app);
            let all = messages(&app);
            press(&mut app, KeyCode::Char('x'));
            press(&mut app, code);
            assert_eq!(app.confirm, None, "{code:?}");
            assert_eq!(world(&app), before, "{code:?}");
            assert_eq!(messages(&app), all, "{code:?}");
            assert_eq!(app.status, None, "{code:?}: no toast");
            // The list has the keys again: `x` asks again.
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(
                app.confirm,
                Some(Confirm::DeleteConversation("Felix Abernathy")),
                "{code:?}"
            );
        }
    }

    #[test]
    fn the_delete_confirm_swallows_every_other_key() {
        let open = || {
            let mut app = messaging_after("jj\n\u{1b}k");
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(
                app.confirm,
                Some(Confirm::DeleteConversation("Ravi Tenorio"))
            );
            app
        };
        let check = |app: &App, before: &World, what: &str| {
            assert_eq!(
                app.confirm,
                Some(Confirm::DeleteConversation("Ravi Tenorio")),
                "{what}"
            );
            assert_eq!(world(app), *before, "{what}");
            assert_eq!(chat_names(app).len(), 4, "{what}");
            assert_eq!(app.status, None, "{what}");
            assert!(!app.should_quit, "{what}");
            assert_eq!(viewing(app), None, "{what}");
            assert!(app.search.is_none() && app.new_message.is_none(), "{what}");
        };
        let mut plain = vec![
            KeyCode::Char('q'),
            KeyCode::Char('x'),
            KeyCode::Char('u'),
            KeyCode::Char('j'),
            KeyCode::Char('k'),
            KeyCode::Down,
            KeyCode::Up,
            KeyCode::Enter,
            KeyCode::Char('v'),
            KeyCode::Char('/'),
            KeyCode::Char('m'),
            KeyCode::Char('Y'),
            KeyCode::Char('N'),
            KeyCode::Char(' '),
            KeyCode::Tab,
            KeyCode::BackTab,
            KeyCode::Backspace,
        ];
        plain.extend(('1'..='5').map(KeyCode::Char));
        for code in plain {
            let mut app = open();
            let before = world(&app);
            press(&mut app, code);
            check(&app, &before, &format!("{code:?}"));
        }
        // With Ctrl or Alt, even `y`, `n` and `Esc` do nothing.
        for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for code in [
                KeyCode::Char('y'),
                KeyCode::Char('n'),
                KeyCode::Esc,
                KeyCode::Char('q'),
                KeyCode::Enter,
                KeyCode::Char('x'),
            ] {
                let mut app = open();
                let before = world(&app);
                app.on_key(KeyEvent::new(code, modifiers));
                check(&app, &before, &format!("{modifiers:?} {code:?}"));
            }
        }
        // Ctrl-C still quits.
        let mut app = open();
        ctrl(&mut app, KeyCode::Char('c'));
        assert!(app.should_quit);
    }

    #[test]
    fn deleting_above_at_and_below_the_open_thread() {
        // Ines Okonkwo's thread (row 2) open in each case.
        let ines = "jj\n\u{1b}";

        // Below it, and the last row: the cursor moves up, the thread stays.
        let app = messaging_after(&format!("{ines}jxy"));
        assert_eq!(
            chat_names(&app),
            ["Maren Holt", "Ravi Tenorio", "Ines Okonkwo"]
        );
        assert_eq!(app.status, Some("Conversation deleted"));
        assert_eq!(app.chat_sel, 2, "the cursor moved up to the new last row");
        assert_eq!(app.open_chat, Some(2), "unchanged: it was above");
        assert_eq!(app.badge(Tab::Messaging), 2, "Felix was read");

        // Above it: one less, still Ines.
        let app = messaging_after(&format!("{ines}kxy"));
        assert_eq!(
            chat_names(&app),
            ["Maren Holt", "Ines Okonkwo", "Felix Abernathy"]
        );
        assert_eq!(app.chat_sel, 1, "the next row slid under the cursor");
        assert_eq!(app.open_chat, Some(1));
        assert_eq!(app.conversations[1].name, "Ines Okonkwo");
        assert_eq!(app.badge(Tab::Messaging), 1, "Ravi was unread");

        // The open thread itself: nothing is open.
        let app = messaging_after(&format!("{ines}xy"));
        assert_eq!(
            chat_names(&app),
            ["Maren Holt", "Ravi Tenorio", "Felix Abernathy"]
        );
        assert_eq!(app.chat_sel, 2, "Felix slid under the cursor");
        assert_eq!(app.open_chat, None);
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert_eq!(app.mode, Mode::Browse);
        // The other conversations keep their messages and flags.
        let seed = App::new();
        for (i, c) in app.conversations.iter().enumerate() {
            let j = seed.conversation_of(c.name).expect("a seed conversation");
            assert_eq!(messages(&app)[i], messages(&seed)[j], "{}", c.name);
            assert_eq!(c.unread, seed.conversations[j].unread, "{}", c.name);
        }
    }

    #[test]
    fn deleting_maren_with_ines_open_keeps_ines_open() {
        // The example in "Messaging": open Ines Okonkwo (row 2), back to the
        // list, up to Maren Holt (row 0), `x`, `y`.
        let mut app = messaging_after("jj\n\u{1b}kk");
        let reply = app.reply.clone();
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.confirm, None);
        assert_eq!(
            chat_names(&app),
            ["Ravi Tenorio", "Ines Okonkwo", "Felix Abernathy"]
        );
        assert_eq!(app.chat_sel, 0, "on Ravi");
        assert_eq!(app.open_chat, Some(1), "still Ines");
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(app.status, Some("Conversation deleted"));
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Browse));
        assert_eq!(app.reply, reply);
        // She is still a connection.
        assert!(app.is_connection(MAREN));
        assert_eq!(app.profile.connections, 312);
    }

    #[test]
    fn a_deleted_conversation_is_gone_but_its_person_can_be_messaged() {
        let deleted = || {
            let mut app = messaging_after("xy");
            assert_eq!(app.conversation_of(MAREN), None);
            app.status = None;
            app
        };
        let app = deleted();
        // Search no longer finds its messages, or it by her name (her post
        // still matches `maren`).
        assert!(app.search_hits("caching write-up").is_empty());
        assert!(
            !app.search_hits("maren")
                .iter()
                .any(|h| matches!(h, SearchHit::Conversation { .. }))
        );
        // The Send picker doesn't offer her.
        assert_eq!(
            recipient_names(&app, ""),
            ["Ravi Tenorio", "Ines Okonkwo", "Felix Abernathy"]
        );
        assert!(recipient_names(&app, "maren").is_empty());

        // Her profile offers a new message, and `m` opens her empty thread.
        let mut app = deleted();
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(viewing(&app), Some(MAREN));
        assert_eq!(app.profile_action(MAREN), Some(ProfileAction::NewMessage));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(viewing(&app), None);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!(app.new_chat, Some(MAREN));
        assert_eq!(chat_names(&app).len(), 3, "nothing added yet");
        // The first message creates a new conversation at the top.
        type_str(&mut app, "Hi again");
        press(&mut app, KeyCode::Enter);
        assert_eq!(chat_names(&app)[0], MAREN);
        assert_eq!(messages(&app)[0], [(true, "Hi again".to_owned(), 0)]);
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));

        // So does picking her in the New message picker.
        let mut app = deleted();
        press(&mut app, KeyCode::Char('n'));
        pick(&mut app, MAREN);
        assert_eq!(app.new_chat, Some(MAREN));
        assert_eq!(app.mode, Mode::Reply);
        assert_eq!(chat_names(&app).len(), 3);
    }

    #[test]
    fn a_deleted_congratulations_conversation_gives_casey_an_empty_thread_again() {
        // Send the congratulations, which creates his conversation at the
        // top, then delete it.
        let mut app = notifications_at(4);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        assert_eq!(chat_names(&app)[0], CASEY);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.confirm, Some(Confirm::DeleteConversation(CASEY)));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.conversation_of(CASEY), None);
        assert_eq!(app.open_chat, None, "his was the open thread");
        // His notification opens his empty thread with the draft again.
        press(&mut app, KeyCode::Char('5'));
        assert_eq!(app.notif_sel, 4);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.new_chat, Some(CASEY));
        assert_eq!(app.reply.text(), CONGRATULATIONS);
        assert_eq!(chat_names(&app).len(), 4);
    }

    #[test]
    fn deleting_a_removed_connections_conversation_leaves_no_way_to_message_them() {
        let mut app = maren_profile();
        type_str(&mut app, "xy");
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.conversation_of(MAREN), None);
        assert_eq!(
            app.profile_action(MAREN),
            Some(ProfileAction::Suggestion(4))
        );
        assert!(
            !app.connections("maren")
                .iter()
                .any(|&i| app.members[i].name == MAREN)
        );
        app.status = None;
        let before = world(&app);
        app.message(MAREN);
        assert_eq!(world(&app), before);
        assert_eq!(app.new_chat, None);
    }

    #[test]
    fn deleting_a_row_below_a_started_conversation_keeps_it_open() {
        let mut app = messaging_after("n");
        pick(&mut app, "Tobias Ferreira-Lund");
        type_str(&mut app, "Hi Tobias");
        press(&mut app, KeyCode::Enter);
        assert_eq!(chat_names(&app)[0], "Tobias Ferreira-Lund");
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
        press(&mut app, KeyCode::Esc);
        // Ravi Tenorio, now row 2.
        type_str(&mut app, "jj");
        type_str(&mut app, "xy");
        assert_eq!(
            chat_names(&app),
            [
                "Tobias Ferreira-Lund",
                "Maren Holt",
                "Ines Okonkwo",
                "Felix Abernathy"
            ]
        );
        assert_eq!(app.open_chat, Some(0), "still Tobias");
        assert_eq!(app.chat_sel, 2, "Ines slid under the cursor");
        // His thread still takes replies.
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Enter);
        type_str(&mut app, "Still there?");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.conversations[0].messages.len(), 2);
    }

    #[test]
    fn deleting_every_conversation_leaves_keys_that_do_nothing() {
        let mut app = messaging_after("jj\n\u{1b}");
        for _ in 0..4 {
            type_str(&mut app, "xy");
        }
        assert!(app.conversations.is_empty());
        assert_eq!((app.chat_sel, app.open_chat), (0, None));
        assert_eq!(app.badge(Tab::Messaging), 0);
        app.status = None;
        let before = world(&app);
        for code in [
            KeyCode::Enter,
            KeyCode::Char('j'),
            KeyCode::Char('k'),
            KeyCode::Down,
            KeyCode::Up,
            KeyCode::Char('v'),
            KeyCode::Char('u'),
            KeyCode::Char('x'),
            KeyCode::Char('y'),
        ] {
            press(&mut app, code);
            assert_eq!(world(&app), before, "{code:?}");
            assert_eq!(app.status, None, "{code:?}: no toast");
            assert_eq!(app.confirm, None, "{code:?}");
            assert_eq!(viewing(&app), None, "{code:?}");
            assert_eq!(app.mode, Mode::Browse, "{code:?}");
        }
        // `n` still starts a conversation, and it fills the list again.
        press(&mut app, KeyCode::Char('n'));
        assert!(app.new_message.is_some());
        pick(&mut app, "Ravi Tenorio");
        assert_eq!(app.new_chat, Some("Ravi Tenorio"), "an empty thread now");
        type_str(&mut app, "Coffee?");
        press(&mut app, KeyCode::Enter);
        assert_eq!(chat_names(&app), ["Ravi Tenorio"]);
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
        assert_eq!(messages(&app)[0], [(true, "Coffee?".to_owned(), 0)]);
    }

    #[test]
    fn u_and_x_are_typed_in_text_boxes_and_do_nothing_elsewhere() {
        // Typed in the reply box, acting on nothing.
        let mut app = messaging_after("\n");
        let flags = unread_flags(&app);
        type_str(&mut app, "uxyn");
        assert_eq!(app.reply.text(), "uxyn");
        assert_eq!(unread_flags(&app), flags);
        assert_eq!(app.confirm, None);
        assert_eq!(chat_names(&app).len(), 4);
        // And in an empty thread's.
        let mut app = messaging_after("n");
        pick(&mut app, "Hana Sorensen");
        type_str(&mut app, "ux");
        assert_eq!(app.reply.text(), "ux");
        assert_eq!(app.confirm, None);
        assert_eq!(app.new_chat, Some("Hana Sorensen"));

        // Typed in search over Messaging, the composer, the comment box, the
        // Send picker and the New message picker.
        let boxes: [(&str, &[KeyCode]); 5] = [
            ("search", &[KeyCode::Char('4'), KeyCode::Char('/')]),
            ("composer", &[KeyCode::Char('p')]),
            ("comment box", &[KeyCode::Enter, KeyCode::Char('c')]),
            ("send picker", &[KeyCode::Char('s')]),
            ("new message", &[KeyCode::Char('4'), KeyCode::Char('n')]),
        ];
        for (what, keys) in boxes {
            let mut app = App::new();
            for &k in keys {
                press(&mut app, k);
            }
            let flags = unread_flags(&app);
            type_str(&mut app, "ux");
            let typed = match what {
                "search" => app.search.as_ref().map(|b| b.query.text().to_owned()),
                "composer" => Some(app.draft.text().to_owned()),
                "comment box" => Some(app.comment_draft.text().to_owned()),
                "send picker" => app.send.as_ref().map(|b| b.query.text().to_owned()),
                _ => app.new_message.as_ref().map(|b| b.query.text().to_owned()),
            };
            assert_eq!(typed.as_deref(), Some("ux"), "{what}");
            assert_eq!(unread_flags(&app), flags, "{what}");
            assert_eq!(app.confirm, None, "{what}");
            assert_eq!(chat_names(&app).len(), 4, "{what}");
        }

        // `u` does nothing in the feed, the post view, on My Network, Jobs,
        // Notifications and a profile; `x` nothing in the feed and on Jobs.
        let places: [(&str, &[KeyCode], &[char]); 7] = [
            ("feed", &[], &['u', 'x']),
            ("post view", &[KeyCode::Enter], &['u']),
            ("network", &[KeyCode::Char('2')], &['u']),
            ("jobs", &[KeyCode::Char('3')], &['u', 'x']),
            ("notifications", &[KeyCode::Char('5')], &['u']),
            ("profile", &[KeyCode::Char('v')], &['u']),
            (
                "profile from messaging",
                &[KeyCode::Char('4'), KeyCode::Char('v')],
                &['u'],
            ),
        ];
        for (what, keys, inert) in places {
            for &ch in inert {
                let mut app = App::new();
                for &k in keys {
                    press(&mut app, k);
                }
                app.status = None;
                let before = world(&app);
                let open = viewing(&app);
                press(&mut app, KeyCode::Char(ch));
                assert_eq!(world(&app), before, "{what} {ch}");
                assert_eq!(viewing(&app), open, "{what} {ch}");
                assert_eq!(app.status, None, "{what} {ch}");
                assert_eq!(app.confirm, None, "{what} {ch}");
                assert_eq!(app.notifications.len(), 5, "{what} {ch}");
            }
        }
    }

    // -------------------------------------------------- Messaging filters

    /// Messaging, with the list focused, after `keys`: `\n` is Enter and
    /// `\u{1b}` Esc. The toast is cleared.
    fn messaging(keys: &str) -> App {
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
        app.status = None;
        app
    }

    /// The names the Messaging list shows, top to bottom.
    fn shown_names(app: &App) -> Vec<&'static str> {
        app.shown_chats()
            .into_iter()
            .map(|i| app.conversations[i].name)
            .collect()
    }

    /// Whose conversation is under the cursor, if any.
    fn under_cursor(app: &App) -> Option<&'static str> {
        app.selected_chat().map(|i| app.conversations[i].name)
    }

    /// Whose conversation is the open thread, if any.
    fn open_name(app: &App) -> Option<&'static str> {
        app.open_chat.map(|i| app.conversations[i].name)
    }

    fn starred_flags(app: &App) -> Vec<bool> {
        app.conversations.iter().map(|c| c.starred).collect()
    }

    const RAVI: &str = "Ravi Tenorio";
    const INES: &str = "Ines Okonkwo";
    const FELIX: &str = "Felix Abernathy";

    #[test]
    fn s_stars_and_unstars_the_row_under_the_cursor() {
        assert_eq!(starred_flags(&App::new()), [false; 4], "no seed star");
        // Maren Holt's thread open, the cursor on Ines Okonkwo.
        let mut app = messaging("\n\u{1b}jj");
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(INES), Some(MAREN))
        );
        let before = world(&app);
        let names = chat_names(&app);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Starred"));
        assert_eq!(starred_flags(&app), [false, false, true, false]);
        // Nothing else: not the order, the cursor, the open thread, the
        // messages, `unread`, the reply draft or the badge.
        assert_eq!(world(&app), before);
        assert_eq!(chat_names(&app), names);
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(app.chat_filter, ChatFilter::All);
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Unstarred"));
        assert_eq!(starred_flags(&app), [false; 4]);
        assert_eq!(world(&app), before);

        // An unread row keeps `unread`, and the badge with it.
        let mut app = messaging("j");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(starred_flags(&app), [false, true, false, false]);
        assert!(app.conversations[1].unread);
        assert_eq!(app.badge(Tab::Messaging), 2);
        assert_eq!(app.open_chat, None, "starring opens nothing");
        assert_eq!(app.mode, Mode::Browse);
    }

    #[test]
    fn f_cycles_all_unread_and_starred_and_wraps() {
        let mut app = messaging("");
        assert_eq!(app.chat_filter, ChatFilter::All, "the default");
        assert_eq!(shown_names(&app), [MAREN, RAVI, INES, FELIX]);
        let mut seen = Vec::new();
        for _ in 0..3 {
            press(&mut app, KeyCode::Char('f'));
            assert_eq!(app.status, None, "no toast");
            seen.push((app.chat_filter, shown_names(&app), under_cursor(&app)));
        }
        assert_eq!(
            seen,
            [
                (ChatFilter::Unread, vec![MAREN, RAVI], Some(MAREN)),
                (ChatFilter::Starred, vec![], None),
                (ChatFilter::All, vec![MAREN, RAVI, INES, FELIX], Some(MAREN)),
            ]
        );
        assert_eq!(app.badge(Tab::Messaging), 2, "the badge ignores the filter");
        assert_eq!(app.open_chat, None);
    }

    #[test]
    fn f_keeps_the_selected_conversation_or_falls_to_the_first_shown() {
        // Ravi Tenorio is unread: `Unread` keeps him.
        let mut app = messaging("j");
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(under_cursor(&app), Some(RAVI));
        // Ines Okonkwo is read: `Unread` falls to Maren Holt.
        let mut app = messaging("jj");
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(under_cursor(&app), Some(MAREN));
        // Felix Abernathy starred, the cursor back on Ravi Tenorio: `Unread`
        // keeps Ravi, `Starred` falls to Felix, and `All` keeps Felix.
        let mut app = messaging("jjjskk");
        assert_eq!(under_cursor(&app), Some(RAVI));
        let open = app.open_chat;
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(under_cursor(&app), Some(RAVI));
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![FELIX], Some(FELIX))
        );
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(
            (app.chat_filter, under_cursor(&app)),
            (ChatFilter::All, Some(FELIX))
        );
        assert_eq!(app.chat_sel, 3);
        assert_eq!(app.open_chat, open, "no filter change opens anything");

        // `j` and `k` move through the shown rows only, stopping at both
        // ends.
        let mut app = messaging("sjjjsf");
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(shown_names(&app), [MAREN, FELIX]);
        assert_eq!(under_cursor(&app), Some(MAREN));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(under_cursor(&app), Some(FELIX));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(under_cursor(&app), Some(FELIX));
        press(&mut app, KeyCode::Char('k'));
        press(&mut app, KeyCode::Char('k'));
        assert_eq!(under_cursor(&app), Some(MAREN));
    }

    #[test]
    fn the_messaging_filter_is_kept_like_a_selection() {
        let mut app = messaging("jf");
        for keys in ["1", "4", "\t", "4", "/", "\u{1b}", "v", "\u{1b}"] {
            for ch in keys.chars() {
                press(
                    &mut app,
                    match ch {
                        '\t' => KeyCode::Tab,
                        '\u{1b}' => KeyCode::Esc,
                        ch => KeyCode::Char(ch),
                    },
                );
            }
            assert_eq!(app.chat_filter, ChatFilter::Unread, "after {keys:?}");
            assert_eq!(under_cursor(&app), Some(RAVI), "after {keys:?}");
        }
        assert_eq!(app.tab, Tab::Messaging);
        // Not persisted: a new run starts on `All`.
        assert_eq!(App::new().chat_filter, ChatFilter::All);
        // The Jobs filter and the Messaging one are separate.
        assert_eq!(app.job_filter, JobFilter::All);
        let mut jobs = jobs_tab();
        press(&mut jobs, KeyCode::Char('f'));
        assert_eq!(jobs.chat_filter, ChatFilter::All);
    }

    #[test]
    fn the_seed_example_reads_its_way_to_inbox_zero() {
        let mut app = messaging("f");
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!(shown_names(&app), [MAREN, RAVI]);
        assert_eq!(app.badge(Tab::Messaging), 2);

        // Enter: Maren Holt's thread opens, and she leaves the list.
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode, Mode::Reply, "the reply box is focused");
        assert_eq!(open_name(&app), Some(MAREN));
        assert!(!app.conversations[0].unread);
        assert_eq!(shown_names(&app), [RAVI]);
        assert_eq!(under_cursor(&app), Some(RAVI));
        assert_eq!(app.badge(Tab::Messaging), 1);
        assert_eq!(app.chat_filter, ChatFilter::Unread);

        // Esc, Enter: Ravi Tenorio's, and the list is empty.
        press(&mut app, KeyCode::Esc);
        assert_eq!(open_name(&app), Some(MAREN), "still open after Esc");
        press(&mut app, KeyCode::Enter);
        assert_eq!(open_name(&app), Some(RAVI));
        assert_eq!(app.mode, Mode::Reply);
        assert!(shown_names(&app).is_empty());
        assert_eq!(under_cursor(&app), None);
        assert_eq!(app.badge(Tab::Messaging), 0);

        // Esc, f: Starred, empty too. f: All, the cursor on the first.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.chat_filter, ChatFilter::Starred);
        assert!(shown_names(&app).is_empty());
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(shown_names(&app), [MAREN, RAVI, INES, FELIX]);
        assert_eq!(under_cursor(&app), Some(MAREN));
        assert_eq!(open_name(&app), Some(RAVI), "the open thread never moved");
        assert_eq!(app.status, None);
    }

    #[test]
    fn enter_under_unread_on_the_last_row_moves_the_cursor_up() {
        let mut app = messaging("fj");
        assert_eq!(under_cursor(&app), Some(RAVI));
        press(&mut app, KeyCode::Enter);
        assert_eq!(open_name(&app), Some(RAVI));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![MAREN], Some(MAREN))
        );
        // Under `Starred` and `All` the opened row stays under the cursor.
        let app = messaging("jsff\n");
        assert_eq!(open_name(&app), Some(RAVI));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![RAVI], Some(RAVI))
        );
        let app = messaging("j\n");
        assert_eq!((app.chat_sel, app.open_chat), (1, Some(1)));
    }

    #[test]
    fn u_under_unread_and_s_under_starred_drop_the_row() {
        // `u` under Unread: marked read, it leaves, the next slides up.
        let mut app = messaging("f");
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.status, Some("Marked as read"));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![RAVI], Some(RAVI))
        );
        assert_eq!(app.badge(Tab::Messaging), 1);
        press(&mut app, KeyCode::Char('u'));
        assert!(shown_names(&app).is_empty());
        assert_eq!(under_cursor(&app), None);
        assert_eq!(app.open_chat, None, "u opens nothing");
        // On the last row the cursor moves up.
        let mut app = messaging("fj");
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![MAREN], Some(MAREN))
        );

        // `u` under All and Starred: the row stays.
        let app = messaging("u");
        assert_eq!(
            (shown_names(&app).len(), under_cursor(&app)),
            (4, Some(MAREN))
        );
        let mut app = messaging("sjjsff");
        assert_eq!(
            (app.chat_filter, under_cursor(&app)),
            (ChatFilter::Starred, Some(MAREN))
        );
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.status, Some("Marked as read"));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![MAREN, INES], Some(MAREN))
        );
        press(&mut app, KeyCode::Char('u'));
        assert_eq!(app.status, Some("Marked as unread"));
        assert_eq!(shown_names(&app), [MAREN, INES]);

        // `s` under Starred: unstarred, it leaves, the next slides up.
        let mut app = messaging("sjjsff");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Unstarred"));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![INES], Some(INES))
        );
        // On the last row the cursor moves up.
        let mut app = messaging("sjjsffj");
        assert_eq!(under_cursor(&app), Some(INES));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![MAREN], Some(MAREN))
        );
        press(&mut app, KeyCode::Char('s'));
        assert!(shown_names(&app).is_empty());

        // `s` under Unread stars and the row stays.
        let mut app = messaging("fj");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(app.status, Some("Starred"));
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![MAREN, RAVI], Some(RAVI))
        );
    }

    #[test]
    fn deleting_under_a_filter_keeps_the_row_and_the_open_thread() {
        // (setup, starred rows, filter presses, cursor moves, open after,
        // shown after, under the cursor after)
        type Case = (
            &'static str,
            &'static [usize],
            &'static str,
            Option<&'static str>,
            &'static [&'static str],
            Option<&'static str>,
        );
        let cases: [Case; 5] = [
            // Maren open, above Ravi, who is deleted from Starred.
            (
                "\n\u{1b}",
                &[1, 3],
                "ff",
                Some(MAREN),
                &[FELIX],
                Some(FELIX),
            ),
            // Felix open, below Ravi, deleted from Starred's last row.
            (
                "jjj\n\u{1b}",
                &[0, 1],
                "ffj",
                Some(FELIX),
                &[MAREN],
                Some(MAREN),
            ),
            // Ravi open and deleted.
            ("j\n\u{1b}", &[1, 2], "ff", None, &[INES], Some(INES)),
            // Ines open, below Maren, who is deleted from Unread.
            ("jj\n\u{1b}", &[], "f", Some(INES), &[RAVI], Some(RAVI)),
            // The only starred one deleted: an empty list.
            ("", &[3], "ff", None, &[], None),
        ];
        for (open, stars, filter, open_after, shown_after, cursor_after) in cases {
            let mut app = messaging(open);
            for &i in stars {
                app.conversations[i].starred = true;
            }
            for ch in filter.chars() {
                press(&mut app, KeyCode::Char(ch));
            }
            let name = under_cursor(&app).expect("a row to delete");
            let unread = app.badge(Tab::Messaging);
            let was_unread = app.conversations[app.chat_sel].unread;
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(app.confirm, Some(Confirm::DeleteConversation(name)));
            press(&mut app, KeyCode::Char('y'));
            let what = format!("{open:?} {filter:?} deleting {name}");
            assert_eq!(app.status, Some("Conversation deleted"), "{what}");
            assert!(!chat_names(&app).contains(&name), "{what}");
            assert_eq!(chat_names(&app).len(), 3, "{what}");
            assert_eq!(open_name(&app), open_after, "{what}");
            assert_eq!(shown_names(&app), shown_after, "{what}");
            assert_eq!(under_cursor(&app), cursor_after, "{what}");
            assert!(app.chat_sel < app.conversations.len(), "{what}");
            assert_eq!(
                app.badge(Tab::Messaging),
                unread - usize::from(was_unread),
                "{what}"
            );
            assert_ne!(app.chat_filter, ChatFilter::All, "{what}: the filter stays");
        }
    }

    /// Searches `query` and jumps to `name`'s conversation in the results.
    fn jump_to_chat(app: &mut App, query: &str, name: &str) {
        let down = app
            .search_hits(query)
            .iter()
            .position(|hit| {
                matches!(hit, SearchHit::Conversation { chat, .. }
                    if app.conversations[*chat].name == name)
            })
            .unwrap_or_else(|| panic!("{query} finds {name}"));
        jump(app, query, down);
    }

    #[test]
    fn a_search_jump_shows_the_conversation_even_when_the_filter_hides_it() {
        // Under Unread, opening marks it read, so the filter goes to All.
        let mut app = messaging("f");
        jump_to_chat(&mut app, "agenda", RAVI);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(RAVI), Some(RAVI))
        );
        assert_eq!(app.mode, Mode::Reply);
        assert_eq!(app.badge(Tab::Messaging), 1);
        // From another tab too.
        let mut app = messaging("f1");
        jump_to_chat(&mut app, "next typo", FELIX);
        assert_eq!(
            (app.tab, app.chat_filter),
            (Tab::Messaging, ChatFilter::All)
        );
        assert_eq!(under_cursor(&app), Some(FELIX));

        // Under Starred, a starred one keeps the filter; another doesn't.
        let mut app = messaging("sff");
        assert_eq!(shown_names(&app), [MAREN]);
        jump_to_chat(&mut app, "caching", MAREN);
        assert_eq!(app.chat_filter, ChatFilter::Starred, "it shows her");
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(MAREN), Some(MAREN))
        );
        press(&mut app, KeyCode::Esc);
        jump_to_chat(&mut app, "next typo", FELIX);
        assert_eq!(app.chat_filter, ChatFilter::All, "it would hide him");
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(FELIX), Some(FELIX))
        );

        // Search finds every conversation, whatever the filter.
        let app = messaging("ff");
        assert!(shown_names(&app).is_empty());
        for (query, name) in [("caching", MAREN), ("agenda", RAVI), ("typo", FELIX)] {
            assert!(
                app.search_hits(query).iter().any(|h| matches!(h,
                    SearchHit::Conversation { chat, .. } if app.conversations[*chat].name == name)),
                "{query}"
            );
        }
    }

    #[test]
    fn the_new_message_picker_under_unread() {
        // Someone you talk to: the filter goes back to All.
        let mut app = new_message_after(&[KeyCode::Char('f')]);
        pick(&mut app, RAVI);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(RAVI), Some(RAVI))
        );
        assert_eq!(app.mode, Mode::Reply);

        // A new person: nothing changes until the first message.
        let mut app = new_message_after(&[KeyCode::Char('j'), KeyCode::Char('f')]);
        let tobias = "Tobias Ferreira-Lund";
        pick(&mut app, tobias);
        assert_eq!(app.new_chat, Some(tobias));
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!((app.chat_sel, app.open_chat), (1, None));
        assert_eq!(shown_names(&app), [MAREN, RAVI]);
        type_str(&mut app, "Hi");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(chat_names(&app)[0], tobias, "at the top");
        assert!(!app.conversations[0].unread && !app.conversations[0].starred);
        assert_eq!((app.chat_sel, app.open_chat), (0, Some(0)));
        assert_eq!(under_cursor(&app), Some(tobias));
        assert_eq!(app.badge(Tab::Messaging), 2);

        // Esc instead: the filter and the cursor as they were.
        let mut app = new_message_after(&[KeyCode::Char('j'), KeyCode::Char('f')]);
        pick(&mut app, tobias);
        type_str(&mut app, "Hi");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!((under_cursor(&app), app.open_chat), (Some(RAVI), None));
        assert_eq!(chat_names(&app).len(), 4);

        // Under Starred the first message goes back to All too.
        let mut app =
            new_message_after(&[KeyCode::Char('s'), KeyCode::Char('f'), KeyCode::Char('f')]);
        pick(&mut app, tobias);
        assert_eq!(app.chat_filter, ChatFilter::Starred);
        type_str(&mut app, "Hi");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(under_cursor(&app), Some(tobias));
        assert_eq!(open_name(&app), Some(tobias));
    }

    #[test]
    fn m_on_a_profile_and_the_casey_notification_under_a_filter() {
        // `m` on Maren Holt's profile from Home, the list on Unread.
        let mut app = messaging("fj1v");
        assert_eq!(viewing(&app), Some(MAREN));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(
            (app.tab, app.chat_filter),
            (Tab::Messaging, ChatFilter::All)
        );
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(MAREN), Some(MAREN))
        );
        // Starred and her starred: kept.
        let mut app = messaging("sff1v");
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.chat_filter, ChatFilter::Starred);
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(MAREN), Some(MAREN))
        );
        // `m` on Tobias Ferreira-Lund's (no conversation): an empty thread,
        // nothing else changes.
        let mut app = messaging("fj1jv");
        assert_eq!(viewing(&app), Some("Tobias Ferreira-Lund"));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.new_chat, Some("Tobias Ferreira-Lund"));
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!((under_cursor(&app), app.open_chat), (Some(RAVI), None));

        // Casey Lindqvist with no conversation, under Unread: his empty
        // thread changes neither, and the congratulations goes to All.
        let mut app = messaging("fj");
        press(&mut app, KeyCode::Char('5'));
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.new_chat, Some(CASEY));
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!((under_cursor(&app), app.open_chat), (Some(RAVI), None));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(CASEY), Some(CASEY))
        );

        // With his conversation, marked unread, under Starred: All.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Char('f'));
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.chat_filter, ChatFilter::Starred);
        press(&mut app, KeyCode::Char('5'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(CASEY), Some(CASEY))
        );
        assert!(!app.conversations[0].unread);
        assert_eq!(app.reply.text(), CONGRATULATIONS);
        // Under Unread, where he shows until opening reads him: All.
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(shown_names(&app)[0], CASEY);
        press(&mut app, KeyCode::Char('5'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.chat_filter, ChatFilter::All);
        assert_eq!(
            (under_cursor(&app), open_name(&app)),
            (Some(CASEY), Some(CASEY))
        );
    }

    #[test]
    fn an_empty_filtered_list_ignores_every_row_key() {
        // Starred, empty, with nothing open; Unread, emptied by `u`, with
        // Ines Okonkwo's thread open; and Unread with no conversations.
        let mut none = messaging("xyxyxyxy");
        press(&mut none, KeyCode::Char('f'));
        let states = [
            ("starred", messaging("ff")),
            ("unread", messaging("jj\n\u{1b}kkujuf")),
            ("no conversations", none),
        ];
        for (what, state) in states {
            assert!(shown_names(&state).is_empty(), "{what}");
            assert_eq!(under_cursor(&state), None, "{what}");
            for code in [
                KeyCode::Enter,
                KeyCode::Char('j'),
                KeyCode::Char('k'),
                KeyCode::Down,
                KeyCode::Up,
                KeyCode::Char('v'),
                KeyCode::Char('u'),
                KeyCode::Char('x'),
                KeyCode::Char('s'),
            ] {
                let mut app = messaging("");
                app.conversations = state.conversations.clone();
                app.chat_sel = state.chat_sel;
                app.chat_filter = state.chat_filter;
                app.open_chat = state.open_chat;
                let before = world(&app);
                let stars = starred_flags(&app);
                press(&mut app, code);
                assert_eq!(world(&app), before, "{what} {code:?}");
                assert_eq!(starred_flags(&app), stars, "{what} {code:?}");
                assert_eq!(app.status, None, "{what} {code:?}");
                assert_eq!(app.confirm, None, "{what} {code:?}");
                assert_eq!(app.profile_page, None, "{what} {code:?}");
                assert_eq!(app.chat_filter, state.chat_filter, "{what} {code:?}");
            }
            // `f` and `n` still work.
            let mut app = state;
            let filter = app.chat_filter;
            press(&mut app, KeyCode::Char('f'));
            assert_eq!(app.chat_filter, filter.next(), "{what}");
            press(&mut app, KeyCode::Char('n'));
            assert!(app.new_message.is_some(), "{what}");
        }
        // The open thread stays open on the emptied Unread list.
        let app = messaging("jj\n\u{1b}kkujuf");
        assert_eq!(open_name(&app), Some(INES));
    }

    #[test]
    fn s_and_f_are_typed_in_text_boxes_and_do_nothing_elsewhere() {
        // Typed in the reply box, an empty thread's and the New message
        // picker, with nothing starred or filtered.
        let mut reply = messaging("\n");
        type_str(&mut reply, "sf");
        assert_eq!(reply.reply.text(), "sf");
        let mut empty = new_message_after(&[]);
        pick(&mut empty, "Tobias Ferreira-Lund");
        type_str(&mut empty, "sf");
        assert_eq!(empty.reply.text(), "sf");
        let mut picker = new_message_after(&[]);
        type_str(&mut picker, "sf");
        assert_eq!(to_filter(&picker), Some("sf"));
        let mut search = messaging("/");
        type_str(&mut search, "sf");
        assert_eq!(query_of(&search).text(), "sf");
        for app in [&reply, &empty, &picker, &search] {
            assert_eq!(starred_flags(app), [false; 4]);
            assert_eq!(app.chat_filter, ChatFilter::All);
            assert_eq!(app.status, None);
        }

        // Nothing at all on My Network, Notifications and profiles.
        let places: [(&str, &str); 4] = [
            ("network", "2"),
            ("notifications", "5"),
            ("profile from messaging", "v"),
            ("profile from home", "1v"),
        ];
        for (what, keys) in places {
            for ch in ['s', 'f'] {
                let mut app = messaging(keys);
                let before = world(&app);
                let page = app.profile_page;
                press(&mut app, KeyCode::Char(ch));
                assert_eq!(world(&app), before, "{what} {ch}");
                assert_eq!(app.profile_page, page, "{what} {ch}");
                assert_eq!(starred_flags(&app), [false; 4], "{what} {ch}");
                assert_eq!(app.chat_filter, ChatFilter::All, "{what} {ch}");
                assert_eq!(app.job_filter, JobFilter::All, "{what} {ch}");
                assert_eq!(app.status, None, "{what} {ch}");
                assert!(app.send.is_none(), "{what} {ch}");
            }
        }
    }

    #[test]
    fn replies_and_shared_posts_never_move_a_conversation_in_or_out() {
        // A reply to Maren Holt's thread under Starred.
        let mut app = messaging("sff\n");
        type_str(&mut app, "hello");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.chat_filter, ChatFilter::Starred);
        assert_eq!(shown_names(&app), [MAREN]);
        assert_eq!(app.conversations[0].messages.len(), 4);
        // A post shared to Ravi Tenorio, unread, under Unread.
        let mut app = messaging("fj1s");
        type_str(&mut app, "ravi");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.status, Some("Post sent"));
        press(&mut app, KeyCode::Char('4'));
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!(
            (shown_names(&app), under_cursor(&app)),
            (vec![MAREN, RAVI], Some(RAVI))
        );
        assert!(app.conversations[1].unread);
        // The Send picker offers every conversation, whatever the filter.
        let mut app = messaging("ff1");
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(recipient_names(&app, ""), [MAREN, RAVI, INES, FELIX]);
    }

    #[test]
    fn f_on_messaging_steps_its_own_filter_not_the_jobs_one() {
        let mut app = jobs_tab();
        press(&mut app, KeyCode::Char('f'));
        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.chat_filter, ChatFilter::Unread);
        assert_eq!(app.job_filter, JobFilter::Remote);
        // From the reply box it is typed instead.
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('f'));
        assert_eq!(app.reply.text(), "f");
        assert_eq!(app.chat_filter, ChatFilter::Unread);
    }

    // ------------------------------------------------------------ Undo

    /// The whole app as text, but the toast and the undo offer: what undoing
    /// must put back exactly, tab, mode, every list, selection, filter and
    /// draft included.
    fn everything(app: &App) -> String {
        let mut app = app.clone();
        app.status = None;
        app.undo = None;
        format!("{app:?}")
    }

    fn z(app: &mut App) {
        press(app, KeyCode::Char('z'));
    }

    /// Presses `x`, then `z`, on Notifications, and checks the notification
    /// under the cursor comes back exactly where it was, selected.
    fn assert_notification_undone(app: &mut App, what: &str) {
        let before = everything(app);
        let row = app.notif_sel;
        let text = app.notifications[row].text;
        let len = app.notifications.len();
        let markers_before = markers(app);
        press(app, KeyCode::Char('x'));
        assert_eq!(app.status, Some("Notification deleted"), "{what}");
        assert!(app.undo.is_some(), "{what}: the offer");
        assert_eq!(app.notifications.len(), len - 1, "{what}");
        z(app);
        assert_eq!(app.status, Some("Notification restored"), "{what}");
        assert!(app.undo.is_none(), "{what}: once");
        assert_eq!(everything(app), before, "{what}");
        assert_eq!(app.notif_sel, row, "{what}: selected");
        assert_eq!(app.notifications[row].text, text, "{what}");
        assert_eq!(markers(app), markers_before, "{what}: the visit goes on");
        assert_eq!(app.tab, Tab::Notifications, "{what}");
    }

    #[test]
    fn z_puts_a_deleted_notification_back_where_it_was() {
        // Top, middle and last, each with the seed's markers.
        for row in [0, 2, 4] {
            let mut app = notifications_at(row);
            assert_notification_undone(&mut app, &format!("row {row}"));
            assert_eq!(markers(&app), SEED_MARKERS);
            assert_eq!(app.badge(Tab::Notifications), 0);
        }
        // An unread one deleted from the list (as no visit would leave it):
        // it comes back unread, and the badge back up.
        let mut app = notifications_at(1);
        app.notifications[1].unread = true;
        assert_eq!(app.badge(Tab::Notifications), 1);
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.badge(Tab::Notifications), 0);
        z(&mut app);
        assert!(app.notifications[1].unread && app.notifications[1].is_new);
        assert_eq!(app.badge(Tab::Notifications), 1);
        // The only one: an empty list comes back with it.
        let mut app = notifications_at(0);
        for _ in 0..4 {
            press(&mut app, KeyCode::Char('x'));
        }
        assert_eq!(texts(&app), [App::new().notifications[4].text]);
        let before = everything(&app);
        press(&mut app, KeyCode::Char('x'));
        assert!(app.notifications.is_empty());
        z(&mut app);
        assert_eq!(everything(&app), before);
        assert_eq!(
            app.notification_target(),
            App::new().notifications[4].target
        );
        // Its target comes back too: Casey's opens his message again.
        let mut app = notifications_at(4);
        press(&mut app, KeyCode::Char('x'));
        z(&mut app);
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!(app.reply.text(), CONGRATULATIONS);
    }

    /// Maren Holt's post view, with comment `index` selected and every
    /// comment made yours, so `x` deletes any of them.
    fn your_comments_on_marens_post(index: usize) -> App {
        let mut app = maren_post_view();
        let you = app.profile.name;
        for c in &mut app.posts[0].comments {
            c.author = you;
        }
        for _ in 0..index {
            press(&mut app, KeyCode::Char('j'));
        }
        assert_eq!(app.mode, Mode::PostDetail { comment: index });
        app
    }

    #[test]
    fn z_puts_a_deleted_comment_back_where_it_was() {
        let len = App::new().posts[0].comments.len();
        assert_eq!(len, 3);
        for index in [0, 1, 2] {
            let mut app = your_comments_on_marens_post(index);
            let before = everything(&app);
            let seed = bodies(&app, 0);
            press(&mut app, KeyCode::Char('x'));
            assert_eq!(app.status, Some("Comment deleted"));
            assert_eq!(app.posts[0].comments.len(), 2, "{index}");
            z(&mut app);
            assert_eq!(app.status, Some("Comment restored"), "{index}");
            assert_eq!(everything(&app), before, "{index}");
            assert_eq!(bodies(&app, 0), seed, "{index}");
            assert_eq!(app.mode, Mode::PostDetail { comment: index }, "{index}");
            assert!(app.is_yours(index), "{index}");
        }
        // The only comment, on Lucia Brandt's post: it was "No comments yet"
        // after the delete, and the comment comes back selected.
        let mut app = App::new();
        assert!(app.posts[7].comments.is_empty());
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Floor three thanks you");
        press(&mut app, KeyCode::Enter);
        let before = everything(&app);
        press(&mut app, KeyCode::Char('x'));
        assert!(app.posts[7].comments.is_empty());
        z(&mut app);
        assert_eq!(everything(&app), before);
        assert_eq!(bodies(&app, 7), ["Floor three thanks you"]);
        assert_eq!(app.mode, Mode::PostDetail { comment: 0 });
        // Search finds it again.
        assert!(
            app.search_hits("floor three")
                .contains(&SearchHit::Comment {
                    post: 7,
                    comment: 0
                })
        );
    }

    #[test]
    fn a_comment_deleted_from_a_repost_card_comes_back_to_the_original() {
        let mut app = App::new();
        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Char('k'));
        assert!(app.feed[app.post_sel].repost);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('c'));
        type_str(&mut app, "Mine");
        press(&mut app, KeyCode::Enter);
        let before = everything(&app);
        press(&mut app, KeyCode::Char('x'));
        z(&mut app);
        assert_eq!(everything(&app), before);
        assert_eq!(
            app.posts[0].comments.last().map(|c| c.body.as_str()),
            Some("Mine")
        );
        assert_eq!(app.post_sel, 0, "still on the repost card");
    }

    /// Deletes the conversation under the cursor with `x` and `y`, then
    /// undoes it with `z`, checking everything is back as before `x`.
    fn assert_conversation_undone(app: &mut App, what: &str) {
        let before = everything(app);
        let name = under_cursor(app).expect("a row to delete");
        let shown = shown_names(app);
        let open = open_name(app);
        let badge = app.badge(Tab::Messaging);
        let filter = app.chat_filter;
        press(app, KeyCode::Char('x'));
        press(app, KeyCode::Char('y'));
        assert_eq!(app.status, Some("Conversation deleted"), "{what}");
        assert!(!chat_names(app).contains(&name), "{what}");
        assert!(app.undo.is_some(), "{what}: the offer");
        z(app);
        assert_eq!(app.status, Some("Conversation restored"), "{what}");
        assert_eq!(app.confirm, None, "{what}: the confirm stays closed");
        assert!(app.undo.is_none(), "{what}: once");
        assert_eq!(everything(app), before, "{what}");
        assert_eq!(under_cursor(app), Some(name), "{what}: under the cursor");
        assert_eq!(shown_names(app), shown, "{what}");
        assert_eq!(open_name(app), open, "{what}: the same open thread");
        assert_eq!(app.badge(Tab::Messaging), badge, "{what}");
        assert_eq!(app.chat_filter, filter, "{what}");
        let chat = app.conversation_of(name).expect("back");
        assert!(app.send_recipients("").contains(&chat), "{what}: Send");
        assert!(
            app.search_hits(name)
                .iter()
                .any(|h| matches!(h, SearchHit::Conversation { chat: c, .. } if *c == chat)),
            "{what}: search"
        );
    }

    #[test]
    fn z_puts_a_deleted_conversation_back_where_it_was() {
        // Under All: (keys, open thread before) for the top row with the
        // open thread below it, a middle row that is the open thread, the
        // last row with the open thread above it, and a row with none open.
        let cases: [(&str, Option<&str>, &str); 4] = [
            ("jj\n\u{1b}kk", Some(INES), MAREN),
            ("j\n\u{1b}", Some(RAVI), RAVI),
            ("\n\u{1b}jjj", Some(MAREN), FELIX),
            ("jj", None, INES),
        ];
        for (keys, open, name) in cases {
            let mut app = messaging(keys);
            assert_eq!((open_name(&app), under_cursor(&app)), (open, Some(name)));
            assert_conversation_undone(&mut app, keys);
            // Its thread is back on the right when it was the open one.
            assert_eq!(
                app.open_chat == app.conversation_of(name),
                open == Some(name)
            );
        }
        // The only one left: an empty list comes back with it.
        let mut app = messaging("xyxyxy");
        assert_eq!(chat_names(&app), [FELIX]);
        assert_conversation_undone(&mut app, "the only one");
        // Its messages, unread and starred flags come back as they were.
        let mut app = messaging("s");
        let seed = messages(&app);
        let flags = (unread_flags(&app), starred_flags(&app));
        assert_conversation_undone(&mut app, "starred and unread");
        assert_eq!(messages(&app), seed);
        assert_eq!((unread_flags(&app), starred_flags(&app)), flags);
    }

    #[test]
    fn a_conversation_deleted_under_a_filter_comes_back_under_the_cursor() {
        // (setup, starred rows, filter presses then moves, open, under the
        // cursor): the open thread above, at and below the deleted row,
        // under Unread and under Starred, and the only shown row.
        type Case = (
            &'static str,
            &'static [usize],
            &'static str,
            Option<&'static str>,
            &'static str,
        );
        let cases: [Case; 8] = [
            // Unread: Maren open (read, so hidden) above Ravi, the only one.
            ("\n\u{1b}", &[], "f", Some(MAREN), RAVI),
            // Unread: Ravi open and marked unread again, deleted.
            ("j\n\u{1b}u", &[], "fj", Some(RAVI), RAVI),
            // Unread: Ines open, below Maren, who is deleted.
            ("jj\n\u{1b}", &[], "f", Some(INES), MAREN),
            // Unread: Felix open, below Ravi, the last row.
            ("jjj\n\u{1b}", &[], "fj", Some(FELIX), RAVI),
            // Starred: Maren open, above Ravi.
            ("\n\u{1b}", &[1, 3], "ff", Some(MAREN), RAVI),
            // Starred: Ravi open and deleted.
            ("j\n\u{1b}", &[1, 2], "ff", Some(RAVI), RAVI),
            // Starred: Felix open, below Maren.
            ("jjj\n\u{1b}", &[0, 1], "ff", Some(FELIX), MAREN),
            // Starred: the only starred one, nothing open.
            ("", &[3], "ff", None, FELIX),
        ];
        for (open, stars, filter, open_before, name) in cases {
            let mut app = messaging(open);
            for &i in stars {
                app.conversations[i].starred = true;
            }
            for ch in filter.chars() {
                press(&mut app, KeyCode::Char(ch));
            }
            let what = format!("{open:?} {stars:?} {filter:?}");
            assert_eq!(open_name(&app), open_before, "{what}");
            assert_eq!(under_cursor(&app), Some(name), "{what}");
            assert_ne!(app.chat_filter, ChatFilter::All, "{what}");
            assert_conversation_undone(&mut app, &what);
        }
    }

    #[test]
    fn z_makes_a_removed_connection_a_connection_again() {
        let mut app = maren_profile();
        // A second post of hers, selected, to show the selection stays.
        app.posts[1].author = MAREN;
        press(&mut app, KeyCode::Char('j'));
        let before = everything(&app);
        let suggestions = suggestion_names(&app);
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.status, Some("Connection removed"));
        assert_eq!(app.profile.connections, 311);
        assert_eq!(suggestion_names(&app).last(), Some(&MAREN));
        z(&mut app);
        assert_eq!(app.status, Some("Connection restored"));
        assert_eq!(app.confirm, None, "the confirm stays closed");
        assert_eq!(everything(&app), before);
        assert!(app.is_connection(MAREN));
        assert_eq!(app.degree(MAREN), Some(Degree::First));
        assert_eq!(app.profile.connections, 312);
        assert_eq!(
            suggestion_names(&app),
            suggestions,
            "the suggestion is gone"
        );
        assert_eq!(app.profile_action(MAREN), Some(ProfileAction::Message(0)));
        assert_eq!(
            app.profile_page,
            Some(ProfilePage {
                name: MAREN,
                post: 1
            }),
            "the profile stays open on the same post"
        );
        // `x` asks again, and `m` messages her.
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.confirm, Some(Confirm::RemoveConnection(MAREN)));
        press(&mut app, KeyCode::Char('n'));
        press(&mut app, KeyCode::Char('m'));
        assert_eq!((app.tab, open_name(&app)), (Tab::Messaging, Some(MAREN)));
    }

    #[test]
    fn undoing_a_removal_keeps_the_my_network_selection_on_its_row() {
        // On the third suggestion, and on the last row, where the appended
        // suggestion would have gone next.
        for (row, item) in [(5, 2), (6, 3)] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char('2'));
            for _ in 0..row {
                press(&mut app, KeyCode::Char('j'));
            }
            assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(item)));
            app.profile_page = Some(ProfilePage {
                name: MAREN,
                post: 0,
            });
            let before = everything(&app);
            press(&mut app, KeyCode::Char('x'));
            press(&mut app, KeyCode::Char('y'));
            z(&mut app);
            assert_eq!(everything(&app), before, "{row}");
            press(&mut app, KeyCode::Esc);
            assert_eq!(app.network_sel, row);
            assert_eq!(app.network_item(), Some(NetworkItem::Suggestion(item)));
            assert_eq!(app.suggestions.len(), 4, "{row}");
            // `j` on the last row stays there: nothing was left behind.
            press(&mut app, KeyCode::Char('j'));
            assert_eq!(app.network_sel, 6.min(row + 1));
        }
        // An invitation accepted from its profile, removed, then undone: a
        // connection again, not an invitation or a suggestion.
        let mut app = network_profile(0);
        let name = viewing(&app).expect("a profile");
        press(&mut app, KeyCode::Char('a'));
        let before = everything(&app);
        assert_eq!(app.profile.connections, 313);
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        z(&mut app);
        assert_eq!(everything(&app), before);
        assert!(app.is_connection(name));
        assert_eq!(app.profile_action(name), Some(ProfileAction::NewMessage));
        assert_eq!(app.profile.connections, 313);
    }

    #[test]
    fn undoing_caseys_removal_gives_his_notification_its_message_back() {
        let mut app = notifications_at(4);
        app.profile_page = Some(ProfilePage {
            name: CASEY,
            post: 0,
        });
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        assert_eq!(app.notification_target(), Some(Target::Profile(CASEY)));
        z(&mut app);
        assert_eq!(app.status, Some("Connection restored"));
        assert_eq!(
            app.notification_target(),
            Some(Target::Message {
                name: CASEY,
                draft: CONGRATULATIONS
            })
        );
        press(&mut app, KeyCode::Esc);
        assert_eq!(markers(&app), SEED_MARKERS, "the visit goes on");
        press(&mut app, KeyCode::Enter);
        assert_eq!((app.tab, app.mode), (Tab::Messaging, Mode::Reply));
        assert_eq!(app.new_chat, Some(CASEY));
        assert_eq!(app.reply.text(), CONGRATULATIONS);
    }

    /// The four deletions, each from the state just before its deleting key
    /// (`x`, or `y` in an open confirm), and the key.
    fn deletions() -> Vec<(&'static str, App, char)> {
        let mut confirm_delete = messaging("");
        press(&mut confirm_delete, KeyCode::Char('x'));
        let mut confirm_remove = maren_profile();
        press(&mut confirm_remove, KeyCode::Char('x'));
        let mut comment = maren_post_view();
        press(&mut comment, KeyCode::Char('c'));
        type_str(&mut comment, "Mine");
        press(&mut comment, KeyCode::Enter);
        vec![
            ("notification", notifications_at(1), 'x'),
            ("comment", comment, 'x'),
            ("conversation", confirm_delete, 'y'),
            ("connection", confirm_remove, 'y'),
        ]
    }

    #[test]
    fn any_other_key_ends_the_offer() {
        // A key that does nothing, Ctrl-z, a move, a tab switch.
        let others = [
            KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::F(5), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('z'), KeyModifiers::ALT),
            KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE),
        ];
        for (what, start, key) in deletions() {
            for other in others {
                let mut app = start.clone();
                press(&mut app, KeyCode::Char(key));
                assert!(app.undo.is_some(), "{what}");
                // The other key does what it does without an offer.
                let mut without = app.clone();
                without.undo = None;
                without.on_key(other);
                app.on_key(other);
                assert!(app.undo.is_none(), "{what} {other:?}: the offer ends");
                assert_eq!(everything(&app), everything(&without), "{what} {other:?}");
                assert_eq!(app.status, without.status, "{what} {other:?}");
                // Then `z` does nothing, not even a toast.
                let after = everything(&app);
                z(&mut app);
                assert_eq!(everything(&app), after, "{what} {other:?}");
                assert_eq!(app.status, None, "{what} {other:?}");
            }
        }
    }

    #[test]
    fn z_undoes_once_and_only_the_latest_deletion() {
        for (what, start, key) in deletions() {
            let mut app = start.clone();
            press(&mut app, KeyCode::Char(key));
            z(&mut app);
            assert!(
                app.status.is_some_and(|s| s.ends_with("restored")),
                "{what}"
            );
            let restored = everything(&app);
            z(&mut app);
            assert_eq!(everything(&app), restored, "{what}: z twice undoes once");
            assert_eq!(app.status, None, "{what}: not even a toast");
        }
        // Two notifications deleted: `z` brings back only the second.
        let mut app = notifications_at(0);
        press(&mut app, KeyCode::Char('x'));
        let after_first = everything(&app);
        press(&mut app, KeyCode::Char('x'));
        z(&mut app);
        assert_eq!(everything(&app), after_first);
        z(&mut app);
        assert_eq!(everything(&app), after_first);
        assert_eq!(app.notifications.len(), 4);
    }

    #[test]
    fn delete_undo_delete_undo_ends_where_it_started() {
        for (what, start, key) in deletions() {
            let mut app = start.clone();
            press(&mut app, KeyCode::Char(key));
            let deleted = everything(&app);
            z(&mut app);
            // The confirm reopens with `x`, as before.
            if key == 'y' {
                press(&mut app, KeyCode::Char('x'));
            }
            assert_eq!(everything(&app), everything(&start), "{what}");
            press(&mut app, KeyCode::Char(key));
            assert_eq!(everything(&app), deleted, "{what}: deleted again");
            z(&mut app);
            if key == 'y' {
                press(&mut app, KeyCode::Char('x'));
            }
            assert_eq!(everything(&app), everything(&start), "{what}: back again");
        }
    }

    #[test]
    fn z_without_an_offer_does_nothing() {
        let mut states: Vec<(&str, App)> = vec![
            ("feed", App::new()),
            ("post view", maren_post_view()),
            ("notifications", notifications_at(1)),
            ("messaging", messaging("")),
            ("profile", maren_profile()),
        ];
        for tab in ['2', '3'] {
            let mut app = App::new();
            press(&mut app, KeyCode::Char(tab));
            states.push(("tab", app));
        }
        // After a toast that isn't a deletion's.
        let mut liked = messaging("");
        press(&mut liked, KeyCode::Char('u'));
        assert_eq!(liked.status, Some("Marked as read"));
        assert!(liked.undo.is_none());
        states.push(("after another toast", liked));
        for (what, mut app) in states {
            let before = everything(&app);
            z(&mut app);
            assert_eq!(everything(&app), before, "{what}");
            assert_eq!(app.status, None, "{what}");
        }
    }

    #[test]
    fn nothing_deleted_gives_no_undo() {
        // `n` and `Esc` on either confirm.
        for (what, start, _) in deletions().into_iter().skip(2) {
            for code in [KeyCode::Char('n'), KeyCode::Esc] {
                let mut app = start.clone();
                press(&mut app, code);
                assert!(app.undo.is_none(), "{what} {code:?}");
                let before = everything(&app);
                z(&mut app);
                assert_eq!(everything(&app), before, "{what} {code:?}");
                assert_eq!(app.status, None);
            }
        }
        // `x` on someone else's comment, and on a post with none.
        let mut app = maren_post_view();
        press(&mut app, KeyCode::Char('x'));
        assert!(app.undo.is_none());
        let mut app = App::new();
        for _ in 0..7 {
            press(&mut app, KeyCode::Char('j'));
        }
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('x'));
        assert!(app.undo.is_none());
        // `x` with no notifications, and the confirm on an empty list.
        let mut app = notifications_at(0);
        for _ in 0..5 {
            press(&mut app, KeyCode::Char('x'));
        }
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('x'));
        assert!(app.undo.is_none() && app.status.is_none());
        let mut app = messaging("xyxyxyxyj");
        press(&mut app, KeyCode::Char('x'));
        assert!(app.undo.is_none() && app.confirm.is_none());
        // `x` on a suggestion's profile.
        let mut app = network_profile(3);
        press(&mut app, KeyCode::Char('x'));
        assert!(app.undo.is_none());
    }

    #[test]
    fn z_is_typed_in_every_text_box() {
        // Straight after a deletion too: the key that focused the box ended
        // the offer.
        let mut app = your_comments_on_marens_post(1);
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('c'));
        z(&mut app);
        assert_eq!(app.comment_draft.text(), "z");
        assert_eq!(app.posts[0].comments.len(), 2, "nothing restored");
        let mut app = messaging("");
        press(&mut app, KeyCode::Char('x'));
        press(&mut app, KeyCode::Char('y'));
        press(&mut app, KeyCode::Enter);
        z(&mut app);
        assert_eq!(app.reply.text(), "z");
        assert_eq!(app.conversations.len(), 3, "nothing restored");
        for (what, mut app, read, _) in text_boxes() {
            z(&mut app);
            assert_eq!(read(&app).text(), "z", "{what}");
            assert_eq!(app.status, None, "{what}");
        }
        let mut app = messaging("n");
        z(&mut app);
        assert_eq!(app.new_message.as_ref().map(|p| p.query.text()), Some("z"));
    }

    #[test]
    fn ctrl_c_quits_while_the_offer_shows() {
        for (what, mut app, key) in deletions() {
            press(&mut app, KeyCode::Char(key));
            ctrl(&mut app, KeyCode::Char('c'));
            assert!(app.should_quit, "{what}");
        }
    }
}
