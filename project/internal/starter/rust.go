package starter

import (
	"strconv"
	"strings"
)

// rustMain is a new Rust mod's src/lib.rs.
const rustMain = `//! {{slug}} is a Modlock mod.
use modlock::console;
use modlock::prelude::*;

/// {{type}} is the mod: one value the server calls for each event.
#[derive(Default)]
struct {{type}};

impl Mod for {{type}} {
    /// start sets the server up when the mod starts: no troopers in the lanes
    /// or creeps in the jungle, and any number of players on the same hero.
    fn start(&mut self, _event: &StartEvent) {
        console::apply(&[
            console::citadel_trooper_spawn_enabled().to(false),
            console::citadel_neutral_spawn_enabled().to(false),
            console::citadel_allow_duplicate_heroes().to(true),
        ]);

        // Bring a fallen hero back after 3 seconds.
        set_respawn_delay(Some(3.0));

        // Greet each player who types /hello in chat.
        command("hello", Self::hello);
    }
}

impl OnJoin for {{type}} {
    /// player_joined gives each player who joins a hero on the smaller team,
    /// skipping the game's team and hero screens, and welcomes them.
    /// HeroPick::Named("haze".into()) names the hero and Some(2) the team.
    fn player_joined(&mut self, event: &PlayerJoinedEvent) {
        let connection = &event.connection;
        connection.player.seat(Seating {
            hero: HeroPick::Any,
            team: None,
        });
        let welcome = format!("Welcome, {}.", connection.name);
        connection.player.announce({{name}}, welcome);
    }
}

impl {{type}} {
    fn hello(&mut self, player: Player) {
        player.chat({{greeting}});
    }
}

modlock::run!({{type}});
`

// rustManifest is a new Rust mod's Cargo.toml. The profile builds a small
// module: the mod is all the game loads of it.
const rustManifest = `[package]
name = "{{slug}}"
version = "0.1.0"
edition = "2021"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
modlock = { {{library}} }

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
panic = "abort"
strip = true
`

// rustTarget is the target a Rust mod compiles for.
const rustTarget = "wasm32-wasip1"

// rustConfig is a new Rust mod's .cargo/config.toml, which builds for the
// mod's target without naming it, so cargo check and the editor read the
// sources as the build does.
const rustConfig = `[build]
target = "` + rustTarget + `"
`

// rustLibrary returns how a Rust mod's Cargo.toml names the Modlock library
// at version, such as "v0.2.0" or "latest": the crate in Modlock's
// repository, at the release's tag.
func rustLibrary(module, version string) string {
	source := `git = "https://` + module + `"`
	if version == "" || version == "latest" {
		return source
	}
	return source + `, tag = "` + version + `"`
}

// rustType returns the name of the mod's type in a new Rust mod named slug,
// such as ZombieTag for zombie-tag. A slug that starts with a digit gets a
// letter first.
func rustType(slug string) string {
	words := strings.FieldsFunc(slug, func(r rune) bool { return r == '-' })
	for i, word := range words {
		words[i] = strings.ToUpper(word[:1]) + word[1:]
	}
	name := strings.Join(words, "")
	if name == "" || (name[0] >= '0' && name[0] <= '9') {
		return "Mod" + name
	}
	return name
}

// rustIgnored is a Rust mod's .gitignore, leaving out its build and Cargo's.
const rustIgnored = "/build/\n/target/\n/.modlock/\n"

// rustFiles returns the source files of a new Rust mod.
func rustFiles(mod Mod) map[string]string {
	rust := strings.NewReplacer(
		"{{slug}}", mod.Slug,
		"{{type}}", rustType(mod.Slug),
		"{{library}}", rustLibrary(mod.Module, mod.Version),
		"{{name}}", strconv.Quote(mod.Name),
		"{{greeting}}", strconv.Quote("Hello from "+mod.Name+"!"),
	)
	return map[string]string{
		"Cargo.toml":         rust.Replace(rustManifest),
		"src/lib.rs":         rust.Replace(rustMain),
		".cargo/config.toml": rustConfig,
		".gitignore":         rustIgnored,
	}
}
