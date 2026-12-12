//! Where the data folder is (`game-mechanics/SAVING.md`, Save locations).
//!
//! Everything here is worked out from an [`Environment`]: the platform, the
//! kind of build, the environment variables and the command line. The
//! environment is passed in rather than read here, so every desktop
//! platform's rule can be checked on any desktop platform. The web version
//! has no absolute paths, so the folder rules are not checked there.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};

/// The environment variable that names another data folder. It holds an
/// absolute path.
pub const DATA_DIR_VARIABLE: &str = "WANDERLANDS_DATA_DIR";
/// The command-line flag that names another data folder, as
/// `--data-dir <path>` or `--data-dir=<path>`.
pub const DATA_DIR_FLAG: &str = "--data-dir";
/// The command-line flag with which a debug build uses the release data
/// folder of its platform instead of its own.
pub const RELEASE_DATA_FLAG: &str = "--use-release-data";
/// The name of a debug build's own data folder, next to its executable.
pub const DEBUG_DATA_FOLDER: &str = "dev-data";

/// The platforms whose data folders differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Linux and the other Unix systems except macOS.
    Unix,
    MacOs,
    Windows,
    /// The browser: there is no folder.
    Web,
}

impl Platform {
    /// The platform the game was built for.
    pub const fn current() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::Web
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Unix
        }
    }
}

/// What the person who started the game asked for on the command line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandLine {
    /// Another data folder, made absolute against the folder the game was
    /// started in.
    pub data_dir: Option<PathBuf>,
    /// A debug build uses the release data folder.
    pub use_release_data: bool,
}

impl CommandLine {
    /// Reads the arguments that follow the program's name. Arguments the
    /// game does not know are left alone. A data-dir flag without a folder
    /// is an error, so the game never saves somewhere the person did not ask
    /// for.
    pub fn parse<I, S>(args: I, current_dir: Option<&Path>) -> Result<Self, LocationError>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut line = Self::default();
        let mut args = args.into_iter().map(Into::into);
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            if text == RELEASE_DATA_FLAG {
                line.use_release_data = true;
            } else if text == DATA_DIR_FLAG {
                let folder = args.next().filter(|value| !value.is_empty());
                let folder = folder.ok_or(LocationError::FlagWithoutFolder)?;
                line.data_dir = Some(absolute(PathBuf::from(folder), current_dir)?);
            } else if let Some(value) = text.strip_prefix(DATA_DIR_FLAG)
                && let Some(value) = value.strip_prefix('=')
            {
                if value.is_empty() {
                    return Err(LocationError::FlagWithoutFolder);
                }
                line.data_dir = Some(absolute(PathBuf::from(value), current_dir)?);
            }
        }
        Ok(line)
    }
}

/// A path from the command line, made absolute against the folder the game
/// was started in.
fn absolute(path: PathBuf, current_dir: Option<&Path>) -> Result<PathBuf, LocationError> {
    if path.is_absolute() {
        return Ok(path);
    }
    current_dir
        .map(|dir| dir.join(&path))
        .ok_or(LocationError::NoCurrentFolder(path))
}

/// Everything the data folder depends on.
#[derive(Debug, Clone)]
pub struct Environment {
    pub platform: Platform,
    /// Built with debug assertions.
    pub debug_build: bool,
    pub command_line: CommandLine,
    /// `WANDERLANDS_DATA_DIR`.
    pub data_dir_variable: Option<OsString>,
    /// `XDG_DATA_HOME`.
    pub xdg_data_home: Option<OsString>,
    /// `HOME`.
    pub home: Option<OsString>,
    /// `LOCALAPPDATA`.
    pub local_app_data: Option<OsString>,
    /// The folder that holds the game's executable.
    pub executable_folder: Option<PathBuf>,
}

