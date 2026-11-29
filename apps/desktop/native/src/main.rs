#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use rune::{
    App, AppSpec, Cx, El, TextEdit, TextStyle, Titlebar, col, el, row, text, text_input, tok,
};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Write};

mod appearance;
mod approval;
mod attachments;
mod browser;
mod composer;
mod confirm_dialog;
mod dictation;
mod image_decode;
mod issues;
mod launch_check;
#[cfg(target_os = "linux")]
mod linux_frame;
#[cfg(target_os = "linux")]
mod linux_menu;
#[cfg(target_os = "macos")]
mod mac_update;
mod mentions;
mod microphone;
mod models;
mod navigation;
mod new_thread;
mod pairing_link;
mod permissions;
mod project_icon;
mod provider_status;
mod pull_requests;
mod questions;
mod saved_views;
mod sidebar_layout;
mod sidebar_providers;
mod stage;
mod terminal;
mod updates;
mod usage;
mod window_zoom;
mod workspace;
use workspace::{ConversationWindow, LiveStatus, LiveUpdate, Project, Thread, Workspace};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Reply {
    LandingProject {
        project: Option<String>,
    },
    ThreadFindAvailable {
        watch: u64,
        labels: Option<Box<workspace::thread_find::Labels>>,
    },
    ThreadFind {
        watch: u64,
        operation: u64,
        result: Option<workspace::thread_find::ResultPage>,
    },
    BrowserPage {
        watch: u64,
        operation: u64,
        page: Box<browser::Page>,
    },
    BrowserFrame {
        watch: u64,
        operation: u64,
        tab: String,
        sequence: u64,
        data: String,
    },
    IssueDetail {
        watch: u64,
        operation: u64,
        document: Option<Box<issues::Document>>,
        older: Option<Vec<issues::Activity>>,
        cursor: Option<String>,
        error: Option<String>,
    },
    Issues {
        watch: u64,
        operation: u64,
        list: Option<issues::List>,
        error: Option<String>,
    },
    PullRequests(pull_requests::Reply),
    DictationChoice {
        watch: u64,
        choice: dictation::Choice,
        error: Option<String>,
    },
    Dictation {
        watch: u64,
        operation: u64,
        phase: dictation::Phase,
        #[serde(default)]
        seconds: usize,
        #[serde(default)]
        level: usize,
        message: Option<String>,
        edit: Option<dictation::Edit>,
    },
    VoiceModels {
        watch: u64,
        catalog: appearance::voice::Catalog,
    },
    #[cfg(target_os = "linux")]
    MenuAction {
        action: linux_menu::Action,
    },
    #[cfg(windows)]
    QuitForUpdate,
    RestartUpdated {
        executable: std::path::PathBuf,
    },
    PairingOffer {
        #[serde(flatten)]
        offer: pairing_link::Offer,
    },
    ReleaseCheck {
        #[serde(flatten)]
        result: updates::Result,
    },
    SystemAppearance {
        dark: bool,
    },
    WindowZoom {
        factor: f64,
    },
    SidebarLayout {
        width: Option<u32>,
        open: Option<bool>,
        error: Option<String>,
    },
    ClientSettings {
        settings_labels: Box<appearance::SettingsLabels>,
        thread_labels: Box<workspace::thread_actions::Labels>,
        confirm_delete: bool,
        confirm_archive: bool,
        confirm_unpin: bool,
        slash_skills: bool,
        reader_title: bool,
        sans: String,
        code: String,
        smoothing: bool,
        chat_width: appearance::ChatWidth,
        contrast: u8,
        error: Option<String>,
    },
    Appearance {
        mode: appearance::Mode,
        error: Option<String>,
    },
    PlanSaved {
        watch: u64,
        error: Option<String>,
    },
    Downloaded {
        error: Option<String>,
    },
    FilteredFiles {
        operation: u64,
        #[serde(default)]
        entries: Vec<workspace::workspace_tree::Entry>,
        #[serde(default)]
        truncated: bool,
        error: Option<String>,
    },
    FileEntries {
        operation: u64,
        directory: String,
        #[serde(default)]
        entries: Vec<workspace::workspace_tree::Entry>,
        #[serde(default)]
        truncated: bool,
        error: Option<String>,
    },
    ComposerSkillsChanged {
        watch: u64,
        instance: String,
    },
    ComposerFilesReady {
        watch: u64,
        ready: bool,
    },
    ComposerFiles {
        operation: u64,
        entries: Option<Vec<mentions::Entry>>,
    },
    FileMatches {
        operation: u64,
        #[serde(default)]
        paths: Vec<String>,
        error: Option<String>,
    },
    WorkspaceFileLink {
        operation: u64,
        link: Option<workspace::workspace_files::LinkTarget>,
    },
    FileSource {
        operation: u64,
        contents: Option<String>,
        #[serde(default)]
        truncated: bool,
        error: Option<String>,
    },
    GitStatus {
        watch: u64,
        non_repo: bool,
        #[serde(default)]
        tracks_git: bool,
    },
    GitInitialized {
        watch: u64,
        error: Option<String>,
    },
    WorkspaceProviders {
        watch: u64,
        instances: Vec<sidebar_providers::Instance>,
        art: std::collections::HashMap<String, sidebar_providers::Art>,
    },
    UsageTotals {
        watch: u64,
        #[serde(flatten)]
        reply: Box<usage::summary::Reply>,
    },
    Usage {
        watch: u64,
        #[serde(flatten)]
        view: Box<usage::Snapshot>,
    },
    WorkspaceEditors {
        watch: u64,
        catalog: workspace::thread_details::editor::Catalog,
    },
    EditorOpened {
        watch: u64,
        message: String,
    },
    EditorError {
        watch: u64,
        error: String,
    },
    LayoutSaveError {
        watch: u64,
        error: String,
    },
    Connected {
        label: String,
        #[serde(default)]
        project_picker_labels: workspace::palette::ProjectPickerLabels,
        scoped_empty_labels: Option<Box<workspace::ScopedEmptyLabels>>,
        sidebar_draft_labels: Option<Box<workspace::sidebar_drafts::Labels>>,
        #[serde(default)]
        mention_labels: Box<mentions::Labels>,
        composer_hints: Box<composer::Hints>,
        #[serde(default)]
        attachment_labels: Box<attachments::Labels>,
        update_labels: Option<Box<updates::Labels>>,
        #[serde(default)]
        panel_width: Box<workspace::panel_width::Widths>,
        browser_labels: Option<Box<browser::Labels>>,
        issues_labels: Option<Box<issues::Labels>>,
        pull_request_labels: Option<Box<pull_requests::Labels>>,
        usage_labels: Option<Box<usage::Labels>>,
        usage_preferences: Option<usage::summary::Preferences>,
        saved_view_labels: Option<Box<saved_views::Labels>>,
        #[serde(default)]
        saved_views: saved_views::Saved,
        details: Option<workspace::thread_details::Settings>,
        #[serde(default)]
        stage: stage::Stage,
        local: bool,
        can_operate: bool,
        #[serde(default)]
        can_read_files: bool,
        #[serde(default)]
        text_paste: attachments::TextPasteLimits,
        #[serde(default)]
        can_write_files: bool,
        #[serde(default)]
        can_pin: bool,
        #[serde(default)]
        terminal_read: bool,
        #[serde(default)]
        terminal_write: bool,
    },
    WorkspaceLive {
        watch: u64,
        #[serde(flatten)]
        changes: workspace::WorkspaceChanges,
    },
    WorkspaceClock {
        watch: u64,
        offset: i64,
    },
    RefreshFavicons {
        watch: u64,
        projects: Option<Vec<String>>,
    },
    WorkspacePaused {
        watch: u64,
    },
    Workspace {
        #[serde(default)]
        dictation: dictation::Choice,
        environment_id: String,
        watch: u64,
        editors: Option<workspace::thread_details::editor::Catalog>,
        #[serde(default)]
        sequence: u64,
        #[serde(default)]
        clock_offset: Option<i64>,
        landing_project: Option<String>,
        scratch_available: bool,
        projects: Vec<Project>,
        threads: Vec<Thread>,
    },
    Thread {
        thread: String,
        #[serde(flatten)]
        window: ConversationWindow,
    },
    ThreadUnavailable {
        thread: String,
    },
    Live {
        watch: u64,
        thread: String,
        sequence: u64,
        update: LiveUpdate,
    },
    Error {
        message: String,
    },
    Image {
        #[serde(default)]
        registry: bool,
        #[serde(default)]
        favicon: bool,
        #[serde(default)]
        retryable: bool,
        watch: u64,
        key: String,
        operation: String,
        data: Option<String>,
        #[serde(default)]
        full: bool,
    },
    ToolDetail {
        key: String,
        operation: String,
        #[serde(flatten)]
        detail: workspace::tool::Detail,
    },
    FileDiff {
        operation: String,
        #[serde(flatten)]
        recorded: workspace::file_diff::Recorded,
    },
    TerminalSessions {
        watch: u64,
        operation: String,
        active: String,
        rows: Vec<terminal::Session>,
    },
    ProjectScriptSaved {
        watch: u64,
        warning: Option<String>,
        error: Option<String>,
    },
    ProjectScripts {
        watch: u64,
        project: String,
        available: bool,
        rows: Vec<workspace::thread_details::scripts::Script>,
        imports: Vec<workspace::thread_details::scripts::Stored>,
    },
    BrowserClipboard {
        watch: u64,
        operation: u64,
        tab: String,
        text: String,
    },
    TerminalCopy {
        watch: u64,
        operation: String,
        request: u64,
        text: String,
    },
    Terminal {
        watch: u64,
        operation: String,
        #[serde(flatten)]
        frame: terminal::Frame,
    },
    CommandOutput {
        operation: String,
        text: String,
    },
    StopResult {
        operation: String,
        thread: String,
        run: String,
        error: Option<String>,
    },
    RequestResult {
        thread: String,
        version: String,
        error: Option<String>,
    },
    ThreadModels {
        watch: u64,
        operation: String,
        instance: String,
        #[serde(default)]
        options: Vec<models::Choice>,
        error: Option<String>,
    },
    SettlementChanged {
        watch: u64,
        sequence: Option<u64>,
    },
    ThreadEdited {
        watch: u64,
        error: Option<String>,
        #[serde(default)]
        operation: Option<String>,
    },
    SnoozePresets {
        operation: u64,
        presets: Vec<workspace::thread_actions::SnoozeChoice>,
    },
    ArchivedThreads {
        operation: u64,
        groups: Vec<appearance::ArchivedGroup>,
        error: Option<String>,
    },
    ModelSaved {
        thread: String,
        instance: String,
        model: String,
    },
    ThreadPermissions {
        watch: u64,
        operation: String,
        instance: String,
        #[serde(default)]
        options: Vec<permissions::OptionRow>,
        error: Option<String>,
    },
    MessageSent {
        thread: String,
        operation: String,
    },
    ProviderStatus {
        watch: u64,
        banner: Option<provider_status::Banner>,
    },
    ProviderRefreshed {
        watch: u64,
        error: Option<String>,
    },
    DraftModels {
        watch: u64,
        project: String,
        choices: Vec<new_thread::Choice>,
        permissions: new_thread::ProviderPermissions,
    },
    LaunchOptions {
        record: Project,
        project: String,
        choices: Vec<new_thread::Choice>,
        permissions: new_thread::ProviderPermissions,
        base: String,
        worktree: bool,
    },
    ThreadLaunched {
        thread: Option<Thread>,
        error: Option<String>,
    },
    LaunchFailed {
        uncertain: bool,
        message: String,
    },
    ProjectSaved {
        added: bool,
    },
    Unchanged,
    Disconnected,
    LocalClosed,
}

