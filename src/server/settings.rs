//! The settings file of a server (`specification/SERVER.md`). A first start writes it. A
//! wrong setting is named, and its value is not repeated, as it may be a password.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use bevy::prelude::*;
use toml_edit::{DocumentMut, InlineTable, Item, Table, TomlError, Value};

use super::starting::SETTINGS as STARTING;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::mods::MAX_MOD_FILES;
use crate::multiplayer::entry::{Entry, Lock, PasswordHash};
use crate::multiplayer::sign_in::SignIn;
use crate::multiplayer::sign_in::service::Service;
use crate::player::username::Username;
use crate::protocol::{Password, Secret, Text};
use crate::save::checked_world_name;
use crate::storage::write_replacing_secret;
use crate::world::simulation::{ChunkDistance, DISTANCE_CHOICES, DistanceSettings};
use crate::worldgen::WorldSeed;

/// The file at the top of the data folder.
pub const SETTINGS_FILE: &str = "server.toml";
/// The largest file that is read, in bytes.
const LARGEST: u64 = 1024 * 1024;
/// The most players of a server (`game-mechanics/MULTIPLAYER.md`).
const MOST_PLAYERS: i64 = 16;
const MINUTES_A_DAY: i64 = 24 * 60;
/// The most sign-in services (`PROTOCOL.md`, Values).
const MOST_SERVICES: usize = 16;

/// What the owner of the server chose.
#[derive(Resource, Debug)]
pub struct ServerSettings {
    pub name: String,
    /// The name or the id of the world.
    pub world: String,
    pub seed: Option<WorldSeed>,
    pub game_mode: GameMode,
    /// `None` for the world's own.
    pub difficulty: Option<Difficulty>,
    pub packs: Vec<String>,
    pub entry: Entry,
    pub distances: DistanceSettings,
    pub port: u16,
    pub on_local_network: bool,
    pub save_interval: Duration,
}

/// The settings as they are written, and what is wrong with them so far.
struct Reader<'a> {
    written: &'a Table,
    starting: &'a Table,
    wrong: Vec<String>,
}

impl Reader<'_> {
    /// The setting `name`, which must be `what` for `read` to understand it.
    fn read<T>(
        &mut self,
        name: &str,
        what: &str,
        read: impl FnOnce(&Value) -> Option<T>,
    ) -> Option<T> {
        let item = self.written.get(name).or_else(|| self.starting.get(name));
        let value = item.and_then(Item::as_value).and_then(read);
        if value.is_none() {
            self.wrong.push(format!("{name}: it must be {what}"));
        }
        value
    }

    fn number(&mut self, name: &str, least: i64, most: i64) -> Option<i64> {
        let what = format!("a whole number from {least} to {most}");
        self.read(name, &what, |value| {
            value.as_integer().filter(|it| (least..=most).contains(it))
        })
    }

    fn distance(&mut self, name: &str) -> Option<ChunkDistance> {
        let what = format!("one of {DISTANCE_CHOICES:?}");
        self.read(name, &what, |value| {
            let chunks = u32::try_from(value.as_integer()?).ok()?;
            let known = DISTANCE_CHOICES.contains(&chunks);
            known.then(|| ChunkDistance::of_chunks(chunks))
        })
    }

    fn yes_or_no(&mut self, name: &str) -> Option<bool> {
        self.read(name, "true or false", Value::as_bool)
    }
}

/// The texts in the list `value`, each as `read` understands it.
fn texts<T>(value: &Value, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    let texts = value.as_array()?.iter();
    texts.map(|text| read(text.as_str()?)).collect()
}

/// The password `value`, or its hash; no text is none.
fn lock(value: &Value) -> Option<Option<Lock>> {
    let text = value.as_str()?;
    if text.is_empty() {
        return Some(None);
    }
    Some(Some(if PasswordHash::is_meant(text) {
        Lock::Hash(PasswordHash::parse(text)?)
    } else {
        Lock::Password(Secret(Text::new(text)?))
    }))
}

/// The tables in the list `value`.
fn tables(value: &Value) -> Option<Vec<InlineTable>> {
    let all = value.as_array()?.iter();
    let all: Option<Vec<_>> = all.map(|it| it.as_inline_table().cloned()).collect();
    all.filter(|all| all.len() <= MOST_SERVICES)
}

