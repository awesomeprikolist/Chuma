//! Headless entry point. Secrets enter via a file or stdin, never an argument.
use chuma_engine::{Engine, Result};
use chuma_model::*;
use clap::{Parser, Subcommand, ValueEnum};
use std::{io::Read, path::PathBuf, sync::mpsc, time::Duration};

#[derive(Parser)]
#[command(
    version,
    about = "Chuma Connect · command-line client. Close the app before using the same profile storage.\nChuma · консольный клиент. Закройте окно приложения перед работой с тем же хранилищем."
)]
struct Args {
    #[arg(
        long,
        global = true,
        help = "Use a separate data folder / Отдельный каталог данных"
    )]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Set display language / Выбрать язык интерфейса
    Language { language: CliLanguage },
    /// List servers, subscriptions and connection mode / Список серверов, подписок и режим подключения
    List {
        #[arg(long)]
        json: bool,
    },
    /// Preview an import without saving / Проверить импорт без записи данных
    Inspect(Input),
    /// Import from a file or stdin / Импортировать файл или данные из stdin
    Import(Input),
    /// Refresh subscriptions or one group by ID / Обновить все подписки или одну группу по идентификатору
    Update { source: Option<String> },
    /// Select a server by ID / Выбрать сервер по идентификатору
    Select { id: String },
    /// Set the connection mode / Сменить режим подключения
    Mode { mode: CliMode },
    /// Test all or selected servers / Проверить все или выбранные серверы
    Test {
        #[arg(long, value_enum, default_value = "tcp")]
        kind: Kind,
        ids: Vec<String>,
    },
    /// Run the selected server until Ctrl+C / Запустить выбранный сервер до нажатия Ctrl+C
    Run { id: Option<String> },
    /// Check the cores and storage mode / Проверить доступность ядер и режим хранения
    Doctor,
    /// Check TUN settings, port and permissions without creating an adapter / Проверить конфигурацию TUN, порт и права, без создания адаптера
    CheckTun,
}
#[derive(clap::Args)]
struct Input {
    #[arg(
        help = "File containing profiles, or - for stdin / Файл с профилями или - для stdin",
        default_value = "-"
    )]
    file: String,
    #[arg(
        long,
        help = "Treat input as a subscription URL / На входе URL подписки"
    )]
    subscription: bool,
    #[arg(long, default_value = "")]
    name: String,
    #[arg(
        long,
        default_value_t = 0,
        help = "Refresh interval in hours, 0 for manual / Интервал обновления, 0 — вручную"
    )]
    hours: u16,
    #[arg(long, default_value = "")]
    agent: String,
}
#[derive(Clone, ValueEnum)]
enum CliLanguage {
    En,
    Ru,
}

#[derive(Clone, ValueEnum)]
enum Kind {
    Tcp,
    Url,
    Speed,
}
#[derive(Clone, ValueEnum)]
enum CliMode {
    Local,
    System,
    Tun,
}

