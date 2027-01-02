//! The settings file a first start of the server writes.

/// Every setting with its starting value, which is also that of one a file lacks.
pub(super) const SETTINGS: &str = r#"# The settings of the Wanderlands server. It reads them when it starts, so a change takes
# effect at the next start. A setting that is missing has the value it has in a new file.

# What the server is called. At most 64 characters.
name = "Wanderlands server"

# The saved world it opens, by its name or its id. If there is none, the server makes one
# with this name. At most 32 characters.
world = "World"

# The seed and the game mode ("survival" or "creative") of a world the server makes. An
# empty seed is a random one. A world that is there keeps its own.
seed = ""
game_mode = "survival"

# "peaceful", "easy", "medium" or "hard". If it is empty, the world keeps its own, and a new
# one is easy.
difficulty = ""

# The mods the world uses, by the names of their files in the "mods" folder without ".lua",
# such as ["ruby"]. Everybody who joins needs the same files.
packs = []

# Who may join. The server starts only with a password, with a list of players, or if it is
# open to everyone, or if the players sign in. Without sign-in, whoever enters a player's
# username is taken for them.
# The server replaces the password in this file by a hash, from which nobody can read it. To
# change it, write a new one in its place.
password = ""
# The usernames of the only players who may join, such as ["Anna", "Ben"].
players = []
open_to_everyone = false

# The services players can sign in with, each of which speaks OpenID Connect. With at least
# one, everybody who joins has to sign in, and a password and the list of players count
# besides. SERVER-SETUP.md, Sign-in, says how to register the server with a service. Each is
# on one line, such as
#   { name = "Google", issuer = "https://accounts.google.com", client_id = "...", secret_file = "google_secret.txt" },
# "name" is what players read. The secret, if the service gives one, never stands here: it is
# in a file in this folder ("secret_file") or in an environment variable ("secret_variable").
sign_in = []

# The most players at once, 1 to 16.
most_players = 16

# How much land a player can see at most, and around each player how much of the world goes
# on, in chunks: 9, 25, 49, 81, 121, 169, 225, 289, 361, 441, 529 or 625. The simulation
# distance is at most the view distance.
largest_view_distance = 169
simulation_distance = 25

# The UDP port, 1 to 65535.
port = 28473

# Whether the Multiplayer screen of others on the local network shows the server.
shown_on_local_network = false

# How many minutes pass from one save to the next, 1 to 1440.
save_interval = 5
"#;