#[derive(Deserialize)]
struct WorkerMessage {
    id: Option<u64>,
    #[serde(flatten)]
    reply: Reply,
}

#[derive(Serialize)]
struct ClientMessage<'a> {
    id: Option<u64>,
    #[serde(flatten)]
    request: Request<'a>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Request<'a> {
    FindThread {
        #[serde(skip_serializing_if = "Option::is_none")]
        start: Option<workspace::thread_find::Match>,
        watch: u64,
        operation: u64,
        query: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
        dark: bool,
    },
    Browser {
        watch: u64,
        operation: u64,
        #[serde(flatten)]
        command: serde_json::Value,
    },
    IssueDetail {
        watch: u64,
        operation: u64,
        reference: Option<issues::Reference>,
        cursor: Option<String>,
    },
    Issues {
        watch: u64,
        operation: u64,
        action: &'static str,
        state: issues::Filter,
        sort: &'static str,
        query: String,
        host: String,
    },
    PullRequests {
        watch: u64,
        operation: u64,
        action: &'static str,
        state: usize,
        involvement: usize,
        sort: usize,
        query: String,
        host: String,
    },
    SetDictation {
        watch: u64,
        enabled: bool,
    },
    Dictate {
        watch: u64,
        operation: u64,
        action: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        draft: Option<dictation::Snapshot<'a>>,
    },
    VoiceModels {
        watch: u64,
        open: bool,
    },
    ChangeVoiceModel {
        watch: u64,
        action: &'a str,
        model: &'a str,
    },
    OpenUrl {
        url: &'a str,
    },
    Usage {
        watch: u64,
        #[serde(flatten)]
        action: usage::Action<'a>,
    },
    SetUsagePreferences {
        preferences: usage::summary::Preferences,
    },
    SetSavedViews {
        list: &'static str,
        views: serde_json::Value,
    },
    ComposerFiles {
        watch: u64,
        operation: u64,
        draft: bool,
        target: &'a str,
        root: &'a str,
        instance: Option<&'a str>,
        slash: bool,
        model: Option<String>,
        query: Option<&'a str>,
    },
    CheckUpdates,
    DownloadUpdate,
    InstallUpdate,
    ShowUpdate,
    #[cfg(target_os = "linux")]
    X11Menu {
        window: u32,
    },
    WorkspaceFiles {
        #[serde(flatten)]
        location: workspace::workspace_files::Location,
        operation: u64,
        #[serde(flatten)]
        input: workspace::workspace_files::Input,
    },
    SetPanelMaximized {
        watch: u64,
        thread: &'a str,
        maximized: bool,
    },
    SetPanelWidth {
        watch: u64,
        thread: &'a str,
        width: u32,
    },
    SetSidebarWidth {
        width: Option<u32>,
    },
    OpenEditor {
        watch: u64,
        editor: &'a str,
        cwd: &'a str,
    },
    ChooseEditor {
        watch: u64,
        editor: &'a str,
    },
    SetDetailsVisible {
        watch: u64,
        draft: bool,
        target: &'a str,
        visible: bool,
    },
    SetSidebarOpen {
        open: bool,
    },
    SetWindowZoom {
        factor: f64,
    },
    SetAppearance {
        mode: appearance::Mode,
    },
    SetContrast {
        value: u8,
    },
    SetReaderTitle {
        enabled: bool,
    },
    SetConfirmation {
        setting: &'static str,
        enabled: bool,
    },
    SetSlashSkills {
        enabled: bool,
    },
    SetChatWidth {
        width: appearance::ChatWidth,
    },
    SetFontFamily {
        slot: appearance::FontSlot,
        family: &'a str,
    },
    SetFontSmoothing {
        smoothing: bool,
    },
    SetSettlement {
        thread: String,
        watch: u64,
        operation: String,
        settled: bool,
        advance: bool,
    },
    SetPin {
        thread: String,
        pinned: bool,
        watch: u64,
        operation: String,
    },
    RenameThread {
        thread: String,
        title: String,
        watch: u64,
        operation: String,
    },
    MarkUnread {
        thread: String,
        watch: u64,
        operation: String,
    },
    SnoozePresets {
        thread: String,
        watch: u64,
        operation: u64,
    },
    Snooze {
        thread: String,
        watch: u64,
        operation: String,
        preset: String,
    },
    Unsnooze {
        thread: String,
        watch: u64,
        operation: String,
    },
    DeleteThread {
        thread: String,
        watch: u64,
        operation: String,
    },
    ArchiveThread {
        thread: String,
        watch: u64,
        operation: String,
    },
    UnarchiveThread {
        thread: String,
        watch: u64,
        operation: String,
    },
    ArchivedThreads {
        operation: u64,
    },
    VisitThread {
        thread: Option<&'a str>,
    },
    WorkspaceHandled {
        watch: u64,
    },
    Terminal {
        watch: u64,
        operation: String,
        #[serde(flatten)]
        input: terminal::Input,
    },
    Local,
    Pair {
        link: &'a str,
    },
    PrepareScratch {
        #[serde(skip)]
        draft: Option<String>,
    },
    PickLandingProject,
    PrepareLanding {
        project: Option<String>,
    },
    WatchProjectScripts {
        watch: u64,
        project: Option<&'a str>,
        thread: Option<&'a str>,
    },
    RefreshProjectFileActions {
        watch: u64,
    },
    SaveProjectScript {
        watch: u64,
        project: &'a str,
        key: Option<&'a str>,
        input: Option<&'a workspace::thread_details::scripts::Input>,
        from_file: bool,
    },
    WatchGit {
        watch: u64,
        selection: Option<&'a workspace::thread_details::git::Selection>,
    },
    InitGit {
        watch: u64,
        subscription: u64,
    },
    WatchProviderStatus {
        watch: u64,
        project: Option<&'a str>,
        instance: Option<&'a str>,
    },
    RefreshProvider {
        watch: u64,
        key: &'a str,
    },
    WatchDraftModels {
        watch: u64,
        project: Option<&'a str>,
    },
    PrepareThread {
        project: String,
        #[serde(skip)]
        draft: Option<String>,
    },
    LaunchThread {
        project: String,
        runtime: String,
        runtime_override: Option<String>,
        model: String,
        text: String,
        files: Vec<attachments::Selection>,
        operation: String,
        base: Option<String>,
    },
    Question {
        thread: String,
        request: String,
        version: String,
        operation: String,
        drafts: Option<std::collections::HashMap<String, questions::Submission>>,
    },
    Approval {
        thread: String,
        request: String,
        version: String,
        decision: String,
        operation: String,
    },
    ImageHandled {
        watch: u64,
        operation: String,
    },
    RegistryIcon {
        watch: u64,
        url: String,
        operation: String,
    },
    ProjectFavicon {
        watch: u64,
        project: String,
        cwd: String,
        path: Option<String>,
        operation: String,
    },
    InspectImage {
        full: bool,
        watch: u64,
        key: String,
        operation: String,
        open: bool,
    },
    InspectTool {
        watch: u64,
        key: String,
        operation: String,
        open: bool,
    },
    PreviewAttachment {
        watch: u64,
        key: String,
        attachment: String,
        operation: u64,
        cancel: bool,
    },
    DownloadBrowserFile {
        watch: u64,
        operation: u64,
        tab: String,
        download: String,
        path: std::path::PathBuf,
    },
    DownloadAttachment {
        watch: u64,
        key: String,
        attachment: String,
        path: std::path::PathBuf,
    },
    DownloadPlan {
        path: std::path::PathBuf,
        contents: String,
    },
    SavePlan {
        watch: u64,
        key: String,
        root: String,
        path: String,
    },
    InspectFile {
        watch: u64,
        key: Option<String>,
        operation: String,
    },
    InspectCommand {
        watch: u64,
        key: Option<String>,
        operation: String,
    },
    StopRun {
        thread: String,
        run: String,
        operation: String,
    },
    ThreadModels {
        watch: u64,
        operation: String,
    },
    SetThreadModel {
        watch: u64,
        thread: String,
        instance: String,
        model: String,
        operation: String,
    },
    ThreadPermissions {
        instance: String,
        watch: u64,
        operation: String,
    },
    SendMessage {
        model: Option<models::Handoff>,
        permission: Option<permissions::Selection>,
        thread: String,
        text: String,
        files: Vec<attachments::Selection>,
        operation: String,
    },
    AddProject {
        path: String,
    },
    ArchiveProject {
        project: String,
        archived: bool,
    },
    Refresh,
    Thread {
        thread: String,
        project_root: Option<String>,
        cursor: Option<String>,
        sequence: Option<u64>,
        oldest: Option<String>,
        earlier_pages: usize,
    },
    Disconnect,
}

