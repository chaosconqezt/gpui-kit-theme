//! In-memory data and operations for the TN mock. This module has no I/O and no TN dependency.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type NodeId = u64;

// A tick is a UI animation step, not a byte count. Small objects are deliberately
// observable; very large virtual objects have a longer, bounded demonstration.
const MIN_ITEM_TICKS: u16 = 16;
const EXTRA_TICK_BYTES: u64 = 32 * 1024 * 1024;
const MAX_EXTRA_TICKS: u16 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Directory,
    File(String),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub name: String,
    pub kind: NodeKind,
    /// Some fixture files advertise a large logical size without allocating it.
    /// Their text is only a preview, not the contents of a real large file.
    pub virtual_size: Option<u64>,
    pub modified: u64,
    /// Windows-style attribute bits; the mock never interprets them (hidden
    /// files stay visible), they are only shown and toggled by «Свойства».
    pub attributes: u8,
}

impl Node {
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, NodeKind::Directory)
    }

    pub fn text(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Directory => None,
            NodeKind::File(text) => Some(text),
        }
    }
}

#[derive(Default)]
struct MemoryFs {
    nodes: BTreeMap<NodeId, Node>,
    next: NodeId,
    clock: u64,
}

impl MemoryFs {
    fn insert(&mut self, parent: Option<NodeId>, name: &str, kind: NodeKind) -> NodeId {
        self.next += 1;
        self.clock += 1;
        let id = self.next;
        self.nodes.insert(
            id,
            Node {
                id,
                parent,
                name: name.to_string(),
                kind: kind.clone(),
                virtual_size: None,
                modified: self.clock,
                attributes: match &kind {
                    NodeKind::Directory => 0,
                    NodeKind::File(_) => ATTR_ARCHIVE,
                },
            },
        );
        id
    }

    fn dir(&mut self, parent: NodeId, name: &str) -> NodeId {
        self.insert(Some(parent), name, NodeKind::Directory)
    }

    fn file(&mut self, parent: NodeId, name: &str, text: &str) -> NodeId {
        self.insert(Some(parent), name, NodeKind::File(text.to_string()))
    }

    fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    fn is_dir(&self, id: NodeId) -> bool {
        self.get(id).is_some_and(Node::is_dir)
    }

    fn children(&self, parent: NodeId) -> Vec<NodeId> {
        self.nodes
            .values()
            .filter(|node| node.parent == Some(parent))
            .map(|node| node.id)
            .collect()
    }

    fn child_named(&self, parent: NodeId, name: &str) -> Option<NodeId> {
        let folded = name.to_lowercase();
        self.nodes
            .values()
            .find(|node| node.parent == Some(parent) && node.name.to_lowercase() == folded)
            .map(|node| node.id)
    }

    fn path(&self, id: NodeId) -> Option<String> {
        let mut parts = Vec::new();
        let mut current = Some(id);
        while let Some(id) = current {
            let node = self.get(id)?;
            parts.push(node.name.as_str());
            current = node.parent;
        }
        parts.reverse();
        if parts.len() == 1 {
            Some(format!("{}\\", parts[0]))
        } else {
            Some(parts.join("\\"))
        }
    }

    fn lookup_dir(&self, path: &str) -> Option<NodeId> {
        let normalized = path.trim().replace('/', "\\");
        let mut parts = normalized.split('\\').filter(|part| !part.is_empty());
        let root = parts.next()?;
        let mut current = self
            .nodes
            .values()
            .find(|node| {
                node.parent.is_none() && node.is_dir() && node.name.eq_ignore_ascii_case(root)
            })?
            .id;
        for part in parts {
            match part {
                "." => {}
                ".." => current = self.get(current)?.parent.unwrap_or(current),
                _ => current = self.child_named(current, part)?,
            }
            if !self.is_dir(current) {
                return None;
            }
        }
        Some(current)
    }

    fn root_of(&self, mut id: NodeId) -> Option<NodeId> {
        loop {
            match self.get(id)?.parent {
                Some(parent) => id = parent,
                None => return Some(id),
            }
        }
    }

    fn is_ancestor(&self, ancestor: NodeId, mut node: NodeId) -> bool {
        loop {
            if ancestor == node {
                return true;
            }
            let Some(parent) = self.get(node).and_then(|entry| entry.parent) else {
                return false;
            };
            node = parent;
        }
    }

    fn size(&self, id: NodeId) -> u64 {
        match self.get(id) {
            Some(Node {
                kind: NodeKind::File(text),
                virtual_size,
                ..
            }) => virtual_size.unwrap_or(text.len() as u64),
            Some(Node {
                kind: NodeKind::Directory,
                ..
            }) => self
                .children(id)
                .into_iter()
                .map(|child| self.size(child))
                .sum(),
            None => 0,
        }
    }

    fn item_ticks(&self, id: NodeId) -> u16 {
        let extra = (self.size(id) / EXTRA_TICK_BYTES).min(u64::from(MAX_EXTRA_TICKS));
        MIN_ITEM_TICKS + extra as u16
    }

    fn remove_tree(&mut self, id: NodeId) {
        for child in self.children(id) {
            self.remove_tree(child);
        }
        self.nodes.remove(&id);
    }

    fn copy_tree(&mut self, source: NodeId, parent: NodeId, name: &str) -> Option<NodeId> {
        let node = self.get(source)?.clone();
        let children = self.children(source);
        let copy = self.insert(Some(parent), name, node.kind);
        self.nodes.get_mut(&copy)?.virtual_size = node.virtual_size;
        for child in children {
            let child_name = self.get(child)?.name.clone();
            self.copy_tree(child, copy, &child_name)?;
        }
        Some(copy)
    }

    /// Find a name at commit time, so a queued operation never replaces a
    /// different object that appeared after the conflict was answered.
    fn available_copy_name(&self, parent: NodeId, name: &str, is_dir: bool) -> String {
        if self.child_named(parent, name).is_none() {
            return name.to_string();
        }
        let (stem, extension) = if is_dir {
            (name, "")
        } else {
            match name.rsplit_once('.') {
                Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => {
                    (stem, &name[stem.len()..])
                }
                _ => (name, ""),
            }
        };
        for index in 2.. {
            let candidate = format!("{stem} ({index}){extension}");
            if self.child_named(parent, &candidate).is_none() {
                return candidate;
            }
        }
        unreachable!("an in-memory directory has finitely many names")
    }

    fn rename(&mut self, id: NodeId, new_name: &str) -> Result<(), String> {
        let name = valid_name(new_name)?;
        let parent = self
            .get(id)
            .and_then(|node| node.parent)
            .ok_or_else(|| "Корень нельзя переименовать".to_string())?;
        if self
            .child_named(parent, name)
            .is_some_and(|other| other != id)
        {
            return Err("Такое имя уже занято".into());
        }
        self.clock += 1;
        if let Some(node) = self.nodes.get_mut(&id) {
            node.name = name.to_string();
            node.modified = self.clock;
        }
        Ok(())
    }
}

fn valid_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        return Err("Введите имя".into());
    }
    // Windows forbids a trailing dot or space in every component.
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("Имя не может заканчиваться точкой или пробелом".into());
    }
    if name
        .chars()
        .any(|ch| ch.is_control() || "\\/:*?\"<>|".contains(ch))
    {
        return Err("В имени есть недопустимые символы".into());
    }
    Ok(name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Size,
    Date,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub directory: NodeId,
    pub cursor: Option<NodeId>,
    pub marks: BTreeSet<NodeId>,
    pub filter: String,
    pub sort: Sort,
    pub descending: bool,
    volume: NodeId,
    history: Vec<NodeId>,
    history_at: usize,
}

