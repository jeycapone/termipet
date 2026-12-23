use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use serde::{Deserialize, Serialize};

const SAVE_FILE: &str = "pet_save.json";
const MAX_LOGS: usize = 30;
const TICK_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Species {
    Cat,
    Fox,
    Dragon,
}

impl Species {
    const ALL: [Species; 3] = [Species::Cat, Species::Fox, Species::Dragon];

    fn label(self) -> &'static str {
        match self {
            Species::Cat => "Cat",
            Species::Fox => "Fox",
            Species::Dragon => "Dragon",
        }
    }

    fn ascii_art(self, mood: Mood) -> &'static str {
        match (self, mood) {
            // Cat
            (Species::Cat, Mood::Happy) => {
                r#"
   /\_/\  
  ( ^.^ ) 
   > ^ <  
  /|   |\ 
 (_|   |_)
"#
            }
            (Species::Cat, Mood::Hungry) => {
                r#"
   /\_/\  
  ( o.o ) 
   > ~ <  ?
  /|   |\ 
 (_|   |_)
"#
            }
            (Species::Cat, Mood::Sleeping) => {
                r#"
   /\_/\  zZ
  ( -.- ) z 
   > - <    
  /|   |\   
 (_|   |_)  
"#
            }
            (Species::Cat, Mood::Sick) => {
                r#"
   /\_/\  
  ( @_@ ) 
   > n <  
  /|   |\ 
 (_|   |_)
"#
            }
            (Species::Cat, Mood::Critical) => {
                r#"
   /\_/\  !
  ( x_x ) 
   > o <  
  /|   |\ 
 (_|   |_)
"#
            }

            // Fox
            (Species::Fox, Mood::Happy) => {
                r#"
  /\   /\  
 //\\_//\\ 
 \  ^ ^  / 
  \  V  /  
  /|   |\  
 (_/___\_) 
"#
            }
            (Species::Fox, Mood::Hungry) => {
                r#"
  /\   /\  
 //\\_//\\ 
 \  o o  / ?
  \  -  /  
  /|   |\  
 (_/___\_) 
"#
            }
            (Species::Fox, Mood::Sleeping) => {
                r#"
  /\   /\ zZ
 //\\_//\\z 
 \  - -  /  
  \  ~  /   
  /|   |\   
 (_/___\_)  
"#
            }
            (Species::Fox, Mood::Sick) => {
                r#"
  /\   /\  
 //\\_//\\ 
 \  @ @  / 
  \  ~  /  
  /|   |\  
 (_/___\_) 
"#
            }
            (Species::Fox, Mood::Critical) => {
                r#"
  /\   /\ !
 //\\_//\\ 
 \  x x  / 
  \  O  /  
  /|   |\  
 (_/___\_) 
"#
            }

            // Dragon
            (Species::Dragon, Mood::Happy) => {
                r#"
  \  _  /  
   \(o)/   
  ==( )==  
  / ^ ^ \  
 /|  w  |\ 
   _/ \_   
"#
            }
            (Species::Dragon, Mood::Hungry) => {
                r#"
  \  _  /  
   \(o)/ ? 
  ==( )==  
  / O O \  
 /|  -  |\ 
   _/ \_   
"#
            }
            (Species::Dragon, Mood::Sleeping) => {
                r#"
  \  _  /zZ
   \(-)/ z 
  ==( )==  
  / - - \  
 /|  ~  |\ 
   _/ \_   
"#
            }
            (Species::Dragon, Mood::Sick) => {
                r#"
  \  _  /  
   \(@)/   
  ==( )==  
  / @ @ \  
 /|  n  |\ 
   _/ \_   
"#
            }
            (Species::Dragon, Mood::Critical) => {
                r#"
  \  _  / !
   \(x)/   
  ==( )==  
  / x x \  
 /|  O  |\ 
   _/ \_   
"#
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mood {
    Happy,
    Hungry,
    Sleeping,
    Sick,
    Critical,
}

impl Mood {
    fn label(self) -> &'static str {
        match self {
            Mood::Happy => "Happy",
            Mood::Hungry => "Hungry",
            Mood::Sleeping => "Sleeping",
            Mood::Sick => "Sick",
            Mood::Critical => "CRITICAL",
        }
    }

    fn color(self) -> Color {
        match self {
            Mood::Happy => Color::Green,
            Mood::Hungry => Color::Yellow,
            Mood::Sleeping => Color::Cyan,
            Mood::Sick => Color::Magenta,
            Mood::Critical => Color::Red,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Pet {
    name: String,
    species: Species,
    age_ticks: u64,
    hunger: f32,    // 0 = full, 100 = starving
    happiness: f32, // 0 = miserable, 100 = ecstatic
    energy: f32,    // 0 = exhausted, 100 = rested
    health: f32,    // 0 = critical, 100 = healthy
    is_sleeping: bool,
    last_saved: u64,
}

impl Pet {
    fn new(name: String, species: Species) -> Self {
        Self {
            name,
            species,
            age_ticks: 0,
            hunger: 15.0,
            happiness: 85.0,
            energy: 90.0,
            health: 100.0,
            is_sleeping: false,
            last_saved: current_unix_secs(),
        }
    }

    fn mood(&self) -> Mood {
        if self.health <= 20.0 || self.hunger >= 90.0 || (self.energy <= 5.0 && !self.is_sleeping) {
            Mood::Critical
        } else if self.health <= 50.0 {
            Mood::Sick
        } else if self.is_sleeping {
            Mood::Sleeping
        } else if self.hunger >= 65.0 {
            Mood::Hungry
        } else {
            Mood::Happy
        }
    }

    fn tick(&mut self, seconds: u64, logs: &mut VecDeque<String>) {
        let prev_mood = self.mood();
        self.apply_decay(seconds);
        let new_mood = self.mood();

        if new_mood != prev_mood {
            let alert = match new_mood {
                Mood::Hungry => format!("Alert: {} is getting hungry! [F] to feed.", self.name),
                Mood::Sick => format!("Alert: {} feels sick! [H] to heal.", self.name),
                Mood::Critical => format!("URGENT: {} is in critical condition!", self.name),
                _ => return,
            };
            push_log(logs, alert);
        }
    }

    fn apply_decay(&mut self, seconds: u64) {
        let dt = seconds as f32;
        self.age_ticks = self.age_ticks.saturating_add(seconds);

        if self.is_sleeping {
            // Slower hunger/happiness decay while recovering energy
            self.hunger = (self.hunger + 0.08 * dt).clamp(0.0, 100.0);
            self.energy = (self.energy + 0.45 * dt).clamp(0.0, 100.0);
            self.happiness = (self.happiness - 0.03 * dt).clamp(0.0, 100.0);
            if self.energy >= 100.0 {
                self.is_sleeping = false;
            }
        } else {
            self.hunger = (self.hunger + 0.22 * dt).clamp(0.0, 100.0);
            self.energy = (self.energy - 0.14 * dt).clamp(0.0, 100.0);
            self.happiness = (self.happiness - 0.12 * dt).clamp(0.0, 100.0);
        }

        // Health reacts to neglect
        if self.hunger >= 80.0 || self.energy <= 10.0 || self.happiness <= 15.0 {
            self.health = (self.health - 0.18 * dt).clamp(0.0, 100.0);
        } else if self.hunger < 40.0 && self.happiness > 60.0 && self.energy > 40.0 {
            self.health = (self.health + 0.05 * dt).clamp(0.0, 100.0);
        }
    }

    fn feed(&mut self, logs: &mut VecDeque<String>) {
        if self.is_sleeping {
            push_log(logs, format!("{} is sleeping. Press [S] to wake up first.", self.name));
            return;
        }
        if self.hunger <= 2.0 {
            push_log(logs, format!("{} is already completely full!", self.name));
            return;
        }
        self.hunger = (self.hunger - 28.0).clamp(0.0, 100.0);
        self.happiness = (self.happiness + 6.0).clamp(0.0, 100.0);
        self.energy = (self.energy + 4.0).clamp(0.0, 100.0);
        push_log(logs, format!("You fed {}. Hunger dropped!", self.name));
    }

    fn play(&mut self, logs: &mut VecDeque<String>) {
        if self.is_sleeping {
            push_log(logs, format!("{} is sleeping. Press [S] to wake up first.", self.name));
            return;
        }
        if self.energy < 12.0 {
            push_log(logs, format!("{} is too tired to play. Let them rest [S].", self.name));
            return;
        }
        self.happiness = (self.happiness + 22.0).clamp(0.0, 100.0);
        self.energy = (self.energy - 14.0).clamp(0.0, 100.0);
        self.hunger = (self.hunger + 8.0).clamp(0.0, 100.0);
        push_log(logs, format!("You played with {}! Happiness increased.", self.name));
    }

    fn toggle_sleep(&mut self, logs: &mut VecDeque<String>) {
        if self.is_sleeping {
            self.is_sleeping = false;
            push_log(logs, format!("{} woke up feeling refreshed!", self.name));
        } else {
            self.is_sleeping = true;
            push_log(logs, format!("{} curled up to sleep. Zzz...", self.name));
        }
    }

    fn heal(&mut self, logs: &mut VecDeque<String>) {
        if self.health >= 98.0 {
            push_log(logs, format!("{} is already in great health!", self.name));
            return;
        }
        self.health = (self.health + 30.0).clamp(0.0, 100.0);
        self.happiness = (self.happiness - 4.0).clamp(0.0, 100.0);
        push_log(logs, format!("You gave {} medicine. Health restored!", self.name));
    }

    fn formatted_age(&self) -> String {
        let total = self.age_ticks;
        let hours = total / 3600;
        let minutes = (total % 3600) / 60;
        let seconds = total % 60;
        if hours > 0 {
            format!("{hours}h {minutes}m")
        } else if minutes > 0 {
            format!("{minutes}m {seconds}s")
        } else {
            format!("{seconds}s")
        }
    }

    fn save(&mut self) -> io::Result<()> {
        self.last_saved = current_unix_secs();
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(SAVE_FILE, json)
    }

    fn load() -> Option<Self> {
        if !Path::new(SAVE_FILE).exists() {
            return None;
        }
        let raw = fs::read_to_string(SAVE_FILE).ok()?;
        serde_json::from_str(&raw).ok()
    }
}

struct OnboardingState {
    name_input: String,
    species_idx: usize,
    error: Option<&'static str>,
}

impl OnboardingState {
    fn new() -> Self {
        Self {
            name_input: String::new(),
            species_idx: 0,
            error: None,
        }
    }
}

enum AppMode {
    Onboarding(OnboardingState),
    Playing(Pet),
}

struct App {
    mode: AppMode,
    logs: VecDeque<String>,
    should_quit: bool,
    last_tick: Instant,
}

impl App {
    fn new() -> Self {
        let mut logs = VecDeque::with_capacity(MAX_LOGS);
        let mode = match Pet::load() {
            Some(mut pet) => {
                let elapsed = current_unix_secs().saturating_sub(pet.last_saved);
                // Cap offline catch-up at 24 hours to keep recovery playable
                let simulated = elapsed.min(86_400);
                if simulated > 0 {
                    pet.apply_decay(simulated);
                    push_log(
                        &mut logs,
                        format!(
                            "Welcome back! {} aged {} while you were away.",
                            pet.name,
                            format_duration(simulated)
                        ),
                    );
                } else {
                    push_log(&mut logs, format!("Loaded {} from save file.", pet.name));
                }
                AppMode::Playing(pet)
            }
            None => AppMode::Onboarding(OnboardingState::new()),
        };

        Self {
            mode,
            logs,
            should_quit: false,
            last_tick: Instant::now(),
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }

        match &mut self.mode {
            AppMode::Onboarding(state) => match key.code {
                KeyCode::Esc => self.should_quit = true,
                KeyCode::Char(c) if state.name_input.len() < 16 && (c.is_alphanumeric() || c == ' ') => {
                    state.name_input.push(c);
                    state.error = None;
                }
                KeyCode::Backspace => {
                    state.name_input.pop();
                    state.error = None;
                }
                KeyCode::Left | KeyCode::Up => {
                    state.species_idx =
                        (state.species_idx + Species::ALL.len() - 1) % Species::ALL.len();
                }
                KeyCode::Right | KeyCode::Down | KeyCode::Tab => {
                    state.species_idx = (state.species_idx + 1) % Species::ALL.len();
                }
                KeyCode::Enter => {
                    let trimmed = state.name_input.trim();
                    if trimmed.is_empty() {
                        state.error = Some("Please enter a name for your pet.");
                        return;
                    }
                    let species = Species::ALL[state.species_idx];
                    let pet = Pet::new(trimmed.to_string(), species);
                    push_log(
                        &mut self.logs,
                        format!("{} the {} hatched! Take good care of them.", pet.name, species.label()),
                    );
                    self.mode = AppMode::Playing(pet);
                    self.last_tick = Instant::now();
                }
                _ => {}
            },
            AppMode::Playing(pet) => match key.code {
                KeyCode::Char('f' | 'F') => pet.feed(&mut self.logs),
                KeyCode::Char('p' | 'P') => pet.play(&mut self.logs),
                KeyCode::Char('s' | 'S') => pet.toggle_sleep(&mut self.logs),
                KeyCode::Char('h' | 'H') => pet.heal(&mut self.logs),
                KeyCode::Char('q' | 'Q') => {
                    if let Err(err) = pet.save() {
                        push_log(&mut self.logs, format!("Save error: {err}"));
                    }
                    self.should_quit = true;
                }
                _ => {}
            },
        }
    }

    fn on_tick(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_tick) >= TICK_INTERVAL {
            let elapsed_secs = now.duration_since(self.last_tick).as_secs();
            self.last_tick = now;
            if let AppMode::Playing(pet) = &mut self.mode {
                pet.tick(elapsed_secs, &mut self.logs);
            }
        }
    }
}

fn push_log(logs: &mut VecDeque<String>, msg: String) {
    if logs.len() >= MAX_LOGS {
        logs.pop_front();
    }
    logs.push_back(msg);
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_duration(total: u64) -> String {
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

fn render(frame: &mut Frame, app: &App) {
    match &app.mode {
        AppMode::Onboarding(state) => render_onboarding(frame, state),
        AppMode::Playing(pet) => render_game(frame, pet, &app.logs),
    }
}

fn render_onboarding(frame: &mut Frame, state: &OnboardingState) {
    let area = centered_rect(64, 65, frame.area());
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(9),
            Constraint::Length(3),
        ])
        .split(area);

    let title = Paragraph::new("Welcome to TermiPet! Create your companion")
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    frame.render_widget(title, layout[0]);

    let name_block = Paragraph::new(format!("{}_", state.name_input))
        .style(Style::default().fg(Color::White))
        .block(Block::default().borders(Borders::ALL).title(" Pet Name "));
    frame.render_widget(name_block, layout[1]);

    let species = Species::ALL[state.species_idx];
    let species_header = format!(" <  {}  >  (Left/Right to switch)", species.label());
    let preview = Paragraph::new(species.ascii_art(Mood::Happy))
        .style(Style::default().fg(Color::Green))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(species_header),
        );
    frame.render_widget(preview, layout[2]);

    let footer_text = match state.error {
        Some(err) => Span::styled(err, Style::default().fg(Color::Red)),
        None => Span::styled(
            "Enter: Start  |  Left/Right: Species  |  Esc: Quit",
            Style::default().fg(Color::Gray),
        ),
    };
    let footer = Paragraph::new(Line::from(footer_text))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    frame.render_widget(footer, layout[3]);
}

fn render_game(frame: &mut Frame, pet: &Pet, logs: &VecDeque<String>) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(12),
            Constraint::Length(7),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let mood = pet.mood();

    // Header
    let header_line = Line::from(vec![
        Span::styled(
            format!(" {} ", pet.name),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("({})  |  Age: {}  |  Mood: ", pet.species.label(), pet.formatted_age())),
        Span::styled(
            mood.label(),
            Style::default()
                .fg(mood.color())
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    let header = Paragraph::new(header_line)
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL).title(" TermiPet "));
    frame.render_widget(header, chunks[0]);

    // Main split: ASCII art + stats
    let main_split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(chunks[1]);

    let art = Paragraph::new(pet.species.ascii_art(mood))
        .style(Style::default().fg(mood.color()).add_modifier(Modifier::BOLD))
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::ALL).title(" Companion "));
    frame.render_widget(art, main_split[0]);

    render_stats(frame, pet, main_split[1]);

    // Event log
    let visible_rows = chunks[2].height.saturating_sub(2) as usize;
    let items: Vec<ListItem> = logs
        .iter()
        .rev()
        .take(visible_rows)
        .rev()
        .map(|entry| ListItem::new(format!("• {entry}")))
        .collect();
    let log_widget = List::new(items)
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::ALL).title(" Event Log "));
    frame.render_widget(log_widget, chunks[2]);

    // Controls footer
    let sleep_label = if pet.is_sleeping { "Wake" } else { "Sleep" };
    let controls = Paragraph::new(format!(
        "[F] Feed   [P] Play   [S] {sleep_label}   [H] Heal   [Q] Save & Quit"
    ))
    .style(Style::default().fg(Color::Cyan))
    .alignment(Alignment::Center)
    .block(Block::default().borders(Borders::ALL).title(" Controls "));
    frame.render_widget(controls, chunks[3]);
}

