use crate::language::tr;
use crate::{
    Dashboard, Snapshot, cache,
    charts::{self, Metric},
    details, fit,
};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

struct Scan {
    cancel: Arc<AtomicBool>,
    result: Receiver<io::Result<Vec<String>>>,
}
impl Scan {
    fn start() -> Self {
        let (tx, result) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            let _ = tx.send(cache::refresh(&flag, false));
        });
        Self { cancel, result }
    }
}
impl Drop for Scan {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn open(
    out: &mut impl Write,
    view: &mut Dashboard,
    s: &Snapshot,
    settings_open: bool,
) -> io::Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    for sig in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(sig, stop.clone())?;
    }
    terminal::enable_raw_mode()?;
    let result = (|| {
        execute!(out, EnterAlternateScreen, EnableMouseCapture, Hide)?;
        navigate(out, view, s, &stop, settings_open)
    })();
    let reset = write!(out, "\x1b[0m");
    let restore = execute!(out, Show, DisableMouseCapture, LeaveAlternateScreen);
    let raw = terminal::disable_raw_mode();
    result.and(reset).and(restore).and(raw)
}

fn navigate(
    out: &mut impl Write,
    view: &mut Dashboard,
    s: &Snapshot,
    stop: &AtomicBool,
    settings_open: bool,
) -> io::Result<()> {
    let mut original = settings_open.then(|| view.prefs.clone());
    let mut selected = 0usize;
    let mut message = String::new();
    let mut particles = crate::effects::Particles::default();
    let mut next_frame = std::time::Instant::now();
    let mut page = None;
    let mut processes = None;
    let mut files = None;
    let mut scan: Option<Scan> = None;
    let mut offset: usize = 0;
    let mut dirty = true;
    let mut clock_text = String::new();
    let (mut w, mut h) = terminal::size()?;
    let mut layout = view.layout(s, w.into(), h.into());
    while !stop.load(Ordering::Relaxed) {
        if let Some(job) = &scan
            && let Ok(result) = job.result.try_recv()
        {
            files = Some(result.unwrap_or_else(|e| vec![e.to_string()]));
            scan = None;
            dirty = true;
        }
        view.prefs.language.activate();
        let menu = original.is_some();
        let menu_rows: Vec<String> = if menu {
            view.prefs
                .items()
                .into_iter()
                .enumerate()
                .map(|(i, (label, value))| {
                    format!(
                        " {}  {label:<21}  {value}",
                        if selected == i { "›" } else { " " }
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        let content = if menu {
            menu_rows.as_slice()
        } else {
            match page {
                Some(Metric::Ram) => processes
                    .get_or_insert_with(|| {
                        details::processes(s.memory.as_ref())
                            .unwrap_or_else(|e| vec![e.to_string()])
                    })
                    .as_slice(),
                Some(Metric::Disk) => files.as_deref().unwrap_or(&[]),
                None => layout.lines.as_slice(),
            }
        };
        let body = usize::from(h).saturating_sub(if menu || page.is_some() { 2 } else { 1 });
        if menu {
            offset = offset
                .min(selected)
                .max((selected + 1).saturating_sub(body));
        }
        offset = offset.min(content.len().saturating_sub(body));
        let clock = view.prefs.clock && w >= 18;
        if dirty {
            clock_text.clear();
            let base = view.prefs.theme.base(view.color);
            write!(out, "{base}")?;
            execute!(out, MoveTo(0, 0), Clear(ClearType::All))?;
            if menu {
                write!(
                    out,
                    "{}\r\n",
                    fit(tr("Настройки NashFetch", "NashFetch settings"), w.into())
                )?;
            }
            if !menu && let Some(metric) = page {
                let title = match metric {
                    Metric::Ram => tr("ОЗУ · процессы по RSS", "RAM · processes by RSS"),
                    Metric::Disk if crate::platform::termux() => {
                        tr("Домашний каталог · типы файлов", "Home · file types")
                    }
                    Metric::Disk => tr("Диск / · типы файлов", "Disk / · file types"),
                };
                write!(
                    out,
                    "{}\r\n",
                    view.prefs
                        .theme
                        .styled(&metric.paint(&fit(title, w.into()), view.color), view.color)
                )?;
            }
            if !menu && page == Some(Metric::Disk) && scan.is_some() {
                write!(
                    out,
                    "{}",
                    fit(tr("Чтение каталогов…", "Scanning directories…"), w.into())
                )?;
            }
            for (i, line) in content.iter().skip(offset).take(body).enumerate() {
                if i > 0 {
                    write!(out, "\r\n")?;
                }
                if menu && i + offset == selected {
                    let text = fit(line, w.into());
                    write!(
                        out,
                        "{}",
                        view.prefs.theme.styled(
                            &crate::tint(&text, view.prefs.theme, view.color),
                            view.color
                        )
                    )?;
                } else if page.is_some() || menu {
                    write!(out, "{}", fit(line, w.into()))?;
                } else {
                    write!(out, "{}", view.prefs.theme.styled(line, view.color))?;
                }
            }
            let hint = if menu {
                if message.is_empty() {
                    tr(
                        "↑↓ выбор · ←→ изменить · Enter сохранить · Esc отменить",
                        "↑↓ select · ←→ change · Enter save · Esc cancel",
                    )
                } else {
                    &message
                }
            } else if page.is_some() {
                tr(
                    "↑↓ прокрутка · Esc назад · Q выход",
                    "↑↓ scroll · Esc back · Q quit",
                )
            } else {
                tr(
                    "S настройки · 1 ОЗУ · 2 Диск · ↑↓ прокрутка · Q выход",
                    "S settings · 1 RAM · 2 Disk · ↑↓ scroll · Q quit",
                )
            };
            execute!(out, MoveTo(0, h.saturating_sub(1)))?;
            write!(
                out,
                "{}",
                fit(
                    hint,
                    usize::from(w).saturating_sub(if clock { 10 } else { 0 })
                )
            )?;
            out.flush()?;
            if page.is_none() || menu {
                let mut mask = Vec::new();
                if menu {
                    mask.push(tr("Настройки NashFetch", "NashFetch settings").into());
                }
                mask.extend(content.iter().skip(offset).take(body).cloned());
                particles.reset(&mask, w, h.saturating_sub(1));
            }
            dirty = false;
        }
        if clock {
            let time = crate::wall_clock::local();
            if time != clock_text {
                execute!(out, MoveTo(w - 8, h.saturating_sub(1)))?;
                write!(out, "{}{time}", view.prefs.theme.base(view.color))?;
                out.flush()?;
                clock_text = time;
            }
        }
        let animated =
            (menu || page.is_none()) && view.prefs.animation != crate::settings::Effect::Off;
        let wait = if animated {
            let now = std::time::Instant::now();
            if now >= next_frame {
                particles.paint(out, &view.prefs, view.color)?;
                next_frame = now + Duration::from_millis(390 / u64::from(view.prefs.speed));
            }
            next_frame.saturating_duration_since(now)
        } else {
            Duration::from_millis(150)
        };
        if !event::poll(wait)? {
            continue;
        }
        let mut next = page;
        match event::read()? {
            Event::Resize(cols, rows) => {
                w = cols;
                h = rows;
                layout = view.layout(s, w.into(), h.into());
            }
            Event::Key(k) if k.kind != KeyEventKind::Release && menu => {
                match k.code {
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Esc => {
                        view.prefs = original.take().unwrap();
                        offset = 0;
                    }
                    KeyCode::Enter => match view.prefs.save() {
                        Ok(()) => {
                            original = None;
                            offset = 0;
                        }
                        Err(e) => message = format!("{}: {e}", tr("Ошибка записи", "Write error")),
                    },
                    KeyCode::Up => selected = selected.saturating_sub(1),
                    KeyCode::Down => selected = (selected + 1).min(menu_rows.len() - 1),
                    KeyCode::Left => view.prefs.change(selected, -1),
                    KeyCode::Right | KeyCode::Char(' ') => view.prefs.change(selected, 1),
                    _ => continue,
                }
                if original.is_none() {
                    view.prefs.language.activate();
                    processes = None;
                    files = cache::load().map(|s| s.rows());
                    layout = view.layout(s, w.into(), h.into());
                }
            }
            Event::Mouse(m) if menu => match m.kind {
                MouseEventKind::Down(MouseButton::Left)
                    if m.row > 0 && m.row < h.saturating_sub(1) =>
                {
                    let index = offset + usize::from(m.row) - 1;
                    if index >= menu_rows.len() {
                        continue;
                    }
                    selected = index;
                    view.prefs.change(selected, 1);
                }
                MouseEventKind::ScrollUp => selected = selected.saturating_sub(1),
                MouseEventKind::ScrollDown => selected = (selected + 1).min(menu_rows.len() - 1),
                _ => continue,
            },
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Char('q' | 'Q') => break,
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Esc if page.is_none() => break,
                KeyCode::Esc | KeyCode::Backspace => next = None,
                KeyCode::Char('s' | 'S') | KeyCode::F(2) => {
                    original = Some(view.prefs.clone());
                    selected = 0;
                    offset = 0;
                    message.clear();
                }
                KeyCode::Char('1') => next = Some(Metric::Ram),
                KeyCode::Char('2') => next = Some(Metric::Disk),
                KeyCode::Up => offset = offset.saturating_sub(1),
                KeyCode::Down => offset += 1,
                KeyCode::PageDown => offset += body,
                KeyCode::PageUp => offset = offset.saturating_sub(body),
                _ => continue,
            },
            Event::Mouse(m) => match m.kind {
                MouseEventKind::ScrollUp => offset = offset.saturating_sub(3),
                MouseEventKind::ScrollDown => offset += 3,
                MouseEventKind::Down(MouseButton::Left)
                    if page.is_none() && view.prefs.charts && usize::from(m.row) < body =>
                {
                    if let (Some(x), Some(y)) = (
                        usize::from(m.column).checked_sub(layout.chart_x),
                        (usize::from(m.row) + offset).checked_sub(layout.chart_y),
                    ) {
                        next = charts::hit(layout.diameter, x, y);
                    }
                }
                _ => continue,
            },
            _ => continue,
        }
        if page != next {
            page = next;
            offset = 0;
            if page == Some(Metric::Disk) {
                if let Some(snapshot) = cache::load() {
                    files = Some(snapshot.rows());
                }
                if files.is_none() {
                    scan = Some(Scan::start());
                }
            } else {
                scan = None;
            }
        }
        dirty = true;
    }
    Ok(())
}