/// The sign-in service that `written` describes. A file it names is in the data folder
/// `folder`. The error says what is wrong.
fn service(written: &InlineTable, folder: &Path) -> Result<Service, String> {
    const SETTINGS: [&str; 5] = [
        "name",
        "issuer",
        "client_id",
        "secret_variable",
        "secret_file",
    ];
    if let Some((name, _)) = written.iter().find(|(name, _)| !SETTINGS.contains(name)) {
        return Err(format!("{name:?}: there is no such setting"));
    }
    let text = |name: &str| match written.get(name).map(Value::as_str) {
        None => Ok(""),
        Some(text) => text.ok_or_else(|| format!("{name}: it must be a text")),
    };
    let (variable, file) = (text("secret_variable")?, text("secret_file")?);
    let secret = match (variable, file) {
        ("", "") => None,
        (variable, "") => {
            let secret = std::env::var(variable);
            Some(secret.map_err(|_| "secret_variable: the server is started without it")?)
        }
        ("", file) => {
            let secret = fs::read_to_string(folder.join(file));
            let secret = secret.map_err(|error| format!("secret_file: {error}"))?;
            Some(secret.trim().to_owned())
        }
        _ => return Err("secret_variable, secret_file: set only one of them".to_owned()),
    };
    if secret.as_ref().is_some_and(String::is_empty) {
        return Err("secret_variable, secret_file: the secret is empty".to_owned());
    }
    let (name, issuer, client) = (text("name")?, text("issuer")?, text("client_id")?);
    Ok(Service::new(name, issuer, client, secret)?)
}

fn seed(value: &Value) -> Option<Option<WorldSeed>> {
    let number = match value.as_str() {
        Some("") => return Some(None),
        Some(text) => text.parse().ok(),
        None => value.as_integer()?.try_into().ok(),
    };
    number.map(WorldSeed::chosen).map(Some)
}