struct Desktop {
    #[cfg(target_os = "linux")]
    frame: linux_frame::Frame,
    zoom: window_zoom::WindowZoom,
    sidebar_layout: sidebar_layout::Layout,
    appearance: appearance::Mode,
    system_dark: Option<bool>,
    font_smoothing: Option<bool>,
    saving_client_settings: bool,
    chat_width: appearance::ChatWidth,
    chat_width_menu: bool,
    contrast: appearance::Contrast,
    font_families: appearance::FontFamilies,
    typography_advanced: bool,
    voice_settings: appearance::voice::VoiceSettings,
    dictation: dictation::Dictation,
    settings_open: bool,
    settings_page: appearance::SettingsPage,
    settings_labels: Option<appearance::SettingsLabels>,
    settings_search: rune::TextEdit,
    thread_labels: Option<Box<workspace::thread_actions::Labels>>,
    confirm_thread_delete: bool,
    confirm_thread_archive: bool,
    confirm_thread_unpin: bool,
    archived: appearance::Archived,
    slash_skills: bool,
    reader_title: bool,
    window_title: Option<[String; 5]>,
    composer_advanced: bool,
    update: updates::Panel,
    settings_error: Option<String>,
    output: Option<std::process::ChildStdin>,
    image_jobs: Option<image_decode::LocalQueue>,
    answer_advance: Option<questions::Advance>,
    link: TextEdit,
    pairing_offers: std::collections::VecDeque<pairing_link::Offer>,
    pairing: bool,
    environment: Option<String>,
    stage: stage::Stage,
    local: bool,
    can_operate: bool,
    can_write_files: bool,
    can_read_files: bool,
    text_paste: attachments::TextPasteLimits,
    can_pin: bool,
    terminal_read: bool,
    terminal_write: bool,
    terminal: Option<terminal::Panel>,
    project_path: Option<TextEdit>,
    workspace: Workspace,
    history: navigation::History,
    landing: navigation::Landing,
    new_threads: new_thread::NewThreads,
    permission_menu: Option<permissions::Menu>,
    models: models::Picker,
    provider_status: provider_status::Status,
    palette: Option<workspace::palette::Palette>,
    last_id: u64,
    request_id: u64,
    request_draft: Option<String>,
    mentions: mentions::Picker,
    composer_hints: composer::Hints,
    clipboard_paste: Option<attachments::PendingPaste>,
    copied_files: attachments::Clipboard,
    clipboard_uploads: std::collections::HashMap<u64, Vec<std::sync::Arc<tempfile::TempPath>>>,
    pending: bool,
    starting_local: bool,
    error: Option<String>,
}

