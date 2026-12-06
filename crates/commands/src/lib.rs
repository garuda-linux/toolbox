//! The one binary's terminal side: a subcommand runs here and never starts
//! egui or wgpu. The arguments live in `toolbox-cli`, the work in the same
//! core, system and apply code the window uses.

mod accounts;
mod act;
mod agent;
mod apply;
mod aur_upgrade;
mod boot;
mod bootrepair;
mod change;
mod configs;
mod diagnostics;
mod doctor;
mod filter;
mod guide;
mod help;
mod interrupt;
mod lists;
mod locales;
mod merges;
mod mirrors;
mod names;
mod network;
mod out;
mod packages;
mod pager;
#[cfg(test)]
mod parity;
mod queue;
mod reads;
mod reset;
mod root;
mod services;
mod settings;
mod setup;
mod spinner;
mod start;
mod status;
mod switches;
mod terminal;
#[cfg(test)]
mod testing;
mod tweaks;
pub mod window;
mod written;

use core::num::NonZeroUsize;
use std::borrow::Cow;
use std::io::Write;
use std::sync::Arc;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    AppsCommand, AppsList, Command, Diagnostics, Group, KernelsCommand, KernelsList, LocalesList,
    MaintenanceCommand, ReadList, ServicesRead, ToggleCommand, Update,
};
use toolbox_cli::output::{ColorMode, GlyphEnv, Mark, Row, json};
use toolbox_core::features::maintenance::RunNow;
use toolbox_plan::protocol::Mode;
use toolbox_plan::{Plan, PlannedAction, Toggle, VariantArray as _};
use toolbox_privatebin::{PrivateBinTransport, Transport};
use toolbox_services::apply::Launcher as _;
use toolbox_services::catalogs::Catalogs;
use toolbox_services::diagnostics::DryRunTransport;
use toolbox_services::i18n;
use toolbox_services::page::PageId;
use toolbox_services::programs::Programs;
use toolbox_state::Snapshot;
use toolbox_system::{Sources, SystemDiagnostics, probe_snapshot};

use self::change::KernelChange;
use self::lists::listing;
pub use self::names::of as names_of;
pub use self::out::error_text;
use self::out::{Json, Listing, Out, OutputSettings, print, say_error, unavailable};
use self::pager::Paged;
pub use self::start::{parse_failed, usage};
use self::terminal::Terminal;

#[derive(Serialize)]
struct PageRow {
    id: &'static str,
    name: String,
}

impl filter::Named for PageRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.id, self.name.as_str()].into_iter()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub verbose: bool,
    pub no_pager: bool,
    pub color: ColorMode,
    pub width: Option<NonZeroUsize>,
    pub quiet: bool,
}

pub fn main(command: Command, options: Options) -> Exit {
    let settings = OutputSettings {
        color: options.color,
        width: options.width,
        quiet: options.quiet,
        verbose: options.verbose,
        json: Json::Off,
        glyphs: GlyphEnv::read(|key| std::env::var_os(key)),
    };

    let _agent = agent::StopAtEnd;
    match Runtime::new() {
        Ok(runtime) => run(command, &runtime, options.no_pager, settings),
        Err(error) => {
            tracing::error!("no runtime for the command: {error}");
            Exit::Failure
        }
    }
}

fn run(command: Command, runtime: &Runtime, no_pager: bool, mut settings: OutputSettings) -> Exit {
    if let Some(refused) =
        diagnostics::json_refused(&command).or_else(|| network::json_refused(&command))
    {
        write!(std::io::stderr(), "{refused}").ok();
        return Exit::Usage;
    }

    if let Some(confirm) = command.confirm()
        && confirm.json
    {
        // Checked before anything asks, a password included.
        if confirm.cannot_ask() {
            return apply::cannot_ask();
        }

        settings.json = Json::Lines;
    } else if reads::json_read(&command) {
        settings.json = Json::Read;
    } else {
        settings.json = Json::Off;
    }

    if let Some(argv) = pager::wanted(&command, no_pager) {
        let mut paged = Paged::new(argv, runtime);
        let (exit, ended) = written_out(command, runtime, &mut paged, settings);

        let exit = written::ended(exit, ended, settings);
        paged.wait();
        return exit;
    }

    let (exit, ended) = written_out(command, runtime, &mut std::io::stdout().lock(), settings);
    written::ended(exit, ended, settings)
}