fn render_stats(frame: &mut Frame, pet: &Pet, area: Rect) {
    let block = Block::default().borders(Borders::ALL).title(" Stats ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Ratio(1, 4),
            Constraint::Ratio(1, 4),
            Constraint::Ratio(1, 4),
            Constraint::Ratio(1, 4),
        ])
        .split(inner);

    let hunger_color = match pet.hunger as u16 {
        0..=39 => Color::Green,
        40..=69 => Color::Yellow,
        _ => Color::Red,
    };

    render_gauge(frame, rows[0], "Hunger", pet.hunger, hunger_color);
    render_gauge(frame, rows[1], "Happiness", pet.happiness, stat_color(pet.happiness));
    render_gauge(frame, rows[2], "Energy", pet.energy, stat_color(pet.energy));
    render_gauge(frame, rows[3], "Health", pet.health, stat_color(pet.health));
}

fn render_gauge(frame: &mut Frame, area: Rect, label: &str, value: f32, color: Color) {
    let pct = value.round().clamp(0.0, 100.0) as u16;
    let gauge = Gauge::default()
        .block(Block::default().title(format!(" {label} ({pct}/100) ")))
        .gauge_style(Style::default().fg(color).bg(Color::DarkGray))
        .percent(pct);
    frame.render_widget(gauge, area);
}

fn stat_color(value: f32) -> Color {
    match value as u16 {
        0..=29 => Color::Red,
        30..=59 => Color::Yellow,
        _ => Color::Green,
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn run(mut terminal: DefaultTerminal) -> io::Result<()> {
    let mut app = App::new();

    loop {
        terminal.draw(|frame| render(frame, &app))?;

        let timeout = TICK_INTERVAL.saturating_sub(app.last_tick.elapsed());
        if event::poll(timeout.min(Duration::from_millis(200)))? {
            if let Event::Key(key) = event::read()? {
                app.handle_key(key);
            }
        }

        app.on_tick();

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

fn main() -> io::Result<()> {
    let terminal = ratatui::init();
    let result = run(terminal);
    ratatui::restore();
    result
}