impl Desktop {
    fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            frame: Default::default(),
            output: None,
            image_jobs: None,
            zoom: Default::default(),
            sidebar_layout: Default::default(),
            answer_advance: None,
            appearance: Default::default(),
            system_dark: cfg!(target_os = "linux").then_some(false),
            font_smoothing: None,
            saving_client_settings: false,
            chat_width: Default::default(),
            chat_width_menu: false,
            contrast: Default::default(),
            font_families: Default::default(),
            typography_advanced: false,
            voice_settings: Default::default(),
            dictation: Default::default(),
            settings_open: false,
            settings_page: Default::default(),
            settings_labels: None,
            settings_search: rune::TextEdit::new(""),
            thread_labels: None,
            confirm_thread_delete: true,
            confirm_thread_archive: false,
            confirm_thread_unpin: false,
            archived: Default::default(),
            slash_skills: true,
            reader_title: false,
            window_title: None,
            composer_advanced: false,
            update: Default::default(),
            settings_error: None,
            link: TextEdit::new("").secure(),
            pairing_offers: Default::default(),
            pairing: false,
            environment: None,
            stage: Default::default(),
            local: false,
            can_operate: false,
            can_write_files: false,
            can_read_files: false,
            text_paste: Default::default(),
            can_pin: false,
            terminal_read: false,
            terminal_write: false,
            terminal: None,
            project_path: None,
            workspace: Workspace::new(),
            history: Default::default(),
            landing: Default::default(),
            new_threads: Default::default(),
            permission_menu: None,
            models: Default::default(),
            provider_status: Default::default(),
            palette: None,
            last_id: 0,
            request_id: 0,
            request_draft: None,
            mentions: Default::default(),
            composer_hints: Default::default(),
            clipboard_paste: None,
            copied_files: Default::default(),
            clipboard_uploads: Default::default(),
            pending: false,
            starting_local: false,
            error: None,
        }
    }

    fn clear_environment(&mut self) {
        self.sidebar_layout.end_drag();
        *self = Self {
            #[cfg(target_os = "linux")]
            frame: self.frame,
            provider_status: self.provider_status.for_new_connection(),
            output: self.output.take(),
            image_jobs: self.image_jobs.clone(),
            last_id: self.last_id,
            request_id: self.request_id,
            copied_files: self.copied_files.clone(),
            clipboard_uploads: std::mem::take(&mut self.clipboard_uploads),
            sidebar_layout: self.sidebar_layout,
            appearance: self.appearance,
            system_dark: self.system_dark,
            font_smoothing: self.font_smoothing,
            saving_client_settings: self.saving_client_settings,
            settings_labels: self.settings_labels.take(),
            settings_search: std::mem::replace(&mut self.settings_search, rune::TextEdit::new("")),
            thread_labels: self.thread_labels.take(),
            confirm_thread_delete: self.confirm_thread_delete,
            confirm_thread_archive: self.confirm_thread_archive,
            confirm_thread_unpin: self.confirm_thread_unpin,
            archived: Default::default(),
            slash_skills: self.slash_skills,
            reader_title: self.reader_title,
            chat_width: self.chat_width,
            contrast: self.contrast,
            font_families: std::mem::take(&mut self.font_families),
            pairing_offers: std::mem::take(&mut self.pairing_offers),
            update: std::mem::take(&mut self.update),
            zoom: self.zoom,
            ..Self::new()
        };
    }

    fn worker_closed(&mut self) {
        *self = Self {
            #[cfg(target_os = "linux")]
            frame: self.frame,
            system_dark: self.system_dark,
            appearance: self.appearance,
            ..Self::new()
        };
    }

    fn write_request(&mut self, id: Option<u64>, request: Request<'_>) -> bool {
        let Some(mut output) = self.output.as_mut() else {
            return false;
        };
        let message = ClientMessage { id, request };
        let sent = serde_json::to_writer(&mut output, &message).is_ok()
            && output
                .write_all(b"\n")
                .and_then(|()| output.flush())
                .is_ok();
        if !sent {
            self.worker_closed();
        }
        sent
    }

    fn next_request_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    fn send(&mut self, request: Request<'_>) {
        if self.pending || self.output.is_none() {
            return;
        }
        let pairing = matches!(request, Request::Pair { .. });
        if matches!(request, Request::Refresh) {
            if self.workspace.refresh_request.is_some() {
                return;
            }
            self.retry_landing();
            if self.workspace.feed.is_some() {
                self.error = None;
                self.commit_title();
                let id = self.next_request_id();
                if self.write_request(Some(id), request) {
                    self.workspace.refresh_request = Some(id);
                }
                return;
            }
        } else if !pairing
            && (self.landing.in_progress_or_failed()
                || matches!(
                    request,
                    Request::Thread { .. }
                        | Request::PrepareThread { .. }
                        | Request::PrepareScratch { .. }
                        | Request::Disconnect
                ))
        {
            self.leave_landing();
        }
        if !matches!(request, Request::Refresh | Request::SetSettlement { .. }) {
            self.cancel_settle_navigation();
        }
        self.permission_menu = None;
        self.models.close();
        if matches!(request, Request::Thread { .. }) {
            self.interrupt_thread_find();
            self.close_conversation_inspectors();
        }
        self.answer_advance = None;
        self.request_id = self.next_request_id();
        let starting_local = matches!(request, Request::Local);
        self.request_draft = match &request {
            Request::LaunchThread { operation, .. } => Some(operation.clone()),
            Request::PrepareThread { draft, .. } | Request::PrepareScratch { draft } => {
                draft.clone()
            }
            _ => None,
        };
        self.hold_clipboard_files(self.request_id, &request);
        if self.write_request(Some(self.request_id), request) {
            self.starting_local = starting_local;
            self.pairing = pairing;
            self.pending = true;
            self.error = None;
        }
    }

    fn pair(&mut self) {
        if self.link.text.trim().is_empty() || self.pending {
            return;
        }
        let link = std::mem::replace(&mut self.link, TextEdit::new("").secure());
        self.send(Request::Pair {
            link: link.text.trim(),
        });
    }

    fn refresh_after_edit(&mut self) {
        if self.pending || self.workspace.refresh_request.is_some() {
            return;
        }
        if let Some(watch) = self.workspace.refresh_after_edit.take()
            && self.workspace.paused
            && self.workspace.feed == Some(watch)
        {
            self.send(Request::Refresh);
        }
    }

    fn receive(&mut self, message: WorkerMessage) {
        if let Reply::ThreadFindAvailable { watch, labels } = message.reply {
            if self.workspace.feed == Some(watch) {
                self.workspace.find_labels = labels;
            }
            return;
        }
        if let Reply::ThreadFind {
            watch,
            operation,
            result,
        } = message.reply
        {
            self.receive_thread_find(watch, operation, result);
            return;
        }
        if let Reply::DictationChoice {
            watch,
            choice,
            error,
        } = message.reply
        {
            if self.workspace.feed == Some(watch) {
                self.dictation.choice = choice;
                self.settings_error = error;
            }
            return;
        }
        if let Reply::Dictation {
            watch,
            operation,
            phase,
            seconds,
            level,
            message,
            edit,
        } = message.reply
        {
            self.dictation_reply(watch, operation, phase, (seconds, level), message, edit);
            return;
        }
        if let Reply::VoiceModels { watch, catalog } = message.reply {
            if self.workspace.feed == Some(watch) {
                self.voice_settings.catalog = Some(catalog);
            }
            return;
        }
        if let Some(id) = message.id {
            self.clipboard_uploads.remove(&id);
        }
        if let Reply::GitStatus {
            watch,
            non_repo,
            tracks_git,
        } = message.reply
        {
            self.git_status(watch, message.id, non_repo, tracks_git);
            return;
        }
        if let Reply::GitInitialized { watch, error } = message.reply {
            self.git_initialized(watch, message.id, error);
            return;
        }
        if let Reply::WorkspaceProviders {
            watch,
            instances,
            art,
        } = message.reply
        {
            if self.workspace.feed == Some(watch) {
                self.workspace.update_providers(watch, instances, art);
            }
            return;
        }
        if let Reply::UsageTotals { watch, reply } = message.reply {
            if self.workspace.feed == Some(watch) && self.workspace.usage.open {
                self.workspace.usage.summary.receive(*reply);
            }
            return;
        }
        if let Reply::BrowserPage {
            watch,
            operation,
            page,
        } = message.reply
        {
            self.receive_browser(watch, operation, *page);
            return;
        }
        if let Reply::IssueDetail {
            watch,
            operation,
            document,
            older,
            cursor,
            error,
        } = message.reply
        {
            self.receive_issue_detail(watch, operation, document, older, cursor, error);
            return;
        }
        if let Reply::Issues {
            watch,
            operation,
            list,
            error,
        } = message.reply
        {
            self.receive_issues(watch, operation, list, error);
            return;
        }
        if let Reply::PullRequests(reply) = message.reply {
            self.receive_pull_requests(reply);
            return;
        }
        if let Reply::Usage { watch, view } = message.reply {
            if self.workspace.feed == Some(watch) && self.workspace.usage.open {
                self.workspace.usage.receive(*view);
            }
            return;
        }
        if let Reply::WorkspaceEditors { watch, catalog } = message.reply {
            self.update_editors(watch, catalog);
            return;
        }
        if let Reply::LayoutSaveError { watch, error } | Reply::EditorError { watch, error } =
            message.reply
        {
            if self.workspace.feed == Some(watch) {
                self.error = Some(error);
            }
            return;
        }
        if let Reply::ProviderStatus { watch, banner } = message.reply {
            self.receive_provider_status(message.id, watch, banner);
            return;
        }
        if let Reply::ProviderRefreshed { watch, error } = message.reply {
            self.refreshed_provider(message.id, watch, error);
            return;
        }
        if let Reply::DraftModels {
            watch,
            project,
            choices,
            permissions,
        } = message.reply
        {
            self.receive_draft_models(watch, &project, message.id, choices, permissions);
            return;
        }
        if let Reply::ComposerSkillsChanged { watch, instance } = message.reply {
            self.mentions.skills_changed(watch, &instance);
            return;
        }
        if let Reply::ComposerFilesReady { watch, ready } = message.reply {
            self.mentions.connection(watch, ready);
            return;
        }
        if let Reply::ComposerFiles { operation, entries } = message.reply {
            self.mentions.receive(operation, entries);
            return;
        }
        if let Reply::FilteredFiles {
            operation,
            entries,
            truncated,
            error,
        } = message.reply
        {
            self.tree_filtered(operation, entries, truncated, error);
            return;
        }
        if let Reply::FileEntries {
            operation,
            directory,
            entries,
            truncated,
            error,
        } = message.reply
        {
            self.directory_loaded(operation, directory, entries, truncated, error);
            return;
        }
        if let Reply::FileMatches {
            operation,
            paths,
            error,
        } = message.reply
        {
            self.receive_file_matches(operation, paths, error);
            return;
        }
        if let Reply::WorkspaceFileLink { operation, link } = message.reply {
            self.receive_workspace_link(operation, link);
            return;
        }
        if let Reply::FileSource {
            operation,
            contents,
            truncated,
            error,
        } = message.reply
        {
            self.receive_file_source(operation, contents, truncated, error);
            return;
        }
        if let Reply::PlanSaved { watch, error } = message.reply {
            self.finish_plan_save(watch, error);
            return;
        }
        if let Reply::Downloaded { error } = message.reply {
            if let Some(error) = error {
                self.error = Some(error);
            }
            return;
        }
        if let Reply::SidebarLayout { width, open, error } = message.reply {
            if let Some(error) = error {
                self.error = Some(error);
            } else {
                self.sidebar_layout.width = width;
                self.sidebar_layout.open = open.unwrap_or(true);
            }
            return;
        }
        if let Reply::PairingOffer { offer } = message.reply {
            if !self.pairing_offers.contains(&offer) {
                self.pairing_offers.push_back(offer);
            }
            return;
        }
        if let Reply::ReleaseCheck { result } = message.reply {
            self.update.receive(result);
            return;
        }
        if let Reply::WindowZoom { factor } = message.reply {
            self.zoom.restore(factor);
            return;
        }
        if let Reply::SystemAppearance { dark } = message.reply {
            self.system_dark = Some(dark);
            return;
        }
        if let Reply::Appearance { mode, error } = message.reply {
            self.appearance = mode;
            self.settings_error = error;
            return;
        }
        if let Reply::ArchivedThreads {
            operation,
            groups,
            error,
        } = message.reply
        {
            self.receive_archived(operation, groups, error);
            return;
        }
        if let Reply::SnoozePresets { operation, presets } = message.reply {
            self.receive_snooze_presets(operation, presets);
            return;
        }
        if let Reply::ThreadEdited {
            watch,
            error,
            operation,
        } = message.reply
        {
            if self.workspace.feed == Some(watch) {
                self.snooze_finished(operation.as_deref(), error.is_some());
            }
            let error = if self.archived_edit_finished(&error) {
                None
            } else {
                error
            };
            if self.workspace.feed == Some(watch) {
                if let Some(message) = error {
                    self.error = Some(message);
                } else if self.workspace.paused {
                    self.workspace.refresh_after_edit = Some(watch);
                    self.refresh_after_edit();
                }
            }
            return;
        }
        if let Reply::WorkspaceLive { watch, changes } = message.reply {
            if self.workspace.feed == Some(watch) {
                self.apply_workspace(changes);
                self.write_request(None, Request::WorkspaceHandled { watch });
                self.advance_after_settle();
            }
            return;
        }
        if let Reply::WorkspaceClock { watch, offset } = message.reply {
            if self.workspace.feed == Some(watch) {
                self.workspace.set_clock_offset(offset);
            }
            return;
        }
        if let Reply::RefreshFavicons { watch, projects } = message.reply {
            if self.workspace.feed == Some(watch) {
                self.workspace.refresh_favicons(projects);
            }
            return;
        }
        if let Reply::WorkspacePaused { watch } = message.reply {
            if self.workspace.feed == Some(watch) {
                self.workspace.paused = true;
                if self.waiting_for_settle() {
                    self.workspace.refresh_after_edit = Some(watch);
                    self.refresh_after_edit();
                }
            }
            return;
        }
        if let Reply::ToolDetail {
            key,
            operation,
            detail,
        } = message.reply
        {
            self.update_tool(&key, &operation, detail);
            return;
        }
        if let Reply::FileDiff {
            operation,
            recorded,
        } = message.reply
        {
            self.workspace.diff.receive(&operation, recorded);
            return;
        }
        if let Reply::TerminalSessions {
            watch,
            operation,
            active,
            rows,
        } = message.reply
        {
            self.terminal_sessions(watch, &operation, active, rows);
            return;
        }
        if let Reply::ProjectScripts {
            watch,
            project,
            available,
            rows,
            imports,
        } = message.reply
        {
            self.receive_scripts(watch, &project, message.id, available, rows, imports);
            return;
        }
        if let Reply::ProjectScriptSaved {
            watch,
            error,
            warning,
        } = message.reply
        {
            self.script_saved(watch, message.id, error, warning);
            return;
        }
        if let Reply::Terminal {
            watch,
            operation,
            frame,
        } = message.reply
        {
            self.terminal_frame(watch, &operation, frame);
            return;
        }
        if let Reply::CommandOutput { operation, text } = message.reply {
            if let Some(pane) = &mut self.workspace.conversation {
                pane.update_output(&operation, text);
            }
            return;
        }
        if let Reply::StopResult {
            thread,
            run,
            operation,
            error,
        } = message.reply
        {
            if let Some(pane) = self.workspace.conversation.as_mut()
                && pane.id == thread
                && pane.active_run.as_deref() == Some(run.as_str())
                && pane.stop_operation.as_deref() == Some(operation.as_str())
            {
                pane.stop_operation = None;
                if let Some(message) = error {
                    pane.stop_feedback = Some(composer::StopFeedback::Retry);
                    self.error = Some(message);
                } else if pane.status == LiveStatus::Paused && !self.pending {
                    self.refresh_thread();
                }
            }
            return;
        }
        if let Reply::Live {
            watch,
            thread,
            sequence,
            update,
        } = message.reply
        {
            let was_open = self.workspace.conversation.is_some();
            self.workspace.apply_live(watch, &thread, sequence, update);
            self.close_stale_terminal();
            self.reconcile_file_location();
            if was_open && self.workspace.conversation.is_none() {
                self.history.close_thread(&thread);
                self.history.retain(&self.workspace, &self.new_threads);
                if self.palette.is_some() {
                    self.filter_palette(true);
                }
            }
            return;
        }
        let refresh = message.id.is_some() && message.id == self.workspace.refresh_request;
        let landing = self.landing.matches(message.id);
        if landing && matches!(message.reply, Reply::Error { .. }) {
            self.landing.fail();
            return;
        }
        if matches!(message.reply, Reply::LocalClosed) {
            if self.environment.is_none() {
                return;
            }
        } else if !landing && !refresh && (!self.pending || message.id != Some(self.request_id)) {
            return;
        }
        if refresh {
            self.workspace.refresh_request = None;
        } else if !landing {
            self.pending = false;
            self.starting_local = false;
            self.error = None;
        }
        match message.reply {
            Reply::RequestResult {
                thread,
                version,
                error,
            } => {
                if self.workspace.conversation.as_ref().is_some_and(|p| {
                    p.id == thread
                        && (p.approvals.iter().any(|a| a.version == version)
                            || self
                                .workspace
                                .questions
                                .get(&thread)
                                .is_some_and(|f| f.prompt.version == version))
                }) {
                    if let Some(message) = error {
                        self.error = Some(message);
                    } else {
                        self.refresh_thread();
                    }
                }
            }
            Reply::SettlementChanged { watch, sequence } => {
                if self.workspace.feed == Some(watch) {
                    if self.workspace.paused {
                        self.workspace.refresh_after_edit = Some(watch);
                    }
                    self.settlement_committed(sequence);
                }
            }
            Reply::ModelSaved {
                thread,
                instance,
                model,
            } => {
                if let Some(draft) = self.workspace.drafts.get_mut(&thread) {
                    draft.set_model(None, &instance, &model);
                }

                if self.workspace.paused {
                    self.send(Request::Refresh);
                }
            }
            Reply::MessageSent { thread, operation } => {
                if self.workspace.finish_message(&thread, &operation)
                    && self
                        .workspace
                        .conversation
                        .as_ref()
                        .is_some_and(|p| p.status == LiveStatus::Paused)
                {
                    self.refresh_thread();
                }
            }
            Reply::ProjectSaved { added } => {
                if added {
                    self.project_path = None;
                }
                self.pending = true;
            }
            Reply::Connected {
                label,
                project_picker_labels,
                scoped_empty_labels,
                sidebar_draft_labels,
                mention_labels,
                composer_hints,
                attachment_labels,
                update_labels,
                panel_width,
                browser_labels,
                issues_labels,
                pull_request_labels,
                usage_labels,
                usage_preferences,
                saved_view_labels,
                saved_views,
                details,
                stage,
                local,
                can_operate,
                can_write_files,
                can_read_files,
                text_paste,
                can_pin,
                terminal_read,
                terminal_write,
            } => {
                if self.pairing && self.environment.is_some() {
                    self.clear_environment();
                }
                self.pairing = false;
                self.landing = Default::default();
                self.workspace.set_clock_offset(0);
                self.stage = stage;
                self.local = local;
                self.can_operate = can_operate;
                self.can_write_files = can_write_files;
                self.can_read_files = can_read_files;
                self.text_paste = text_paste;
                self.can_pin = can_operate && can_pin;
                self.terminal_read = terminal_read;
                self.terminal_write = terminal_write;
                self.workspace.details.settings = details;
                self.workspace.project_picker_labels = project_picker_labels;
                self.workspace.scoped_empty_labels = scoped_empty_labels;
                self.workspace.sidebar_draft_labels = sidebar_draft_labels;
                self.mentions.labels = *mention_labels;
                self.composer_hints = *composer_hints;
                self.workspace.attachment_labels = *attachment_labels;
                self.update.labels = update_labels.map(|labels| *labels);
                self.workspace.panel_width = *panel_width;
                self.workspace.browser.labels = browser_labels;
                self.workspace.issues.labels = issues_labels.map(|labels| *labels);
                self.workspace.pull_requests.labels = pull_request_labels.map(|labels| *labels);
                self.workspace.usage.labels = usage_labels.map(|labels| *labels);
                self.workspace.usage.summary.restore(usage_preferences);
                self.workspace.saved_view_labels = saved_view_labels.map(|labels| *labels);
                self.workspace
                    .pull_requests
                    .views
                    .restore(saved_views.pull_requests);
                self.workspace.issues.views.restore(saved_views.issues);
                self.environment = Some(label);
                self.pending = true;
            }
            Reply::Workspace {
                dictation,
                environment_id,
                watch,
                editors,
                sequence,
                projects,
                threads,
                scratch_available,
                clock_offset,
                landing_project,
            } => {
                if let Some(offset) = clock_offset {
                    self.workspace.set_clock_offset(offset);
                }
                self.workspace.sequence = sequence;
                self.workspace.set_feed(environment_id, watch);
                self.voice_settings.catalog = None;
                self.dictation.choice = dictation;
                if self.settings_open && self.settings_page == appearance::SettingsPage::Voice {
                    self.show_voice_models(true);
                }
                if self.workspace.usage.open {
                    self.start_usage();
                }
                self.workspace.details.editor = editors;
                self.workspace.paused = false;
                self.workspace.scratch_available = scratch_available;
                self.replace_workspace(projects, threads);
                if let Some(project) = landing_project {
                    self.begin_landing(project);
                }
            }
            Reply::LandingProject { project } => {
                if landing && matches!(self.landing, navigation::Landing::Choosing(_)) {
                    self.landing = navigation::Landing::Index;
                    if let Some(project) = project {
                        self.begin_landing(project);
                    }
                }
            }
            Reply::LaunchOptions {
                record,
                project,
                choices,
                permissions,
                base,
                worktree,
            } => {
                let draft = if landing {
                    None
                } else {
                    self.request_draft.take()
                };
                if let Some(id) = &draft {
                    if self.new_threads.active.as_ref() != Some(id) {
                        return;
                    }
                    self.new_threads.retarget(id, &record, worktree, &base);
                    self.history.retain(&self.workspace, &self.new_threads);
                }
                self.leave_visible_thread();
                self.close_conversation_inspectors();
                let id = self.new_threads.configure(
                    project,
                    choices,
                    permissions,
                    worktree,
                    &base,
                    draft.as_deref(),
                );
                let page = navigation::Page::NewThread(id);
                if landing {
                    self.landing = navigation::Landing::Left;
                    self.history.replace(page);
                } else {
                    self.history.visit(page);
                    self.workspace.upsert_project(record);
                }
                self.workspace.show_projects = false;
            }
            Reply::ThreadLaunched { thread, error } => {
                let Some(draft) = self.request_draft.take() else {
                    return;
                };
                self.new_threads.forget(&draft);
                if let Some(thread) = thread {
                    let id = thread.id.clone();
                    self.history.launched(&draft, &id);
                    self.workspace.insert_launched(thread);
                    self.open_thread(&id);
                } else {
                    self.show_projects();
                    self.error = error.or_else(|| {
                        Some("The thread started and is no longer in this workspace.".into())
                    });
                }
                self.history.retain(&self.workspace, &self.new_threads);
            }
            Reply::LaunchFailed { uncertain, message } => {
                if let Some(draft) = self.request_draft.take() {
                    self.new_threads.mark_unconfirmed(&draft, uncertain);
                }
                self.error = Some(message);
            }
            Reply::Thread { thread, window } => {
                if let Some(pane) = &mut self.workspace.conversation
                    && pane.id == thread
                {
                    pane.replace(window, &mut self.workspace.questions);
                    pane.begin_watch(self.request_id);
                }
            }
            Reply::ThreadUnavailable { thread } => {
                self.workspace.close_unavailable_thread(&thread);
                self.history.close_thread(&thread);
                self.close_stale_terminal();
                self.reconcile_file_location();
                self.history.retain(&self.workspace, &self.new_threads);
                if self.palette.is_some() {
                    self.filter_palette(true);
                }
            }
            Reply::Unchanged => {
                if let Some(pane) = &mut self.workspace.conversation {
                    pane.begin_watch(self.request_id);
                }
            }
            #[cfg(target_os = "linux")]
            Reply::MenuAction { .. } => unreachable!(),
            #[cfg(windows)]
            Reply::QuitForUpdate => unreachable!(),
            Reply::Live { .. }
            | Reply::PlanSaved { .. }
            | Reply::Downloaded { .. }
            | Reply::FileMatches { .. }
            | Reply::FileEntries { .. }
            | Reply::ComposerSkillsChanged { .. }
            | Reply::ComposerFilesReady { .. }
            | Reply::ComposerFiles { .. }
            | Reply::FilteredFiles { .. }
            | Reply::WorkspaceFileLink { .. }
            | Reply::FileSource { .. }
            | Reply::StopResult { .. }
            | Reply::WorkspaceClock { .. }
            | Reply::ProviderStatus { .. }
            | Reply::ProviderRefreshed { .. }
            | Reply::DraftModels { .. }
            | Reply::WorkspaceLive { .. }
            | Reply::ThreadEdited { .. }
            | Reply::SnoozePresets { .. }
            | Reply::ArchivedThreads { .. }
            | Reply::GitStatus { .. }
            | Reply::GitInitialized { .. }
            | Reply::WorkspaceProviders { .. }
            | Reply::DictationChoice { .. }
            | Reply::Dictation { .. }
            | Reply::VoiceModels { .. }
            | Reply::ThreadFindAvailable { .. }
            | Reply::ThreadFind { .. }
            | Reply::Issues { .. }
            | Reply::PullRequests(_)
            | Reply::BrowserPage { .. }
            | Reply::BrowserFrame { .. }
            | Reply::IssueDetail { .. }
            | Reply::Usage { .. }
            | Reply::UsageTotals { .. }
            | Reply::WorkspaceEditors { .. }
            | Reply::EditorError { .. }
            | Reply::EditorOpened { .. }
            | Reply::LayoutSaveError { .. }
            | Reply::SidebarLayout { .. }
            | Reply::ClientSettings { .. }
            | Reply::RestartUpdated { .. }
            | Reply::PairingOffer { .. }
            | Reply::ReleaseCheck { .. }
            | Reply::WindowZoom { .. }
            | Reply::SystemAppearance { .. }
            | Reply::Appearance { .. }
            | Reply::RefreshFavicons { .. }
            | Reply::WorkspacePaused { .. }
            | Reply::ThreadModels { .. }
            | Reply::ThreadPermissions { .. }
            | Reply::TerminalSessions { .. }
            | Reply::ProjectScriptSaved { .. }
            | Reply::ProjectScripts { .. }
            | Reply::BrowserClipboard { .. }
            | Reply::TerminalCopy { .. }
            | Reply::Terminal { .. }
            | Reply::CommandOutput { .. }
            | Reply::Image { .. }
            | Reply::ToolDetail { .. }
            | Reply::FileDiff { .. } => {
                unreachable!()
            }
            Reply::Error { message } => {
                if !refresh && !landing {
                    self.pairing = false;
                }
                if !refresh || self.waiting_for_settle() {
                    self.cancel_settle_navigation();
                }
                self.error = Some(message);
            }
            Reply::Disconnected | Reply::LocalClosed => {
                let lost = matches!(message.reply, Reply::LocalClosed);
                let pairing = lost && self.pairing;
                self.clear_environment();
                self.pending = pairing;
                self.pairing = pairing;
                if lost {
                    self.error = Some(
                        "The local environment stopped. Reconnect to start it again.".to_owned(),
                    );
                }
            }
        }
        self.close_stale_terminal();
        self.reconcile_file_location();
        self.advance_after_settle();
        self.refresh_after_edit();
    }
}