impl Tab {
    fn new(directory: NodeId, cursor: Option<NodeId>, volume: NodeId) -> Self {
        Self {
            directory,
            cursor,
            volume,
            marks: BTreeSet::new(),
            filter: String::new(),
            sort: Sort::Name,
            descending: false,
            history: vec![directory],
            history_at: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pane {
    pub tabs: Vec<Tab>,
    pub selected: usize,
}

impl Pane {
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.selected]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.selected]
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: Option<NodeId>,
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub modified: u64,
    pub marked: bool,
    pub cursor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Directory,
    File(NodeId),
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Copy,
    Move,
    Delete,
}

impl Operation {
    pub fn title(self) -> &'static str {
        match self {
            Self::Copy => "Копирование",
            Self::Move => "Перемещение",
            Self::Delete => "Удаление",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferPolicy {
    Ask,
    Skip,
    Replace,
    KeepBoth,
}

impl TransferPolicy {
    pub fn title(self) -> &'static str {
        match self {
            Self::Ask => "Спрашивать",
            Self::Skip => "Пропускать",
            Self::Replace => "Заменять",
            Self::KeepBoth => "Оставлять оба",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Ask => Self::Skip,
            Self::Skip => Self::Replace,
            Self::Replace => Self::KeepBoth,
            Self::KeepBoth => Self::Ask,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub kind: Operation,
    pub source_dir: NodeId,
    pub destination: Option<NodeId>,
    pub items: Vec<NodeId>,
    pub done: usize,
    pub completed: usize,
    pub skipped: usize,
    pub errors: usize,
    pub ticks: u16,
    pub paused: bool,
    pub policy: TransferPolicy,
    item_ticks: Vec<u16>,
    overwrite: Option<NodeId>,
    keep_both: bool,
    last_error: Option<String>,
}

impl Job {
    /// Weighted by the fixed, simulated work budget captured at enqueue time.
    pub fn percent(&self) -> u8 {
        let total: u128 = self.item_ticks.iter().map(|ticks| u128::from(*ticks)).sum();
        if total == 0 {
            return 100;
        }
        let completed: u128 = self
            .item_ticks
            .iter()
            .take(self.done)
            .map(|ticks| u128::from(*ticks))
            .sum();
        (((completed + u128::from(self.ticks)) * 100 / total).min(100)) as u8
    }

    pub fn item_percent(&self) -> u8 {
        let Some(total) = self.item_ticks.get(self.done).copied() else {
            return 100;
        };
        (u32::from(self.ticks) * 100 / u32::from(total)) as u8
    }

    pub fn current(&self) -> Option<NodeId> {
        self.items.get(self.done).copied()
    }
}

#[derive(Clone, Debug)]
pub struct Conflict {
    pub job: u64,
    pub source: NodeId,
    pub target: NodeId,
    pub name: String,
    pub source_path: String,
    pub target_path: String,
    pub source_directory: bool,
    pub target_directory: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Replace,
    Skip,
    KeepBoth,
    ReplaceAll,
    SkipAll,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Idle,
    Progress,
    Conflict,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonKind {
    Equal,
    Different,
    LeftOnly,
    RightOnly,
    Directories,
    TypeMismatch,
}

impl ComparisonKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Equal => "совпадают",
            Self::Different => "различаются",
            Self::LeftOnly => "только слева",
            Self::RightOnly => "только справа",
            Self::Directories => "каталоги",
            Self::TypeMismatch => "разные типы",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Comparison {
    pub name: String,
    pub kind: ComparisonKind,
}

pub struct MockTn {
    fs: MemoryFs,
    roots: [NodeId; 2],
    pub panes: [Pane; 2],
    pub active: Side,
    pub queue: VecDeque<Job>,
    pub conflict: Option<Conflict>,
    pub status: String,
    pub completed: usize,
    next_job: u64,
}

impl Default for MockTn {
    fn default() -> Self {
        let mut fs = MemoryFs::default();
        let c = fs.insert(None, "C:", NodeKind::Directory);
        let d = fs.insert(None, "D:", NodeKind::Directory);
        let work = fs.dir(c, "vibecode");
        let left = fs.dir(work, "Total-Navigator");
        let backup = fs.dir(d, "Backup");
        let right = fs.dir(backup, "Total-Navigator");

        let crates = fs.dir(left, "crates");
        let ui = fs.dir(crates, "tn-ui");
        let src = fs.dir(ui, "src");
        fs.file(
            src,
            "dropdown.rs",
            "// Виртуальный пример меню\nfn menu() { }\n",
        );
        fs.file(
            src,
            "dialog.rs",
            "// Виртуальный пример диалога\nfn dialog() { }\n",
        );
        let docs = fs.dir(left, "docs");
        fs.file(
            docs,
            "UI.md",
            "# Интерфейс\n\nПанели, диалоги и состояния в макете.\n",
        );
        fs.file(
            docs,
            "KEYS.md",
            "# Клавиши\n\nF3 — просмотр. F5 — копирование.\n",
        );
        fs.dir(left, ".agents");
        fs.file(
            left,
            "Cargo.toml",
            "[package]\nname = \"total-navigator-mock\"\n",
        );
        fs.file(left, "Cargo.lock", "# Вымышленные данные для стенда\n");
        fs.file(
            left,
            "AGENTS.md",
            "# Макет\n\nЭто не файлы настоящего проекта.\n",
        );
        let left_readme = fs.file(
            left,
            "README.md",
            "# Total Navigator\n\nТестовый файл левой панели.\nЕго можно редактировать в памяти.\n",
        );
        fs.file(
            left,
            "NEW_FINDS.md",
            "# Примеры\n\nВсе данные здесь вымышлены.\n",
        );
        fs.file(
            left,
            "total-navigator-src-06.zip",
            "Имитация архива; распаковка не выполняется.\n",
        );
        let large = fs.file(
            left,
            "Большой-файл.mock",
            "Это короткое текстовое представление виртуального файла на 2 ГиБ.\n\
             Никакие данные такого размера не выделяются и на диск не записываются.\n\
             Сохранение изменённого текста заменит этот образец обычным текстовым файлом.\n",
        );
        if let Some(node) = fs.nodes.get_mut(&large) {
            node.virtual_size = Some(2 * 1024 * 1024 * 1024);
        }
        fs.dir(left, "target");

        fs.dir(right, "crates");
        fs.dir(right, "docs");
        fs.file(
            right,
            "Cargo.toml",
            "[package]\nname = \"total-navigator-mock\"\n",
        );
        let right_readme = fs.file(
            right,
            "README.md",
            "# Резервная копия\n\nДругой текст для проверки конфликта.\n",
        );
        fs.file(right, "PLAN.md", "# План\n\nПример файла другой панели.\n");
        fs.file(
            right,
            "total-navigator-src-06.zip",
            "Имитация архива; старая версия.\n",
        );
        fs.dir(right, "target");

        Self {
            fs,
            roots: [c, d],
            panes: [
                Pane {
                    tabs: vec![Tab::new(left, Some(left_readme), c)],
                    selected: 0,
                },
                Pane {
                    tabs: vec![Tab::new(right, Some(right_readme), d)],
                    selected: 0,
                },
            ],
            active: Side::Left,
            queue: VecDeque::new(),
            conflict: None,
            status: "F1 — клавиши · Tab — панель · Enter — открыть · Insert — отметить · Ctrl+S — фильтр".into(),
            completed: 0,
            next_job: 0,
        }
    }
}

impl MockTn {
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.fs.get(id)
    }

    pub fn path(&self, id: NodeId) -> String {
        self.fs
            .path(id)
            .unwrap_or_else(|| "(объект отсутствует)".into())
    }

    pub fn directory(&self, side: Side) -> NodeId {
        self.panes[side.index()].tab().directory
    }

    pub fn directory_path(&self, side: Side) -> String {
        self.path(self.directory(side))
    }

    pub fn breadcrumbs(&self, side: Side) -> Vec<(NodeId, String)> {
        let mut parts = Vec::new();
        let mut current = Some(self.directory(side));
        while let Some(id) = current {
            let Some(node) = self.node(id) else { break };
            parts.push((id, node.name.clone()));
            current = node.parent;
        }
        parts.reverse();
        parts
    }

    pub fn go_to(&mut self, side: Side, directory: NodeId) -> bool {
        if !self.fs.is_ancestor(directory, self.directory(side)) {
            return false;
        }
        self.active = side;
        self.navigate(side, directory, None)
    }

    /// Navigate only within the virtual tree, including switching its C:/D: roots.
    pub fn open_path(&mut self, side: Side, path: &str) -> Result<(), String> {
        let directory = self
            .fs
            .lookup_dir(path)
            .ok_or_else(|| "Такого каталога нет в макете".to_string())?;
        self.active = side;
        self.navigate(side, directory, None);
        Ok(())
    }

    pub fn tab_label(&self, side: Side, index: usize) -> String {
        self.panes[side.index()]
            .tabs
            .get(index)
            .and_then(|tab| self.node(tab.directory))
            .map_or_else(|| "?".to_string(), |node| node.name.clone())
    }

    pub fn rows(&self, side: Side) -> Vec<Row> {
        let tab = self.panes[side.index()].tab();
        let mut ids = self.fs.children(tab.directory);
        if !tab.filter.trim().is_empty() {
            ids.retain(|id| {
                self.fs
                    .get(*id)
                    .is_some_and(|node| matches_filter(&tab.filter, &node.name))
            });
        }
        ids.sort_by(|a, b| {
            let left = &self.fs.nodes[a];
            let right = &self.fs.nodes[b];
            let by_kind = right.is_dir().cmp(&left.is_dir());
            let order = match tab.sort {
                Sort::Name => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
                Sort::Size => self.fs.size(*a).cmp(&self.fs.size(*b)),
                Sort::Date => left.modified.cmp(&right.modified),
            };
            by_kind
                .then(if tab.descending {
                    order.reverse()
                } else {
                    order
                })
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        let mut rows = Vec::new();
        if self
            .fs
            .get(tab.directory)
            .and_then(|node| node.parent)
            .is_some()
        {
            rows.push(Row {
                id: None,
                name: "..".into(),
                folder: true,
                size: 0,
                modified: 0,
                marked: false,
                cursor: tab.cursor.is_none(),
            });
        }
        rows.extend(ids.into_iter().filter_map(|id| {
            self.node(id).map(|node| Row {
                id: Some(id),
                name: node.name.clone(),
                folder: node.is_dir(),
                size: self.fs.size(id),
                modified: node.modified,
                marked: tab.marks.contains(&id),
                cursor: tab.cursor == Some(id),
            })
        }));
        rows
    }

    pub fn select(&mut self, side: Side, id: Option<NodeId>) {
        if self.rows(side).iter().any(|row| row.id == id) {
            self.active = side;
            self.panes[side.index()].tab_mut().cursor = id;
        }
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.panes[self.active.index()].tab().cursor
    }

    pub fn targets(&self) -> Vec<NodeId> {
        let tab = self.panes[self.active.index()].tab();
        let marks: Vec<_> = self
            .fs
            .children(tab.directory)
            .into_iter()
            .filter(|id| tab.marks.contains(id))
            .collect();
        if marks.is_empty() {
            tab.cursor
                .filter(|id| {
                    self.fs
                        .get(*id)
                        .is_some_and(|node| node.parent == Some(tab.directory))
                })
                .into_iter()
                .collect()
        } else {
            marks
        }
    }

    pub fn switch_pane(&mut self) {
        self.active = self.active.other();
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let rows = self.rows(self.active);
        if rows.is_empty() {
            return;
        }
        let cursor = self.panes[self.active.index()].tab().cursor;
        let at = rows.iter().position(|row| row.id == cursor).unwrap_or(0);
        let next = (at as isize + delta).clamp(0, rows.len() as isize - 1) as usize;
        self.select(self.active, rows[next].id);
    }

    pub fn toggle_mark(&mut self, advance: bool) {
        let tab = self.panes[self.active.index()].tab_mut();
        if let Some(id) = tab.cursor {
            if !tab.marks.remove(&id) {
                tab.marks.insert(id);
            }
            if advance {
                self.move_cursor(1);
            }
        }
    }

    pub fn mark_all(&mut self, mark: bool) {
        let side = self.active;
        // Mark the visible rows, but "clear all" must also clear marks hidden
        // by the current filter; otherwise a later file operation could still
        // act on an invisible selection.
        let ids: Vec<_> = if mark {
            self.rows(side)
                .into_iter()
                .filter_map(|row| row.id)
                .collect()
        } else {
            self.fs.children(self.directory(side))
        };
        let tab = self.panes[side.index()].tab_mut();
        for id in ids {
            if mark {
                tab.marks.insert(id);
            } else {
                tab.marks.remove(&id);
            }
        }
    }

    fn navigate(&mut self, side: Side, directory: NodeId, cursor: Option<NodeId>) -> bool {
        if !self.fs.is_dir(directory) {
            return false;
        }
        let Some(volume) = self.fs.root_of(directory) else {
            return false;
        };
        let cursor = cursor.or_else(|| {
            self.fs.get(directory).and_then(|node| {
                node.parent
                    .is_none()
                    .then(|| self.fs.children(directory).first().copied())
                    .flatten()
            })
        });
        let tab = self.panes[side.index()].tab_mut();
        if tab.directory != directory {
            tab.history.truncate(tab.history_at + 1);
            tab.history.push(directory);
            tab.history_at += 1;
            tab.directory = directory;
            tab.filter.clear();
        }
        tab.cursor = cursor;
        tab.volume = volume;
        self.normalize_panes();
        true
    }

    pub fn open_selected(&mut self) -> Opened {
        let side = self.active;
        let selected = self.panes[side.index()].tab().cursor;
        match selected.and_then(|id| self.node(id).map(|node| (id, node.is_dir()))) {
            Some((id, true)) => {
                self.navigate(side, id, None);
                Opened::Directory
            }
            Some((id, false)) => Opened::File(id),
            None => {
                if self.up() {
                    Opened::Directory
                } else {
                    Opened::Nothing
                }
            }
        }
    }

    pub fn up(&mut self) -> bool {
        let side = self.active;
        let directory = self.directory(side);
        let Some(parent) = self.node(directory).and_then(|node| node.parent) else {
            return false;
        };
        self.navigate(side, parent, Some(directory))
    }

    pub fn root(&mut self) {
        let side = self.active;
        let root = self
            .breadcrumbs(side)
            .first()
            .map(|part| part.0)
            .unwrap_or(self.roots[side.index()]);
        self.navigate(side, root, None);
    }

    pub fn history(&mut self, forward: bool) {
        let side = self.active;
        let tab = self.panes[side.index()].tab_mut();
        let mut next = tab.history_at;
        loop {
            next = if forward {
                if next + 1 >= tab.history.len() {
                    break;
                }
                next + 1
            } else if let Some(previous) = next.checked_sub(1) {
                previous
            } else {
                break;
            };
            let directory = tab.history[next];
            if self.fs.is_dir(directory) {
                tab.history_at = next;
                tab.directory = directory;
                if let Some(volume) = self.fs.root_of(directory) {
                    tab.volume = volume;
                }
                tab.cursor = self.fs.get(directory).and_then(|node| {
                    node.parent
                        .is_none()
                        .then(|| self.fs.children(directory).first().copied())
                        .flatten()
                });
                tab.filter.clear();
                break;
            }
        }
    }

    pub fn new_tab(&mut self) {
        let pane = &mut self.panes[self.active.index()];
        let tab = pane.tab().clone();
        pane.tabs.push(tab);
        pane.selected = pane.tabs.len() - 1;
    }

    pub fn select_tab(&mut self, side: Side, index: usize) {
        let pane = &mut self.panes[side.index()];
        if index < pane.tabs.len() {
            pane.selected = index;
            self.active = side;
        }
    }

    pub fn close_tab(&mut self) {
        let pane = &mut self.panes[self.active.index()];
        if pane.tabs.len() > 1 {
            pane.tabs.remove(pane.selected);
            pane.selected = pane.selected.min(pane.tabs.len() - 1);
        } else {
            self.status = "Последнюю вкладку закрыть нельзя".into();
        }
    }

    pub fn sort(&mut self, side: Side, sort: Sort) {
        let tab = self.panes[side.index()].tab_mut();
        if tab.sort == sort {
            tab.descending = !tab.descending;
        } else {
            tab.sort = sort;
            tab.descending = false;
        }
    }

    pub fn set_filter(&mut self, filter: String) {
        let side = self.active;
        self.panes[side.index()].tab_mut().filter = filter;
        let rows = self.rows(side);
        let cursor = self.panes[side.index()].tab().cursor;
        if !rows.iter().any(|row| row.id == cursor) {
            self.panes[side.index()].tab_mut().cursor = rows.first().and_then(|row| row.id);
        }
    }

    pub fn create(&mut self, name: &str, directory: bool) -> Result<NodeId, String> {
        let name = valid_name(name)?;
        let parent = self.directory(self.active);
        if self.fs.child_named(parent, name).is_some() {
            return Err("Такое имя уже занято".into());
        }
        let id = if directory {
            self.fs.dir(parent, name)
        } else {
            self.fs.file(parent, name, "")
        };
        self.panes[self.active.index()].tab_mut().filter.clear();
        self.panes[self.active.index()].tab_mut().cursor = Some(id);
        self.normalize_panes();
        self.status = format!("Создано в памяти: {}", self.path(id));
        Ok(id)
    }

    pub fn rename_selected(&mut self, name: &str) -> Result<(), String> {
        let id = self
            .selected()
            .ok_or_else(|| "Выберите файл или каталог".to_string())?;
        self.fs.rename(id, name)?;
        self.normalize_panes();
        self.status = format!("Переименовано в памяти: {}", self.path(id));
        Ok(())
    }

    pub fn save(&mut self, id: NodeId, text: String) -> Result<(), String> {
        let Some(node) = self.fs.nodes.get_mut(&id) else {
            return Err("Файл больше не существует".into());
        };
        if !matches!(node.kind, NodeKind::File(_)) {
            return Err("Это каталог".into());
        }
        self.fs.clock += 1;
        node.kind = NodeKind::File(text);
        node.virtual_size = None;
        node.modified = self.fs.clock;
        self.status = format!("Сохранено в памяти: {}", self.path(id));
        Ok(())
    }

    /// Reject a stale editor snapshot rather than silently overwriting a newer
    /// edit, rename or move made in another window.
    pub fn save_if_revision(
        &mut self,
        id: NodeId,
        expected_revision: u64,
        text: String,
    ) -> Result<u64, String> {
        let node = self
            .node(id)
            .ok_or_else(|| "Файл больше не существует".to_string())?;
        if node.modified != expected_revision {
            return Err("Файл изменён в макете; перечитайте его перед сохранением".into());
        }
        self.save(id, text)?;
        Ok(self.node(id).expect("saved node exists").modified)
    }

    pub fn size(&self, id: NodeId) -> u64 {
        self.fs.size(id)
    }

    pub fn object_count(&self, side: Side) -> usize {
        self.fs.children(self.directory(side)).len()
    }

    pub fn marked_summary(&self, side: Side) -> (usize, u64) {
        let tab = self.panes[side.index()].tab();
        let ids: Vec<_> = self
            .fs
            .children(tab.directory)
            .into_iter()
            .filter(|id| tab.marks.contains(id))
            .collect();
        (ids.len(), ids.into_iter().map(|id| self.fs.size(id)).sum())
    }

    /// Name-only search used by the mock's tests; the stand itself calls
    /// [`Self::search_with_options`] so the example binary has no dead door.
    #[cfg(test)]
    pub fn search(&self, query: &str) -> Vec<NodeId> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        self.search_with_options(query, "", true)
    }

    /// Search the virtual tree only. Content matches the stored text (a preview
    /// for the deliberately large fixture), never external files or real bytes.
    pub fn search_with_options(&self, mask: &str, content: &str, recursive: bool) -> Vec<NodeId> {
        let root = self.directory(self.active);
        let content = content.to_lowercase();
        let mut found: Vec<_> = self
            .fs
            .nodes
            .values()
            .filter(|node| {
                node.id != root
                    && if recursive {
                        self.fs.is_ancestor(root, node.id)
                    } else {
                        node.parent == Some(root)
                    }
            })
            .filter(|node| mask.trim().is_empty() || matches_filter(mask, &node.name))
            .filter(|node| {
                content.is_empty()
                    || node
                        .text()
                        .is_some_and(|text| text.to_lowercase().contains(&content))
            })
            .map(|node| node.id)
            .collect();
        found.sort_by_key(|id| self.path(*id).to_lowercase());
        found
    }

    pub fn reveal(&mut self, id: NodeId) -> bool {
        let Some(parent) = self.node(id).and_then(|node| node.parent) else {
            return false;
        };
        self.panes[self.active.index()].tab_mut().filter.clear();
        self.navigate(self.active, parent, Some(id))
    }

    pub fn compare(&self) -> Vec<Comparison> {
        let mut names: BTreeMap<String, (Option<NodeId>, Option<NodeId>)> = BTreeMap::new();
        for side in [Side::Left, Side::Right] {
            for id in self.fs.children(self.directory(side)) {
                if let Some(node) = self.node(id) {
                    let pair = names.entry(node.name.to_lowercase()).or_default();
                    if side == Side::Left {
                        pair.0 = Some(id);
                    } else {
                        pair.1 = Some(id);
                    }
                }
            }
        }
        names
            .into_values()
            .filter_map(|(left, right)| {
                let l = left.and_then(|id| self.node(id));
                let r = right.and_then(|id| self.node(id));
                let name = l.or(r)?.name.clone();
                let kind = match (l, r) {
                    (Some(a), Some(b)) => match (&a.kind, &b.kind) {
                        (NodeKind::Directory, NodeKind::Directory) => ComparisonKind::Directories,
                        (NodeKind::File(left_text), NodeKind::File(right_text))
                            if left_text == right_text
                                && self.fs.size(a.id) == self.fs.size(b.id) =>
                        {
                            ComparisonKind::Equal
                        }
                        (NodeKind::File(_), NodeKind::File(_)) => ComparisonKind::Different,
                        _ => ComparisonKind::TypeMismatch,
                    },
                    (Some(_), None) => ComparisonKind::LeftOnly,
                    (None, Some(_)) => ComparisonKind::RightOnly,
                    (None, None) => return None,
                };
                Some(Comparison { name, kind })
            })
            .collect()
    }

    /// Compare exactly the selected transfer sources with names in a chosen
    /// virtual destination. Like panel comparison, directories are not walked.
    pub fn compare_targets(&self, destination: &str) -> Result<Vec<Comparison>, String> {
        let directory = self
            .fs
            .lookup_dir(destination)
            .ok_or_else(|| "Такого каталога нет в макете".to_string())?;
        let targets = self.targets();
        if targets.is_empty() {
            return Err("Выберите файл или каталог".into());
        }
        let mut comparisons = Vec::new();
        for id in targets {
            let Some(source) = self.node(id) else {
                continue;
            };
            let target = self
                .fs
                .child_named(directory, &source.name)
                .and_then(|id| self.node(id));
            let kind = match target {
                None => ComparisonKind::LeftOnly,
                Some(target) => match (&source.kind, &target.kind) {
                    (NodeKind::Directory, NodeKind::Directory) => ComparisonKind::Directories,
                    (NodeKind::File(a), NodeKind::File(b))
                        if a == b && self.size(source.id) == self.size(target.id) =>
                    {
                        ComparisonKind::Equal
                    }
                    (NodeKind::File(_), NodeKind::File(_)) => ComparisonKind::Different,
                    _ => ComparisonKind::TypeMismatch,
                },
            };
            comparisons.push(Comparison {
                name: source.name.clone(),
                kind,
            });
        }
        Ok(comparisons)
    }

    pub fn enqueue(&mut self, kind: Operation, destination: Option<&str>) -> Result<(), String> {
        self.enqueue_with_policy(kind, destination, TransferPolicy::Ask)
    }

    pub fn enqueue_with_policy(
        &mut self,
        kind: Operation,
        destination: Option<&str>,
        policy: TransferPolicy,
    ) -> Result<(), String> {
        let items = self.targets();
        if items.is_empty() {
            return Err("Выберите файл или каталог".into());
        }
        let source_dir = self.directory(self.active);
        let destination = if kind == Operation::Delete {
            None
        } else {
            let path = destination.ok_or_else(|| "Введите каталог назначения".to_string())?;
            let dir = self
                .fs
                .lookup_dir(path)
                .ok_or_else(|| "Такого каталога нет в макете".to_string())?;
            if dir == source_dir {
                return Err("Источник и назначение совпадают".into());
            }
            if items.iter().any(|id| self.fs.is_ancestor(*id, dir)) {
                return Err("Нельзя поместить каталог внутрь самого себя".into());
            }
            Some(dir)
        };
        let item_ticks = items.iter().map(|id| self.fs.item_ticks(*id)).collect();
        self.next_job += 1;
        self.queue.push_back(Job {
            id: self.next_job,
            kind,
            source_dir,
            destination,
            items,
            done: 0,
            completed: 0,
            skipped: 0,
            errors: 0,
            ticks: 0,
            paused: false,
            policy,
            item_ticks,
            overwrite: None,
            keep_both: false,
            last_error: None,
        });
        self.status = format!("В очереди: {}", kind.title().to_lowercase());
        Ok(())
    }

    pub fn toggle_pause(&mut self) {
        if let Some(job) = self.queue.front_mut() {
            job.paused = !job.paused;
            self.status = if job.paused {
                "Пауза"
            } else {
                "Продолжение"
            }
            .into();
        }
    }

    pub fn stop(&mut self) {
        if self.queue.pop_front().is_some() {
            self.conflict = None;
            self.status = "Остановлено; уже выполненные изменения остались в памяти".into();
        }
    }

    pub fn cancel_job(&mut self, id: u64) {
        if self.queue.front().is_some_and(|job| job.id == id) {
            self.stop();
        } else if let Some(index) = self.queue.iter().position(|job| job.id == id) {
            self.queue.remove(index);
            self.status = "Задание удалено из очереди".into();
        }
    }

    pub fn resolve(&mut self, resolution: Resolution) {
        let Some(conflict) = self.conflict.take() else {
            return;
        };
        if self
            .queue
            .front()
            .is_none_or(|job| job.id != conflict.job || job.current() != Some(conflict.source))
        {
            return;
        }
        match resolution {
            Resolution::Replace | Resolution::ReplaceAll => {
                if let Some(job) = self.queue.front_mut() {
                    job.overwrite = Some(conflict.target);
                    job.keep_both = false;
                    if resolution == Resolution::ReplaceAll {
                        job.policy = TransferPolicy::Replace;
                    }
                }
                self.status = format!("Будет заменено в макете: {}", conflict.name);
            }
            Resolution::Skip | Resolution::SkipAll => {
                if resolution == Resolution::SkipAll {
                    if let Some(job) = self.queue.front_mut() {
                        job.policy = TransferPolicy::Skip;
                    }
                }
                if self.finish_item(false, false) != Tick::Finished {
                    self.status = format!("Пропущено: {}", conflict.name);
                }
            }
            Resolution::KeepBoth => {
                if let Some(job) = self.queue.front_mut() {
                    job.overwrite = None;
                    job.keep_both = true;
                }
                self.status = format!("Оставить оба в макете: {}", conflict.name);
            }
            Resolution::Cancel => self.stop(),
        }
    }

    pub fn tick(&mut self) -> Tick {
        if self.conflict.is_some() {
            return Tick::Conflict;
        }
        let Some(job) = self.queue.front() else {
            return Tick::Idle;
        };
        if job.paused {
            return Tick::Idle;
        }
        let Some(source) = job.current() else {
            return self.finish_job();
        };
        let (
            job_id,
            kind,
            source_dir,
            destination,
            mut overwrite,
            mut keep_both,
            policy,
            ticks,
            total,
        ) = (
            job.id,
            job.kind,
            job.source_dir,
            job.destination,
            job.overwrite,
            job.keep_both,
            job.policy,
            job.ticks,
            job.item_ticks[job.done],
        );
        let Some(node) = self.node(source).cloned() else {
            self.status = "Источник больше не существует; пропущен".into();
            return self.finish_item(false, true);
        };
        if node.parent != Some(source_dir) {
            self.status = format!("Источник перемещён: {}", node.name);
            return self.finish_item(false, true);
        }
        if let Some(destination) = destination {
            if !self.fs.is_dir(destination) || self.fs.is_ancestor(source, destination) {
                self.status = format!("Недопустимое назначение: {}", node.name);
                return self.finish_item(false, true);
            }
            if let Some(target) = self.fs.child_named(destination, &node.name) {
                if self.fs.is_ancestor(target, source) {
                    self.status = format!(
                        "Нельзя заменить родительский каталог источника: {}",
                        node.name
                    );
                    return self.finish_item(false, true);
                }
                if !keep_both && Some(target) != overwrite {
                    match policy {
                        TransferPolicy::Ask => {
                            self.conflict = Some(Conflict {
                                job: job_id,
                                source,
                                target,
                                name: node.name.clone(),
                                source_path: self.path(source),
                                target_path: self.path(target),
                                source_directory: node.is_dir(),
                                target_directory: self.fs.is_dir(target),
                            });
                            self.status = format!("Имя уже занято: {}", node.name);
                            return Tick::Conflict;
                        }
                        TransferPolicy::Skip => {
                            self.status = format!("Пропущено: {}", node.name);
                            return self.finish_item(false, false);
                        }
                        TransferPolicy::Replace => {
                            overwrite = Some(target);
                            if let Some(job) = self.queue.front_mut() {
                                job.overwrite = overwrite;
                            }
                        }
                        TransferPolicy::KeepBoth => {
                            keep_both = true;
                            if let Some(job) = self.queue.front_mut() {
                                job.keep_both = true;
                            }
                        }
                    }
                }
            }
        }
        if ticks + 1 < total {
            if let Some(job) = self.queue.front_mut() {
                job.ticks += 1;
            }
            return Tick::Progress;
        }
        let success = match (kind, destination) {
            (Operation::Delete, _) => {
                self.fs.remove_tree(source);
                true
            }
            (Operation::Copy | Operation::Move, Some(destination)) => {
                // Keep-both chooses its final name now, not when the user answered.
                let name = if keep_both {
                    self.fs
                        .available_copy_name(destination, &node.name, node.is_dir())
                } else {
                    if let Some(target) = self.fs.child_named(destination, &node.name) {
                        if Some(target) != overwrite || target == source {
                            self.status = format!("Назначение изменилось: {}", node.name);
                            return self.finish_item(false, true);
                        }
                        self.fs.remove_tree(target);
                    }
                    node.name.clone()
                };
                if kind == Operation::Copy {
                    self.fs.copy_tree(source, destination, &name).is_some()
                } else if let Some(entry) = self.fs.nodes.get_mut(&source) {
                    self.fs.clock += 1;
                    entry.parent = Some(destination);
                    entry.name = name;
                    entry.modified = self.fs.clock;
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        self.normalize_panes();
        self.finish_item(success, !success)
    }

    fn finish_item(&mut self, success: bool, error: bool) -> Tick {
        let Some(job) = self.queue.front_mut() else {
            return Tick::Idle;
        };
        job.done += 1;
        job.ticks = 0;
        job.overwrite = None;
        job.keep_both = false;
        if success {
            job.completed += 1;
        } else if error {
            job.errors += 1;
            job.last_error = Some(self.status.clone());
        } else {
            job.skipped += 1;
        }
        if job.done >= job.items.len() {
            self.finish_job()
        } else {
            Tick::Progress
        }
    }

    fn finish_job(&mut self) -> Tick {
        if let Some(job) = self.queue.pop_front() {
            self.completed += 1;
            let detail = job
                .last_error
                .map_or_else(String::new, |error| format!(" · {error}"));
            self.status = format!(
                "{}: готово {}, пропущено {}, ошибок {} (макет){}",
                job.kind.title(),
                job.completed,
                job.skipped,
                job.errors,
                detail
            );
            Tick::Finished
        } else {
            Tick::Idle
        }
    }

    fn normalize_panes(&mut self) {
        for pane in &mut self.panes {
            for tab in &mut pane.tabs {
                if !self.fs.is_dir(tab.directory) {
                    // Prefer a surviving history entry on the same virtual volume;
                    // if none exists, recover to that volume's root, not to the
                    // pane's original C:/D: default.
                    let fallback = tab
                        .history
                        .iter()
                        .take(tab.history_at + 1)
                        .rev()
                        .copied()
                        .find(|id| self.fs.is_dir(*id) && self.fs.root_of(*id) == Some(tab.volume))
                        .unwrap_or(tab.volume);
                    tab.directory = fallback;
                    tab.cursor = None;
                    tab.filter.clear();
                    tab.history = vec![fallback];
                    tab.history_at = 0;
                }
                if let Some(volume) = self.fs.root_of(tab.directory) {
                    tab.volume = volume;
                }
                tab.marks.retain(|id| self.fs.get(*id).is_some());
                if tab.cursor.is_some_and(|id| {
                    self.fs.get(id).is_none_or(|node| {
                        node.parent != Some(tab.directory)
                            || (!tab.filter.trim().is_empty()
                                && !matches_filter(&tab.filter, &node.name))
                    })
                }) {
                    tab.cursor = None;
                }
                if tab.cursor.is_none()
                    && self
                        .fs
                        .get(tab.directory)
                        .is_some_and(|node| node.parent.is_none())
                {
                    tab.cursor = self.fs.children(tab.directory).into_iter().find(|id| {
                        self.fs.get(*id).is_some_and(|node| {
                            tab.filter.trim().is_empty() || matches_filter(&tab.filter, &node.name)
                        })
                    });
                }
            }
        }
    }
}

fn matches_filter(filter: &str, name: &str) -> bool {
    filter
        .split(';')
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .any(|pattern| {
            let pattern = pattern.to_lowercase();
            let name = name.to_lowercase();
            if pattern.contains('*') || pattern.contains('?') {
                glob(
                    &pattern.chars().collect::<Vec<_>>(),
                    &name.chars().collect::<Vec<_>>(),
                )
            } else {
                name.contains(&pattern)
            }
        })
}

fn glob(pattern: &[char], value: &[char]) -> bool {
    let (mut p, mut v, mut star, mut retry) = (0, 0, None, 0);
    while v < value.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == value[v]) {
            p += 1;
            v += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            p += 1;
            retry = v;
        } else if let Some(at) = star {
            retry += 1;
            v = retry;
            p = at + 1;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn child(model: &MockTn, side: Side, name: &str) -> NodeId {
        model
            .fs
            .child_named(model.directory(side), name)
            .expect("fixture child")
    }

    fn finish(model: &mut MockTn) {
        for _ in 0..1000 {
            match model.tick() {
                Tick::Idle if model.queue.is_empty() => return,
                Tick::Conflict => panic!("unexpected conflict"),
                _ => {}
            }
        }
        panic!("queue did not finish");
    }

    #[test]
    fn navigation_tabs_filter_and_marks_are_independent() {
        let mut model = MockTn::default();
        let readme = child(&model, Side::Left, "README.md");
        model.select(Side::Left, Some(readme));
        model.toggle_mark(false);
        model.set_filter("*.md".into());
        assert!(
            model
                .rows(Side::Left)
                .iter()
                .filter_map(|row| row.id)
                .all(|id| model.node(id).unwrap().name.ends_with(".md"))
        );
        assert_eq!(model.targets(), vec![readme]);
        model.new_tab();
        let docs = child(&model, Side::Right, "docs");
        model.select(Side::Right, Some(docs));
        assert_eq!(model.open_selected(), Opened::Directory);
        assert!(model.directory_path(Side::Right).ends_with("\\docs"));
        model.select_tab(Side::Left, 0);
        assert_eq!(model.targets(), vec![readme]);
        assert_eq!(model.panes[0].tabs.len(), 2);
    }

    #[test]
    fn drive_switch_and_history_stay_inside_the_virtual_tree() {
        let mut model = MockTn::default();
        let left_start = model.directory_path(Side::Left);
        model.open_path(Side::Left, "d:/").unwrap();
        assert_eq!(model.directory_path(Side::Left), "D:\\");
        assert!(model.selected().is_some(), "root selects a visible child");
        model.open_path(Side::Left, "d:/bAcKuP").unwrap();
        assert_eq!(model.directory_path(Side::Left), "D:\\Backup");
        model.history(false);
        assert_eq!(model.directory_path(Side::Left), "D:\\");
        model.history(true);
        assert_eq!(model.directory_path(Side::Left), "D:\\Backup");
        assert!(model.open_path(Side::Left, "Z:/not-real").is_err());
        assert_eq!(model.directory_path(Side::Left), "D:\\Backup");
        model.open_path(Side::Right, &left_start).unwrap();
        assert_eq!(model.directory_path(Side::Right), left_start);
        assert_eq!(model.directory_path(Side::Left), "D:\\Backup");
    }

    #[test]
    fn deleted_open_directory_recovers_on_its_current_virtual_volume() {
        let mut model = MockTn::default();
        model
            .open_path(
                Side::Right,
                "C:\\vibecode\\Total-Navigator\\crates\\tn-ui\\src",
            )
            .unwrap();
        // Delete the right pane's open ancestor from the left pane. Its history
        // has no surviving C: directory, only its original D: location.
        let crates = child(&model, Side::Left, "crates");
        model.select(Side::Left, Some(crates));
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        assert_eq!(model.directory_path(Side::Right), "C:\\");
        assert!(model.rows(Side::Right).iter().any(|row| row.cursor));
        assert!(model.node(crates).is_none());
    }

    #[test]
    fn moving_an_open_directory_updates_its_volume_for_later_recovery() {
        let mut model = MockTn::default();
        model
            .open_path(
                Side::Right,
                "C:\\vibecode\\Total-Navigator\\crates\\tn-ui\\src",
            )
            .unwrap();
        let crates = child(&model, Side::Left, "crates");
        model.select(Side::Left, Some(crates));
        model.enqueue(Operation::Move, Some("D:\\Backup")).unwrap();
        finish(&mut model);
        assert!(model.directory_path(Side::Right).starts_with("D:\\"));

        model.open_path(Side::Left, "D:\\Backup").unwrap();
        model.select(Side::Left, Some(crates));
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        assert!(
            model.directory_path(Side::Right).starts_with("D:\\"),
            "recovery follows the moved directory's volume"
        );
        assert!(model.rows(Side::Right).iter().any(|row| row.cursor));
    }

    #[test]
    fn creating_in_an_empty_root_restores_the_other_panels_cursor() {
        let mut model = MockTn::default();
        model.open_path(Side::Left, "C:\\").unwrap();
        let work = child(&model, Side::Left, "vibecode");
        model.select(Side::Left, Some(work));
        model.enqueue(Operation::Delete, None).unwrap();
        model.open_path(Side::Right, "C:\\").unwrap();
        finish(&mut model);
        assert!(model.rows(Side::Left).is_empty());
        assert!(model.rows(Side::Right).is_empty());
        model.switch_pane();
        let created = model.create("new.txt", false).unwrap();
        assert!(
            model
                .rows(Side::Left)
                .iter()
                .any(|row| row.id == Some(created) && row.cursor)
        );
        assert!(
            model
                .rows(Side::Right)
                .iter()
                .any(|row| row.id == Some(created) && row.cursor)
        );
    }

    #[test]
    fn rename_keeps_cursor_visible_in_both_panels_and_all_tabs() {
        let mut model = MockTn::default();
        let path = model.directory_path(Side::Left);
        model.open_path(Side::Right, &path).unwrap();
        let readme = child(&model, Side::Right, "README.md");
        model.set_filter("*.md".into());
        model.select(Side::Right, Some(readme));
        model.new_tab();
        model.select(Side::Left, Some(readme));
        model.rename_selected("README.txt").unwrap();
        for index in 0..2 {
            model.select_tab(Side::Right, index);
            let rows = model.rows(Side::Right);
            assert!(
                rows.iter().any(|row| row.cursor),
                "tab {index} has visible cursor"
            );
            assert!(!rows.iter().any(|row| row.id == Some(readme)));
            assert_ne!(model.selected(), Some(readme));
        }
    }

    #[test]
    fn clear_all_removes_marks_hidden_by_the_filter() {
        let mut model = MockTn::default();
        let readme = child(&model, Side::Left, "README.md");
        model.select(Side::Left, Some(readme));
        model.toggle_mark(false);
        model.set_filter("*.rs".into());
        assert_eq!(model.targets(), vec![readme], "hidden marks persist");
        model.mark_all(false);
        assert!(
            model.targets().is_empty(),
            "clear all removes hidden marks too"
        );
        model.set_filter(String::new());
        assert_eq!(model.marked_summary(Side::Left).0, 0);
    }

    #[test]
    fn copy_conflict_skip_and_replace_change_only_virtual_destination() {
        let mut model = MockTn::default();
        let source = child(&model, Side::Left, "README.md");
        let target = child(&model, Side::Right, "README.md");
        let original = model.node(target).unwrap().text().unwrap().to_string();
        let source_text = model.node(source).unwrap().text().unwrap().to_string();
        model.select(Side::Left, Some(source));
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        assert_eq!(model.tick(), Tick::Conflict);
        model.resolve(Resolution::Skip);
        assert_eq!(model.node(target).unwrap().text(), Some(original.as_str()));
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        assert_eq!(model.tick(), Tick::Conflict);
        model.resolve(Resolution::Replace);
        finish(&mut model);
        let replaced = child(&model, Side::Right, "README.md");
        assert_eq!(
            model.node(replaced).unwrap().text(),
            Some(source_text.as_str())
        );
        assert_eq!(
            model.node(source).unwrap().text(),
            Some(source_text.as_str())
        );
    }

    #[test]
    fn per_item_and_total_progress_reach_three_quarters_without_overflow() {
        let mut model = MockTn::default();
        for name in ["NEW_FINDS.md", "AGENTS.md"] {
            let id = child(&model, Side::Left, name);
            model.select(Side::Left, Some(id));
            model.toggle_mark(false);
        }
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        for (item, total) in [(25, 12), (50, 25), (75, 37)] {
            for _ in 0..4 {
                assert_eq!(model.tick(), Tick::Progress);
            }
            let job = model.queue.front().unwrap();
            assert_eq!(job.item_percent(), item);
            assert_eq!(job.percent(), total);
        }
        for _ in 0..4 {
            assert_eq!(model.tick(), Tick::Progress);
        }
        let job = model.queue.front().unwrap();
        assert_eq!((job.done, job.item_percent(), job.percent()), (1, 0, 50));
        finish(&mut model);
        assert!(model.queue.is_empty());
    }

    #[test]
    fn queue_pause_cancel_move_and_delete_have_real_in_memory_effects() {
        let mut model = MockTn::default();
        let source = child(&model, Side::Left, "NEW_FINDS.md");
        model.select(Side::Left, Some(source));
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Move, Some(&destination)).unwrap();
        model.toggle_pause();
        assert_eq!(model.tick(), Tick::Idle);
        assert_eq!(
            model.node(source).unwrap().parent,
            Some(model.directory(Side::Left))
        );
        model.toggle_pause();
        finish(&mut model);
        assert_eq!(
            model.node(source).unwrap().parent,
            Some(model.directory(Side::Right))
        );
        model.select(Side::Right, Some(source));
        model.enqueue(Operation::Delete, None).unwrap();
        model.stop();
        assert!(model.node(source).is_some());
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        assert!(model.node(source).is_none());
    }

    #[test]
    fn copying_directory_into_itself_and_duplicate_names_are_rejected() {
        let mut model = MockTn::default();
        let docs = child(&model, Side::Left, "docs");
        model.select(Side::Left, Some(docs));
        let inside = model.path(docs);
        assert!(model.enqueue(Operation::Copy, Some(&inside)).is_err());
        assert!(model.create("README.md", false).is_err());
        assert!(model.create("../real-file", false).is_err());
        assert!(
            model
                .enqueue(Operation::Copy, Some("Z:\\real\\path"))
                .is_err()
        );
        assert!(model.queue.is_empty());
    }

    #[test]
    fn edit_search_compare_and_reveal_share_one_model() {
        let mut model = MockTn::default();
        let left = child(&model, Side::Left, "README.md");
        assert!(
            model
                .compare()
                .iter()
                .any(|row| row.name == "README.md" && row.kind == ComparisonKind::Different)
        );
        let right = child(&model, Side::Right, "README.md");
        let right_text = model.node(right).unwrap().text().unwrap().to_string();
        model.save(left, right_text).unwrap();
        assert!(
            model
                .compare()
                .iter()
                .any(|row| row.name == "README.md" && row.kind == ComparisonKind::Equal)
        );
        let results = model.search("dropdown");
        assert_eq!(results.len(), 1);
        assert!(model.reveal(results[0]));
        assert_eq!(model.selected(), Some(results[0]));
        assert!(model.directory_path(Side::Left).ends_with("\\tn-ui\\src"));
    }

    #[test]
    fn recursive_copy_keeps_children_and_delete_recovers_open_pane() {
        let mut model = MockTn::default();
        let crates = child(&model, Side::Left, "crates");
        model.select(Side::Left, Some(crates));
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        assert_eq!(model.tick(), Tick::Conflict);
        model.resolve(Resolution::Replace);
        finish(&mut model);
        let copy = child(&model, Side::Right, "crates");
        let ui = model.fs.child_named(copy, "tn-ui").unwrap();
        let src = model.fs.child_named(ui, "src").unwrap();
        assert!(model.fs.child_named(src, "dropdown.rs").is_some());
        assert!(model.fs.child_named(crates, "tn-ui").is_some());
        model.select(Side::Right, Some(copy));
        assert_eq!(model.open_selected(), Opened::Directory);
        model.select(Side::Left, Some(crates));
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        assert!(model.node(crates).is_none());
        assert!(model.node(copy).is_some());
        model.select(Side::Left, Some(child(&model, Side::Left, "docs")));
        assert_eq!(model.open_selected(), Opened::Directory);
        model.select(Side::Right, None);
        assert!(model.up());
        model.select(Side::Right, Some(copy));
        model.enqueue(Operation::Delete, None).unwrap();
        model.select(Side::Right, Some(copy));
        assert_eq!(model.open_selected(), Opened::Directory);
        finish(&mut model);
        assert_eq!(
            model.directory_path(Side::Right),
            "D:\\Backup\\Total-Navigator"
        );
        assert!(
            model.rows(Side::Right).iter().any(|row| row.cursor),
            "the surviving history location has a visible cursor"
        );
    }

    #[test]
    fn replacing_an_ancestor_is_rejected_without_removing_source() {
        let mut model = MockTn::default();
        let docs = child(&model, Side::Left, "docs");
        model.select(Side::Left, Some(docs));
        assert_eq!(model.open_selected(), Opened::Directory);
        let source = model.create("vibecode", true).unwrap();
        model.enqueue(Operation::Copy, Some("C:\\")).unwrap();
        finish(&mut model);
        assert!(model.node(source).is_some());
        assert!(model.directory_path(Side::Left).ends_with("\\docs"));
        assert!(model.status.contains("ошибок 1"));
    }

    #[test]
    fn search_reveal_and_rename_do_not_leave_an_invisible_cursor() {
        let mut model = MockTn::default();
        model.set_filter("*.md".into());
        let cargo = model.search("cargo.toml")[0];
        assert!(model.reveal(cargo));
        assert!(model.panes[0].tab().filter.is_empty());
        assert!(
            model
                .rows(Side::Left)
                .iter()
                .any(|row| row.id == Some(cargo) && row.cursor)
        );

        let readme = child(&model, Side::Left, "README.md");
        model.set_filter("*.md".into());
        model.select(Side::Left, Some(readme));
        model.rename_selected("README.txt").unwrap();
        assert!(model.rows(Side::Left).iter().any(|row| row.cursor));
        assert_ne!(model.selected(), Some(readme));
        assert!(model.targets().is_empty());
    }

    #[test]
    fn replacement_rechecks_the_conflicting_target() {
        let mut model = MockTn::default();
        let source = child(&model, Side::Left, "README.md");
        model.select(Side::Left, Some(source));
        let destination = model.directory(Side::Right);
        let path = model.path(destination);
        model.enqueue(Operation::Copy, Some(&path)).unwrap();
        assert_eq!(model.tick(), Tick::Conflict);
        let original = model.conflict.as_ref().unwrap().target;
        model.fs.remove_tree(original);
        let newer = model.fs.file(destination, "README.md", "другая версия");
        model.resolve(Resolution::Replace);
        assert_eq!(model.tick(), Tick::Conflict);
        assert_eq!(model.conflict.as_ref().unwrap().target, newer);
        model.resolve(Resolution::Skip);
        assert_eq!(model.node(newer).unwrap().text(), Some("другая версия"));
    }

    #[test]
    fn history_skips_removed_directories_and_root_cursor_survives_deletion() {
        let mut model = MockTn::default();
        let temp = model.create("temporary", true).unwrap();
        assert_eq!(model.open_selected(), Opened::Directory);
        assert!(model.up());
        model.select(Side::Left, Some(temp));
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        model.history(false);
        assert_eq!(model.panes[0].tab().history_at, 0);
        model.history(true);
        assert_eq!(model.panes[0].tab().history_at, 2);

        model.root();
        let deleted = model.create("test.txt", false).unwrap();
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        assert!(model.node(deleted).is_none());
        assert!(model.rows(Side::Left).iter().any(|row| row.cursor));
    }

    #[test]
    fn queued_source_removed_by_earlier_job_does_not_report_success() {
        let mut model = MockTn::default();
        let source = child(&model, Side::Left, "NEW_FINDS.md");
        model.select(Side::Left, Some(source));
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Delete, None).unwrap();
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        finish(&mut model);
        assert!(
            model
                .fs
                .child_named(model.directory(Side::Right), "NEW_FINDS.md")
                .is_none()
        );
        assert!(model.status.contains("ошибок 1"));
    }

    #[test]
    fn large_copy_move_and_delete_are_observable_pauseable_and_cancelable() {
        for operation in [Operation::Copy, Operation::Move, Operation::Delete] {
            let mut model = MockTn::default();
            let source = child(&model, Side::Left, "Большой-файл.mock");
            let source_dir = model.directory(Side::Left);
            let destination = model.directory(Side::Right);
            model.select(Side::Left, Some(source));
            let path = model.path(destination);
            model.enqueue(operation, Some(&path)).unwrap();
            let budget = model.queue.front().unwrap().item_ticks[0];
            assert_eq!(budget, MIN_ITEM_TICKS + MAX_EXTRA_TICKS);
            for _ in 0..20 {
                assert_eq!(model.tick(), Tick::Progress);
            }
            assert_eq!(model.queue.front().unwrap().item_percent(), 25);
            assert_eq!(model.queue.front().unwrap().percent(), 25);
            assert_eq!(model.node(source).unwrap().parent, Some(source_dir));
            assert!(
                model
                    .fs
                    .child_named(destination, "Большой-файл.mock")
                    .is_none()
            );
            model.toggle_pause();
            for _ in 0..10 {
                assert_eq!(model.tick(), Tick::Idle);
            }
            assert_eq!(model.queue.front().unwrap().ticks, 20);
            model.stop();
            assert!(model.node(source).is_some());
            assert!(
                model
                    .fs
                    .child_named(destination, "Большой-файл.mock")
                    .is_none()
            );

            model.enqueue(operation, Some(&path)).unwrap();
            finish(&mut model);
            match operation {
                Operation::Copy => {
                    let copy = model
                        .fs
                        .child_named(destination, "Большой-файл.mock")
                        .unwrap();
                    assert_eq!(model.size(copy), 2 * 1024 * 1024 * 1024);
                    assert!(model.node(source).is_some());
                }
                Operation::Move => {
                    assert_eq!(model.node(source).unwrap().parent, Some(destination));
                    assert_eq!(model.size(source), 2 * 1024 * 1024 * 1024);
                }
                Operation::Delete => assert!(model.node(source).is_none()),
            }
        }
    }

    #[test]
    fn overall_progress_uses_the_captured_work_budget_and_never_moves_back() {
        let mut model = MockTn::default();
        for name in ["Большой-файл.mock", "NEW_FINDS.md"] {
            let id = child(&model, Side::Left, name);
            model.select(Side::Left, Some(id));
            model.toggle_mark(false);
        }
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        let job = model.queue.front().unwrap();
        assert_eq!(
            job.item_ticks
                .iter()
                .map(|n| usize::from(*n))
                .sum::<usize>(),
            96
        );
        let mut last = 0;
        while !model.queue.is_empty() {
            assert_ne!(model.tick(), Tick::Conflict);
            if let Some(job) = model.queue.front() {
                assert!(job.percent() >= last);
                assert!(job.percent() < 100);
                last = job.percent();
            }
        }
        assert_eq!(model.completed, 1);
    }

    #[test]
    fn stop_preserves_completed_items_but_does_not_commit_current_item() {
        let mut model = MockTn::default();
        for name in ["AGENTS.md", "NEW_FINDS.md"] {
            let id = child(&model, Side::Left, name);
            model.select(Side::Left, Some(id));
            model.toggle_mark(false);
        }
        let dest = model.directory(Side::Right);
        let destination = model.path(dest);
        model.enqueue(Operation::Copy, Some(&destination)).unwrap();
        for _ in 0..MIN_ITEM_TICKS {
            assert_eq!(model.tick(), Tick::Progress);
        }
        let job = model.queue.front().unwrap();
        assert_eq!(job.done, 1);
        let copied = job.items[0];
        let pending = job.items[1];
        let copied_name = model.node(copied).unwrap().name.clone();
        let pending_name = model.node(pending).unwrap().name.clone();
        assert_eq!(model.tick(), Tick::Progress);
        model.stop();
        assert!(model.fs.child_named(dest, &copied_name).is_some());
        assert!(model.fs.child_named(dest, &pending_name).is_none());
        assert!(model.node(copied).is_some() && model.node(pending).is_some());
    }

    #[test]
    fn keep_both_rechecks_the_chosen_name_at_commit_time() {
        let mut model = MockTn::default();
        let source = child(&model, Side::Left, "README.md");
        let destination = model.directory(Side::Right);
        let target = model.fs.child_named(destination, "README.md").unwrap();
        let original_text = model.node(target).unwrap().text().unwrap().to_string();
        model.select(Side::Left, Some(source));
        let path = model.path(destination);
        model.enqueue(Operation::Copy, Some(&path)).unwrap();
        assert_eq!(model.tick(), Tick::Conflict);
        model.resolve(Resolution::KeepBoth);
        assert_eq!(model.tick(), Tick::Progress);
        let other = model.fs.file(destination, "README (2).md", "новый объект");
        finish(&mut model);
        let copy = model.fs.child_named(destination, "README (3).md").unwrap();
        assert_eq!(
            model.node(target).unwrap().text(),
            Some(original_text.as_str())
        );
        assert_eq!(model.node(other).unwrap().text(), Some("новый объект"));
        assert_eq!(
            model.node(copy).unwrap().text(),
            model.node(source).unwrap().text()
        );
    }

    #[test]
    fn replace_all_and_skip_all_apply_only_to_the_current_job() {
        for resolution in [Resolution::ReplaceAll, Resolution::SkipAll] {
            let mut model = MockTn::default();
            for name in ["Cargo.toml", "README.md"] {
                let id = child(&model, Side::Left, name);
                model.select(Side::Left, Some(id));
                model.toggle_mark(false);
            }
            let path = model.directory_path(Side::Right);
            let original_readme = child(&model, Side::Right, "README.md");
            let old = model
                .node(original_readme)
                .unwrap()
                .text()
                .unwrap()
                .to_string();
            model.enqueue(Operation::Copy, Some(&path)).unwrap();
            assert_eq!(model.tick(), Tick::Conflict);
            model.resolve(resolution);
            finish(&mut model);
            let right = child(&model, Side::Right, "README.md");
            let left = child(&model, Side::Left, "README.md");
            if resolution == Resolution::ReplaceAll {
                assert_eq!(
                    model.node(right).unwrap().text(),
                    model.node(left).unwrap().text()
                );
            } else {
                assert_eq!(model.node(right).unwrap().text(), Some(old.as_str()));
            }
            // Another job returns to asking instead of inheriting the old policy.
            model.mark_all(false);
            model.select(Side::Left, Some(left));
            model.enqueue(Operation::Copy, Some(&path)).unwrap();
            assert_eq!(model.tick(), Tick::Conflict);
        }
    }

    #[test]
    fn explicit_transfer_policies_work_for_copy_and_move() {
        for operation in [Operation::Copy, Operation::Move] {
            for policy in [
                TransferPolicy::Ask,
                TransferPolicy::Skip,
                TransferPolicy::Replace,
                TransferPolicy::KeepBoth,
            ] {
                let mut model = MockTn::default();
                let source = child(&model, Side::Left, "README.md");
                let dest = model.directory(Side::Right);
                let original = child(&model, Side::Right, "README.md");
                model.select(Side::Left, Some(source));
                let path = model.path(dest);
                model
                    .enqueue_with_policy(operation, Some(&path), policy)
                    .unwrap();
                if policy == TransferPolicy::Ask {
                    assert_eq!(model.tick(), Tick::Conflict);
                    model.resolve(Resolution::Skip);
                } else {
                    finish(&mut model);
                }
                match policy {
                    TransferPolicy::Ask | TransferPolicy::Skip => {
                        assert!(model.node(original).is_some());
                        assert_eq!(
                            model.node(source).unwrap().parent,
                            Some(model.directory(Side::Left))
                        );
                    }
                    TransferPolicy::Replace => {
                        assert!(model.node(original).is_none());
                        assert!(model.fs.child_named(dest, "README.md").is_some());
                    }
                    TransferPolicy::KeepBoth => {
                        assert!(model.node(original).is_some());
                        assert!(model.fs.child_named(dest, "README (2).md").is_some());
                    }
                }
                if operation == Operation::Move
                    && matches!(policy, TransferPolicy::Replace | TransferPolicy::KeepBoth)
                {
                    assert_eq!(model.node(source).unwrap().parent, Some(dest));
                }
            }
        }
    }

    #[test]
    fn saving_a_large_file_replaces_only_its_virtual_preview() {
        let mut model = MockTn::default();
        let source = child(&model, Side::Left, "Большой-файл.mock");
        assert_eq!(model.size(source), 2 * 1024 * 1024 * 1024);
        model.save(source, "текст".into()).unwrap();
        assert_eq!(model.size(source), "текст".len() as u64);
        assert_eq!(model.node(source).unwrap().virtual_size, None);
    }

    #[test]
    fn search_options_filter_names_content_and_recursion_in_memory() {
        let model = MockTn::default();
        let recursive = model.search_with_options("*.rs;*.md", "меню", true);
        assert_eq!(recursive.len(), 1);
        assert!(model.path(recursive[0]).ends_with("\\dropdown.rs"));
        assert!(model.search_with_options("*.rs", "меню", false).is_empty());
        assert!(
            model
                .search_with_options("*.md", "несуществующий текст", true)
                .is_empty()
        );
        let top = model.search_with_options("*", "", false);
        assert_eq!(top.len(), model.object_count(Side::Left));
        assert!(
            top.iter()
                .all(|id| model.node(*id).unwrap().parent == Some(model.directory(Side::Left)))
        );
        assert_eq!(
            model.search_with_options("Cargo", "[PACKAGE]", false).len(),
            1
        );
    }

    #[test]
    fn stale_editor_snapshot_cannot_overwrite_a_newer_edit() {
        let mut model = MockTn::default();
        let id = child(&model, Side::Left, "README.md");
        let revision = model.node(id).unwrap().modified;
        let next = model
            .save_if_revision(id, revision, "первая правка".into())
            .unwrap();
        assert!(next > revision);
        assert!(
            model
                .save_if_revision(id, revision, "устаревшая правка".into())
                .is_err()
        );
        assert_eq!(model.node(id).unwrap().text(), Some("первая правка"));
        assert!(
            model
                .save_if_revision(id, next, "вторая правка".into())
                .is_ok()
        );
        assert_eq!(model.node(id).unwrap().text(), Some("вторая правка"));
    }

    #[test]
    fn stale_editor_snapshot_is_rejected_after_rename_move_and_deletion() {
        let mut model = MockTn::default();
        let id = child(&model, Side::Left, "README.md");
        let original = model.node(id).unwrap().text().unwrap().to_owned();
        let before_rename = model.node(id).unwrap().modified;
        model.select(Side::Left, Some(id));
        model.rename_selected("renamed.md").unwrap();
        assert!(
            model
                .save_if_revision(id, before_rename, "старое".into())
                .is_err()
        );
        let before_move = model.node(id).unwrap().modified;
        let destination = model.directory_path(Side::Right);
        model.enqueue(Operation::Move, Some(&destination)).unwrap();
        finish(&mut model);
        assert!(
            model
                .save_if_revision(id, before_move, "старое".into())
                .is_err()
        );
        assert_eq!(model.node(id).unwrap().text(), Some(original.as_str()));
        let before_delete = model.node(id).unwrap().modified;
        model.select(Side::Right, Some(id));
        model.enqueue(Operation::Delete, None).unwrap();
        finish(&mut model);
        assert!(
            model
                .save_if_revision(id, before_delete, "старое".into())
                .is_err()
        );
        assert!(model.node(id).is_none());
    }

    #[test]
    fn transfer_comparison_uses_selected_sources_and_requested_destination() {
        let mut model = MockTn::default();
        let readme = child(&model, Side::Left, "README.md");
        let new = child(&model, Side::Left, "NEW_FINDS.md");
        for id in [readme, new] {
            model.select(Side::Left, Some(id));
            model.toggle_mark(false);
        }
        let destination = model.directory_path(Side::Right);
        let rows = model.compare_targets(&destination).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .any(|row| row.name == "README.md" && row.kind == ComparisonKind::Different)
        );
        assert!(
            rows.iter()
                .any(|row| row.name == "NEW_FINDS.md" && row.kind == ComparisonKind::LeftOnly)
        );
        assert!(model.compare_targets("Z:\\not-real").is_err());
        assert!(model.queue.is_empty());
    }
}

// ---------------------------------------------------------------------------
// File-operation dialogs support (added 2026-12-08, mirrors `tn-core::dialog`
// for MASS_RENAME/MASK/SPLIT/PROPERTIES/REPORT semantics). Everything here is
// pure in-memory logic; no real files are touched.
// ---------------------------------------------------------------------------

/// «Только чтение» in the virtual Windows-style attribute set.
pub const ATTR_READONLY: u8 = 0b0001;
/// «Скрытый»; the mock still shows hidden entries — the bit is only displayed.
pub const ATTR_HIDDEN: u8 = 0b0010;
/// «Системный».
pub const ATTR_SYSTEM: u8 = 0b0100;
/// «Архивный»; set on every file the fixture creates, like Windows does.
pub const ATTR_ARCHIVE: u8 = 0b1000;

/// Fate of one preview line; mirrors `tn_fs::massrename::RenameStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameStatus {
    /// The name changes and is free.
    Change,
    /// The rule leaves the name alone.
    Unchanged,
    /// The name is not acceptable (see `valid_name`).
    Invalid,
    /// Two plan lines produce the same name.
    Duplicate,
    /// The name is taken by another entry of the directory.
    Taken,
}

impl RenameStatus {
    /// Column glyph shown before the pair, like TN's preview.
    pub fn mark(self) -> char {
        match self {
            Self::Change => '→',
            Self::Unchanged => '=',
            Self::Invalid | Self::Duplicate | Self::Taken => '!',
        }
    }
}

/// One line of the mass-rename preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenamePreviewItem {
    pub id: NodeId,
    pub source: String,
    pub to: String,
    pub status: RenameStatus,
}

/// Whole preview of the mass-rename rule against the current selection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RenamePreview {
    pub items: Vec<RenamePreviewItem>,
    pub changes: usize,
    pub blocked: usize,
    /// Counter field was filled but does not parse as up to nine ASCII digits.
    /// TN treats the whole plan as broken in this case, and so does the mock.
    pub counter_invalid: bool,
}

impl RenamePreview {
    pub fn is_blocked(&self) -> bool {
        self.blocked > 0 || self.counter_invalid
    }
}

/// `700K`, `2M`, `1024` — bytes, kibibytes, mebibytes, gibibytes.
/// Same rules as `tn-shell::parse_size`; `None` when nothing usable remains.
pub fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let (digits, factor) = match text.chars().last()? {
        'K' | 'k' => (&text[..text.len() - 1], 1024u64),
        'M' | 'm' => (&text[..text.len() - 1], 1024 * 1024),
        'G' | 'g' => (&text[..text.len() - 1], 1024 * 1024 * 1024),
        _ => (text, 1),
    };
    let value: u64 = digits.trim().parse().ok()?;
    value.checked_mul(factor).filter(|size| *size > 0)
}

fn replace_ignore_case(text: &str, find: &str, replace: &str) -> String {
    if find.is_empty() {
        return text.to_string();
    }
    let lower_text = text.to_lowercase();
    let lower_find = find.to_lowercase();
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    let mut lower_rest = lower_text.as_str();
    while let Some(index) = lower_rest.find(&lower_find) {
        result.push_str(&rest[..index]);
        result.push_str(replace);
        rest = &rest[index + find.len()..];
        lower_rest = &lower_rest[index + lower_find.len()..];
    }
    result.push_str(rest);
    result
}

/// Counter field: all ASCII digits, at most nine; leading zeros set the width.
/// Empty disables the counter; anything else is ignored like in TN.
fn parse_counter_field(text: &str) -> Option<(u64, usize)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.len() > 9 || !text.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok().map(|start| (start, text.len()))
}