fn read(draft: Input) -> Result<Import> {
    let reader: Box<dyn Read> = if draft.file == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(std::fs::File::open(&draft.file).map_err(|_| "Не удалось открыть файл.")?)
    };
    let mut text = String::new();
    reader
        .take(MAX_INPUT as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| "Ожидался файл UTF-8.")?;
    Ok(Import {
        source: None,
        name: draft.name,
        remote: draft.subscription,
        content: text,
        refresh_hours: draft.hours,
        agent: draft.agent,
    })
}
fn list(s: Snapshot) {
    let lang = s.settings.language;
    println!(
        "{} · 127.0.0.1:{}",
        lang.mode(s.settings.mode),
        s.settings.port
    );
    for g in &s.sources {
        println!("\n{}  {}  ({})", g.id, g.name, lang.server_count(g.count));
        for p in s.servers.iter().filter(|v| v.source == g.id) {
            println!(
                "{} {}  {:16}  {:>10}  {} {}",
                if s.selected.as_ref() == Some(&p.id) {
                    "›"
                } else {
                    " "
                },
                p.id,
                p.protocol,
                match p.latency {
                    Some(n) if n >= 0 => format!("{n} {}", lang.text("мс", "ms")),
                    Some(_) => lang.text("ошибка", "failed").into(),
                    None => "—".into(),
                },
                if p.favorite { "★" } else { " " },
                p.name
            );
        }
    }
}
fn run(selected: &mut Language) -> Result<()> {
    let args = Args::parse();
    let folder = if let Some(path) = args.data_dir {
        path
    } else {
        chuma_engine::vault::data_folder()?
    };
    let core = chuma_engine::runtime::bundled_dir()?;
    let engine = Engine::open(&folder, &core)?;
    let lang = engine.settings().language;
    *selected = lang;
    let commit = matches!(args.command, Action::Import(_));
    match args.command {
        Action::Language { language } => {
            let language = match language {
                CliLanguage::En => Language::English,
                CliLanguage::Ru => Language::Russian,
            };
            engine.handle(Request::SetLanguage(language))?;
            println!("{}", language.text("Русский", "English"));
        }
        Action::CheckTun => {
            if let Reply::Text(text) = engine.handle(Request::CheckTun(engine.settings()))? {
                println!("{text}");
            }
        }
        Action::Doctor => {
            let caps = engine.snapshot().capabilities;
            println!(
                "Chuma Connect {VERSION}\nsing-box {}\nXray {}\n{}\n{}",
                caps.core
                    .as_deref()
                    .unwrap_or(lang.text("недоступно", "unavailable")),
                if caps.xray {
                    lang.text("доступно", "available")
                } else {
                    lang.text("недоступно", "unavailable")
                },
                caps.vault,
                folder.display()
            );
            if caps.core.is_none() {
                return Err("Проверьте папку runtime рядом с программой.".into());
            }
        }
        Action::List { json: true } => println!(
            "{}",
            serde_json::to_string_pretty(&engine.snapshot()).map_err(|_| "Ошибка JSON.")?
        ),
        Action::List { json: false } => list(engine.snapshot()),
        Action::Select { id } => {
            engine.handle(Request::Select { id })?;
            list(engine.snapshot())
        }
        Action::Import(input) | Action::Inspect(input) => {
            let Reply::Preview(p) = engine.handle(Request::Preview(read(input)?))? else {
                unreachable!()
            };
            println!(
                "{} · {} · {} {} · {} {}",
                p.name,
                lang.server_count(p.count),
                lang.text("пропущено", "skipped"),
                p.skipped,
                lang.text("повторов", "duplicates"),
                p.duplicates
            );
            for (method, n) in &p.protocols {
                println!("  {method}  {n}")
            }
            for w in p.warnings {
                eprintln!("{w}")
            }
            if commit {
                engine.handle(Request::Commit {
                    ticket: p.ticket,
                    name: p.name,
                })?;
            }
        }
        Action::Update { source } => {
            if let Reply::Done(message) = engine.handle(Request::Update { source })? {
                println!("{message}")
            }
        }
        Action::Mode { mode } => {
            let mode = match mode {
                CliMode::Local => Mode::Local,
                CliMode::System => Mode::System,
                CliMode::Tun => Mode::Tun,
            };
            engine.handle(Request::Configure(Settings {
                mode,
                ..engine.settings()
            }))?;
            println!("{}", lang.mode(mode))
        }
        Action::Test { ids, kind } => {
            let (tx, rx) = mpsc::channel();
            ctrlc::set_handler(move || {
                let _ = tx.send(());
            })
            .map_err(|_| "Не удалось привязать Ctrl+C.")?;
            let ids = if ids.is_empty() {
                engine
                    .snapshot()
                    .servers
                    .into_iter()
                    .map(|p| p.id)
                    .collect()
            } else {
                ids
            };
            let kind = match kind {
                Kind::Tcp => TestKind::Tcp,
                Kind::Url => TestKind::Url,
                Kind::Speed => TestKind::Speed,
            };
            engine.handle(Request::Test { ids, kind })?;
            while engine.live().test.is_some() {
                if rx.recv_timeout(Duration::from_millis(100)).is_ok() {
                    engine.handle(Request::CancelTest)?;
                }
            }
            list(engine.snapshot())
        }
        Action::Run { id } => {
            let (tx, rx) = mpsc::channel();
            ctrlc::set_handler(move || {
                let _ = tx.send(());
            })
            .map_err(|_| "Не удалось привязать Ctrl+C.")?;
            if let Some(id) = id {
                engine.handle(Request::Connect { id })?;
            } else {
                engine.connect_selected()?;
            }
            engine.start_worker();
            println!(
                "{} · 127.0.0.1:{} · {}",
                lang.mode(engine.settings().mode),
                engine.settings().port,
                lang.text("Ctrl+C для остановки", "Press Ctrl+C to stop")
            );
            let mut last = String::new();
            while rx.recv_timeout(Duration::from_millis(300)).is_err() {
                let live = engine.live();
                if live.phase == Phase::Failed {
                    return Err(live.message.into());
                }
                if live.message != last {
                    println!("{}", live.message);
                    last = live.message;
                }
            }
            engine.handle(Request::Disconnect)?;
        }
    }
    engine.shutdown();
    Ok(())
}

fn main() {
    let mut language = Language::default();
    if let Err(e) = run(&mut language) {
        eprintln!(
            "{} {}",
            language.text("Ошибка.", "Error."),
            e.translated(language)
        );
        std::process::exit(1)
    }
}