fn written_out(
    command: Command,
    runtime: &Runtime,
    writer: &mut dyn Write,
    settings: OutputSettings,
) -> (Exit, out::Ended) {
    let mut out = Out::new(writer, settings);
    let exit = dispatch(command, runtime, &mut out);
    (exit, out.finish())
}

fn dispatch(command: Command, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    match command {
        Command::Status(args) => status::status(args, runtime.handle(), out),
        Command::Doctor(read) => doctor::run(read, runtime, out),
        Command::Pages(list) => pages(&list, out),
        Command::Guide(Group(command)) => guide::command(command, out),
        Command::Diagnostics(args) => diagnose(&args, runtime, out),
        Command::Toggle(ToggleCommand::List(list)) => switches::list(&list, out),
        Command::Toggle(ToggleCommand::Show(show)) => switches::show(&show, out),
        Command::Apps(AppsCommand::List(list)) => apps(&list, out),
        Command::Update(args) => update(&args, runtime, out),
        Command::Services(command) => match command.change() {
            Ok((change, unit)) => act::service(change, unit, runtime, out),
            Err(ServicesRead::List(list)) => services::list(list, runtime, out),
            Err(ServicesRead::Show(show)) => services::show(show, runtime, out),
        },
        Command::Toggle(ToggleCommand::On(args)) => act::toggle(&args, Toggle::On, runtime, out),
        Command::Toggle(ToggleCommand::Off(args)) => act::toggle(&args, Toggle::Off, runtime, out),
        Command::Apps(AppsCommand::Install(args)) => act::app(&args, Toggle::On, runtime, out),
        Command::Apps(AppsCommand::Remove(args)) => act::app(&args, Toggle::Off, runtime, out),
        Command::Kernels(KernelsCommand::List(list)) => kernels(&list, out),
        Command::Kernels(KernelsCommand::Install(args)) => {
            act::kernel(&args, KernelChange::Install, runtime, out)
        }
        Command::Kernels(KernelsCommand::Remove(args)) => {
            act::kernel(&args, KernelChange::Remove, runtime, out)
        }
        Command::Kernels(KernelsCommand::Headers(args)) => {
            act::kernel(&args, KernelChange::Headers, runtime, out)
        }
        Command::Maintenance(MaintenanceCommand::List(read)) => act::tasks(&read, out),
        Command::Maintenance(MaintenanceCommand::Run(args)) => act::task(&args, runtime, out),
        Command::Maintenance(MaintenanceCommand::Reset(args)) => {
            reset::command(&args, runtime, out)
        }
        Command::Kernels(KernelsCommand::Default(args)) => {
            boot::kernel_default(&args, runtime, out)
        }
        Command::Dkms(dkms) => boot::dkms(dkms, runtime, out),
        Command::Locales(command) => locales::command(command, runtime, out),
        Command::Users(command) => accounts::users_command(command, runtime, out),
        Command::Groups(command) => accounts::groups_command(command, runtime, out),
        Command::Boot(Group(command)) => boot::command(command, runtime, out),
        Command::Configs(command) => configs::command(command, runtime, out),
        Command::Merges(command) => merges::command(&command, runtime, out),
        Command::Network(Group(command)) => network::command(command, runtime, out),
        Command::Tweaks(Group(command)) => tweaks::command(&command, runtime, out),
        Command::Packages(command) => packages::command(command, runtime, out),
        Command::BootRepair(command) => bootrepair::command(command, runtime, out),
        Command::Setup(command) => setup::command(command, runtime, out),
        Command::Settings(Group(command)) => settings::command(command, out),
        Command::Queue(Group(command)) => queue::command(command, runtime, out),
        Command::Completions(args) => help::completions(&args, out),
        Command::Help(args) => help::help(&args, out),
    }
}

fn apps(list: &AppsList, out: &mut Out<'_>) -> Exit {
    if let Some(category) = &list.category
        && let Err(refused) = names::app_category(category.as_ref())
    {
        say_error(out, refused.message());
        return refused.exit();
    }

    let catalogs = catalogs();
    let rows = lists::apps(
        &catalogs.apps.apps,
        list.category.as_ref().map(AsRef::as_ref),
        &snapshot(&catalogs),
    );

    filter::print(&list.read, &rows, &filter::apps(list), out, |rows| {
        listing::toggles(rows, "Apps", "garuda-toolbox apps install <id>")
    })
}