/// Name with the rename rule applied; the extension (last dot) is preserved.
fn rename_target(name: &str, directory: bool, fields: &[String; 5], index: usize) -> String {
    let (stem, extension) = if directory {
        (name, "")
    } else {
        match name.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => {
                (stem, &name[stem.len()..])
            }
            _ => (name, ""),
        }
    };
    let stem = replace_ignore_case(stem, &fields[2], &fields[3]);
    let mut renamed = String::with_capacity(fields[0].len() + stem.len() + fields[1].len() + 12);
    renamed.push_str(&fields[0]);
    renamed.push_str(&stem);
    renamed.push_str(&fields[1]);
    if let Some((start, digits)) = parse_counter_field(&fields[4]) {
        renamed.push_str(&format!(
            "{:0width$}",
            start.saturating_add(index as u64),
            width = digits.max(1)
        ));
    }
    renamed.push_str(extension);
    renamed
}

impl MockTn {
    /// Mark or unmark the visible rows whose name matches `mask`
    /// (`*`, `?`, several masks separated by `;`); returns the number of
    /// marks that changed state. Hidden-by-filter rows are not affected.
    pub fn mark_by_mask(&mut self, side: Side, mask: &str, mark: bool) -> usize {
        let ids: Vec<_> = self
            .rows(side)
            .into_iter()
            .filter_map(|row| row.id)
            .filter(|id| {
                self.node(*id)
                    .is_some_and(|node| matches_filter(mask, &node.name))
            })
            .collect();
        let tab = self.panes[side.index()].tab_mut();
        ids.into_iter()
            .filter(|id| {
                if mark {
                    tab.marks.insert(*id)
                } else {
                    tab.marks.remove(id)
                }
            })
            .count()
    }