fn button(label: &str, enabled: bool, theme: &tok::Theme, action: fn(&mut Desktop)) -> El {
    let button = el()
        .key(label)
        .role("button")
        .label(label)
        .h(30.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.text)
        .child(
            text(label)
                .font(TextStyle::new(13.0, 500.0))
                .color(theme.bg),
        );
    if enabled {
        button.focusable(true).on_press(action)
    } else {
        button.disabled(true).opacity(0.5)
    }
}

const CAPTION_HEIGHT: f32 = 40.;
const WORKSPACE_TOPBAR_HEIGHT: f32 = 52.;

fn native_titlebar(zoom: f32) -> Titlebar {
    let center = WORKSPACE_TOPBAR_HEIGHT * zoom / 2.;
    let light_top = (center - 7.).round().max(0.);
    Titlebar::new(CAPTION_HEIGHT).traffic_lights(16., light_top)
}

fn view(s: &Desktop, cx: &mut Cx<Desktop>) -> El {
    cx.zoom(s.zoom.factor as f32);
    #[cfg(target_os = "macos")]
    cx.set_titlebar(native_titlebar(s.zoom.factor as f32));
    let dark = s.dark(cx);
    let mut theme = tok::theme(dark);
    theme.bg = if dark {
        rune::Color::BLACK
    } else {
        rune::oklch(0.992, 0.0, 0.0)
    };
    theme.text = rune::color::hex(if dark { "#f5f5f5" } else { "#18181b" }).unwrap();
    theme.text_secondary = rune::color::hex(if dark { "#a1a1a1" } else { "#71717b" }).unwrap();
    theme.separator = theme.text.alpha(0.12);
    s.contrast.apply(&mut theme, dark);
    let content = if s.output.is_some() && s.environment.is_some() {
        workspace::view(s, cx, &theme)
    } else {
        connection(s, cx, theme)
    };
    #[cfg(target_os = "linux")]
    let content = linux_frame::view(s, content, dark);
    content
}

