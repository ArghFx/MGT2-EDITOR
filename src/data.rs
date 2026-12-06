// SPDX-License-Identifier: GPL-3.0-or-later
//! Structural knowledge about the save format (slot numbers and what values mean).
//! This file contains no names, texts or assets from the game.

/// The achievement array has 73 flags; these two are never used by the game.
pub const ACH_UNUSED: [usize; 2] = [55, 56];
pub const ACH_REAL: usize = 71;

pub fn ach_used(i: usize) -> bool {
    !ACH_UNUSED.contains(&i)
}

pub const MAX_REPUTATION: i64 = 4500;

/// Game-speed factor presets (values verified from saves made with each new-game option).
pub const GAME_SPEED: [(f64, &str); 5] = [
    (0.01, "Very slow"),
    (0.03, "Slow"),
    (0.05, "Normal (default)"),
    (0.07, "Fast"),
    (0.1, "Very fast"),
];

pub const SKILLS: [&str; 8] = [
    "Design",
    "Programming",
    "Graphics",
    "Sound",
    "Marketing",
    "Testing",
    "Hardware",
    "Research",
];

pub const DIFFICULTY: [(i64, &str); 6] = [
    (0, "0 - lowest"),
    (1, "1 - low"),
    (2, "2 - medium (default)"),
    (3, "3 - high"),
    (4, "4 - very high"),
    (5, "5 - highest"),
];
pub const COMPETITION: [(i64, &str); 3] = [(0, "Low"), (1, "Normal"), (2, "High")];
pub const DEV_TIME: [(i64, &str); 3] = [
    (0, "Standard"),
    (1, "Realistic (not yet verified)"),
    (2, "Short"),
];
pub const REVIEW_LEVEL: [(i64, &str); 4] = [
    (1, "+/-3%"),
    (2, "+/-6%"),
    (3, "+/-9%"),
    (4, "+/-12%"),
];
pub const POPULARITY_LEVEL: [(i64, &str); 4] = [
    (1, "Low"),
    (2, "Medium"),
    (3, "High"),
    (4, "Full"),
];

/// (preset field name, description, globals_bool slot) - all verified by experiment.
pub const MODIFIERS: [(&str, &str, usize); 7] = [
    ("mod_reviews", "Wider random spread in review scores", 5),
    ("mod_popularity", "Random platform popularity", 19),
    ("mod_lifetime", "Popularity extends platform lifetime", 14),
    ("mod_concept", "Random concept settings", 20),
    ("mod_genre_combos", "Random genre combinations", 21),
    ("mod_genre_suit", "Random genre/platform suitability", 39),
    ("mod_subsidiaries", "Subsidiaries keep their consoles", 35),
];

/// Our own short descriptions of what each achievement slot asks for (array index -> text).
/// They deliberately do not reuse the game's titles. Empty = slot the game never uses.
pub const ACH_LABELS: [&str; 73] = [
    "Action genre hit (rating 70%+)", // 0
    "Skill genre hit (70%+)", // 1
    "Puzzle genre hit (70%+)", // 2
    "Adventure genre hit (70%+)", // 3
    "Role-playing genre hit (70%+)", // 4
    "Strategy genre hit (70%+)", // 5
    "Platformer genre hit (70%+)", // 6
    "Simulation genre hit (70%+)", // 7
    "Sports genre hit (70%+)", // 8
    "Economic-sim genre hit (70%+)", // 9
    "Fighting genre hit (70%+)", // 10
    "Building genre hit (70%+)", // 11
    "Interactive-movie genre hit (70%+)", // 12
    "Real-time-strategy genre hit (70%+)", // 13
    "Make a first-person shooter", // 14
    "Visual-novel genre hit (70%+)", // 15
    "Third-person-shooter genre hit (70%+)", // 16
    "Racing genre hit (70%+)", // 17
    "Make a retro-style game", // 18
    "Make an online multiplayer game", // 19
    "Make a free-to-play game", // 20
    "Build an arcade machine", // 21
    "Make a mobile-phone game", // 22
    "Build your own engine", // 23
    "Build your own home console", // 24
    "Build your own handheld console", // 25
    "Make a contract game", // 26
    "Release a game bundle", // 27
    "Publish a budget game", // 28
    "Publish an add-on bundle", // 29
    "Create a spin-off", // 30
    "Create a sequel", // 31
    "Port a game to another platform", // 32
    "Create a remaster", // 33
    "Win a trend-setting award", // 34
    "Win the game-of-the-year award", // 35
    "Win the developer award", // 36
    "Win the publisher award", // 37
    "Win the best-graphics award", // 38
    "Win the best-sound award", // 39
    "Win the worst-game award", // 40
    "Run a hype campaign", // 41
    "Sign an exclusive publisher contract", // 42
    "Reach 100% client reputation", // 43
    "Release a game without a publisher", // 44
    "Reach the year 2050", // 45
    "Publish a game from another company", // 46
    "Max out a publisher relationship", // 47
    "Sell 1 million copies", // 48
    "Sell 10 million copies", // 49
    "Sell 50 million copies", // 50
    "Get an 80%+ rating", // 51
    "Get a 90%+ rating", // 52
    "Get a 100% rating", // 53
    "Reach 1 million fans", // 54
    "", // 55
    "", // 56
    "Max out an IP's popularity", // 57
    "Max out studio reputation", // 58
    "Have an employee at 100% experience", // 59
    "Employ 20 people", // 60
    "Employ 50 people", // 61
    "Employ 100 people", // 62
    "Hold $50 million", // 63
    "Hold $500 million", // 64
    "Hold $1 billion", // 65
    "Sell 10 million of your own consoles", // 66
    "Sell 50 million of your own consoles", // 67
    "Hire a developer legend", // 68
    "Buy an NPC company", // 69
    "Buy 10 NPC companies", // 70
    "Buy 30 NPC companies", // 71
    "Survival genre hit (70%+)", // 72
];

/// Plain-language perk names (our own wording). Slots without a label stay generic.
pub fn perk_label(slot: usize) -> Option<&'static str> {
    match slot {
        0 => Some("CEO: never loses motivation"),
        1 => Some("Star designer: generates hype"),
        2 => Some("Tireless: needs no breaks"),
        3 => Some("Bug-free: never creates bugs"),
        5 => Some("Fast learner"),
        6 => Some("Lucky: more critical successes"),
        7 => Some("Fast mover"),
        8 => Some("Tidy: makes no mess"),
        9 => Some("Never sick"),
        10 => Some("No toilet breaks"),
        14 => Some("Lead-developer bonus"),
        15 => Some("Wider secondary skills"),
        23 => Some("Retro graphics bonus"),
        24 => Some("Porting tech bonus"),
        25 => Some("Sequel gameplay bonus"),
        26 => Some("Fast engine builder"),
        28 => Some("Fast contract worker"),
        29 => Some("Slightly faster on all tasks"),
        _ => None,
    }
}

/// Perk slots that are positive perks (all confirmed in-game). Every other slot below
/// PERK_SLOTS_SHOWN is a negative trait.
pub const POSITIVE_SLOTS: [usize; 18] = [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 14, 15, 23, 24, 25, 26, 28, 29];
/// Slots 0..30 correspond to icons the game shows; slots 30..40 are unused.
pub const PERK_SLOTS_SHOWN: usize = 30;