    /// Preview of the five-field rename rule against the marked entries
    /// (or the cursor entry when nothing is marked). Collisions are matched
    /// case-insensitively: the mock has no case-sensitivity probe, so like
    /// `tn_fs::massrename::CaseSensitivity::Unknown` this can only be exact
    /// about identical spellings; the summary line says so.
    pub fn mass_rename_preview(&self, fields: &[String; 5]) -> RenamePreview {
        let sources = self.targets();
        let directory = self.directory(self.active);
        // Pass 1: rule + validity, before collision accounting.
        let mut items = Vec::with_capacity(sources.len());
        for (index, id) in sources.iter().enumerate() {
            let Some(node) = self.node(*id) else {
                continue;
            };
            let to = rename_target(&node.name, node.is_dir(), fields, index);
            let status = if to == node.name {
                RenameStatus::Unchanged
            } else if valid_name(&to).is_err() {
                RenameStatus::Invalid
            } else {
                RenameStatus::Change
            };
            items.push(RenamePreviewItem {
                id: *id,
                source: node.name.clone(),
                to,
                status,
            });
        }
        // A name only "still exists" for the preview if nothing in the same
        // batch is moving away from it: TN renames through temporary names,
        // so exchanging two entries of a directory is a legal batch. An entry
        // whose own line is invalid or unchanged keeps its name occupied.
        let moving: std::collections::HashSet<String> = items
            .iter()
            .filter(|item| item.status == RenameStatus::Change)
            .map(|item| item.source.to_lowercase())
            .collect();
        let existing: std::collections::HashSet<String> = self
            .fs
            .children(directory)
            .into_iter()
            .filter_map(|id| self.node(id).map(|node| node.name.to_lowercase()))
            .filter(|name| !moving.contains(name))
            .collect();
        let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for item in items
            .iter()
            .filter(|item| item.status == RenameStatus::Change)
        {
            *counts.entry(item.to.to_lowercase()).or_default() += 1;
        }
        for item in &mut items {
            if item.status != RenameStatus::Change {
                continue;
            }
            let key = item.to.to_lowercase();
            item.status = if counts.get(&key).copied().unwrap_or_default() > 1 {
                RenameStatus::Duplicate
            } else if existing.contains(&key) {
                RenameStatus::Taken
            } else {
                RenameStatus::Change
            };
        }
        let changes = items
            .iter()
            .filter(|item| item.status == RenameStatus::Change)
            .count();
        let blocked = items
            .iter()
            .filter(|item| {
                matches!(
                    item.status,
                    RenameStatus::Invalid | RenameStatus::Duplicate | RenameStatus::Taken
                )
            })
            .count();
        RenamePreview {
            items,
            changes,
            blocked,
            counter_invalid: !fields[4].trim().is_empty()
                && parse_counter_field(&fields[4]).is_none(),
        }
    }