fn connection(s: &Desktop, cx: &mut Cx<Desktop>, theme: tok::Theme) -> El {
    let title = |label: &str| {
        text(label)
            .font(TextStyle::new(20.0, 600.0))
            .color(theme.text)
    };
    let mut panel = col().w_full().max_w(576.0).padding(24.0).gap(12.0);
    if s.output.is_none() {
        panel = panel
            .child(title("The desktop connection closed"))
            .child(text("Relaunch T3 Code to reconnect.").color(theme.text_secondary));
    } else if s.starting_local {
        panel = panel.child(title("T3 Code"));
    } else {
        let field = text_input(&s.link, TextStyle::new(14.0, 400.0))
            .key("pairing-link")
            .label("Pairing link")
            .single_line()
            .secure()
            .w_full()
            .h(36.0)
            .px(10.0)
            .radius(6.0)
            .border(1.0, theme.separator)
            .color(theme.text)
            .placeholder("Paste a pairing link", theme.text_secondary)
            .disabled(s.pending)
            .on_edit(|s: &mut Desktop| &mut s.link)
            .on_submit(|s: &mut Desktop, _| s.pair());
        panel = panel
            .radius(16.0)
            .border(1.0, theme.separator)
            .child(
                text("T3 Code")
                    .font(TextStyle::new(18.0, 500.0))
                    .color(theme.text),
            )
            .child(
                row().child(button("Use this computer", !s.pending, &theme, |s| {
                    s.send(Request::Local)
                })),
            )
            .child(title("Pair with this environment"))
            .child(text("Pairing link").color(theme.text))
            .child(field)
            .child(row().child(button(
                "Continue",
                !s.pending && !s.link.text.trim().is_empty(),
                &theme,
                Desktop::pair,
            )));
    }
    if s.pending {
        panel = panel.child(
            text(if s.starting_local {
                "Starting local environment…"
            } else if s.environment.is_some() {
                "Loading projects…"
            } else {
                "Pairing…"
            })
            .color(theme.text_secondary),
        );
    }
    if let Some(error) = &s.error {
        panel = panel.child(text(error).wrap().color(theme.text));
    }
    let mut root = col()
        .key("connection")
        .w_full()
        .h_full()
        .center()
        .fill(theme.bg)
        .child(panel);
    #[cfg(target_os = "linux")]
    if s.frame.visible() {
        root = root.child(
            el().absolute(0., 0.)
                .w_full()
                .h(CAPTION_HEIGHT / s.zoom.factor as f32)
                .window_drag(),
        );
    }
    if s.output.is_some() {
        root = root.child(appearance::trigger(&theme).absolute(12., 50.));
    }
    let mut overlays = Vec::new();
    appearance::overlay(s, cx, &theme, &mut overlays);
    updates::overlay(s, &theme, s.dark(cx), &mut overlays);
    pairing_link::overlay(s, &theme, s.dark(cx), &mut overlays);
    rune_kit::root(root, overlays)
}

fn disclosure_chevron(expanded: bool, size: f32) -> El {
    // Rotating an element requires a GPU layer, even for a static icon on Windows.
    const RIGHT: rune::Icon = rune::Icon {
        name: "chevron-right",
        view: 16.,
        body: r#"<path d="M6.5 5L9.5 8L6.5 11" stroke="currentColor" stroke-width="1" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    rune::icon(
        if expanded {
            &rune_kit::glyphs::CHEVRON_DOWN
        } else {
            &RIGHT
        },
        size,
    )
}

fn product_name() -> &'static str {
    option_env!("T3CODE_RUNE_PRODUCT_NAME").unwrap_or("T3 Code")
}

#[cfg(target_os = "linux")]
fn claim_installed_instance() -> io::Result<bool> {
    let mut id = format!("com.t3tools.T3Code.{}", product_name());
    let home = std::env::var("T3CODE_HOME").unwrap_or_default();
    if !home.trim().is_empty() {
        // Match the worker's path.resolve, including .. through a nonexistent directory.
        let mut path = std::path::PathBuf::new();
        for component in std::path::absolute(home.trim())?.components() {
            if component == std::path::Component::ParentDir {
                path.pop();
            } else {
                path.push(component);
            }
        }
        let hash = blake3::hash(path.as_os_str().as_encoded_bytes()).to_hex();
        id.push('-');
        id.push_str(&hash[..16]);
    }
    Ok(rune::single_instance(&id))
}

#[cfg(windows)]
fn claim_installed_instance() -> io::Result<bool> {
    // Browser activations inherit Explorer's environment, even when T3 started with a custom home.
    Ok(rune::single_instance("com.t3tools.T3Code"))
}

