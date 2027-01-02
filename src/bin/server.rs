//! Entry point of the dedicated server: it asks the library to start it.

use bevy::app::AppExit;

fn main() -> AppExit {
    wanderlands::app::run_server()
}
