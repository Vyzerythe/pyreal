# A world's plugin policy

**Provenance: design.** The plugin interface is this client's own addition, not the original's; every statement here is what a host must do, and the conformance suite pins it.

A world says which kinds of plugin automation it allows in a small document, which the client
honours, tells the player (`/plugin policy`), and which
plugins read (`policy.info()`, and the `session.world_policy` event when it changes). The client cannot enforce anything against a modified client; the server keeps
real enforcement. The policy is what an unmodified client respects and tells the player.

```toml
policy_version = 1
world = "Example World"

[automation]              # per domain: "allow" | "interactive-only" | "deny"
loot = "allow"
buff = "allow"
heal = "interactive-only"
combat = "deny"
nav = "interactive-only"
vendor = "allow"
craft = "allow"
trade = "interactive-only"
social = "deny"
support = "allow"         # beneficial spells cast on other characters: a buffbot
session = "allow"         # a plugin choosing a character, logging in and out
default = "deny"          # a domain the document does not name (deny when absent)

[features]                # the client's own features: "allow" | "deny"
sense = "deny"
default = "allow"         # a feature the document does not name (allow when absent)

[limits]
peers_local = 3           # other clients on the machine a plugin may hear from (0 = none)
pk_automation = false     # automation while the character is a player killer
read_parity = false       # plugins see only what the radar shows

[notes]
text = "Unattended macroing is not allowed; see our rules page."
url = "https://example.org/rules"
```

`support` is beneficial spells cast on another character (a buffbot's buffs, a helper's
protections), apart from `combat`, so a world that forbids unattended fighting can still allow a
buffbot; a heal asked for as one is `heal` (the domains: [permissions.md](permissions.md#gestures-and-automation)).

`allow` lets an action in the domain run with or without a gesture, `interactive-only` only with a
live gesture (see [permissions](permissions.md#gestures-and-automation)), `deny` never; a refused
action's promise fails with `denied_by_world`. A line a plugin sends that runs a recall is
`nav`, and one that runs an allegiance, squelch or friends command `social`, under the same rules
([permissions](permissions.md#gestures-and-automation)). Keys a later version adds are ignored; a
known key of the wrong kind, or an unknown rule, refuses the document, and the client then applies
the policy of a world that publishes none and says why. The host enforces `pk_automation` and
`read_parity` as [automation.md](automation.md) says.

**The client's own features.** The same document says which of the client's own features the
world allows, apart from any plugin. `[features]` names each by its key, `allow` or `deny`, and
`default` covers the ones it leaves out. A feature the world denies is switched off and greyed in
Settings with the world's note, and `/plugin policy` lists it. A document with no `[features]`
table, or none that names `default`, leaves every feature on: a world that wrote only plugin rules
said nothing about the client's. A key the client does not have is kept and ignored. A feature
that acts for the player without a click (sorting loot, walking to a place) also needs its
automation domain.

| key | feature |
|---|---|
| `chat_windows` | Extra chat windows beyond the main one |
| `chat_rules` | Rules that route, colour or hide chat lines by their text |
| `chat_settings` | Chat text size, timestamps and mention highlights |
| `quiet_replies` | The client asking the game and keeping the answer out of chat |
| `multi_select` | Selecting many items to drop, give or move at once |
| `pack_filters` | Filtering packs by item attributes |
| `item_counts` | Counts of chosen items on screen |
| `auto_sort` | Sorting new loot into packs by rules (also `loot`) |
| `tidy_pack` | Joining a pack's part stacks and putting it in order in one click |
| `enlightenment_calculator` | The enlightenment calculator |
| `titles` | The titles window |
| `quest_timers` | Quest timers beyond the game's own |
| `tracker` | Experience, luminance and kills per hour |
| `monsters` | The Journal's Monsters tab: damage, kills and loot by monster, and where each was seen |
| `radar_rings` | Range rings on the radar |
| `radar_styles` | Marker styles on the radar |
| `landscape_radar` | The landscape drawn on the radar |
| `sense` | Finding an object by name beyond the radar |
| `dungeon_map` | The map of the dungeon you are in |
| `nameplates` | Health bars over monsters |
| `travel` | Planning a trip by portals and recalls |
| `walk_to` | Walking to a place on its own (also `nav`) |

**Where it comes from.** A world's server names it in its status ping
([06-status-ping.md](../networking/06-status-ping.md), reply format 2), or the world publishes it
in its world entry (`plugins.policy` or `plugin_policy`); either way inline or as an `https://`
URL. What the server names outranks the entry, which a list may hold an old copy of. The launcher
hands it to the client (`--plugin-policy <file or URL>`).

**A world that publishes none** allows everything: every domain and `session` `allow`, with or
without a gesture, automation while a player killer too, no cap on peers, and every client
feature. A world that wants less publishes a policy.