fn packaged_runtime() -> io::Result<Option<(std::path::PathBuf, std::path::PathBuf)>> {
    #[cfg(target_os = "macos")]
    let package = {
        let exe = std::env::current_exe()?;
        exe.parent()
            .filter(|dir| dir.ends_with("Contents/MacOS"))
            .and_then(|dir| dir.parent())
            .map(|dir| (dir.join("Helpers/node"), dir.join("Resources")))
    };
    #[cfg(target_os = "linux")]
    let package = {
        let exe = std::env::current_exe()?;
        let installed = exe.file_name().is_some_and(|name| name == "t3code")
            && exe
                .parent()
                .and_then(std::path::Path::parent)
                .is_some_and(|parent| parent.ends_with("opt"));
        let resources = if installed {
            exe.parent().map(|dir| dir.join("resources"))
        } else {
            exe.parent()
                .filter(|dir| dir.ends_with("usr/bin"))
                .and_then(|dir| dir.parent())
                .map(|dir| dir.join("lib/t3-code"))
        };
        rune::set_app_id(if installed {
            "t3code"
        } else if resources.is_some() {
            "com.t3tools.T3Code.Rune"
        } else {
            "com.t3tools.T3Code.Rune.Development"
        });
        resources.map(|dir| (dir.join("node"), dir))
    };
    #[cfg(target_os = "windows")]
    let package = {
        let exe = std::env::current_exe()?;
        exe.parent()
            .map(|dir| dir.join("resources"))
            .filter(|dir| dir.is_dir() || exe.ends_with(format!("{}.exe", product_name())))
            .map(|dir| (dir.join("node.exe"), dir))
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let package = None;
    Ok(package)
}

fn worker_command(
    mode: Option<&str>,
    package: Option<(std::path::PathBuf, std::path::PathBuf)>,
) -> io::Result<std::process::Command> {
    use std::process::Command;
    if let Some((node, resources)) = package {
        let mut command = Command::new(node);
        command
            .arg(resources.join("rune-projects.mjs"))
            .arg("--packaged");
        return Ok(command);
    }

    let node = std::env::var_os("T3CODE_RUNE_NODE").ok_or_else(|| {
        io::Error::other("Open the Rune desktop app or run vp run dev:desktop:rune.")
    })?;
    let worker = std::env::var_os("T3CODE_RUNE_WORKER")
        .ok_or_else(|| io::Error::other("Missing desktop worker path."))?;
    let mut command = Command::new(node);
    command.arg(worker);
    command.args(mode);
    Ok(command)
}

#[cfg(windows)]
fn run_windows_cli(mut cli: std::process::Command) -> io::Result<()> {
    use std::os::windows::io::{AsHandle, AsRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use winsafe::{AttachConsole, PidParent, co};

    // Attaching a GUI executable to cmd.exe can replace redirected standard handles.
    fn inherited(stream: impl AsHandle + AsRawHandle) -> Option<OwnedHandle> {
        if stream.as_raw_handle().is_null() {
            return None;
        }
        stream.as_handle().try_clone_to_owned().ok()
    }
    let stdin = inherited(io::stdin());
    let stdout = inherited(io::stdout());
    let stderr = inherited(io::stderr());
    match AttachConsole(PidParent::Parent) {
        Ok(()) | Err(co::ERROR::ACCESS_DENIED) => {
            // The child handles Ctrl+C and Ctrl+Break while this launcher waits for its exit code.
            ctrlc::set_handler(|| {}).map_err(io::Error::other)?;
        }
        Err(_) => {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cli.creation_flags(CREATE_NO_WINDOW);
        }
    }
    if let Some(input) = stdin {
        cli.stdin(input);
    }
    if let Some(output) = stdout {
        cli.stdout(output);
    }
    if let Some(error) = stderr {
        cli.stderr(error);
    }
    std::process::exit(cli.status()?.code().unwrap_or(1));
}

fn start() -> io::Result<()> {
    use std::process::Stdio;

    let mode = std::env::args_os().nth(1);
    let mode = mode
        .as_deref()
        .and_then(|arg| arg.to_str())
        .filter(|arg| matches!(*arg, "--integrated-dev" | "--source-build"));
    let package = packaged_runtime()?;
    if let Some((node, resources)) = &package
        && std::env::var_os("ELECTRON_RUN_AS_NODE").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        // A t3 launcher installed before the upgrade can run before Rune refreshes it.
        let mut args = std::env::args_os().skip(1);
        if args.next().is_some_and(|entry| {
            std::path::Path::new(&entry).ends_with("app.asar/apps/server/dist/bin.mjs")
        }) {
            let mut cli = std::process::Command::new(node);
            cli.arg(resources.join("server/dist/bin.mjs"))
                .args(args)
                .env_remove("ELECTRON_RUN_AS_NODE");
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                return Err(cli.exec());
            }
            #[cfg(windows)]
            {
                return run_windows_cli(cli);
            }
        }
    }
    #[cfg(target_os = "linux")]
    if package.is_some() && std::env::var_os("APPIMAGE").is_some() {
        // Keep the runtime's FUSE pipe and mount descriptor in the original process.
        close_fds::set_fds_cloexec(3, &[]);
    }
    let launch_check = launch_check::LaunchCheck::requested()?;
    #[cfg(any(target_os = "linux", windows))]
    if launch_check.is_none()
        && package
            .as_ref()
            .is_some_and(|(_, resources)| resources.join("rune-release.json").is_file())
        && !claim_installed_instance()?
    {
        return Ok(());
    }
    let mut worker = worker_command(mode, package)?;
    worker.env("T3CODE_RUNE_EXECUTABLE", std::env::current_exe()?);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        worker.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = worker
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let output = child.stdin.take();
    let input = BufReader::new(child.stdout.take().unwrap());
    let (images, image_requests) = std::sync::mpsc::channel();
    let (composer_images, composer_requests) = std::sync::mpsc::sync_channel(16);
    let spec = AppSpec {
        min_size: Some((400.0, 360.0)),
        poll: Some(|s: &mut Desktop, now, tx| {
            s.sync_window_title(tx);
            s.sync_draft_model_watch();
            let browser = s.sync_browser(tx);
            let issues = s.sync_issues(tx) | s.sync_pull_requests(tx);
            let find = s.sync_thread_find(tx);
            let mentions = s.sync_mentions(tx);
            let banner = s.sync_provider_status();
            let git = s.sync_git();
            let scripts = s.sync_project_scripts();
            let details = s.reconcile_details();
            let sidebar = s.reconcile_sidebar_menus();
            let stop = s.poll_stop(now, tx);
            let copied = s.poll_copy_feedback(tx);
            let expired_discards = s.new_threads.expire_discards(now);
            let clock = s.workspace.poll_sidebar_clock(tx);
            let renamed = s.finish_title_on_blur();
            let resized = s.sidebar_layout.cancel_unfocused_drag(tx);
            let panel_resized = s.cancel_panel_resize(tx);
            let contrast = s.contrast.cancel_unfocused_drag(tx);
            let dictation = s.reconcile_dictation();
            let microphone = s.poll_microphone(tx);
            s.poll_answer(tx)
                || browser
                || issues
                || find
                || microphone
                || dictation
                || stop
                || copied
                || expired_discards
                || clock
                || renamed
                || resized
                || panel_resized
                || contrast
                || mentions
                || banner
                || git
                || scripts
                || sidebar
                || details
        }),
        on_key: Some(|s: &mut Desktop, ev, tx| {
            #[cfg(target_os = "linux")]
            if linux_menu::shortcut(s, ev, tx) {
                return true;
            }
            if !ev.mods.shift
                && !ev.mods.alt
                && ev.is_command('u')
                && tx.focused() != Some("thread-terminal-grid")
                && s.environment.is_some()
                && s.pairing_offers.is_empty()
                && !s.update.open
                && !s.script_editor_open()
                && !s.settings_open
            {
                if !tx.key_repeat() {
                    if s.workspace.usage.open {
                        s.close_usage();
                    } else {
                        s.open_usage();
                    }
                }
                return true;
            }
            if s.workspace.usage.open
                && !s.workspace.usage.providers_open
                && s.pairing_offers.is_empty()
                && !s.update.open
                && !ev.mods.alt
            {
                use usage::summary::Metric;
                let metric = match &ev.key {
                    rune::Key::Text(c) if !ev.mods.shift && !ev.mods.cmd && !ev.mods.ctrl => {
                        match c.as_str() {
                            "c" => Some(Metric::Cost),
                            "t" => Some(Metric::Tokens),
                            "l" => Some(Metric::Limits),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                if let Some(metric) = metric {
                    if !tx.key_repeat() {
                        s.select_usage_metric(metric);
                    }
                    return true;
                }
                if ev.mods.shift
                    && let Some((_, days)) = [('1', 1), ('2', 7), ('3', 30), ('4', 90)]
                        .into_iter()
                        .find(|(key, _)| {
                            rune::Chord::new(rune::ChordKey::Char(*key))
                                .with(rune::ChordMod::Primary)
                                .with(rune::ChordMod::Shift)
                                .matches_tx(ev, tx)
                        })
                {
                    if !tx.key_repeat() {
                        s.select_usage_period(days);
                    }
                    return true;
                }
            }
            if !s.pairing_offers.is_empty()
                || s.update.open
                || s.workspace.usage.open
                || s.script_editor_open()
            {
                return false;
            }
            if s.undo_sidebar_drafts_key(ev, tx, false) {
                return true;
            }
            if s.zoom_key(ev, tx) {
                return true;
            }
            if !ev.mods.alt && !ev.mods.shift && ev.is_command(',') {
                if !tx.key_repeat() {
                    s.open_settings(tx);
                }
                return true;
            }
            if s.settings_open {
                return s.settings_search_key(ev, tx);
            }
            if !ev.mods.alt && !ev.mods.shift && ev.is_command('k') {
                if !tx.key_repeat() {
                    s.toggle_palette(tx);
                }
                return true;
            }
            if ev.key == rune::Key::Escape && s.cancel_title_edit(tx) {
                return true;
            }
            if ev.key == rune::Key::Escape && s.close_image() {
                return true;
            }
            if !ev.mods.alt
                && !ev.mods.shift
                && ev.is_command('p')
                && tx.focused() != Some("thread-terminal-grid")
                && s.file_location().is_some()
                && !s.pending
            {
                if !tx.key_repeat() {
                    s.toggle_file_picker(tx);
                }
                return true;
            }
            if s.palette.is_some() {
                return false;
            }
            if !ev.mods.alt
                && !ev.mods.shift
                && ev.is_command('f')
                && s.can_find_thread()
                && !matches!(
                    tx.focused(),
                    Some(
                        "thread-terminal-grid"
                            | "browser-address"
                            | "browser-page"
                            | "browser-response"
                    )
                )
            {
                if !tx.key_repeat() {
                    s.open_thread_find(None, tx);
                }
                return true;
            }
            if ev.key == rune::Key::Escape && s.close_thread_find(tx) {
                return true;
            }
            if s.environment.is_some()
                && !ev.mods.alt
                && !ev.mods.shift
                && (ev.is_command('[') || ev.is_command(']'))
            {
                if !tx.key_repeat() {
                    s.navigate_history(ev.is_command(']'), tx);
                }
                return true;
            }
            if ev.key == rune::Key::Escape && s.close_issue_detail(tx) {
                return true;
            }
            if ev.key == rune::Key::Escape && s.dismiss_details(tx) {
                return true;
            }
            if ev.mods.shift
                && !ev.mods.alt
                && ev.is_command('b')
                && tx.focused() != Some("thread-terminal-grid")
                && s.can_show_details()
            {
                if !tx.key_repeat() {
                    s.toggle_details(tx);
                }
                return true;
            }
            if !ev.mods.shift
                && !ev.mods.alt
                && ev.is_command('o')
                && s.can_open_editor()
                && tx.focused() != Some("thread-terminal-grid")
            {
                if !tx.key_repeat() {
                    s.open_editor();
                }
                return true;
            }
            if s.dictation_shortcut(ev, tx)
                || s.thread_action_shortcut(ev, tx)
                || s.workspace_mode_shortcut(ev, tx)
                || s.model_shortcut(ev, tx)
                || s.permission_shortcut(ev, tx)
            {
                return true;
            }
            if !ev.mods.alt && ev.mods.shift && ev.is_command('j') && s.browser_available() {
                if !tx.key_repeat() {
                    s.toggle_browser(tx);
                }
                return true;
            }
            if ev.key == rune::Key::Escape && s.workspace.browser.panel.is_some() {
                s.toggle_browser(tx);
                return true;
            }
            if s.terminal_toggle_key(ev) {
                if !tx.key_repeat() {
                    s.toggle_terminal(tx);
                }
                return true;
            }
            if ev.mods.alt
                && !ev.mods.shift
                && ev.is_command('b')
                && s.file_location().is_some()
                && !s.pending
            {
                if !tx.key_repeat() {
                    s.toggle_files_panel(tx);
                }
                return true;
            }
            if ev.key == rune::Key::Escape
                && s.workspace.explorer.is_some()
                && s.workspace.file_preview.is_none()
            {
                s.dismiss_right_panel();
                return true;
            }
            if ev.key == rune::Key::Escape && s.workspace.file_preview.is_some() {
                s.dismiss_file_preview(tx);
                return true;
            }
            if ev.key == rune::Key::Escape && s.workspace.diff.visible(s) {
                s.dismiss_right_panel();
                return true;
            }
            if s.question_shortcut(ev, tx) {
                return true;
            }
            if s.environment.is_some() && !ev.mods.alt && !ev.mods.shift && ev.is_command('b') {
                if !tx.key_repeat() {
                    s.toggle_sidebar();
                }
                return true;
            }
            if s.can_operate && tx.focused() != Some("thread-terminal-grid") {
                let scratch = ev.is_command('n') && ev.mods.alt && !ev.mods.shift;
                let new_thread =
                    !ev.mods.alt && (ev.is_command('n') || (ev.mods.shift && ev.is_command('o')));
                if !scratch && !new_thread {
                    return false;
                }
                if !tx.key_repeat() {
                    if scratch {
                        s.prepare_scratch();
                    } else {
                        s.new_thread_in_workspace(ev.is_command('n') && ev.mods.shift, tx);
                    }
                }
                return true;
            }
            false
        }),
        families: (appearance::SANS, appearance::MONO),
        ..AppSpec::new(product_name(), (1100.0, 780.0), Desktop::new, view)
    };
    let app = App::new(spec)
        .on_focus(Desktop::browser_window_focus)
        .on_ime(Desktop::browser_ime)
        .on_open_url(|s, url, _| {
            s.write_request(None, Request::OpenUrl { url });
        });
    #[cfg(target_os = "macos")]
    let app = app.font_smoothing(rune::FontSmoothing::Off);
    #[cfg(target_os = "macos")]
    let app = window_zoom::view_menu(app);
    let app = app
        .tab_visits_controls(true)
        .menu_item(
            rune::MenuItem::new("Check for Updates…", Desktop::check_updates).id("check-updates"),
        )
        .menu_item(
            rune::MenuItem::new("Settings…", Desktop::open_settings)
                .id("settings")
                .key_equivalent("mod+,".parse().expect("valid settings shortcut"))
                .keys_first(),
        )
        .menu_item(
            rune::MenuItem::new("Command Palette…", Desktop::toggle_palette)
                .id("command-palette")
                .key_equivalent("mod+k".parse().expect("valid palette shortcut"))
                .keys_first()
                .menu("View"),
        )
        .titlebar(native_titlebar(1.))
        .init(move || {
            let mut desktop = Desktop {
                output,
                image_jobs: Some(composer_images),
                ..Desktop::new()
            };
            desktop.send(Request::Local);
            desktop
        });
    #[cfg(target_os = "linux")]
    let app = linux_menu::register(app);
    let handle = app.handle();
    if mode.is_some() {
        let owner = handle.clone();
        std::thread::spawn(move || {
            let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
            owner.close();
        });
    }
    image_decode::start(handle.clone(), image_requests);
    image_decode::start_local(handle.clone(), composer_requests);
    let source_build = mode == Some("--source-build");
    let reader = std::thread::spawn(move || {
        let mut received_response = false;
        let mut restart = None;
        for line in input.lines() {
            let Ok(line) = line else { break };
            let Ok(reply) = serde_json::from_str::<WorkerMessage>(&line) else {
                break;
            };
            received_response |= reply.id.is_some();
            if let Reply::BrowserFrame {
                watch,
                operation,
                tab,
                sequence,
                data,
            } = reply.reply
            {
                if images
                    .send(image_decode::Job {
                        watch,
                        key: tab,
                        operation: String::new(),
                        data: Some(data),
                        kind: image_decode::Kind::Browser {
                            operation,
                            sequence,
                        },
                    })
                    .is_err()
                {
                    break;
                }
                continue;
            }
            if let Reply::Image {
                registry,
                favicon,
                retryable,
                watch,
                key,
                operation,
                data,
                full,
            } = reply.reply
            {
                if images
                    .send(image_decode::Job {
                        watch,
                        key,
                        operation,
                        data,
                        kind: if registry {
                            image_decode::Kind::Registry
                        } else if favicon {
                            image_decode::Kind::Project { retryable }
                        } else if full {
                            image_decode::Kind::Preview
                        } else {
                            image_decode::Kind::Thumbnail
                        },
                    })
                    .is_err()
                {
                    break;
                }
                continue;
            }
            #[cfg(windows)]
            if matches!(reply.reply, Reply::QuitForUpdate) {
                handle.close();
                continue;
            }
            if let Reply::RestartUpdated { executable } = reply.reply {
                restart = Some(executable);
                handle.close();
                continue;
            }
            #[cfg(target_os = "linux")]
            if matches!(&reply.reply, Reply::PairingOffer { .. }) {
                handle.open();
            }
            handle.update(move |s, tx| {
                #[cfg(target_os = "linux")]
                if let Reply::MenuAction { action } = reply.reply {
                    action.activate(s, tx);
                    return;
                }
                if let Reply::EditorOpened { watch, message } = reply.reply {
                    if s.workspace.feed == Some(watch) {
                        tx.announce(message, rune::LiveRegion::Polite);
                    }
                    return;
                }
                if let Reply::ClientSettings {
                    settings_labels,
                    thread_labels,
                    confirm_delete,
                    confirm_archive,
                    confirm_unpin,
                    slash_skills,
                    reader_title,
                    sans,
                    code,
                    smoothing,
                    chat_width,
                    contrast,
                    error,
                } = reply.reply
                {
                    s.reader_title = reader_title;
                    s.sync_window_title(tx);
                    s.settings_labels = Some(*settings_labels);
                    s.thread_labels = Some(thread_labels);
                    s.confirm_thread_delete = confirm_delete;
                    s.confirm_thread_archive = confirm_archive;
                    s.confirm_thread_unpin = confirm_unpin;
                    if s.slash_skills != slash_skills {
                        s.slash_skills = slash_skills;
                        s.mentions.slash_settings_changed();
                    }
                    s.chat_width = chat_width;
                    s.font_smoothing = Some(smoothing);
                    if s.saving_client_settings {
                        s.settings_error = error;
                        s.saving_client_settings = false;
                    }
                    s.receive_contrast(contrast);
                    appearance::apply_fonts(tx, &sans, &code, smoothing);
                    s.font_families.receive(sans, code);
                    return;
                }
                if let Reply::ThreadModels {
                    watch,
                    operation,
                    instance,
                    options,
                    error,
                } = reply.reply
                {
                    s.receive_models(watch, &operation, &instance, options, error);
                    return;
                }
                if let Reply::ThreadPermissions {
                    watch,
                    operation,
                    instance,
                    options,
                    error,
                } = reply.reply
                {
                    s.receive_permissions(watch, &operation, &instance, options, error, tx);
                    return;
                }
                if let Reply::BrowserClipboard {
                    watch,
                    operation,
                    tab,
                    text,
                } = reply.reply
                {
                    s.receive_browser_clipboard(watch, operation, &tab, text, tx);
                    return;
                }
                if let Reply::TerminalCopy {
                    watch,
                    operation,
                    request,
                    text,
                } = reply.reply
                {
                    s.receive_terminal_copy(watch, &operation, request, text, tx);
                    return;
                }
                let focus = matches!(reply.reply, Reply::LaunchOptions { .. })
                    && ((s.pending && reply.id == Some(s.request_id))
                        || (s.landing.matches(reply.id)
                            && tx.focused().is_none()
                            && !s.settings_open
                            && s.palette.is_none()));
                let update_palette = matches!(
                    reply.reply,
                    Reply::WorkspaceClock { .. }
                        | Reply::WorkspaceLive { .. }
                        | Reply::Live {
                            update: LiveUpdate::Deleted,
                            ..
                        }
                );
                s.receive(reply);
                s.sync_window_title(tx);
                s.sync_permission_menu(tx);
                s.close_stale_models();
                if update_palette && let Some(palette) = &s.palette {
                    palette.reveal_selection(tx);
                }
                if focus {
                    tx.focus("new-thread-prompt", true);
                }
            });
        }
        handle.update(|s, tx| {
            s.worker_closed();
            s.sync_window_title(tx);
        });
        let status = child.wait()?;
        if source_build && !received_response && !status.success() {
            handle.close();
        }
        Ok::<_, io::Error>((status, restart))
    });
    // Rune's fast exit would skip reaping the worker and its scoped backend.
    rune::orderly_exit();
    let (app, verified) = if let Some(check) = launch_check {
        let passed = std::rc::Rc::new(std::cell::Cell::new(false));
        (check.observe(app, passed.clone()), Some(passed))
    } else {
        (app, None)
    };
    let result = app.try_run();
    let (status, restart) = reader
        .join()
        .map_err(|_| io::Error::other("The desktop worker reader stopped unexpectedly."))??;
    #[cfg(any(target_os = "linux", windows))]
    rune::release_instance();
    result.map_err(io::Error::other)?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "The desktop worker exited with {status}."
        )));
    }
    if let Some(executable) = restart {
        std::process::Command::new(executable)
            .env_remove("APPIMAGE")
            .env_remove("APPDIR")
            .env_remove("ARGV0")
            .env_remove("APPIMAGE_EXIT_AFTER_INSTALL")
            .spawn()?;
    }
    if let Some(passed) = verified {
        if !passed.get() {
            return Err(io::Error::other(
                "Window closed before showing the fixture message",
            ));
        }
        println!("T3 Code Rune launch check passed");
    }
    Ok(())
}