impl ServerSettings {
    /// The settings in `written`, or what is wrong with them. The files they name are in
    /// `folder`.
    fn of(written: &Table, folder: &Path) -> Result<Self, Vec<String>> {
        let starting = STARTING.parse::<DocumentMut>().unwrap_or_default();
        let unknown = written
            .iter()
            .filter(|(name, _)| !starting.contains_key(name));
        let unknown = unknown.map(|(name, _)| format!("{name:?}: there is no such setting"));
        let mut from = Reader {
            written,
            starting: &starting,
            wrong: unknown.collect(),
        };

        let name = from.read("name", "a text of 1 to 64 characters", |value| {
            let name = value.as_str()?.trim();
            let fits = !name.is_empty() && name.chars().count() <= 64;
            (fits && !name.contains(char::is_control)).then(|| name.to_owned())
        });
        let world = from.read("world", "a text of 1 to 32 characters", |value| {
            checked_world_name(value.as_str()?).ok()
        });
        let seed = from.read("seed", "a whole number from 0 to 2^64 - 1, or empty", seed);
        let game_mode = from.read(
            "game_mode",
            "\"survival\" or \"creative\"",
            |value| match value.as_str()? {
                "survival" => Some(GameMode::Survival),
                "creative" => Some(GameMode::Creative),
                _ => None,
            },
        );
        let levels = "\"peaceful\", \"easy\", \"medium\", \"hard\" or empty";
        let difficulty = from.read("difficulty", levels, |value| match value.as_str()? {
            "" => Some(None),
            "peaceful" => Some(Some(Difficulty::Peaceful)),
            "easy" => Some(Some(Difficulty::Easy)),
            "medium" => Some(Some(Difficulty::Medium)),
            "hard" => Some(Some(Difficulty::Hard)),
            _ => None,
        });
        let what = format!("a list of at most {MAX_MOD_FILES} names of mods");
        let packs = from.read("packs", &what, |value| {
            texts(value, |name| Some(name.to_owned())).filter(|all| all.len() <= MAX_MOD_FILES)
        });
        let lock = from.read(
            "password",
            "a text of at most 128 characters, or the hash the server has written",
            lock,
        );
        let listed = from.read("players", "a list of usernames", |value| {
            texts(value, |name| Some(Username::new(name)?.key()))
        });
        let open = from.yes_or_no("open_to_everyone");
        let what =
            format!("a list of at most {MOST_SERVICES} services in the form {{ name = ... }}");
        let mut services: Vec<Arc<Service>> = Vec::new();
        for written in from.read("sign_in", &what, tables).iter().flatten() {
            match service(written, folder) {
                Ok(service) if services.iter().any(|other| other.name == service.name) => {
                    let problem = "sign_in: name: two services have the same";
                    from.wrong.push(problem.to_owned());
                }
                Ok(service) => services.push(Arc::new(service)),
                Err(problem) => from.wrong.push(format!("sign_in: {problem}")),
            }
        }
        // One that is wrong is named already.
        let signs_in = written.get("sign_in").and_then(Item::as_array);
        let signs_in = signs_in.is_some_and(|services| !services.is_empty());
        if let (Some(None), Some([]), Some(false), false) =
            (&lock, listed.as_deref(), open, signs_in)
        {
            let problem = "password, players, open_to_everyone, sign_in: say who may join. Set a \
                           password, list the players, open the server to everyone, or let them \
                           sign in";
            from.wrong.push(problem.to_owned());
        }
        let most_players = from.number("most_players", 1, MOST_PLAYERS);
        let view = from.distance("largest_view_distance");
        let simulation = from.distance("simulation_distance");
        if let (Some(view), Some(simulation)) = (view, simulation)
            && simulation.chunks() > view.chunks()
        {
            let problem = "simulation_distance: it must not be above largest_view_distance";
            from.wrong.push(problem.to_owned());
        }
        let port = from.number("port", 1, u16::MAX.into());
        let on_local_network = from.yes_or_no("shown_on_local_network");
        let minutes = from.number("save_interval", 1, MINUTES_A_DAY);

        let wrong = std::mem::take(&mut from.wrong);
        let all = || {
            Some(Self {
                name: name?,
                world: world?,
                seed: seed?,
                game_mode: game_mode?,
                difficulty: difficulty?,
                packs: packs?,
                entry: Entry {
                    lock: lock?,
                    most_players: most_players? as usize,
                    listed: listed?.into_iter().collect(),
                    banned: default(),
                    sign_in: (!services.is_empty()).then(|| SignIn {
                        services,
                        accounts: default(),
                    }),
                },
                distances: DistanceSettings {
                    simulation: simulation?,
                    view: view?,
                },
                port: port? as u16,
                on_local_network: on_local_network?,
                save_interval: Duration::from_secs(minutes? as u64 * 60),
            })
        };
        all().filter(|_| wrong.is_empty()).ok_or(wrong)
    }

    /// Reads the settings from `file`, and writes it first if there is none. A password in
    /// it is replaced by its hash. The error is what the owner has to know.
    pub fn read_from(file: &Path) -> Result<Self, String> {
        let shown = file.display();
        let of_file = |error: io::Error| format!("{shown}: {error}");
        if !file.try_exists().map_err(of_file)? {
            // Its owner may write a password into it, which stands there until the next start.
            write_replacing_secret(file, |out| out.write_all(STARTING.as_bytes()))
                .map_err(of_file)?;
            info!("the settings of the server are now in {shown}");
        }
        if fs::metadata(file).map_err(of_file)?.len() > LARGEST {
            return Err(format!("{shown}: it is larger than {LARGEST} bytes"));
        }
        let text = fs::read_to_string(file).map_err(of_file)?;
        let mut written: DocumentMut = (text.parse())
            .map_err(|error| format!("{shown}: {}", place_and_problem(&text, &error)))?;
        let folder = file.parent().unwrap_or(Path::new(""));
        let mut settings = Self::of(&written, folder)
            .map_err(|wrong| format!("{shown}:\n  {}", wrong.join("\n  ")))?;
        if let Some(Lock::Password(password)) = &settings.entry.lock {
            settings.entry.lock = Some(hash_in(&mut written, password).map_err(of_file)?);
            let text = written.to_string();
            write_replacing_secret(file, |out| out.write_all(text.as_bytes())).map_err(of_file)?;
            info!("the password in {shown} is replaced by its hash");
        }
        Ok(settings)
    }
}