impl Environment {
    /// The environment of the running game. A bad command line is returned
    /// as an error.
    pub fn current() -> Result<Self, LocationError> {
        let current_dir = std::env::current_dir().ok();
        let command_line = CommandLine::parse(std::env::args_os().skip(1), current_dir.as_deref())?;
        Ok(Self {
            platform: Platform::current(),
            debug_build: cfg!(debug_assertions),
            command_line,
            data_dir_variable: std::env::var_os(DATA_DIR_VARIABLE),
            xdg_data_home: std::env::var_os("XDG_DATA_HOME"),
            home: std::env::var_os("HOME"),
            local_app_data: std::env::var_os("LOCALAPPDATA"),
            executable_folder: std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_path_buf)),
        })
    }
}

/// Where the player's data is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// A folder on the computer.
    Folder(PathBuf),
    /// The browser's storage for the game's site (the web build).
    BrowserStorage,
}

/// Why no data folder could be worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocationError {
    /// `--data-dir` was given without a folder.
    FlagWithoutFolder,
    /// A relative `--data-dir` and no current folder to resolve it against.
    NoCurrentFolder(PathBuf),
    /// `WANDERLANDS_DATA_DIR` does not hold an absolute path.
    RelativeVariable(PathBuf),
    /// The environment variable the platform's folder is built on is unset,
    /// empty or not an absolute path.
    NoBaseFolder(&'static str),
    /// The folder of the executable is unknown (debug build).
    NoExecutableFolder,
}

impl fmt::Display for LocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlagWithoutFolder => write!(f, "{DATA_DIR_FLAG} names no folder"),
            Self::NoCurrentFolder(path) => {
                write!(
                    f,
                    "cannot resolve {} without a current folder",
                    path.display()
                )
            }
            Self::RelativeVariable(path) => write!(
                f,
                "{DATA_DIR_VARIABLE} is not an absolute path: {}",
                path.display()
            ),
            Self::NoBaseFolder(variable) => {
                write!(f, "{variable} is unset or not an absolute path")
            }
            Self::NoExecutableFolder => write!(f, "the game's own folder is unknown"),
        }
    }
}

impl std::error::Error for LocationError {}

/// Where the player's data is kept, in this order: the command line, the
/// environment variable, the browser on the web, a debug build's own folder
/// (unless it was asked for the release folder), the platform's folder.
pub fn data_location(env: &Environment) -> Result<Location, LocationError> {
    if env.platform == Platform::Web {
        return Ok(Location::BrowserStorage);
    }
    if let Some(folder) = &env.command_line.data_dir {
        return Ok(Location::Folder(folder.clone()));
    }
    if let Some(value) = env.data_dir_variable.as_ref().filter(|v| !v.is_empty()) {
        let folder = PathBuf::from(value);
        if !folder.is_absolute() {
            return Err(LocationError::RelativeVariable(folder));
        }
        return Ok(Location::Folder(folder));
    }
    if env.debug_build && !env.command_line.use_release_data {
        let exe = env
            .executable_folder
            .as_ref()
            .ok_or(LocationError::NoExecutableFolder)?;
        return Ok(Location::Folder(exe.join(DEBUG_DATA_FOLDER)));
    }
    release_data_folder(env).map(Location::Folder)
}

/// The release data folder of the environment's platform.
pub fn release_data_folder(env: &Environment) -> Result<PathBuf, LocationError> {
    match env.platform {
        Platform::Unix => match absolute_variable(env.xdg_data_home.as_deref()) {
            Some(data_home) => Ok(data_home.join("wanderlands")),
            None => absolute_variable(env.home.as_deref())
                .map(|home| home.join(".local").join("share").join("wanderlands"))
                .ok_or(LocationError::NoBaseFolder("HOME")),
        },
        Platform::MacOs => absolute_variable(env.home.as_deref())
            .map(|home| {
                home.join("Library")
                    .join("Application Support")
                    .join("Wanderlands")
            })
            .ok_or(LocationError::NoBaseFolder("HOME")),
        Platform::Windows => absolute_variable(env.local_app_data.as_deref())
            .map(|local| local.join("Wanderlands"))
            .ok_or(LocationError::NoBaseFolder("LOCALAPPDATA")),
        Platform::Web => Err(LocationError::NoBaseFolder("the browser has no folder")),
    }
}

