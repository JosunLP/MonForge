//! Built-in UI texts of the runtime (concept §12.4).
//!
//! Keys start with `ui.` and use `{name}` placeholders. Projects may
//! override any key or add languages in their `strings.<lang>.json`;
//! languages without built-in texts fall back to English.

use monforge_content::ContentPack;

/// `(key, German, English)`.
pub const UI_TEXTS: &[(&str, &str, &str)] = &[
    // Title and general
    (
        "ui.title.subtitle",
        "Plattform-Prototyp: Kampf, Fang, Speichern",
        "Platform prototype: battle, capture, save",
    ),
    (
        "ui.title.header",
        "{title} - MonForge Runtime-Prototyp ({platform})",
        "{title} - MonForge runtime prototype ({platform})",
    ),
    (
        "ui.title.stats",
        "Siege: {wins}   Gefangen: {captures}   Team: {team}",
        "Wins: {wins}   Caught: {captures}   Team: {team}",
    ),
    (
        "ui.title.resume_battle",
        "Kampf fortsetzen",
        "Resume battle",
    ),
    (
        "ui.title.continue",
        "Abenteuer fortsetzen",
        "Continue adventure",
    ),
    (
        "ui.title.slots",
        "Spielstand (Platz {slot})",
        "Save slot ({slot})",
    ),
    ("ui.slot.prompt", "Spielstand wählen", "Choose a save slot"),
    ("ui.slot.empty", "Platz {slot}: leer", "Slot {slot}: empty"),
    ("ui.slot.copy", "Platz kopieren …", "Copy slot …"),
    ("ui.field.fly_menu", "Fliegen", "Fly"),
    ("ui.field.flash_menu", "Blitz", "Flash"),
    (
        "ui.field.flash",
        "{name} erhellt die Umgebung!",
        "{name} lights up the surroundings!",
    ),
    (
        "ui.field.waterfall_hint",
        "Ein tosender Wasserfall. Vielleicht kann ein Wesen ihn erklimmen.",
        "A roaring waterfall. Perhaps a creature could climb it.",
    ),
    (
        "ui.field.waterfall",
        "{name} überwindet den Wasserfall!",
        "{name} crosses the waterfall!",
    ),
    (
        "ui.field.waterfall_blocked",
        "Hinter dem Wasserfall geht es nicht weiter.",
        "There is no way on behind the waterfall.",
    ),
    ("ui.field.teleport_menu", "Teleport", "Teleport"),
    (
        "ui.field.teleport",
        "{name} bringt dich zum letzten Rastplatz zurück!",
        "{name} takes you back to the last resting place!",
    ),
    ("ui.field.fly_where", "Wohin fliegen?", "Fly where?"),
    ("ui.field.fly", "{name} fliegt los!", "{name} takes off!"),
    ("ui.slot.delete", "Platz löschen …", "Delete slot …"),
    ("ui.slot.target", "Platz {slot}", "Slot {slot}"),
    (
        "ui.slot.copy_to",
        "Wohin soll der aktuelle Spielstand kopiert werden?",
        "Copy the current save to which slot?",
    ),
    (
        "ui.slot.delete_which",
        "Welcher Platz soll gelöscht werden?",
        "Delete which slot?",
    ),
    (
        "ui.slot.overwrite",
        "Platz {slot} ist belegt. Überschreiben?",
        "Slot {slot} is in use. Overwrite it?",
    ),
    (
        "ui.slot.delete_confirm",
        "Platz {slot} wirklich löschen? Das lässt sich nicht rückgängig machen.",
        "Really delete slot {slot}? This cannot be undone.",
    ),
    (
        "ui.slot.copied",
        "Platz {from} wurde nach Platz {slot} kopiert.",
        "Slot {from} was copied to slot {slot}.",
    ),
    (
        "ui.slot.deleted",
        "Platz {slot} wurde gelöscht.",
        "Slot {slot} was deleted.",
    ),
    (
        "ui.slot.damaged",
        "Platz {slot}: beschädigt",
        "Slot {slot}: damaged",
    ),
    (
        "ui.slot.filled",
        "Platz {slot}: {map} · Team {team} (Lv. {level}) · Tag {day}, {hour} Uhr · {money} Münzen",
        "Slot {slot}: {map} · team {team} (Lv. {level}) · day {day}, {hour}:00 · {money} coins",
    ),
    ("ui.title.new", "Neues Abenteuer", "New adventure"),
    ("ui.title.lab_wild", "Kampflabor: Wild", "Battle lab: wild"),
    (
        "ui.title.lab_double",
        "Kampflabor: Doppel",
        "Battle lab: double",
    ),
    ("ui.title.rest", "Rasten (Team heilen)", "Rest (heal team)"),
    (
        "ui.title.language",
        "Sprache / Language: {language}",
        "Language / Sprache: {language}",
    ),
    (
        "ui.title.music_volume",
        "Musik: {percent} %",
        "Music: {percent}%",
    ),
    (
        "ui.title.effects_volume",
        "Effekte: {percent} %",
        "Effects: {percent}%",
    ),
    (
        "ui.field.rock",
        "Ein rissiger Felsen. Eine Kreatur könnte ihn zertrümmern.",
        "A cracked rock. A creature could smash it.",
    ),
    (
        "ui.field.smash",
        "{name} zertrümmert den Felsen!",
        "{name} smashed the rock!",
    ),
    (
        "ui.field.shake",
        "Ein Baum. Vielleicht versteckt sich darin eine Kreatur.",
        "A tree. A creature might be hiding in it.",
    ),
    (
        "ui.field.headbutt",
        "{name} rammt den Baum!",
        "{name} headbutted the tree!",
    ),
    (
        "ui.field.nothing",
        "Es passiert nichts.",
        "Nothing happened.",
    ),
    ("ui.player", "Spieler", "Player"),
    ("ui.back", "Zurück", "Back"),
    ("ui.next", "Weiter", "Next"),
    ("ui.busy", "...", "..."),
    ("ui.hp", "{hp}/{max} KP", "{hp}/{max} HP"),
    ("ui.level", "Lv{level}", "Lv{level}"),
    ("ui.money", "{amount} M", "{amount} M"),
    ("ui.invalid_choice", "Ungültige Auswahl.", "Invalid choice."),
    (
        "ui.save_failed",
        "Speichern fehlgeschlagen: {error}",
        "Saving failed: {error}",
    ),
    ("ui.saved", "Spielstand gespeichert.", "Game saved."),
    (
        "ui.team_healed",
        "Dein Team hat sich vollständig erholt.",
        "Your team is fully healed.",
    ),
    // Battle setup and menus
    (
        "ui.battle.challenge",
        "{name} fordert dich heraus!",
        "{name} challenges you!",
    ),
    (
        "ui.battle.wild_appears",
        "Ein wildes Wesen erscheint!",
        "A wild creature appears!",
    ),
    (
        "ui.battle.wild_appears_named",
        "Ein wildes {name} (Lv{level}) erscheint!",
        "A wild {name} (Lv{level}) appears!",
    ),
    (
        "ui.battle.cannot_start",
        "Kampf konnte nicht starten: {error}",
        "The battle could not start: {error}",
    ),
    (
        "ui.battle.invalid_action",
        "Ungültige Aktion: {error}",
        "Invalid action: {error}",
    ),
    (
        "ui.battle.what_will",
        "Was soll {name} tun?",
        "What will {name} do?",
    ),
    (
        "ui.battle.bag_for",
        "Tasche - für {name}",
        "Bag - for {name}",
    ),
    (
        "ui.battle.switch_for",
        "Wen statt {name} einwechseln?",
        "Switch {name} for whom?",
    ),
    (
        "ui.battle.pivot_to",
        "Wer kommt nach dem Angriff für {name}?",
        "Who comes in for {name} after the attack?",
    ),
    (
        "ui.battle.replace",
        "Wer ersetzt {name}?",
        "Who replaces {name}?",
    ),
    ("ui.battle.target", "Welches Ziel?", "Which target?"),
    ("ui.battle.partner", "Partner {name}", "Partner {name}"),
    ("ui.battle.foe", "Gegn. {name}", "Foe {name}"),
    (
        "ui.battle.resumed",
        "Kampf in Runde {turn} fortgesetzt.",
        "Battle resumed in turn {turn}.",
    ),
    ("ui.menu.bag", "Tasche", "Bag"),
    ("ui.menu.team", "Team", "Team"),
    ("ui.menu.run", "Flucht", "Run"),
    ("ui.menu.struggle", "Verzweifeln", "Struggle"),
    ("ui.menu.register", "Register", "Register"),
    ("ui.toss.menu", "Wegwerfen", "Toss"),
    ("ui.bag.arrange", "Ordnen", "Arrange"),
    (
        "ui.bag.arrange_prompt",
        "Welches Item soll eine Stelle nach oben?",
        "Move which item up one place?",
    ),
    ("ui.bag.sort_name", "Nach Name sortieren", "Sort by name"),
    (
        "ui.use.friendlier",
        "{name} schaut dich zufrieden an.",
        "{name} looks at you contentedly.",
    ),
    (
        "ui.use.less_friendly",
        "{name} verzieht das Gesicht.",
        "{name} pulls a face.",
    ),
    (
        "ui.toss.prompt",
        "Was soll weggeworfen werden?",
        "What should be thrown away?",
    ),
    (
        "ui.toss.how_many",
        "{item} (x{count}): wie viele wegwerfen?",
        "{item} (x{count}): toss how many?",
    ),
    ("ui.toss.amount", "{count} Stück", "{count}"),
    (
        "ui.toss.done",
        "{count}x {item} weggeworfen.",
        "Threw away {count}x {item}.",
    ),
    (
        "ui.register.title",
        "Kreaturenregister - gesehen: {seen}, gefangen: {caught} von {total}",
        "Creature register - seen: {seen}, caught: {caught} of {total}",
    ),
    (
        "ui.register.caught_line",
        "Nr. {number} {name} (gefangen)",
        "No. {number} {name} (caught)",
    ),
    (
        "ui.register.seen_line",
        "Nr. {number} {name}",
        "No. {number} {name}",
    ),
    (
        "ui.register.unknown_line",
        "Nr. {number} ???",
        "No. {number} ???",
    ),
    (
        "ui.register.detail_caught",
        "{name} - Typ {types} - gefangen",
        "{name} - type {types} - caught",
    ),
    (
        "ui.register.detail_seen",
        "{name} - Typ {types} - nur gesehen",
        "{name} - type {types} - seen only",
    ),
    ("ui.type.normal", "Normal", "Normal"),
    ("ui.type.fire", "Feuer", "Fire"),
    ("ui.type.water", "Wasser", "Water"),
    ("ui.type.electric", "Blitz", "Electric"),
    ("ui.type.grass", "Pflanze", "Grass"),
    ("ui.type.ice", "Eis", "Ice"),
    ("ui.type.fighting", "Kampf", "Fighting"),
    ("ui.type.poison", "Gift", "Poison"),
    ("ui.type.ground", "Boden", "Ground"),
    ("ui.type.flying", "Flug", "Flying"),
    ("ui.type.psychic", "Psyche", "Psychic"),
    ("ui.type.bug", "Insekt", "Bug"),
    ("ui.type.rock", "Fels", "Rock"),
    ("ui.type.ghost", "Geist", "Ghost"),
    ("ui.type.dragon", "Drache", "Dragon"),
    ("ui.type.dark", "Finsternis", "Dark"),
    ("ui.type.steel", "Stahl", "Steel"),
    ("ui.type.fairy", "Fee", "Fairy"),
    // Battle results
    (
        "ui.result.won_reward",
        "Gewonnen! +{reward} Münzen",
        "You won! +{reward} coins",
    ),
    ("ui.result.won", "Gewonnen!", "You won!"),
    (
        "ui.result.caught_team",
        "{name} wurde ins Team aufgenommen.",
        "{name} joined your team.",
    ),
    (
        "ui.result.caught_box",
        "{name} wurde in Box {box} geschickt.",
        "{name} was sent to box {box}.",
    ),
    ("ui.result.fled", "Du bist entkommen.", "You got away."),
    (
        "ui.result.foe_fled",
        "Der Gegner hat das Weite gesucht.",
        "The opponent got away.",
    ),
    (
        "ui.ev.end_foe_fled",
        "Der Gegner ist geflohen.",
        "The opponent fled.",
    ),
    (
        "ui.ev.seeded",
        "{who} wurde bepflanzt!",
        "{who} was seeded!",
    ),
    (
        "ui.ev.seed_drain",
        "Der Samen entzieht {who} Energie.",
        "{who}'s health is sapped by the seed.",
    ),
    (
        "ui.ev.trapped",
        "{who} wird von {other} festgehalten!",
        "{who} is trapped by {other}!",
    ),
    (
        "ui.ev.trap_damage",
        "{who} leidet unter der Umklammerung.",
        "{who} is hurt by the trap.",
    ),
    (
        "ui.ev.trap_end",
        "{who} ist wieder frei.",
        "{who} broke free.",
    ),
    (
        "ui.ev.disabled",
        "{move} von {who} wurde blockiert!",
        "{who}'s {move} was disabled!",
    ),
    (
        "ui.ev.disable_end",
        "{who} kann die blockierte Attacke wieder einsetzen.",
        "{who}'s move is no longer disabled.",
    ),
    (
        "ui.ev.taunted",
        "{who} lässt sich provozieren!",
        "{who} fell for the taunt!",
    ),
    (
        "ui.ev.taunt_end",
        "{who} hat sich wieder beruhigt.",
        "{who} shook off the taunt.",
    ),
    (
        "ui.ev.tormented",
        "{who} wird gequält!",
        "{who} is being tormented!",
    ),
    (
        "ui.ev.blocked_disabled",
        "{move} von {who} ist blockiert!",
        "{who}'s {move} is disabled!",
    ),
    (
        "ui.ev.blocked_taunted",
        "{who} kann {move} wegen der Provokation nicht einsetzen!",
        "{who} can't use {move} after the taunt!",
    ),
    (
        "ui.ev.escape_blocked",
        "{who} kann nicht mehr fliehen!",
        "{who} can no longer escape!",
    ),
    (
        "ui.ev.imprisoned",
        "{who} versiegelt die Attacken, die es kennt!",
        "{who} sealed the moves it knows!",
    ),
    (
        "ui.ev.pivoted",
        "{who} kehrt zu seinem Trainer zurück!",
        "{who} went back to its trainer!",
    ),
    (
        "ui.ev.rooted",
        "{who} schlägt Wurzeln!",
        "{who} planted its roots!",
    ),
    (
        "ui.ev.shifted_to_center",
        "{who} rückt in die Mitte!",
        "{who} moved to the center!",
    ),
    (
        "ui.ev.focused",
        "{who} konzentriert sich!",
        "{who} is getting pumped!",
    ),
    (
        "ui.ev.charging",
        "{who} sammelt Kraft für {move}!",
        "{who} is charging up {move}!",
    ),
    (
        "ui.ev.root_heal",
        "{who} nimmt über seine Wurzeln Nährstoffe auf.",
        "{who} absorbed nutrients with its roots!",
    ),
    (
        "ui.ev.blocked_imprisoned",
        "{who} kann das versiegelte {move} nicht einsetzen!",
        "{who} can't use the sealed {move}!",
    ),
    (
        "ui.ev.blocked_tormented",
        "{who} kann {move} nicht zweimal hintereinander einsetzen!",
        "{who} can't use {move} twice in a row!",
    ),
    (
        "ui.ev.cursed",
        "{who} opfert KP und verflucht {other}!",
        "{who} cut its own HP and laid a curse on {other}!",
    ),
    (
        "ui.ev.curse_damage",
        "{who} leidet unter dem Fluch.",
        "{who} is afflicted by the curse.",
    ),
    (
        "ui.ev.forced_out",
        "{who} wurde vom Feld gedrängt!",
        "{who} was blown away!",
    ),
    (
        "ui.ev.anchored",
        "{who} hat sich festgesaugt und bleibt im Kampf!",
        "{who} anchored itself and stays in battle!",
    ),
    (
        "ui.ev.item_held_fast",
        "{who} hält sein Item eisern fest!",
        "{who} holds on tight to its item!",
    ),
    (
        "ui.ev.stat_drop_prevented",
        "Die Werte von {who} lassen sich nicht senken!",
        "{who}'s stats cannot be lowered!",
    ),
    (
        "ui.result.lost",
        "Dein Team wurde besiegt...",
        "Your team was defeated...",
    ),
    (
        "ui.result.evolved",
        "{before} hat sich zu {after} entwickelt!",
        "{before} evolved into {after}!",
    ),
    (
        "ui.result.spawned",
        "{name} hat sich dem Team angeschlossen!",
        "{name} joined the team!",
    ),
    ("ui.result.continue", "Weiter", "Continue"),
    (
        "ui.use.learned",
        "{name} hat {move} gelernt!",
        "{name} learned {move}!",
    ),
    (
        "ui.use.cannot_learn",
        "Diese Attacke kann nicht erlernt werden.",
        "This move cannot be learned.",
    ),
    (
        "ui.use.moves_full",
        "Es sind schon vier Attacken bekannt.",
        "Four moves are already known.",
    ),
    (
        "ui.learn.forget_which",
        "{name} möchte {move} lernen, kennt aber schon vier Attacken. Welche soll vergessen werden?",
        "{name} wants to learn {move} but already knows four moves. Which one should be forgotten?",
    ),
    ("ui.learn.skip", "{move} nicht lernen", "Don't learn {move}"),
    (
        "ui.tutor.who",
        "Wem soll ich eine Attacke beibringen?",
        "Who should I teach a move?",
    ),
    (
        "ui.tutor.remind_who",
        "Wer soll sich an eine Attacke erinnern?",
        "Who should remember a move?",
    ),
    (
        "ui.tutor.which",
        "Welche Attacke soll {name} lernen?  Münzen: {money}",
        "Which move should {name} learn?  Coins: {money}",
    ),
    (
        "ui.tutor.move_line",
        "{move}  {price} M",
        "{move}  {price} M",
    ),
    (
        "ui.tutor.cost_line",
        "{move}  (1 {item})",
        "{move}  (1 {item})",
    ),
    (
        "ui.learn.replaced",
        "{name} hat {old} vergessen und {move} gelernt!",
        "{name} forgot {old} and learned {move}!",
    ),
    (
        "ui.learn.skipped",
        "{name} hat {move} nicht gelernt.",
        "{name} did not learn {move}.",
    ),
    // Battle events
    ("ui.ev.switched_in", "{who} erscheint!", "{who} appears!"),
    (
        "ui.ev.move_used",
        "{who} setzt {move} ein!",
        "{who} used {move}!",
    ),
    (
        "ui.ev.struggled",
        "{who} wehrt sich verzweifelt!",
        "{who} struggles!",
    ),
    ("ui.ev.failed", "Es schlägt fehl!", "But it failed!"),
    ("ui.ev.missed", "{who} verfehlt das Ziel.", "{who} missed."),
    (
        "ui.ev.no_effect",
        "Keine Wirkung auf {who}...",
        "It doesn't affect {who}...",
    ),
    (
        "ui.ev.ability",
        "[{ability} von {who}]",
        "[{who}'s {ability}]",
    ),
    (
        "ui.ev.held_item",
        "{who} nutzt {item}.",
        "{who} used its {item}.",
    ),
    ("ui.ev.critical", "Volltreffer!", "A critical hit!"),
    (
        "ui.ev.super_effective",
        "Sehr effektiv!",
        "It's super effective!",
    ),
    (
        "ui.ev.not_very_effective",
        "Nicht sehr effektiv...",
        "It's not very effective...",
    ),
    ("ui.ev.damage_note", "{who} - {notes}", "{who} - {notes}"),
    (
        "ui.ev.endured",
        "{who} hält durch!",
        "{who} endured the hit!",
    ),
    (
        "ui.ev.healed",
        "{who} erholt sich (+{amount} KP).",
        "{who} restored {amount} HP.",
    ),
    (
        "ui.ev.recoil",
        "{who} erleidet Rückstoß.",
        "{who} is hit with recoil.",
    ),
    (
        "ui.ev.status",
        "{who} ist jetzt {status}.",
        "{who} is now {status}.",
    ),
    (
        "ui.ev.cured",
        "{who} ist wieder fit.",
        "{who} is healthy again.",
    ),
    (
        "ui.ev.status_failed",
        "Bei {who} wirkt das nicht.",
        "It doesn't work on {who}.",
    ),
    (
        "ui.ev.stat_up",
        "{who}: {stat} steigt.",
        "{who}'s {stat} rose.",
    ),
    (
        "ui.ev.stat_down",
        "{who}: {stat} sinkt.",
        "{who}'s {stat} fell.",
    ),
    (
        "ui.ev.stat_limit",
        "{who}: {stat} verändert sich nicht weiter.",
        "{who}'s {stat} won't go any further.",
    ),
    ("ui.ev.asleep", "{who} schläft.", "{who} is fast asleep."),
    ("ui.ev.woke", "{who} wacht auf!", "{who} woke up!"),
    (
        "ui.ev.frozen",
        "{who} ist eingefroren.",
        "{who} is frozen solid.",
    ),
    ("ui.ev.thawed", "{who} ist aufgetaut.", "{who} thawed out."),
    (
        "ui.ev.paralyzed",
        "{who} ist paralysiert!",
        "{who} is paralyzed! It can't move!",
    ),
    (
        "ui.ev.confused",
        "{who} wurde verwirrt!",
        "{who} became confused!",
    ),
    (
        "ui.ev.is_confused",
        "{who} ist verwirrt!",
        "{who} is confused!",
    ),
    (
        "ui.ev.confusion_end",
        "{who} ist nicht mehr verwirrt!",
        "{who} snapped out of its confusion!",
    ),
    (
        "ui.ev.hurt_itself",
        "{who} hat sich vor Verwirrung selbst verletzt!",
        "{who} hurt itself in its confusion!",
    ),
    (
        "ui.ev.attracted",
        "{who} hat sich in {other} verliebt!",
        "{who} fell in love with {other}!",
    ),
    (
        "ui.ev.in_love",
        "{who} ist in {other} verliebt und greift nicht an!",
        "{who} is in love with {other} and cannot attack!",
    ),
    (
        "ui.ev.ability_suppressed",
        "Die Fähigkeit von {who} wirkt nicht mehr!",
        "{who}'s ability was suppressed!",
    ),
    (
        "ui.ev.abilities_swapped",
        "{who} tauscht die Fähigkeit mit {other}.",
        "{who} swapped abilities with {other}.",
    ),
    (
        "ui.ev.ability_changed",
        "{who} hat jetzt die Fähigkeit {ability}!",
        "{who} acquired {ability}!",
    ),
    (
        "ui.ev.knocked_off",
        "{who} hat {item} verloren!",
        "{who} lost its {item}!",
    ),
    (
        "ui.ev.stole_item",
        "{who} hat {other} {item} abgenommen!",
        "{who} stole {item} from {other}!",
    ),
    (
        "ui.ev.swapped_items",
        "{who} tauscht die Items mit {other}.",
        "{who} swapped items with {other}.",
    ),
    (
        "ui.ev.screen_up",
        "{screen} wirkt nun bei {side}.",
        "{screen} now covers {side}.",
    ),
    (
        "ui.ev.screen_down",
        "{screen} von {side} lässt nach.",
        "{side}'s {screen} wore off.",
    ),
    (
        "ui.ev.hazard_set",
        "{hazard} liegen nun bei {side}.",
        "{hazard} now surround {side}.",
    ),
    (
        "ui.ev.hazard_damage",
        "{who} wird von {hazard} verletzt.",
        "{who} is hurt by the {hazard}.",
    ),
    ("ui.screen.reflect", "Panzerwand", "Armor Wall"),
    ("ui.screen.light_screen", "Glanzwand", "Glow Wall"),
    ("ui.screen.mist", "Dunstschleier", "Haze Veil"),
    ("ui.screen.tailwind", "Rückenbrise", "Back Breeze"),
    (
        "ui.ev.mist_protected",
        "Der Dunstschleier schützt {who}!",
        "{who} is protected by the haze veil!",
    ),
    ("ui.hazard.spikes", "Stachelfallen", "Spike Traps"),
    (
        "ui.hazard.stealth_rock",
        "Schwebesplitter",
        "Floating Shards",
    ),
    ("ui.hazard.toxic_spikes", "Giftdornen", "Venom Thorns"),
    (
        "ui.ev.hazard_cleared",
        "Die {hazard} bei {side} sind verschwunden!",
        "The {hazard} around {side} are gone!",
    ),
    (
        "ui.ev.seed_cleared",
        "{who} hat sich vom Samen befreit!",
        "{who} shook off the seed!",
    ),
    ("ui.side.own", "dein Team", "your team"),
    ("ui.side.foe", "das gegnerische Team", "the opposing team"),
    (
        "ui.ev.love_end",
        "{who} ist nicht mehr verliebt.",
        "{who} got over its infatuation.",
    ),
    (
        "ui.ev.flinched",
        "{who} schreckt zurück.",
        "{who} flinched.",
    ),
    (
        "ui.ev.residual",
        "{who} leidet unter {status}.",
        "{who} is hurt by {status}.",
    ),
    (
        "ui.ev.weather_start",
        "{weather} setzt ein.",
        "{weather} begins.",
    ),
    (
        "ui.ev.weather_end",
        "{weather} lässt nach.",
        "The {weather} stopped.",
    ),
    (
        "ui.ev.weather_damage",
        "{who} wird vom {weather} getroffen.",
        "{who} is buffeted by the {weather}.",
    ),
    (
        "ui.ev.item_used",
        "Du setzt {item} ein.",
        "You used {item}.",
    ),
    (
        "ui.ev.pp_restored",
        "AP wurden aufgefüllt.",
        "PP was restored.",
    ),
    (
        "ui.ev.revived",
        "Ein Teammitglied ist wieder kampfbereit!",
        "A team member was revived!",
    ),
    (
        "ui.ev.critical_capture",
        "Kritischer Fang!",
        "Critical capture!",
    ),
    ("ui.ev.caught", "Gefangen!", "Gotcha!"),
    (
        "ui.ev.broke_free",
        "{shakes}x gewackelt... und befreit!",
        "Shook {shakes}x... and broke free!",
    ),
    ("ui.ev.fainted", "{who} ist kampfunfähig!", "{who} fainted!"),
    (
        "ui.ev.level_up",
        "Level {level} erreicht!",
        "Reached level {level}!",
    ),
    ("ui.ev.move_learned", "{move} erlernt!", "Learned {move}!"),
    (
        "ui.ev.flee_failed",
        "Flucht misslungen!",
        "Couldn't get away!",
    ),
    ("ui.ev.end_won", "Du hast gewonnen!", "You won!"),
    ("ui.ev.end_lost", "Du hast verloren...", "You lost..."),
    (
        "ui.ev.end_fled",
        "Erfolgreich geflohen.",
        "Got away safely.",
    ),
    (
        "ui.ev.end_caught",
        "Das Wesen wurde gefangen.",
        "The creature was caught.",
    ),
    // Stats, statuses, weather, pockets
    ("ui.stat.attack", "Angriff", "Attack"),
    ("ui.stat.defense", "Verteidigung", "Defense"),
    ("ui.stat.sp_attack", "Spezial-Angriff", "Sp. Atk"),
    ("ui.stat.sp_defense", "Spezial-Verteidigung", "Sp. Def"),
    ("ui.stat.speed", "Initiative", "Speed"),
    ("ui.stat.accuracy", "Genauigkeit", "accuracy"),
    ("ui.stat.evasion", "Ausweichen", "evasiveness"),
    ("ui.status.burn", "VER", "BRN"),
    ("ui.status.freeze", "GEF", "FRZ"),
    ("ui.status.paralysis", "PAR", "PAR"),
    ("ui.status.poison", "GIF", "PSN"),
    ("ui.status.bad_poison", "GIF+", "TOX"),
    ("ui.status.sleep", "SLF", "SLP"),
    ("ui.weather.rain", "Regen", "rain"),
    ("ui.weather.sun", "Sonne", "harsh sunlight"),
    ("ui.weather.sandstorm", "Sandsturm", "sandstorm"),
    ("ui.weather.hail", "Hagel", "hail"),
    ("ui.pocket.medicine", "Medizin", "Medicine"),
    ("ui.pocket.ball", "Bälle", "Balls"),
    ("ui.pocket.battle", "Kampf", "Battle"),
    ("ui.pocket.held", "Tragen", "Held"),
    ("ui.pocket.berry", "Beeren", "Berries"),
    ("ui.pocket.key", "Basis", "Key"),
    ("ui.pocket.other", "Sonstiges", "Other"),
    // Items, party, shop
    (
        "ui.use.healed",
        "{name} erholt sich um {amount} KP.",
        "{name} recovered {amount} HP.",
    ),
    (
        "ui.use.cured",
        "{name} ist nicht mehr {status}.",
        "{name} is no longer {status}.",
    ),
    (
        "ui.use.revived",
        "{name} ist wieder kampfbereit ({hp} KP).",
        "{name} was revived ({hp} HP).",
    ),
    (
        "ui.use.pp",
        "Die AP von {name} wurden aufgefüllt.",
        "{name}'s PP was restored.",
    ),
    (
        "ui.use.no_effect",
        "Das hätte keine Wirkung.",
        "It won't have any effect.",
    ),
    (
        "ui.use.not_usable",
        "Das kann hier nicht benutzt werden.",
        "That can't be used here.",
    ),
    (
        "ui.use.missing",
        "Dieses Item fehlt.",
        "You don't have that item.",
    ),
    (
        "ui.shop.no_money",
        "Dafür reichen deine Münzen nicht.",
        "You don't have enough coins.",
    ),
    (
        "ui.shop.bag_full",
        "Davon kannst du nicht mehr tragen.",
        "You can't carry any more of those.",
    ),
    (
        "ui.shop.not_tradable",
        "Das kann nicht gehandelt werden.",
        "That can't be traded.",
    ),
    (
        "ui.party.full",
        "Das Team ist voll (max. 6).",
        "Your team is full (max. 6).",
    ),
    ("ui.party.box_full", "Die Box ist voll.", "The box is full."),
    (
        "ui.party.last_healthy",
        "Mindestens ein kampffähiges Wesen muss im Team bleiben.",
        "At least one creature able to battle must stay in your team.",
    ),
    // Overworld
    (
        "ui.world.new",
        "Ein neues Abenteuer beginnt.",
        "A new adventure begins.",
    ),
    (
        "ui.world.status",
        "{map}   Team: {team}   Münzen: {money}",
        "{map}   Team: {team}   Coins: {money}",
    ),
    ("ui.world.talk", "Sprechen / Untersuchen", "Talk / Examine"),
    ("ui.world.save", "Speichern", "Save"),
    ("ui.world.to_title", "Zum Titel", "Title screen"),
    ("ui.world.team", "Dein Team", "Your team"),
    ("ui.world.box", "Box ({count})", "Box ({count})"),
    ("ui.world.lead", "An die Spitze", "Make lead"),
    ("ui.world.deposit", "In die Box", "Send to box"),
    (
        "ui.world.box_empty",
        "Die Box ist leer.",
        "The box is empty.",
    ),
    (
        "ui.world.withdraw_who",
        "Wen ins Team holen?",
        "Who should join the team?",
    ),
    (
        "ui.world.bag_empty",
        "Die Tasche ist leer.",
        "Your bag is empty.",
    ),
    (
        "ui.world.bag",
        "Tasche - {money} Münzen",
        "Bag - {money} coins",
    ),
    (
        "ui.world.item_for",
        "{item} x{count} - für wen?",
        "{item} x{count} - on whom?",
    ),
    (
        "ui.world.order_changed",
        "Neue Reihenfolge im Team.",
        "The team order changed.",
    ),
    (
        "ui.world.deposited",
        "In die Box geschickt.",
        "Sent to the box.",
    ),
    (
        "ui.world.withdrawn",
        "Ins Team geholt.",
        "Added to the team.",
    ),
    (
        "ui.world.encounter_failed",
        "Begegnung fehlgeschlagen: {error}",
        "Encounter failed: {error}",
    ),
    (
        "ui.world.script_error",
        "Skriptfehler: {error}",
        "Script error: {error}",
    ),
    (
        "ui.world.got_items",
        "Du erhältst {count}x {item}.",
        "You received {count}x {item}.",
    ),
    (
        "ui.world.got_item",
        "Du erhältst {item}.",
        "You received {item}.",
    ),
    (
        "ui.world.joined",
        "{name} schließt sich deinem Team an!",
        "{name} joined your team!",
    ),
    (
        "ui.world.got_money",
        "Du erhältst {amount} Münzen.",
        "You received {amount} coins.",
    ),
    (
        "ui.world.no_fighter",
        "Du hast kein kampffähiges Wesen dabei.",
        "You have no creature able to battle.",
    ),
    (
        "ui.world.blackout",
        "Du eilst zum letzten Rastplatz. Dein Team erholt sich.",
        "You hurry back to the last resting place. Your team recovers.",
    ),
    (
        "ui.shop.buy_line",
        "{item}  {price} M  (hast {owned})",
        "{item}  {price} M  (own {owned})",
    ),
    ("ui.shop.sell", "Verkaufen", "Sell"),
    (
        "ui.shop.amount_prompt",
        "{item}: wie viele?  Münzen: {money}",
        "{item}: how many?  Coins: {money}",
    ),
    (
        "ui.shop.amount_line",
        "{count}×  {total} M",
        "{count}×  {total} M",
    ),
    (
        "ui.shop.amount_max",
        "Alle: {count}×  {total} M",
        "All: {count}×  {total} M",
    ),
    ("ui.shop.done", "Fertig", "Done"),
    (
        "ui.field.repel",
        "{item} wirkt für {steps} Schritte.",
        "{item} works for {steps} steps.",
    ),
    (
        "ui.field.repel_end",
        "Die Schutzwirkung ist verflogen.",
        "The repel wore off.",
    ),
    (
        "ui.field.repel_again",
        "Noch einmal {item} benutzen? (noch {count})",
        "Use another {item}? ({count} left)",
    ),
    ("ui.yes", "Ja", "Yes"),
    ("ui.no", "Nein", "No"),
    (
        "ui.field.no_water",
        "Hier ist kein Wasser zum Angeln.",
        "There is no water to fish in here.",
    ),
    (
        "ui.field.bite",
        "Etwas hat angebissen!",
        "Something is biting!",
    ),
    ("ui.field.no_bite", "Nichts beißt an.", "Not even a nibble."),
    (
        "ui.field.water",
        "Das Wasser ist tief. Ein Wesen könnte darauf surfen.",
        "The water is deep. A creature could surf on it.",
    ),
    (
        "ui.field.tree",
        "Ein kleiner Baum. Ein Wesen könnte ihn zerschneiden.",
        "A small tree. A creature could cut it down.",
    ),
    (
        "ui.field.locked",
        "{name} könnte hier helfen, doch dafür fehlt dir noch die Erlaubnis.",
        "{name} could help here, but you are not allowed to use that yet.",
    ),
    (
        "ui.field.cut",
        "{name} zerschneidet den Baum!",
        "{name} cut the tree down!",
    ),
    (
        "ui.field.boulder",
        "Ein schwerer Felsen. Ein starkes Wesen könnte ihn schieben.",
        "A heavy boulder. A strong creature could push it.",
    ),
    (
        "ui.field.strength",
        "{name} kann jetzt Felsen schieben!",
        "{name} can now push boulders!",
    ),
    (
        "ui.field.bike_on",
        "Du steigst aufs Fahrrad.",
        "You got on the bike.",
    ),
    (
        "ui.field.bike_off",
        "Du steigst vom Fahrrad.",
        "You got off the bike.",
    ),
    (
        "ui.field.no_bike",
        "Hier kannst du nicht Fahrrad fahren.",
        "You cannot ride a bike here.",
    ),
    (
        "ui.field.surf",
        "{name} surft los!",
        "{name} starts to surf!",
    ),
    ("ui.name.rename", "Spitzname", "Nickname"),
    ("ui.name.erase", "Löschen", "Delete"),
    ("ui.name.done", "Fertig", "Done"),
    ("ui.name.space", "Leerzeichen", "Space"),
    (
        "ui.name.prompt",
        "Name: {name}  ({len}/{max})",
        "Name: {name}  ({len}/{max})",
    ),
    (
        "ui.name.named",
        "Es heißt jetzt {name}.",
        "It is now called {name}.",
    ),
    ("ui.box.release", "Freilassen …", "Release …"),
    (
        "ui.box.release_who",
        "Wen möchtest du freilassen?",
        "Release whom?",
    ),
    (
        "ui.box.release_confirm",
        "{who} wirklich freilassen? Das lässt sich nicht rückgängig machen.",
        "Really release {who}? This cannot be undone.",
    ),
    ("ui.box.release_yes", "Ja, freilassen", "Yes, release"),
    (
        "ui.box.released",
        "{who} wurde freigelassen. Mach's gut!",
        "{who} was released. Farewell!",
    ),
    (
        "ui.party.bag_full",
        "In der Tasche ist kein Platz für das getragene Item.",
        "The bag has no room for the held item.",
    ),
    (
        "ui.box.title",
        "{number} ({count}/{size}).",
        "{number} ({count}/{size}).",
    ),
    ("ui.box.default_name", "Box {number}", "Box {number}"),
    ("ui.box.rename", "Box umbenennen", "Rename box"),
    (
        "ui.box.renamed",
        "Die Box heißt jetzt {name}.",
        "The box is now called {name}.",
    ),
    ("ui.box.next", "Nächste Box", "Next box"),
    ("ui.box.prev", "Vorige Box", "Previous box"),
    (
        "ui.box.all_full",
        "Alle Boxen sind voll. {name} wurde freigelassen.",
        "All boxes are full. {name} was released.",
    ),
    ("ui.hold.give", "Item geben", "Give item"),
    ("ui.hold.take", "Item nehmen", "Take item"),
    ("ui.hold.holds", "trägt: {item}", "holds: {item}"),
    ("ui.hold.nothing", "nichts", "nothing"),
    (
        "ui.hold.give_what",
        "Was soll {name} tragen?",
        "What should {name} hold?",
    ),
    (
        "ui.hold.given",
        "{name} trägt jetzt {item}.",
        "{name} is now holding {item}.",
    ),
    (
        "ui.hold.taken",
        "{item} kommt zurück in die Tasche.",
        "{item} went back into the bag.",
    ),
    (
        "ui.hold.cannot",
        "Das kann nicht getragen werden.",
        "That cannot be held.",
    ),
    (
        "ui.daycare.prompt",
        "Pension ({count}/2 Gäste). Was möchtest du tun?",
        "Daycare ({count}/2 guests). What would you like to do?",
    ),
    (
        "ui.daycare.compat_none",
        "Die beiden scheinen sich nicht zu beachten.",
        "The two prefer to play with others.",
    ),
    (
        "ui.daycare.compat_low",
        "Die beiden kommen nicht besonders gut miteinander aus.",
        "The two don't seem to like each other much.",
    ),
    (
        "ui.daycare.compat_mid",
        "Die beiden scheinen sich gut zu verstehen.",
        "The two seem to get along.",
    ),
    (
        "ui.daycare.compat_high",
        "Die beiden sind ein Herz und eine Seele.",
        "The two seem to get along very well.",
    ),
    (
        "ui.daycare.take_line",
        "Abholen: {member}  ({fee} Münzen)",
        "Take back: {member}  ({fee} coins)",
    ),
    ("ui.daycare.egg", "Ei abholen", "Collect the egg"),
    ("ui.daycare.leave", "Wesen abgeben", "Leave a creature"),
    (
        "ui.daycare.leave_who",
        "Wen möchtest du abgeben?",
        "Who should stay here?",
    ),
    (
        "ui.daycare.left",
        "{name} bleibt in der Pension.",
        "{name} stays at the daycare.",
    ),
    (
        "ui.daycare.took",
        "{name} ist zurück im Team. ({fee} Münzen)",
        "{name} rejoined the team. ({fee} coins)",
    ),
    (
        "ui.daycare.full",
        "Die Pension ist voll.",
        "The daycare is full.",
    ),
    (
        "ui.daycare.egg_found",
        "In der Pension wurde ein Ei gefunden!",
        "An egg was found at the daycare!",
    ),
    (
        "ui.daycare.got_egg",
        "Du hast ein Ei erhalten.",
        "You received an egg.",
    ),
    (
        "ui.daycare.egg_line",
        "Ei (noch {steps} Schritte)",
        "Egg ({steps} steps to go)",
    ),
    (
        "ui.daycare.hatched",
        "Aus dem Ei ist {name} geschlüpft!",
        "{name} hatched from the egg!",
    ),
    (
        "ui.shop.prompt",
        "Was darf es sein?  Münzen: {money}",
        "What would you like?  Coins: {money}",
    ),
    (
        "ui.shop.sell_line",
        "{item} x{count}  für {price} M",
        "{item} x{count}  for {price} M",
    ),
    (
        "ui.shop.nothing_to_sell",
        "Du hast nichts, was ich kaufen würde.",
        "You have nothing I'd buy.",
    ),
    (
        "ui.shop.sell_prompt",
        "Was verkaufst du?  Münzen: {money}",
        "What will you sell?  Coins: {money}",
    ),
    (
        "ui.shop.bought",
        "{count}× {item} gekauft (-{cost} M).",
        "Bought {count}× {item} (-{cost} M).",
    ),
    (
        "ui.shop.sold",
        "{count}× {item} verkauft (+{earned} M).",
        "Sold {count}× {item} (+{earned} M).",
    ),
];

/// Adds the built-in UI texts to every language of `pack` (and German and
/// English), without overriding texts the project defines itself.
pub fn install(pack: &mut ContentPack) {
    for lang in ["de", "en"] {
        pack.strings.entry(lang.to_string()).or_default();
    }
    for (lang, table) in &mut pack.strings {
        for (key, de, en) in UI_TEXTS {
            let text = if lang == "de" || lang.starts_with("de-") {
                de
            } else {
                en
            };
            table
                .entry((*key).to_string())
                .or_insert_with(|| (*text).to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_placeholders_match() {
        let mut seen = std::collections::BTreeSet::new();
        let placeholders = |s: &str| {
            let mut out: Vec<String> = s
                .split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}').map(|(n, _)| n.to_string()))
                .collect();
            out.sort();
            out
        };
        for (key, de, en) in UI_TEXTS {
            assert!(key.starts_with("ui."), "{key}");
            assert!(seen.insert(*key), "duplicate {key}");
            assert_eq!(placeholders(de), placeholders(en), "{key}");
        }
    }
}