/// Puts the hash of `password` in its place in the file `written`.
fn hash_in(written: &mut DocumentMut, password: &Password) -> io::Result<Lock> {
    let hash = PasswordHash::of(password)?;
    if let Some(value) = written.get_mut("password").and_then(Item::as_value_mut) {
        let around = value.decor().clone();
        *value = hash.to_string().into();
        *value.decor_mut() = around;
    }
    Ok(Lock::Hash(hash))
}

/// The line of `text` that is no TOML and why, without the line itself.
fn place_and_problem(text: &str, error: &TomlError) -> String {
    let before = error.span().and_then(|span| text.get(..span.start));
    let line = before.map_or(1, |before| before.matches('\n').count() + 1);
    let problem = error.message().lines().next().unwrap_or_default();
    format!("line {line}: {problem}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<ServerSettings, Vec<String>> {
        ServerSettings::of(
            &text.parse::<DocumentMut>().unwrap_or_default(),
            Path::new(""),
        )
    }

    /// The names of the settings that are wrong in `text`.
    fn wrong(text: &str) -> Vec<String> {
        let wrong = read(text).err().unwrap_or_default();
        let name = |problem: &String| problem.split(':').next().unwrap_or_default().to_owned();
        wrong.iter().map(name).collect()
    }

    // specification/SERVER.md; game-mechanics/MULTIPLAYER.md; game-mechanics/SAVING.md, Saving.
    #[test]
    fn the_starting_values_are_those_of_the_game_spec() {
        let settings = read("open_to_everyone = true");
        let numbers = settings.map(|it| {
            let distances = (it.distances.view.chunks(), it.distances.simulation.chunks());
            let minutes = it.save_interval.as_secs() / 60;
            (
                it.entry.most_players,
                distances,
                it.on_local_network,
                minutes,
            )
        });
        assert_eq!(numbers, Ok((16, (169, 25), false, 5)));
    }

    // specification/SERVER.md: a new server without sign-in starts only with one of these.
    #[test]
    fn a_server_says_who_may_join_before_it_starts() {
        assert_eq!(wrong(""), ["password, players, open_to_everyone, sign_in"]);
        for said in [
            "password = 'a'",
            "players = ['Anna']",
            "open_to_everyone = true",
            "sign_in = [{ name = 'A', issuer = 'https://a.example', client_id = 'b' }]",
        ] {
            assert!(read(said).is_ok(), "{said}");
        }
    }

    // specification/SERVER.md: a wrong setting is reported by name; AGENTS.md rule 28.
    #[test]
    fn every_wrong_setting_is_named_and_no_value_is_repeated() {
        for (name, values) in [
            ("name", &["''", "7", "'a\\u0007'"][..]),
            ("world", &["''", "'123456789012345678901234567890123'"]),
            ("seed", &["-1", "'x'", "1.5"]),
            ("game_mode", &["'hard'", "''"]),
            ("difficulty", &["'Easy'", "1"]),
            ("packs", &["'ruby'", "[1]"]),
            ("password", &["12345", "'pbkdf2-sha256-600000:12345'"]),
            ("players", &["['x']", "['Anna', 7]", "'Anna'"]),
            ("most_players", &["0", "17", "'8'"]),
            ("largest_view_distance", &["10", "-9", "9999999999"]),
            ("simulation_distance", &["10", "225", "[25]"]),
            ("port", &["0", "65536", "'x'"]),
            ("shown_on_local_network", &["1"]),
            ("save_interval", &["0", "1441", "0.5"]),
            ("save_intervall", &["5"]),
            (
                "sign_in",
                &["true", "['x']", "[{}]", "[{ name = 'x', secret = 'y' }]"],
            ),
        ] {
            for value in values {
                let open = "open_to_everyone = true";
                let written = format!("{open}\n{name} = {}", value.replace('\'', "\""));
                let named = wrong(&written);
                let named: Vec<_> = named.iter().map(|it| it.trim_matches('"')).collect();
                assert_eq!(named, [name], "{written}");
            }
        }
        let problems = read("open_to_everyone = true\npassword = 12345\nport = 0");
        let problems = problems.err().unwrap_or_default();
        assert_eq!(problems.len(), 2, "all are named at once");
        assert!(!problems.concat().contains("12345"));
    }

    /// Calls `test` with a settings file of its own.
    fn with_file(name: &str, test: impl FnOnce(&Path)) {
        let folder = format!("wanderlands-server-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        assert!(fs::create_dir_all(&folder).is_ok());
        test(&folder.join(SETTINGS_FILE));
        _ = fs::remove_dir_all(folder);
    }

    // specification/SERVER.md: a first start writes every setting and its starting value.
    #[test]
    fn a_first_start_writes_a_file_that_opens_to_nobody() {
        with_file("first", |file| {
            let problem = ServerSettings::read_from(file).err().unwrap_or_default();
            assert!(problem.contains("open_to_everyone"), "{problem}");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(file).map(|it| it.permissions().mode());
                let others = mode.map(|mode| mode & 0o077).ok();
                assert_eq!(others, Some(0), "a password may come into it");
            }
            let written = fs::read_to_string(file).unwrap_or_default();
            let opened = written.replace("open_to_everyone = false", "open_to_everyone = true");
            assert_ne!(written, opened);
            assert!(fs::write(file, &opened).is_ok());
            assert!(ServerSettings::read_from(file).is_ok());
            assert_eq!(fs::read_to_string(file).ok(), Some(opened), "it stays");
        });
    }

    // PROTOCOL.md, Sign-in, Server configuration; AGENTS.md rule 33.
    #[test]
    fn the_secret_of_a_sign_in_service_comes_from_elsewhere_and_is_not_repeated() {
        with_file("sign-in", |file| {
            let read = |more: &str| {
                let service = "name = 'A', issuer = 'https://a.example', client_id = 'b'";
                let text = format!("sign_in = [{{ {service}, {more} }}]");
                assert!(fs::write(file, text).is_ok());
                ServerSettings::read_from(file).map(|settings| format!("{settings:?}"))
            };
            let secret = file.with_file_name("secret");
            assert!(read("secret_file = 'secret'").is_err(), "it is not there");
            assert!(fs::write(&secret, "sesame\n").is_ok());
            let settings = read("secret_file = 'secret'");
            assert!(settings.is_ok_and(|shown| !shown.contains("sesame")));
            assert!(fs::write(&secret, "\n").is_ok());
            for wrong in [
                "secret_file = 'secret'",
                "secret_variable = 'WANDERLANDS_NO_SUCH_VARIABLE'",
                "secret_file = 'secret', secret_variable = 'PATH'",
                "client_secret = 'sesame'",
            ] {
                let problem = read(wrong).err().unwrap_or_default();
                assert!(problem.contains("sign_in: "), "{wrong}: {problem}");
                assert!(!problem.contains("sesame"), "{problem}");
            }
        });
    }

    // PROTOCOL.md, Joining: a server stores only a hash of the password.
    #[test]
    fn the_password_in_the_file_becomes_its_hash_and_all_else_stays() {
        with_file("password", |file| {
            let text = "# Mine\npassword = 'sesame' # ours\nport = 4000\n";
            assert!(fs::write(file, text).is_ok());
            for start in ["first", "second"] {
                let settings = ServerSettings::read_from(file).ok();
                let lock = settings.and_then(|settings| settings.entry.lock);
                assert!(matches!(lock, Some(Lock::Hash(_))), "{start}");
            }
            let written = fs::read_to_string(file).unwrap_or_default();
            assert!(!written.contains("sesame"));
            assert!(written.starts_with("# Mine\npassword = \"pbkdf2"));
            assert!(written.ends_with("\" # ours\nport = 4000\n"), "{written}");
        });
    }

    // AGENTS.md rules 28 and 33.
    #[test]
    fn a_file_that_is_no_toml_is_refused_by_its_line_alone() {
        with_file("broken", |file| {
            assert!(fs::write(file, "port = 4000\npassword = sesame'\n").is_ok());
            let problem = ServerSettings::read_from(file).err().unwrap_or_default();
            assert!(problem.contains("line 2"), "{problem}");
            assert!(!problem.contains("sesame"), "{problem}");
        });
    }
}