/// The variable's value as a path, if it is set, not empty and absolute.
///
/// Whether a path is absolute is judged by the platform the game runs on;
/// tests use paths that are absolute on every desktop platform's terms
/// where it matters.
fn absolute_variable(value: Option<&OsStr>) -> Option<PathBuf> {
    value
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// An absolute path on the platform the tests run on.
    fn root() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\")
        } else {
            PathBuf::from("/")
        }
    }

    fn release(platform: Platform) -> Environment {
        Environment {
            platform,
            debug_build: false,
            command_line: CommandLine::default(),
            data_dir_variable: None,
            xdg_data_home: None,
            home: Some(root().join("home").join("player").into()),
            local_app_data: Some(root().join("Users").join("player").join("Local").into()),
            executable_folder: Some(root().join("games").join("wanderlands")),
        }
    }

    fn debug(platform: Platform) -> Environment {
        Environment {
            debug_build: true,
            ..release(platform)
        }
    }

    fn folder(env: &Environment) -> Option<PathBuf> {
        match data_location(env) {
            Ok(Location::Folder(path)) => Some(path),
            _ => None,
        }
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn unix_uses_the_xdg_data_home() {
        let mut env = release(Platform::Unix);
        env.xdg_data_home = Some(root().join("data").into());
        assert_eq!(folder(&env), Some(root().join("data").join("wanderlands")));
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn unix_falls_back_to_local_share_when_xdg_data_home_is_unset() {
        let env = release(Platform::Unix);
        let expected = root()
            .join("home")
            .join("player")
            .join(".local/share/wanderlands");
        assert_eq!(folder(&env), Some(expected));
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn unix_falls_back_when_xdg_data_home_is_empty_or_relative() {
        let expected = root()
            .join("home")
            .join("player")
            .join(".local/share/wanderlands");
        for value in ["", "relative/data"] {
            let mut env = release(Platform::Unix);
            env.xdg_data_home = Some(value.into());
            assert_eq!(
                folder(&env),
                Some(expected.clone()),
                "XDG_DATA_HOME={value:?}"
            );
        }
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn macos_uses_application_support() {
        let env = release(Platform::MacOs);
        let expected = root()
            .join("home")
            .join("player")
            .join("Library")
            .join("Application Support")
            .join("Wanderlands");
        assert_eq!(folder(&env), Some(expected));
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn windows_uses_the_local_app_data_folder() {
        let env = release(Platform::Windows);
        let expected = root()
            .join("Users")
            .join("player")
            .join("Local")
            .join("Wanderlands");
        assert_eq!(folder(&env), Some(expected));
    }

    #[test]
    fn a_missing_home_is_an_error_not_another_folder() {
        let mut env = release(Platform::Unix);
        env.home = None;
        assert_eq!(
            data_location(&env),
            Err(LocationError::NoBaseFolder("HOME"))
        );
    }

    #[test]
    fn the_web_build_keeps_its_data_in_the_browser() {
        for env in [release(Platform::Web), debug(Platform::Web)] {
            assert_eq!(data_location(&env), Ok(Location::BrowserStorage));
        }
    }

    #[test]
    fn a_debug_build_keeps_its_data_next_to_its_executable() {
        for platform in [Platform::Unix, Platform::MacOs, Platform::Windows] {
            let env = debug(platform);
            let expected = root().join("games").join("wanderlands").join("dev-data");
            assert_eq!(folder(&env), Some(expected), "{platform:?}");
        }
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn a_debug_build_never_uses_the_release_folder_by_itself() {
        for platform in [Platform::Unix, Platform::MacOs, Platform::Windows] {
            let release_folder = release_data_folder(&release(platform)).ok();
            assert_ne!(folder(&debug(platform)), release_folder, "{platform:?}");
        }
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn a_debug_build_can_use_the_release_folder_through_its_setting() {
        for platform in [Platform::Unix, Platform::MacOs, Platform::Windows] {
            let mut env = debug(platform);
            env.command_line.use_release_data = true;
            assert_eq!(
                folder(&env),
                folder(&release(platform)),
                "{platform:?}: the same folder as a release build"
            );
        }
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn the_release_setting_changes_nothing_in_a_release_build() {
        let mut env = release(Platform::Unix);
        env.command_line.use_release_data = true;
        assert_eq!(folder(&env), folder(&release(Platform::Unix)));
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn the_environment_variable_overrides_the_folder() {
        let chosen = root().join("chosen");
        for env in [
            release(Platform::Unix),
            debug(Platform::Windows),
            release(Platform::MacOs),
        ] {
            let mut env = env;
            env.data_dir_variable = Some(chosen.clone().into());
            assert_eq!(folder(&env), Some(chosen.clone()), "{:?}", env.platform);
        }
    }

    #[test]
    fn a_relative_environment_variable_is_an_error_not_another_folder() {
        let mut env = release(Platform::Unix);
        env.data_dir_variable = Some("relative".into());
        assert!(matches!(
            data_location(&env),
            Err(LocationError::RelativeVariable(_))
        ));
    }

    #[test]
    fn the_command_line_overrides_the_folder() {
        let chosen = root().join("from-the-command-line");
        for env in [release(Platform::Unix), debug(Platform::MacOs)] {
            let mut env = env;
            env.command_line.data_dir = Some(chosen.clone());
            assert_eq!(folder(&env), Some(chosen.clone()), "{:?}", env.platform);
        }
    }

    #[test]
    fn the_command_line_wins_over_the_environment_variable() {
        let mut env = release(Platform::Unix);
        env.data_dir_variable = Some(root().join("variable").into());
        env.command_line.data_dir = Some(root().join("flag"));
        assert_eq!(folder(&env), Some(root().join("flag")));
    }

    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "checks a desktop folder rule that needs an absolute path, and no path is absolute in the web version, which keeps its data in the browser"
    )]
    fn the_command_line_reads_both_forms_of_the_flag() {
        let chosen = root().join("chosen");
        let spaced =
            CommandLine::parse([OsString::from("--data-dir"), chosen.clone().into()], None);
        let joined = CommandLine::parse(
            [OsString::from(format!("--data-dir={}", chosen.display()))],
            None,
        );
        assert_eq!(spaced.map(|line| line.data_dir), Ok(Some(chosen.clone())));
        assert_eq!(joined.map(|line| line.data_dir), Ok(Some(chosen)));
    }

    #[test]
    fn a_relative_command_line_folder_is_taken_from_the_current_folder() {
        let current = root().join("here");
        let line = CommandLine::parse(["--data-dir", "saves"], Some(&current));
        assert_eq!(
            line.map(|line| line.data_dir),
            Ok(Some(current.join("saves")))
        );
    }

    #[test]
    fn the_command_line_reads_the_release_setting_and_ignores_other_arguments() {
        let line = CommandLine::parse(["--something-else", "--use-release-data"], None);
        assert_eq!(
            line,
            Ok(CommandLine {
                data_dir: None,
                use_release_data: true
            })
        );
    }

    #[test]
    fn a_data_dir_flag_without_a_folder_is_an_error() {
        for args in [
            vec!["--data-dir"],
            vec!["--data-dir="],
            vec!["--data-dir", ""],
        ] {
            assert_eq!(
                CommandLine::parse(args.clone(), None),
                Err(LocationError::FlagWithoutFolder),
                "{args:?}"
            );
        }
    }
}