fn main() -> io::Result<()> {
    match std::env::args_os()
        .nth(1)
        .and_then(|a| a.into_string().ok())
        .as_deref()
    {
        Some("--microphone-test") => return microphone::helper(false),
        Some("--capture-dictation") => return microphone::helper(true),
        _ => {}
    }
    #[cfg(target_os = "macos")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--exchange-mac-update"))
    {
        return mac_update::exchange();
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some()
        && std::env::var("APPIMAGE_EXIT_AFTER_INSTALL").as_deref() == Ok("true")
    {
        return Ok(());
    }
    start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archiving_preserves_the_open_folder_draft() {
        let mut desktop = Desktop {
            project_path: Some(TextEdit::new("/shared/repo")),
            pending: true,
            ..Desktop::new()
        };
        desktop.receive(WorkerMessage {
            id: Some(0),
            reply: Reply::ProjectSaved { added: false },
        });
        assert_eq!(desktop.project_path.as_ref().unwrap().text, "/shared/repo");
        desktop.receive(WorkerMessage {
            id: Some(0),
            reply: Reply::ProjectSaved { added: true },
        });
        assert!(desktop.project_path.is_none());
    }

    #[test]
    fn an_old_reply_cannot_finish_reconnection_after_the_local_server_exits() {
        let mut desktop = Desktop {
            environment: Some("This computer".into()),
            request_id: 4,
            pending: true,
            ..Desktop::new()
        };
        desktop.receive(WorkerMessage {
            id: None,
            reply: Reply::LocalClosed,
        });
        assert!(desktop.environment.is_none());
        assert!(!desktop.pending);
        desktop.request_id += 1;
        desktop.pending = true;
        desktop.starting_local = true;
        for reply in [
            Reply::Disconnected,
            Reply::Error {
                message: "Refresh failed".into(),
            },
        ] {
            desktop.receive(WorkerMessage { id: Some(4), reply });
            assert!(desktop.pending && desktop.starting_local);
        }
        desktop.receive(WorkerMessage {
            id: Some(5),
            reply: Reply::Connected {
                project_picker_labels: Default::default(),
                scoped_empty_labels: None,
                sidebar_draft_labels: None,
                mention_labels: Default::default(),
                composer_hints: Default::default(),
                attachment_labels: Default::default(),
                update_labels: None,
                panel_width: Default::default(),
                browser_labels: None,
                issues_labels: None,
                pull_request_labels: None,
                usage_labels: None,
                usage_preferences: None,
                saved_view_labels: None,
                saved_views: Default::default(),
                label: "This computer".into(),
                details: None,
                stage: stage::Stage::Dev,
                local: true,
                can_operate: true,
                can_write_files: true,
                can_read_files: true,
                text_paste: Default::default(),
                can_pin: true,
                terminal_read: true,
                terminal_write: true,
            },
        });
        assert_eq!(desktop.environment.as_deref(), Some("This computer"));
    }
}