    /// Apply the rename rule; blocked when any line is invalid/duplicate/taken,
    /// so a half-renamed directory is impossible in the mock either.
    pub fn apply_mass_rename(&mut self, fields: &[String; 5]) -> Result<usize, String> {
        let preview = self.mass_rename_preview(fields);
        if preview.items.is_empty() {
            return Err("Нечего переименовывать".into());
        }
        if preview.counter_invalid {
            return Err("Счётчик: только до 9 цифр; пусто — выключен".into());
        }
        if preview.is_blocked() {
            return Err("Есть занятые или недопустимые имена: так переименовать нельзя".into());
        }
        let pairs: Vec<(NodeId, String, String)> = preview
            .items
            .iter()
            .filter(|item| item.status == RenameStatus::Change)
            .map(|item| {
                let original = self
                    .node(item.id)
                    .map(|node| node.name.clone())
                    .unwrap_or_default();
                (item.id, original, item.to.clone())
            })
            .collect();
        let count = pairs.len();
        let directory = self.directory(self.active);
        // Rollback parks everything under fresh temporaries and then assigns
        // original names, so it works no matter how far the forward pass got.
        let restore = |this: &mut Self, pairs: &[(NodeId, String, String)]| {
            for (index, (id, _, _)) in pairs.iter().enumerate() {
                let mut serial = 0usize;
                let temp = loop {
                    let candidate = format!(".tn-mass-rename-rollback-{index}-{serial}");
                    let taken =
                        this.fs.children(directory).into_iter().any(|other| {
                            this.node(other).is_some_and(|node| node.name == candidate)
                        });
                    if !taken {
                        break candidate;
                    }
                    serial += 1;
                };
                // If the park fails, the name is simply left where it is;
                // the final pass below still restores the original name.
                let _ = this.fs.rename(*id, &temp);
            }
            for (id, original, _) in pairs {
                let _ = this.fs.rename(*id, original);
            }
        };
        // Phase 1: park every renamed entry under a fresh temporary name.
        for (id, _, _) in pairs.iter() {
            let mut serial = 0usize;
            let temp = loop {
                let candidate = format!(".tn-mass-rename-{serial}");
                let taken = self
                    .fs
                    .children(directory)
                    .into_iter()
                    .any(|other| self.node(other).is_some_and(|node| node.name == candidate));
                if !taken {
                    break candidate;
                }
                serial += 1;
            };
            match self.fs.rename(*id, &temp) {
                Ok(()) => {}
                Err(message) => {
                    restore(self, &pairs);
                    return Err(message);
                }
            }
        }
        // Phase 2: give every parked entry its final name.
        for (id, _, to) in pairs.iter() {
            if let Err(message) = self.fs.rename(*id, to) {
                restore(self, &pairs);
                return Err(format!("{message} (изменения отменены)"));
            }
        }
        self.normalize_panes();
        self.status = format!("Переименовано: {count}");
        Ok(count)
    }