fn kernels(list: &KernelsList, out: &mut Out<'_>) -> Exit {
    let (snapshot, menus) = spinner::while_reading(out.spin(), || {
        (system(), boot::default_menus(out.settings()))
    });

    match lists::kernels(&snapshot, menus.view()) {
        Some(rows) => filter::print(
            &list.read,
            &rows,
            &filter::kernels(list),
            out,
            listing::kernels,
        ),
        None => unavailable(change::DATABASES_UNREAD, out),
    }
}

fn locales(list: &LocalesList, out: &mut Out<'_>) -> Exit {
    let rows = spinner::while_reading(out.spin(), || lists::locales(&system()));
    filter::print(
        &list.read,
        &rows,
        &filter::locales(list),
        out,
        listing::locales,
    )
}

/// The people's accounts and root, every account with `all`. `--json`
/// leaves out the same ones.
fn users(list: &ReadList, all: bool, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    match lists::users(snapshot) {
        Some(rows) if all => {
            let (every, _) = lists::people(rows, lists::Shown::All);
            filter::print_all(list, &every, out, |people| listing::users(people, 0))
        }
        Some(rows) => {
            let (shown, hidden) = lists::people(rows, lists::Shown::People);
            filter::print_whole(list, &shown, out, |people| listing::users(people, hidden))
        }
        None => unavailable("the accounts could not be read", out),
    }
}

fn groups(list: &ReadList, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    match lists::groups(snapshot) {
        Some(rows) => filter::print_all(list, &rows, out, listing::groups),
        None => unavailable("the accounts could not be read", out),
    }
}

fn pages(list: &ReadList, out: &mut Out<'_>) -> Exit {
    let rows: Vec<PageRow> = PageId::VARIANTS
        .iter()
        .map(|page| PageRow {
            id: page.slug(),
            // English, as all command line output, whatever the session.
            name: i18n::text_in(&i18n::FALLBACK, page.text_id()).into_owned(),
        })
        .collect();

    filter::print_all(list, &rows, out, |rows| Listing {
        title: "Pages",
        summary: Some(rows.len().to_string()),
        head: &["PAGE", "NAME"],
        rows: rows
            .iter()
            .map(|row| Row::new(Mark::Blank, [row.id, &row.name]))
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox --page <page>")),
    })
}

fn diagnose(args: &Diagnostics, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let launcher = Arc::new(root::helper(out.settings()));
    let transport: Arc<dyn Transport> = if launcher.mode() == Mode::DryRun {
        Arc::new(DryRunTransport)
    } else {
        Arc::new(PrivateBinTransport::new())
    };

    diagnostics::collect(
        args.report.0,
        // Diagnostics change nothing, so a dry run only keeps the
        // report from going out.
        match (args.upload && !args.confirm.dry_run, args.confirm.yes) {
            (false, _) => diagnostics::Share::Skip,
            (true, false) => diagnostics::Share::Asking,
            (true, true) => diagnostics::Share::Confirmed,
        },
        runtime.handle(),
        Arc::new(SystemDiagnostics::system(launcher)),
        transport,
        &mut Terminal {
            color: out.settings().color,
        },
        out,
    )
}

fn update(args: &Update, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let mut snapshot = system();
    root::sudo_route(out.settings(), &mut snapshot);
    let program = Programs::check().garuda_update;

    let system: Vec<PlannedAction> = RunNow::UpgradeSystem
        .plan(&snapshot, program)
        .steps()
        .iter()
        .map(|step| step.action.clone())
        .collect();

    let actions = if args.aur {
        aur_upgrade::of_system(out.settings(), &snapshot).after(system)
    } else {
        system
    };

    let plan = Plan::new(actions);

    apply::carry_out(
        plan,
        args.confirm,
        None,
        runtime.handle(),
        root::launcher(out.settings()),
        &mut Terminal {
            color: out.settings().color,
        },
        out,
    )
}

fn catalogs() -> Catalogs {
    Catalogs::from_env()
}

fn snapshot(catalogs: &Catalogs) -> Snapshot {
    let sources = Sources::system().with_config_edits(catalogs.config_edits());

    probe_snapshot(&sources).0
}

/// The system without the toggle catalogs.
fn system() -> Snapshot {
    probe_snapshot(&Sources::system()).0
}