    /// Attribute bits of one node.
    pub fn attribute_of(&self, id: NodeId) -> u8 {
        self.node(id).map_or(0, |node| node.attributes)
    }

    /// Set or clear one attribute bit on the given nodes.
    pub fn set_attribute(&mut self, ids: &[NodeId], bit: u8, on: bool) -> usize {
        let mut changed = 0;
        for id in ids {
            let Some(node) = self.fs.nodes.get_mut(id) else {
                continue;
            };
            if on {
                if node.attributes & bit == 0 {
                    node.attributes |= bit;
                    changed += 1;
                }
            } else if node.attributes & bit != 0 {
                node.attributes &= !bit;
                changed += 1;
            }
        }
        if changed > 0 {
            self.fs.clock += 1;
        }
        changed
    }

    /// Split one virtual file into `<name>.001 …` parts. Part sizes are
    /// advertised as `virtual_size`; no real bytes are produced or deleted.
    /// When `delete_source`, the source node disappears — as in TN, only
    /// after every part has been created without an error.
    pub fn split_file(
        &mut self,
        id: NodeId,
        part_bytes: u64,
        delete_source: bool,
    ) -> Result<Vec<String>, String> {
        let node = self
            .node(id)
            .ok_or_else(|| "Файл больше не существует".to_string())?;
        if node.is_dir() {
            return Err("Это каталог".into());
        }
        if part_bytes == 0 {
            return Err("Размер части должен быть больше нуля".into());
        }
        let size = self.fs.size(id);
        if size == 0 {
            return Err("Файл пуст — разбивать нечего".into());
        }
        let parts = size.div_ceil(part_bytes);
        if parts < 2 {
            return Err("Файл помещается в одну часть".into());
        }
        if parts > 10_000 {
            // TN caps the part count at 10 000; the mock must not try to
            // materialise more nodes either.
            return Err("Слишком много частей (предел 10 000)".into());
        }
        let parent = node
            .parent
            .ok_or_else(|| "У этого файла нет каталога".to_string())?;
        let source_attributes = node.attributes;
        let base = node.name.clone();
        let mut remaining = size;
        let mut names = Vec::with_capacity(parts as usize);
        for index in 1..=parts {
            let part_size = remaining.min(part_bytes);
            remaining -= part_size;
            let name = format!("{base}.{index:03}");
            if self.fs.child_named(parent, &name).is_some() {
                // Create-new semantics like in TN: a part that already
                // exists blocks the whole operation before anything is made.
                return Err(format!("«{name}» уже есть в каталоге"));
            }
            names.push((name, part_size));
        }
        let mut created = Vec::with_capacity(names.len());
        for (name, part_size) in names {
            let part = self
                .fs
                .insert(Some(parent), &name, NodeKind::File(String::new()));
            if let Some(part_node) = self.fs.nodes.get_mut(&part) {
                part_node.virtual_size = Some(part_size);
                part_node.attributes = source_attributes;
            }
            created.push(name);
        }
        if delete_source {
            self.fs.remove_tree(id);
        }
        self.normalize_panes();
        self.status = format!("Создано частей: {}", created.len());
        Ok(created)
    }
}
